//! Explorer never opens a folder window elevated. An elevated caller (an installer's "Open folder", an admin
//! console) would otherwise get an elevated rexplorer: everything opened from it runs elevated, and later
//! medium-integrity launches cannot reach it (UIPI drops their WM_COPYDATA). So an elevated process starts itself
//! again under the desktop shell's token and exits. It needs that token and the shell user's environment block
//! (`CreateEnvironmentBlock`); when either cannot be had the window stays elevated.
//!
//! Installing (`--install`, `--uninstall`, `--register`, `--unregister`, `--import-explorer`, the setup window) does
//! not run above the user it installs for where a desktop shell runs below it: it writes where that user's other
//! programs can put a link first (`%LOCALAPPDATA%\Programs\rexplorer`, `install.txt`). `plan` decides from the two
//! tokens, and `below` carries it out:
//! - Quiet callers (winget, the Apps and Features entry, scripts/) wait and read the exit code, so the command line
//!   runs again under the desktop shell's token and this process waits and exits with that child's code.
//! - Elevated as someone else (a standard user who typed an administrator's password): attempted, not verified. If
//!   the signed-in user's shell can be opened, its token is theirs and the child gets their environment, so the
//!   install lands in their profile. Opening another account's explorer.exe may need SeDebugPrivilege, which nothing
//!   here enables: then there is no shell to join, and one of the next two rows decides.
//! - Elevated with no filtered half and no unelevated shell that can be joined: it installs here, as it always did,
//!   whoever is signed in. With User Account Control off (as GitHub says its hosted runners are and a test asserts
//!   there) or as SYSTEM nothing of this account runs below this process; the rest is under "Not covered".
//! - The elevated half of a split token and no unelevated shell to join (no shell window, a shell that is elevated
//!   too, one that cannot be opened): refused, exit code 1, nothing changed. Going on elevated is the hole this closes.
//! - This process's own token cannot be opened or read: `is_elevated` says elevated, an install is refused, and
//!   nothing is started, since a child would find the same and start another.
//! - The elevated process reads none of the user's files before it hands over (main.rs asks first), and the child
//!   gets the shell user's environment, not this one's: only the REXPLORER_* overrides and, for the same account,
//!   APPDATA and LOCALAPPDATA carry over, so a secret set in an administrator's terminal stays there. Building that
//!   environment, `CreateEnvironmentBlock` reads the shell user's `HKCU\Environment` and `Volatile Environment` in
//!   this process; the values go into the child's block and nowhere else.
//!
//! Not covered: a whole elevated token (no filtered half) with no shell it can join installs in place and honours its
//! own REXPLORER_INSTALL_DIR, REXPLORER_REG_BASE and LOCALAPPDATA, as before this gate existed, though programs with
//! fewer rights may run: the same account in another session (an administrator's remote or service sign-in; not
//! checked), or a standard user signed in under whom the built-in Administrator's password was typed (or `runas`
//! with User Account Control off) while their shell is ended, replaced by a custom one or cannot be opened.
use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, E_ACCESSDENIED, E_FAIL, HANDLE};
use windows::Win32::Security::{
    DuplicateTokenEx, EqualSid, GetTokenInformation, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID,
    TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_ELEVATION, TOKEN_ELEVATION_TYPE, TOKEN_IMPERSONATE,
    TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenElevationType, TokenElevationTypeDefault,
    TokenPrimary, TokenUser,
};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock, GetCommandLineW};
use windows::Win32::System::Threading::{
    CREATE_PROCESS_LOGON_FLAGS, CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, CreateProcessWithTokenW,
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
    PROCESS_QUERY_INFORMATION, STARTUPINFOW, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
use windows::core::{Error, HSTRING, PCWSTR, PWSTR, Result};

/// What a token is, for `plan`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Token {
    /// Not elevated: the user's everyday rights.
    Plain,
    /// Elevated with no filtered half (TokenElevationTypeDefault): User Account Control filters nothing for this
    /// account (off, the built-in Administrator, SYSTEM).
    Whole,
    /// The elevated half of a split token (TokenElevationTypeFull): the same account's other programs run below it.
    Full,
}

/// Where an install runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// In this process.
    Here,
    /// In a child under the desktop shell's token.
    Below,
    /// Nowhere: programs run below this process and it cannot join them.
    Refuse,
}

/// `token`: this process's, None when it cannot be opened or read. `shell_below`: the desktop shell's token could be
/// taken and is not elevated.
pub fn plan(token: Option<Token>, shell_below: bool) -> Plan {
    match (token, shell_below) {
        (Some(Token::Plain), _) => Plan::Here,
        // Nothing is started either: a child with the same fault would start the next.
        (None, _) => Plan::Refuse,
        (Some(Token::Whole | Token::Full), true) => Plan::Below,
        (Some(Token::Whole), false) => Plan::Here,
        (Some(Token::Full), false) => Plan::Refuse,
    }
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

unsafe fn info<T: Default>(tok: HANDLE, class: TOKEN_INFORMATION_CLASS) -> Option<T> {
    let mut v = T::default();
    let mut n = 0u32;
    unsafe { GetTokenInformation(tok, class, Some(&mut v as *mut T as *mut c_void), size_of::<T>() as u32, &mut n) }.ok()?;
    Some(v)
}

/// None when the token does not say.
unsafe fn token_of(tok: HANDLE) -> Option<Token> {
    unsafe {
        let (elevation, kind) = (info::<TOKEN_ELEVATION>(tok, TokenElevation)?, info::<TOKEN_ELEVATION_TYPE>(tok, TokenElevationType)?);
        Some(match kind {
            _ if elevation.TokenIsElevated == 0 => Token::Plain,
            k if k == TokenElevationTypeDefault => Token::Whole,
            _ => Token::Full,
        })
    }
}

fn own_token() -> Result<Owned> {
    let mut tok = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok)? };
    Ok(Owned(tok))
}

/// This process's token; None when it cannot be opened or read.
pub fn token() -> Option<Token> {
    own_token().ok().and_then(|t| unsafe { token_of(t.0) })
}

/// Whether this process holds an elevated (UAC) token. True when the token cannot be read.
pub fn is_elevated() -> bool {
    token() != Some(Token::Plain)
}

/// A primary copy of the desktop shell's token. Err when there is no shell, or its token is elevated too (UAC off).
fn shell_token() -> Result<Owned> {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_invalid() {
            return Err(Error::new(E_FAIL, "no desktop shell window"));
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(shell, Some(&mut pid));
        let process = Owned(OpenProcess(PROCESS_QUERY_INFORMATION, false, pid)?);
        let mut tok = HANDLE::default();
        OpenProcessToken(process.0, TOKEN_DUPLICATE | TOKEN_QUERY, &mut tok)?;
        let tok = Owned(tok);
        let mut primary = HANDLE::default();
        let access = TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID;
        DuplicateTokenEx(tok.0, access, None, SecurityImpersonation, TokenPrimary, &mut primary)?;
        let primary = Owned(primary);
        if token_of(primary.0) != Some(Token::Plain) {
            return Err(Error::new(E_FAIL, "the shell runs elevated too"));
        }
        Ok(primary)
    }
}

/// `plan` for this process, with its token and the shell's when the plan is `Below`. The shell is looked for only by
/// a process that knows it is elevated.
fn settle() -> (Plan, Option<(Owned, Owned)>) {
    let own = own_token().ok();
    let token = own.as_ref().and_then(|t| unsafe { token_of(t.0) });
    let shell = if matches!(token, Some(Token::Whole | Token::Full)) { shell_token().ok() } else { None };
    (plan(token, shell.is_some()), own.zip(shell))
}

/// `plan` for this process.
pub fn plan_here() -> Plan {
    settle().0
}

unsafe fn same_user(a: HANDLE, b: HANDLE) -> bool {
    // TOKEN_USER and the SID after it; u64s keep it aligned.
    let (mut x, mut y) = ([0u64; 16], [0u64; 16]);
    let sid = |tok: HANDLE, buf: &mut [u64; 16]| {
        let mut n = 0u32;
        unsafe {
            GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(buf) as u32, &mut n).ok()?;
            Some((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid)
        }
    };
    matches!((sid(a, &mut x), sid(b, &mut y)), (Some(p), Some(q)) if unsafe { EqualSid(p, q) }.is_ok())
}

/// The environment block of `token`'s user, as Windows builds it at sign-in, without the block's last terminator.
/// Windows reads that user's `HKCU\Environment` and `Volatile Environment` for it, in this process.
unsafe fn user_env(token: HANDLE) -> Result<Vec<u16>> {
    unsafe {
        let mut block = std::ptr::null_mut::<c_void>();
        CreateEnvironmentBlock(&mut block, Some(token), false)?;
        let p = block as *const u16;
        let mut n = 0;
        while *p.add(n) != 0 || *p.add(n + 1) != 0 {
            n += 1;
        }
        let v = std::slice::from_raw_parts(p, n + 1).to_vec();
        let _ = DestroyEnvironmentBlock(block);
        Ok(v)
    }
}

/// A child's environment block: `theirs` (`user_env` of the shell's account), with these of `vars` (this process's)
/// in place of its own entries of the same name: the REXPLORER_* overrides a script set, and for the same account
/// APPDATA and LOCALAPPDATA (a scratch profile). Nothing else of an elevated environment reaches the child.
fn env_block(vars: impl Iterator<Item = (OsString, OsString)>, theirs: &[u16], same_user: bool) -> Vec<u16> {
    let name = |k: &OsString| k.to_string_lossy().to_ascii_uppercase();
    let carried: Vec<(OsString, OsString)> = vars
        .filter(|(k, _)| name(k).starts_with("REXPLORER_") || (same_user && matches!(name(k).as_str(), "APPDATA" | "LOCALAPPDATA")))
        .collect();
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in &carried {
        block.extend(k.encode_wide().chain(Some(b'=' as u16)).chain(v.encode_wide()).chain(Some(0)));
    }
    // One entry a name: a program that rebuilds the block (std's Command with .env()) keeps the last of two.
    for entry in theirs.split(|&c| c == 0).filter(|e| !e.is_empty()) {
        let end = entry.iter().skip(1).position(|&c| c == b'=' as u16).map_or(entry.len(), |i| i + 1);
        let theirs_name = String::from_utf16_lossy(&entry[..end]).to_ascii_uppercase();
        if !carried.iter().any(|(k, _)| name(k) == theirs_name) {
            block.extend(entry.iter().copied().chain(Some(0)));
        }
    }
    block.push(0);
    block
}

/// Starts `exe` with the command line `cmd` and the environment `env` under `token`; with `wait`, answers its exit
/// code once it ended.
unsafe fn run_as(token: HANDLE, exe: &Path, cmd: &[u16], env: &[u16], wait: bool) -> Result<Option<u32>> {
    let exe = HSTRING::from(exe.as_os_str());
    let mut cmd: Vec<u16> = cmd.iter().copied().chain(Some(0)).collect();
    let env = Some(env.as_ptr() as *const c_void);
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        // An elevated process may hand another token to the first only (SeImpersonatePrivilege). The second serves a
        // process given a copy of its own token, which is all a test can do unelevated.
        let line = Some(PWSTR(cmd.as_mut_ptr()));
        CreateProcessWithTokenW(token, CREATE_PROCESS_LOGON_FLAGS(0), &exe, line, CREATE_UNICODE_ENVIRONMENT, env, PCWSTR::null(), &si, &mut pi)
            .or_else(|first| {
                CreateProcessAsUserW(Some(token), &exe, line, None, None, false, CREATE_UNICODE_ENVIRONMENT, env, PCWSTR::null(), &si, &mut pi)
                    .map_err(|_| first)
            })?;
        let _ = CloseHandle(pi.hThread);
        let process = Owned(pi.hProcess);
        if !wait {
            return Ok(None);
        }
        WaitForSingleObject(process.0, INFINITE);
        let mut code = 0u32;
        GetExitCodeProcess(process.0, &mut code)?;
        Ok(Some(code))
    }
}

/// `run_as` under the shell's token: `run`'s exe and command line, or this exe (named, not found by a search of the
/// command line's first token) with its own command line.
unsafe fn run_below(own: &Owned, shell: &Owned, run: Option<(&Path, &str)>, wait: bool) -> Result<Option<u32>> {
    unsafe {
        let env = env_block(std::env::vars_os(), &user_env(shell.0)?, same_user(own.0, shell.0));
        match run {
            Some((exe, cmd)) => run_as(shell.0, exe, &cmd.encode_utf16().collect::<Vec<u16>>(), &env, wait),
            None => {
                let exe = std::env::current_exe().map_err(|e| Error::new(E_FAIL, e.to_string()))?;
                run_as(shell.0, &exe, GetCommandLineW().as_wide(), &env, wait)
            }
        }
    }
}

/// Starts this exe again with the same command line under the desktop shell's token; the caller exits on Ok.
/// Err when there is no shell, its token is elevated too (UAC off), this process's own cannot be read, or the shell
/// user's environment block cannot be built (`CreateEnvironmentBlock`): then this process just keeps running, elevated.
pub fn relaunch_unelevated() -> Result<()> {
    let own = own_token()?;
    if unsafe { token_of(own.0) }.is_none() {
        return Err(Error::new(E_FAIL, "this process's token cannot be read"));
    }
    let shell = shell_token()?;
    unsafe { run_below(&own, &shell, None, false) }.map(drop)
}

/// Carries out `plan` for `run` (an exe and its command line; None: this exe and its own command line).
/// Ok(None): `Plan::Here`, the caller does it itself. Ok(Some(code)): it ran under the shell's token; with `wait`,
/// `code` is its exit code. Err: `Plan::Refuse`, or the child could not be started; nothing ran.
pub fn below(run: Option<(&Path, &str)>, wait: bool) -> Result<Option<u32>> {
    match settle() {
        (Plan::Here, _) => Ok(None),
        (Plan::Below, Some((own, shell))) => Ok(Some(unsafe { run_below(&own, &shell, run, wait) }?.unwrap_or(0))),
        _ => Err(Error::new(E_ACCESSDENIED, "elevated, with no unelevated desktop shell to run under")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_an_install_runs() {
        assert_eq!(plan(Some(Token::Plain), false), Plan::Here, "the usual case; no shell is looked for");
        assert_eq!(plan(Some(Token::Plain), true), Plan::Here);
        assert_eq!(plan(Some(Token::Full), true), Plan::Below, "an administrator's terminal: the child installs, this process waits");
        assert_eq!(plan(Some(Token::Full), false), Plan::Refuse, "no way down: never elevated");
        assert_eq!(plan(Some(Token::Whole), true), Plan::Below, "the built-in Administrator's password typed for a standard user whose shell can be opened");
        assert_eq!(plan(Some(Token::Whole), false), Plan::Here, "no shell to join: in place as before, whoever is signed in (User Account Control off, SYSTEM)");
        assert_eq!(plan(None, true), Plan::Refuse, "a token that cannot be read starts nothing, shell or not");
        assert_eq!(plan(None, false), Plan::Refuse);
    }

    #[test]
    fn this_process_installs_here_unless_it_is_elevated_over_a_shell() {
        let (token, here) = (token(), plan_here());
        if token == Some(Token::Plain) {
            assert_eq!(here, Plan::Here);
        }
        // The smoke checks start `--install` and look for its windows in that process: a hosted runner must install
        // in the process it started. Its account is an administrator with User Account Control off, by GitHub's word;
        // this is the token's (never Full, or `here` would not be Here).
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            assert_eq!(here, Plan::Here, "the hosted runner's token ({token:?}) is not what elevation.rs takes it for");
        }
    }

    fn own_primary() -> Owned {
        let mut own = HANDLE::default();
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut own) }.unwrap();
        let own = Owned(own);
        let mut primary = HANDLE::default();
        let access = TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID;
        unsafe { DuplicateTokenEx(own.0, access, None, SecurityImpersonation, TokenPrimary, &mut primary) }.unwrap();
        Owned(primary)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn a_child_under_a_token_is_waited_for_and_its_exit_code_comes_back() {
        let token = own_primary();
        let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        // The exit code is the variable's value: it is the block handed over that the child reads.
        let theirs = unsafe { user_env(token.0) }.unwrap();
        let env = env_block([("REXPLORER_TEST_EXIT".into(), "37".into())].into_iter(), &theirs, true);
        let line = wide("cmd.exe /d /c exit %REXPLORER_TEST_EXIT%");
        assert_eq!(unsafe { run_as(token.0, &cmd, &line, &env, true) }.unwrap(), Some(37));
        assert_eq!(unsafe { run_as(token.0, &cmd, &wide("cmd.exe /d /c exit 0"), &env, true) }.unwrap(), Some(0));
        assert_eq!(unsafe { run_as(token.0, &cmd, &line, &env, false) }.unwrap(), None, "not waited for");
        assert!(unsafe { run_as(token.0, Path::new(r"C:\no such folder\no.exe"), &line, &env, true) }.is_err());
    }

    #[test]
    fn this_exe_or_another_runs_under_the_shells_token_with_that_users_environment() {
        // The shell's token is stood in for by a copy of this process's: the same account. cargo sets
        // CARGO_MANIFEST_DIR for this process, which is not one of the names that carry over.
        let (own, shell) = (own_token().unwrap(), own_primary());
        let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let line = "cmd.exe /d /c if defined CARGO_MANIFEST_DIR (exit 9) else if defined LOCALAPPDATA (exit 41) else (exit 8)";
        assert_eq!(unsafe { run_below(&own, &shell, Some((&cmd, line)), true) }.unwrap(), Some(41));
        assert_eq!(unsafe { run_below(&own, &shell, Some((&cmd, line)), false) }.unwrap(), None);
    }

    #[test]
    fn a_child_gets_the_shell_users_environment_and_only_the_overrides_of_this_one() {
        let vars = || [("APPDATA", r"C:\scratch"), ("Rexplorer_Reg_Base", "x"), ("SECRET", "s"), ("PATH", "p")].into_iter().map(|(k, v)| (k.into(), v.into()));
        let text = |block: Vec<u16>| String::from_utf16(&block).unwrap();
        let theirs = wide("=C:=C:\\x\0AppData=C:\\Users\\them\0PATH=q\0REXPLORER_REG_BASE=theirs\0");
        // The same account: its scratch profile and overrides, once each, and nothing else of this process.
        assert_eq!(text(env_block(vars(), &theirs, true)), "APPDATA=C:\\scratch\0Rexplorer_Reg_Base=x\0=C:=C:\\x\0PATH=q\0\0");
        // Another account: its own profile, with the overrides alone.
        assert_eq!(text(env_block(vars(), &theirs, false)), "Rexplorer_Reg_Base=x\0=C:=C:\\x\0AppData=C:\\Users\\them\0PATH=q\0\0");
        // One terminator where Windows wants two for an empty block: never built, `user_env` always has entries.
        assert_eq!(text(env_block(std::iter::empty(), &[], true)), "\0");
    }

    #[test]
    fn a_users_environment_is_read_from_their_token() {
        let token = own_primary();
        let block = String::from_utf16(&unsafe { user_env(token.0) }.unwrap()).unwrap();
        let names: Vec<String> = block.split_terminator('\0').filter_map(|e| e.split_once('=')).map(|(k, _)| k.to_ascii_uppercase()).collect();
        assert!(names.iter().any(|n| n == "LOCALAPPDATA") && names.iter().any(|n| n == "SYSTEMROOT"), "{names:?}");
        assert!(block.ends_with('\0') && !block.ends_with("\0\0"), "each entry ended, the block's own end left to env_block");
        assert!(unsafe { same_user(token.0, own_token().unwrap().0) });
    }
}
