//! Updates: the opt-in daily check (Folder options, or the question `--install` asks; `check_updates=true`, off by
//! default), the check someone asks for (`check_now`), and "Update now".
//!
//! A check is one HTTPS GET to `api.github.com/repos/CodingDiego/rexplorer/releases/latest` with User-Agent
//! `rexplorer/<version>`, no cookies, no credentials, no ids. It follows no redirect, reads at most `MAX_BODY` bytes
//! within `CHECK_DEADLINE` and takes only the release's version from the answer. `auto_check` makes it at most once
//! a day and never with the setting off; `check_now` makes it once per call. Nothing else here asks the network
//! unasked.
//!
//! "Update now", only on a click on the notice of the installed copy, for a version newer than this build and than
//! the installed copy: three HTTPS GETs to `github.com/CodingDiego/rexplorer/releases/download/v<version>/`,
//! `SHA256SUMS.txt` (at most `MAX_SUMS` bytes), this build's `rexplorer-<version>-<x64|arm64>.exe` (at most
//! `MAX_EXE`) and `rexplorer-<version>.sigstore.json` (at most `attest::MAX_BUNDLE`). The path is built from the
//! checked version's numbers. One redirect is followed, by hand: HTTPS on port 443 to `github.com` or a host under
//! `githubusercontent.com` (GitHub's asset host), nowhere else; cookies and authentication stay off.
//!
//! The exe is installed only if both hold: it is listed exactly once in SHA256SUMS.txt with its SHA-256 (BCrypt) and
//! is an exe for this machine, and the bundle proves (`attest::verify`) that the release workflow of this repository
//! built these bytes at the tag `v<version>`. A missing or unprovable bundle installs nothing; there is no fallback
//! to the hash alone and no override. Then the exe runs as `--install --quiet` from a new folder inside the install
//! folder (only this user can write there, unlike a shared %TEMP%), which replaces the installed copy; started from
//! there, the installer itself refuses unless it is newer than the installed copy (install.rs). Each download ends
//! after `DEADLINE`, the wait for the installer after `INSTALL_WAIT`. The files are not code-signed: the proof is of
//! which workflow built them, not of who may push a tag (SECURITY.md).

use std::ffi::c_void;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use crate::attest::{self, Reject};

/// What the notice opens: a fixed page, never a URL taken from the response.
pub const RELEASE_PAGE: &str = "https://github.com/CodingDiego/rexplorer/releases/latest";
const HOST: &str = "api.github.com";
const PATH: &str = "/repos/CodingDiego/rexplorer/releases/latest";
const MAX_BODY: usize = 1 << 20;
/// Where "Update now" downloads a release's files: `https://github.com<RELEASES>/v<version>/<file>`.
const DOWNLOAD_HOST: &str = "github.com";
const RELEASES: &str = "/CodingDiego/rexplorer/releases/download";
const SUMS: &str = "SHA256SUMS.txt";
/// The prefix of `run_installer`'s folder: `rexplorer-update-<pid>-<hex>` in the install folder.
pub const UPDATE_DIR: &str = "rexplorer-update-";
pub const MAX_SUMS: usize = 64 << 10;
pub const MAX_EXE: usize = 64 << 20;
/// A whole download, its redirect included, however slowly the bytes trickle in.
const DEADLINE: Duration = Duration::from_secs(10 * 60);
/// The check's one GET: someone may be waiting for "Check for updates".
const CHECK_DEADLINE: Duration = Duration::from_secs(30);
/// The installer's run, in ms: past it the notice says it failed (the installer may still finish).
const INSTALL_WAIT: u32 = 5 * 60 * 1000;
/// This build's architecture: its name in a release's files and its PE Machine.
const ARCH: (&str, u16) = if cfg!(target_arch = "aarch64") { ("arm64", 0xAA64) } else { ("x64", 0x8664) };
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// In the settings folder: the last check's time (its mtime) and the version it found.
const STAMP: &str = "update-check.txt";

/// `1.2.3`, `v1.2.3` or `1.2` (missing parts are 0). Pre-releases, build metadata and anything else are None.
pub fn parse_version(s: &str) -> Option<[u32; 3]> {
    let parts: Vec<&str> = s.strip_prefix('v').unwrap_or(s).split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut v = [0; 3];
    for (slot, p) in v.iter_mut().zip(&parts) {
        // u32's parser takes a leading '+'; a tag does not.
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = p.parse().ok()?;
    }
    Some(v)
}

fn format(v: [u32; 3]) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}

/// The `tag_name` of a GitHub "latest release" JSON body, as a version.
pub fn parse_latest(body: &[u8]) -> Option<[u32; 3]> {
    let text = String::from_utf8_lossy(body);
    // A quote inside a JSON string is escaped, so this only matches a key.
    let rest = &text[text.find("\"tag_name\"")? + "\"tag_name\"".len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    parse_version(&rest[..rest.find('"')?])
}

/// Any bytes as a release answer or a version: no panic, and what parses reads back through its own text.
#[cfg(any(test, fuzzing))]
pub fn fuzz_check(body: &[u8]) {
    if let Some(v) = parse_latest(body) {
        assert_eq!(parse_version(&format(v)), Some(v), "{body:?}");
    }
    let text = String::from_utf8_lossy(body);
    assert!(parse_version(&text).is_none_or(|v| parse_version(&format(v)) == Some(v)), "{body:?}");
    let _ = newer([u32::MAX; 3], &text);
    // The same bytes as a release's SHA256SUMS.txt and as a downloaded exe.
    if sum_of(body, "rexplorer-1.0.0-x64.exe").is_ok() {
        assert!(text.contains("rexplorer-1.0.0-x64.exe"), "{body:?}");
    }
    let _ = is_exe_for(body, ARCH.1);
}

/// One dot-separated part of a pre-release (`rc`, `1`): numbers before words, numbers by value (SemVer).
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Pre {
    Num(u64),
    Word(String),
}

/// This build's version, a pre-release too, in SemVer order: 0.2.0 < 1.0.0-rc.1 < 1.0.0-rc.2 < 1.0.0. Field order is
/// the comparison order.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Current {
    core: [u32; 3],
    release: bool,
    pre: Vec<Pre>,
}

fn parse_current(s: &str) -> Option<Current> {
    let s = s.split_once('+').map_or(s, |(v, _)| v);
    let (core, pre) = s.split_once('-').map_or((s, None), |(c, p)| (c, Some(p)));
    let pre = match pre {
        None => Vec::new(),
        Some(p) => p
            .split('.')
            .map(|id| match id.parse::<u64>() {
                Ok(n) if id.bytes().all(|b| b.is_ascii_digit()) => Some(Pre::Num(n)),
                _ if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => Some(Pre::Word(id.to_string())),
                _ => None,
            })
            .collect::<Option<_>>()?,
    };
    Some(Current { core: parse_version(core)?, release: pre.is_empty(), pre })
}

/// `latest` (a release, never a pre-release) as text when it is newer than `current`.
fn newer(latest: [u32; 3], current: &str) -> Option<String> {
    (Current { core: latest, release: true, pre: Vec::new() } > parse_current(current)?).then(|| format(latest))
}

/// Whether release `version` is newer than `installed` (pre-releases included); None when either is no version.
pub fn is_newer(version: &str, installed: &str) -> Option<bool> {
    Some(Current { core: parse_version(version)?, release: true, pre: Vec::new() } > parse_current(installed)?)
}

/// Whether the build `own` (a pre-release too) is newer than `installed`; None when either is no version.
pub fn build_is_newer(own: &str, installed: &str) -> Option<bool> {
    Some(parse_current(own)? > parse_current(installed)?)
}

/// Checked under a day ago; a stamp from the future (the clock moved back) is stale.
fn fresh(checked: SystemTime, now: SystemTime) -> bool {
    now.duration_since(checked).is_ok_and(|d| d < DAY)
}

/// What a check's one request brought: `fetch_latest` is the real one, tests pass their own.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Fetched {
    /// The body of a 200 answer.
    Body(Vec<u8>),
    /// GitHub's rate limit (60 requests an hour for an address): when it ends, in Unix seconds, if the answer said.
    Limited(Option<u64>),
    /// No answer, another status, a body over its cap or past the deadline.
    Failed,
}

/// What `check_now` found.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Checked {
    /// A release newer than this build.
    Newer(String),
    /// This build is the latest release.
    Current,
    /// This build is newer than the latest release (named): a build from source, or a release candidate past it.
    Ahead(String),
    Offline,
    /// As `Fetched::Limited`.
    RateLimited(Option<u64>),
    /// An answer without a release version in it.
    Malformed,
}

/// The daily check: the release newer than `current`, if any, from the last check's answer while it is under a day
/// old, else asked now through `fetch`. With `enabled` (the profile's `check_updates`) off it returns at once:
/// no request, no file. Blocks on the network: call it on a worker thread.
pub fn auto_check(enabled: bool, dir: &Path, current: &str, fetch: impl FnOnce() -> Fetched) -> Option<String> {
    if !enabled {
        return None;
    }
    let stamp = dir.join(STAMP);
    let checked = std::fs::metadata(&stamp).and_then(|m| m.modified());
    let latest = if checked.is_ok_and(|t| fresh(t, SystemTime::now())) {
        parse_version(std::fs::read_to_string(&stamp).ok()?.trim())?
    } else {
        // Stamped before asking, so a failed check also waits a day; no stamp, no request.
        std::fs::write(&stamp, "").ok()?;
        let Fetched::Body(body) = fetch() else { return None };
        let v = parse_latest(&body)?;
        let _ = std::fs::write(&stamp, format(v));
        v
    };
    newer(latest, current)
}

/// "Check for updates": asks now, once, whatever the daily stamp says. An answer with a version in it becomes the
/// daily check's answer for a day; a failure leaves the stamp as it was. Blocks on the network: call it on a worker
/// thread.
pub fn check_now(dir: &Path, current: &str, fetch: impl FnOnce() -> Fetched) -> Checked {
    let latest = match fetch() {
        Fetched::Body(body) => match parse_latest(&body) {
            Some(v) => v,
            None => return Checked::Malformed,
        },
        Fetched::Limited(until) => return Checked::RateLimited(until),
        Fetched::Failed => return Checked::Offline,
    };
    let _ = std::fs::write(dir.join(STAMP), format(latest));
    let release = Current { core: latest, release: true, pre: Vec::new() };
    match parse_current(current).map(|have| release.cmp(&have)) {
        Some(std::cmp::Ordering::Greater) => Checked::Newer(format(latest)),
        Some(std::cmp::Ordering::Less) => Checked::Ahead(format(latest)),
        // A build whose own version does not parse is offered nothing, as by `newer`.
        Some(std::cmp::Ordering::Equal) | None => Checked::Current,
    }
}

/// The real `fetch` of both checks: one GET for the latest release, no redirect followed, within `CHECK_DEADLINE`.
pub fn fetch_latest() -> Fetched {
    match request(HOST, PATH, MAX_BODY, Instant::now() + CHECK_DEADLINE) {
        Some(Answer::Body(body)) => Fetched::Body(body),
        Some(Answer::Limited(until)) => Fetched::Limited(until),
        _ => Fetched::Failed,
    }
}

/// What `--install` does with the profile's `check_updates`.
#[derive(Debug, PartialEq, Eq)]
pub enum Setup {
    /// A new install with someone there: ask, "no" by default.
    Ask,
    /// `--check-updates` / `--no-check-updates` answered.
    Set(bool),
    /// `--quiet` (Update now's own install too), or an update of an installed copy: the setting stays as it is.
    Keep,
}

pub fn setup(switch: Option<bool>, quiet: bool, installed: bool) -> Setup {
    match switch {
        Some(on) => Setup::Set(on),
        None if quiet || installed => Setup::Keep,
        None => Setup::Ask,
    }
}

/// Why "Update now" did not finish. Before `Install` nothing ran; after it, what the installer did is not known.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Failure {
    /// The version is not newer than this build, or than the installed copy: asked for nothing, changed nothing.
    NotNewer,
    /// The release has no bare exe for this build (404, or not in its SHA256SUMS.txt): releases up to 1.1.0.
    NotPublished,
    /// No answer, another status, or a body over its cap.
    Download,
    /// SHA256SUMS.txt is malformed or lists the exe twice, the hash differs, the file is no exe for this machine, or
    /// the release has no provenance bundle.
    Verify,
    /// The bundle does not prove that the release workflow built this exe: the check that refused it.
    Provenance(Reject),
    /// The downloaded installer could not be written or started, reported an error, or did not end in time.
    Install,
}

/// This build's bare exe in a release: `rexplorer-1.2.3-x64.exe`.
pub fn asset_name(v: [u32; 3]) -> String {
    format!("rexplorer-{}-{}.exe", format(v), ARCH.0)
}

/// A release file's path on `DOWNLOAD_HOST`, from the version's numbers only.
fn release_path(v: [u32; 3], file: &str) -> String {
    format!("{RELEASES}/v{}/{file}", format(v))
}

/// A release's provenance bundle: `rexplorer-1.2.3.sigstore.json`, one for all its files.
pub fn bundle_name(v: [u32; 3]) -> String {
    format!("rexplorer-{}.sigstore.json", format(v))
}

/// Downloads release `version` (as a check returned it), checks it and installs it over the installed copy:
/// `fetch(path, cap)` gets SHA256SUMS.txt, this build's exe and the provenance bundle; the exe then runs as
/// `--install --quiet` from a new folder in the install folder. `download` is the real `fetch`; tests pass local
/// bytes. Blocks: call it on a worker thread.
pub fn install_release(version: &str, fetch: impl Fn(&str, usize) -> Result<Vec<u8>, Failure>) -> Result<(), Failure> {
    let installed = crate::install::installed_version(&crate::install::reg_base());
    install_with(version, env!("CARGO_PKG_VERSION"), installed.as_deref(), fetch, attest::verify, run_installer)
}

/// `install_release` with the provenance check left to the caller, for the test that installs a local build, which
/// no release workflow built. Only with the `test-seams` feature, which no shipped build has (crates/app turns it on
/// for its tests alone).
#[cfg(feature = "test-seams")]
pub fn install_release_unproven(
    version: &str,
    fetch: impl Fn(&str, usize) -> Result<Vec<u8>, Failure>,
    verify: impl FnOnce(&[u8], &[u8; 32], [u32; 3], &str) -> Result<(), Reject>,
) -> Result<(), Failure> {
    let installed = crate::install::installed_version(&crate::install::reg_base());
    install_with(version, env!("CARGO_PKG_VERSION"), installed.as_deref(), fetch, verify, run_installer)
}

/// `install_release` for the build `running` over the copy `installed` (its version, None without one); `verify`
/// is `attest::verify` and `run` runs the checked exe. Nothing reaches `run` that both checks did not pass.
fn install_with(
    version: &str,
    running: &str,
    installed: Option<&str>,
    fetch: impl Fn(&str, usize) -> Result<Vec<u8>, Failure>,
    verify: impl FnOnce(&[u8], &[u8; 32], [u32; 3], &str) -> Result<(), Reject>,
    run: impl FnOnce(&[u8], &[u8; 32]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let v = parse_version(version).ok_or(Failure::Verify)?;
    // Only ever forward, and before any request: an older release is as well signed as a new one. Installed another
    // way since the check (a window open for days) counts too.
    match installed.map(|have| is_newer(version, have)) {
        _ if newer(v, running).is_none() => return Err(Failure::NotNewer),
        Some(Some(false)) => return Err(Failure::NotNewer),
        // An Apps entry that names no version: "already installed" would tell that copy it is current, for ever.
        Some(None) => return Err(Failure::Verify),
        None | Some(Some(true)) => {}
    }
    let name = asset_name(v);
    let capped = |b: Vec<u8>, cap: usize| if b.len() > cap { Err(Failure::Download) } else { Ok(b) };
    let sums = capped(fetch(&release_path(v, SUMS), MAX_SUMS)?, MAX_SUMS)?;
    let want = sum_of(&sums, &name)?;
    let exe = capped(fetch(&release_path(v, &name), MAX_EXE)?, MAX_EXE)?;
    let hash = sha256(&exe).ok_or(Failure::Verify)?;
    if hash != want || !is_exe_for(&exe, ARCH.1) {
        return Err(Failure::Verify);
    }
    // A release without a bundle is unproven, not "nothing published": the hash list alone installs nothing. A
    // bundle over its cap (`download` hands back `cap + 1` bytes for it) goes to `verify`, which refuses its shape.
    let bundle = match fetch(&release_path(v, &bundle_name(v)), attest::MAX_BUNDLE) {
        Err(Failure::NotPublished) => return Err(Failure::Verify),
        other => other?,
    };
    // The hash of the bytes that will run, not the list's word for it.
    verify(&bundle, &hash, v, ARCH.0).map_err(Failure::Provenance)?;
    run(&exe, &hash)
}

/// One line for rexplorer.log about an "Update now" that ended: the version's numbers and the outcome's name
/// (`update 1.5.0: Provenance(Identity)`). No path, and nothing of the network's but those numbers.
pub fn log_line(version: &str, result: &Result<(), Failure>) -> String {
    let v = parse_version(version).map_or_else(|| "?".to_string(), format);
    match result {
        Ok(()) => format!("update {v}: installed"),
        Err(why) => format!("update {v}: {why:?}"),
    }
}

/// The real `fetch` of `install_release`: a GET on github.com that follows one redirect, by hand, to GitHub's asset
/// host and nowhere else (`redirect_target`). Both requests share `DEADLINE`. A body over `cap` comes back as
/// `cap + 1` zero bytes, nothing of the body itself, as a local fetch's oversized one does: too long, not missing.
pub fn download(path: &str, cap: usize) -> Result<Vec<u8>, Failure> {
    let until = Instant::now() + DEADLINE;
    let answer = match request(DOWNLOAD_HOST, path, cap, until) {
        Some(Answer::Moved(to)) => {
            let (host, path) = redirect_target(&to).ok_or(Failure::Download)?;
            request(&host, &path, cap, until)
        }
        other => other,
    };
    match answer {
        Some(Answer::Body(body)) => Ok(body),
        Some(Answer::TooLong) => Ok(vec![0; cap + 1]),
        Some(Answer::Status(404)) => Err(Failure::NotPublished),
        // A second redirect too: one hop is all GitHub needs.
        _ => Err(Failure::Download),
    }
}

/// Whether a download may be redirected to `host`: github.com itself or a name under githubusercontent.com, whole
/// labels only, so neither `evilgithubusercontent.com` nor `githubusercontent.com.evil.example` passes.
fn redirect_host_ok(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let label = |l: &str| !l.is_empty() && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    host == DOWNLOAD_HOST || host.strip_suffix(".githubusercontent.com").is_some_and(|sub| sub.split('.').all(label))
}

/// The host and path a redirect's `Location` names, if a download may follow it: an absolute HTTPS URL on port 443
/// without a user name, to a host `redirect_host_ok` takes. WinHTTP splits the URL, the same code that connects.
fn redirect_target(location: &str) -> Option<(String, String)> {
    use windows::Win32::Networking::WinHttp::{URL_COMPONENTS, WINHTTP_INTERNET_SCHEME_HTTPS, WinHttpCrackUrl};
    // NUL-terminated: WinHTTP reads a length of 0 as "up to the NUL".
    let url: Vec<u16> = location.encode_utf16().chain(Some(0)).collect();
    // A length of 1 with no buffer asks for a pointer into `url` and the part's real length.
    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: 1,
        dwUserNameLength: 1,
        dwPasswordLength: 1,
        dwUrlPathLength: 1,
        dwExtraInfoLength: 1,
        ..Default::default()
    };
    // SAFETY: `parts` is sized and zeroed as WinHttpCrackUrl wants; the pointers it returns are into `url`.
    let part = |p: windows::core::PWSTR, len: u32| unsafe { (!p.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len as usize))) };
    unsafe { WinHttpCrackUrl(&url[..url.len() - 1], 0, &mut parts) }.ok()?;
    let host = part(parts.lpszHostName, parts.dwHostNameLength)?;
    let plain = parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS && parts.nPort == 443 && parts.dwUserNameLength == 0 && parts.dwPasswordLength == 0;
    if !plain || !redirect_host_ok(&host) {
        return None;
    }
    let query = part(parts.lpszExtraInfo, parts.dwExtraInfoLength).unwrap_or_default();
    // The path and query as sent; a fragment is never sent.
    Some((host, part(parts.lpszUrlPath, parts.dwUrlPathLength)? + query.split('#').next().unwrap_or_default()))
}

/// The SHA-256 that SHA256SUMS.txt gives for `name`. Every line must be `<64 hex digits><spaces>[*]<file>` (LF or
/// CRLF), no file listed twice; otherwise, or if any line is malformed, the whole list is refused (`Verify`). A file
/// not listed is `NotPublished`; a name with a folder (`rexplorer-1.0.0-x64/rexplorer.exe`) never matches a bare one.
fn sum_of(sums: &[u8], name: &str) -> Result<[u8; 32], Failure> {
    let text = std::str::from_utf8(sums).map_err(|_| Failure::Verify)?;
    let mut seen: Vec<(&str, [u8; 32])> = Vec::new();
    for line in text.strip_suffix('\n').unwrap_or(text).split('\n') {
        let (hash, file) = sum_line(line.strip_suffix('\r').unwrap_or(line)).ok_or(Failure::Verify)?;
        if seen.iter().any(|(f, _)| *f == file) {
            return Err(Failure::Verify);
        }
        seen.push((file, hash));
    }
    seen.iter().find(|(f, _)| *f == name).map(|(_, h)| *h).ok_or(Failure::NotPublished)
}

fn sum_line(line: &str) -> Option<([u8; 32], &str)> {
    // from_str_radix takes a leading '+': only hex digits get that far.
    let hex = line.get(..64).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let rest = &line[64..];
    let file = rest.trim_start_matches([' ', '\t']);
    let file = file.strip_prefix('*').unwrap_or(file);
    if file.len() == rest.len() || file.is_empty() || file.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let mut hash = [0u8; 32];
    for (i, b) in hash.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some((hash, file))
}

/// SHA-256 by Windows' own BCrypt.
pub fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) }.is_ok().then_some(out)
}

/// A PE exe, not a DLL, whose Machine is `machine`.
fn is_exe_for(b: &[u8], machine: u16) -> bool {
    let u16_at = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let Some(pe) = b.get(0x3c..0x40).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize) else { return false };
    // Characteristics: IMAGE_FILE_EXECUTABLE_IMAGE set, IMAGE_FILE_DLL clear.
    b.starts_with(b"MZ")
        && b.get(pe..pe + 4) == Some(b"PE\0\0")
        && u16_at(pe + 4) == Some(machine)
        && u16_at(pe + 22).is_some_and(|c| c & 0x0002 != 0 && c & 0x2000 == 0)
}

/// Writes the checked exe into a new folder in the install folder, runs it as `--install --quiet` from there, waits,
/// and deletes the folder. No install folder (uninstalled since), no run.
fn run_installer(exe: &[u8], hash: &[u8; 32]) -> Result<(), Failure> {
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    // The pid lets `install::cleanup_old` sweep the folder of a rexplorer that died mid-update.
    let dir = crate::install::default_dir().join(format!("{UPDATE_DIR}{}-{nanos:x}", std::process::id()));
    // create_dir, not create_dir_all: a folder that is already there is not ours.
    std::fs::create_dir(&dir).map_err(|_| Failure::Install)?;
    let r = run_from(&dir.join("rexplorer.exe"), exe, hash);
    let _ = std::fs::remove_dir_all(&dir);
    r
}

fn run_from(path: &Path, exe: &[u8], hash: &[u8; 32]) -> Result<(), Failure> {
    use std::io::{Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
    use windows::Win32::System::Threading::*;
    use windows::core::{HSTRING, PWSTR};

    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(exe));
    written.map_err(|_| Failure::Install)?;
    // Held open with writes and deletes denied until the installer exits, and hashed again through this handle:
    // what runs is what was checked.
    let mut held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(path).map_err(|_| Failure::Install)?;
    let mut again = Vec::with_capacity(exe.len());
    held.read_to_end(&mut again).map_err(|_| Failure::Install)?;
    if sha256(&again) != Some(*hash) {
        return Err(Failure::Verify);
    }
    let app = HSTRING::from(path.as_os_str());
    // Its own folder as the working directory too, not rexplorer's.
    let cwd = HSTRING::from(path.parent().unwrap_or(path).as_os_str());
    let mut line: Vec<u16> = format!("\"{}\" --install --quiet", path.display()).encode_utf16().chain(Some(0)).collect();
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    let mut code = 1u32;
    unsafe {
        CreateProcessW(&app, Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, &cwd, &si, &mut pi)
            .map_err(|_| Failure::Install)?;
        let _ = CloseHandle(pi.hThread);
        // Still running at the limit: its exit code is STILL_ACTIVE, an Install failure.
        WaitForSingleObject(pi.hProcess, INSTALL_WAIT);
        let _ = GetExitCodeProcess(pi.hProcess, &mut code);
        let _ = CloseHandle(pi.hProcess);
    }
    drop(held);
    if code == 0 { Ok(()) } else { Err(Failure::Install) }
}

/// Reads to the end through `read` (bytes read into the buffer, 0 at the end, None on an error). A longer or slower
/// body is a failure, never cut short: Err(true) past `cap` bytes, Err(false) on an error or once `until` has passed.
fn read_capped(mut read: impl FnMut(&mut [u8]) -> Option<usize>, cap: usize, until: Instant) -> Result<Vec<u8>, bool> {
    let (mut body, mut buf) = (Vec::new(), vec![0u8; 64 << 10]);
    loop {
        if Instant::now() >= until {
            return Err(false);
        }
        let n = read(&mut buf).ok_or(false)?;
        if n == 0 {
            return Ok(body);
        }
        if body.len() + n > cap {
            return Err(true);
        }
        body.extend_from_slice(buf.get(..n).ok_or(false)?);
    }
}

/// What one GET brought.
enum Answer {
    /// 200 and its body.
    Body(Vec<u8>),
    /// 200 with a body over the cap.
    TooLong,
    /// A redirect and its `Location`, not followed.
    Moved(String),
    /// GitHub's rate limit, and when it ends if the answer said.
    Limited(Option<u64>),
    /// Any other status.
    Status(u32),
}

/// GitHub's rate limit: 403 or 429 with `x-ratelimit-remaining: 0`. Some(when it ends, `x-ratelimit-reset` in Unix
/// seconds, if that is a number).
fn limited(status: u32, remaining: Option<&str>, reset: Option<&str>) -> Option<Option<u64>> {
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit()).then(|| t.parse().ok())?;
    (matches!(status, 403 | 429) && remaining.map(str::trim) == Some("0")).then(|| reset.and_then(|t| digits(t.trim())))
}

/// One HTTPS GET, no redirect followed: None without an answer, when the body is over `cap` bytes or once `until`
/// has passed. Each of WinHTTP's phases (resolve, connect, send, receive) gets a quarter of the time left, at most
/// 10 s.
fn request(host: &str, path: &str, cap: usize, until: Instant) -> Option<Answer> {
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, w};

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    let handle = |h: *mut c_void| (!h.is_null()).then_some(Handle(h));
    let phase = (until.saturating_duration_since(Instant::now()).as_millis() / 4).min(10_000) as i32;
    if phase == 0 {
        return None;
    }
    unsafe {
        let agent = HSTRING::from(format!("rexplorer/{}", env!("CARGO_PKG_VERSION")));
        let session = handle(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, phase, phase, phase, phase).ok()?;
        let connect = handle(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request =
            handle(WinHttpOpenRequest(connect.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let r = Some(request.0.cast_const());
        // Never WinHTTP's own redirects: `download` follows one itself, to a host it has checked.
        WinHttpSetOption(r, WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())).ok()?;
        WinHttpSetOption(r, WINHTTP_OPTION_DISABLE_FEATURE, Some(&(WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes())).ok()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut len) = (0u32, 4u32);
        let flags = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        WinHttpQueryHeaders(request.0, flags, PCWSTR::null(), Some(&mut status as *mut u32 as *mut c_void), &mut len, std::ptr::null_mut()).ok()?;
        // A header's text; None when it is absent or longer than the buffer.
        let header = |query: u32, name: PCWSTR| {
            let mut text = [0u16; 4096];
            let mut bytes = size_of_val(&text) as u32;
            WinHttpQueryHeaders(request.0, query, name, Some(text.as_mut_ptr().cast()), &mut bytes, std::ptr::null_mut()).ok()?;
            Some(String::from_utf16_lossy(text.get(..bytes as usize / 2)?))
        };
        let read = |buf: &mut [u8]| {
            let mut n = 0u32;
            WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n).ok().map(|_| n as usize)
        };
        let custom = |name: PCWSTR| header(WINHTTP_QUERY_CUSTOM, name);
        Some(match status {
            200 => read_capped(read, cap, until).map_or_else(|long| long.then_some(Answer::TooLong), |body| Some(Answer::Body(body)))?,
            301 | 302 | 303 | 307 | 308 => Answer::Moved(header(WINHTTP_QUERY_LOCATION, PCWSTR::null())?),
            _ => match limited(status, custom(w!("x-ratelimit-remaining")).as_deref(), custom(w!("x-ratelimit-reset")).as_deref()) {
                Some(until) => Answer::Limited(until),
                None => Answer::Status(status),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// `install_with` as the build 1.0.0 with a `verify` that takes anything: the result, and whether the installer
    /// was reached.
    fn attempt(version: &str, installed: Option<&str>, fetch: impl Fn(&str, usize) -> Result<Vec<u8>, Failure>) -> (Result<(), Failure>, bool) {
        let ran = Cell::new(false);
        let run = |_: &[u8], _: &[u8; 32]| {
            ran.set(true);
            Ok(())
        };
        (install_with(version, "1.0.0", installed, fetch, |_, _, _, _| Ok(()), run), ran.get())
    }

    /// What a release serves for its three files.
    struct Release {
        sums: Result<Vec<u8>, Failure>,
        exe: Result<Vec<u8>, Failure>,
        bundle: Result<Vec<u8>, Failure>,
    }

    impl Release {
        /// Release `v` with `exe` as this build's exe, listed with its hash, and `bundle`.
        fn of(v: [u32; 3], exe: &[u8], bundle: &[u8]) -> Release {
            let hex: String = sha256(exe).unwrap().iter().map(|b| format!("{b:02x}")).collect();
            Release { sums: Ok(format!("{hex}  {}\n", asset_name(v)).into_bytes()), exe: Ok(exe.to_vec()), bundle: Ok(bundle.to_vec()) }
        }

        fn fetch(&self) -> impl Fn(&str, usize) -> Result<Vec<u8>, Failure> + '_ {
            |path, _| match path.rsplit('/').next().unwrap_or_default() {
                SUMS => self.sums.clone(),
                f if f.ends_with(".exe") => self.exe.clone(),
                f if f.ends_with(".sigstore.json") => self.bundle.clone(),
                _ => panic!("unexpected request {path}"),
            }
        }
    }

    fn me() -> Vec<u8> {
        std::fs::read(std::env::current_exe().unwrap()).unwrap()
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("rexplorer-check-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The stamp of a check made `ago` ago.
    fn stamp(dir: &Path, text: &str, ago: Duration) -> SystemTime {
        let at = SystemTime::now() - ago;
        std::fs::write(dir.join(STAMP), text).unwrap();
        std::fs::File::options().write(true).open(dir.join(STAMP)).unwrap().set_modified(at).unwrap();
        std::fs::metadata(dir.join(STAMP)).unwrap().modified().unwrap()
    }

    fn latest(v: &str) -> Fetched {
        Fetched::Body(format!("{{\"tag_name\":\"v{v}\"}}").into_bytes())
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("1.2.3"), Some([1, 2, 3]));
        assert_eq!(parse_version("v0.10.0"), Some([0, 10, 0]));
        assert_eq!(parse_version("2"), Some([2, 0, 0]));
        for bad in ["", "v", ".", "1..2", "1.2.3.4", "1.2.3-rc1", "1.2.3+b", "+1.2.3", "-1.0.0", " 1.2.3", "1.2.x", "V1.2.3", "99999999999.0.0", "1.\u{661}.0"] {
            assert_eq!(parse_version(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn only_a_newer_version_counts() {
        assert_eq!(newer([0, 1, 5], "0.1.4"), Some("0.1.5".into()));
        assert_eq!(newer([1, 0, 0], "0.9.9"), Some("1.0.0".into()));
        assert_eq!(newer([0, 2, 0], "0.10.0"), None, "numeric, not text, order");
        assert_eq!(newer([0, 1, 4], "0.1.4"), None);
        assert_eq!(newer([0, 1, 3], "0.1.4"), None);
        assert_eq!(newer([9, 9, 9], "junk"), None);
        // A release candidate is told about its release, not about older ones.
        assert_eq!(newer([1, 0, 0], "1.0.0-rc.1"), Some("1.0.0".into()));
        assert_eq!(newer([0, 2, 0], "1.0.0-rc.1"), None);
        assert_eq!(newer([1, 0, 0], "1.0.0"), None);
    }

    #[test]
    fn pre_releases_order_as_semver() {
        let v = |s| parse_current(s).unwrap_or_else(|| panic!("{s}"));
        let order = ["0.2.0", "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-rc.1", "1.0.0-rc.2", "1.0.0-rc.10", "1.0.0", "1.0.1-rc.1", "1.0.1"];
        for w in order.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
        }
        assert_eq!(v("1.0.0+build.5"), v("1.0.0"), "build metadata does not count");
        assert!(parse_current(env!("CARGO_PKG_VERSION")).is_some(), "this build's own version parses");
        for bad in ["1.0.0-", "1.0.0-rc..1", "1.0.0-rc!", "-rc.1", "1.0.x-rc.1"] {
            assert_eq!(parse_current(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn latest_release_bodies() {
        assert_eq!(parse_latest(br#"{"url":"x","tag_name": "v1.2.3","name":"1.2.3"}"#), Some([1, 2, 3]));
        assert_eq!(parse_latest(b"{\"tag_name\"\n:\t\"0.2.0\"}"), Some([0, 2, 0]));
        // Hostile or broken bodies.
        let bad: [&[u8]; 12] = [
            b"",
            b"\"tag_name\"",
            b"{\"tag_name\": 123}",
            b"{\"tag_name\": \"v1.2.3",
            b"{\"tag_name\": \"v1.2.3-rc1\"}",
            b"{\"tag_name\": \"../../evil\"}",
            b"{\"tag_name\": \"https://evil.example/1.2.3\"}",
            b"{\"tag_name\": \"\"}",
            br#"{"body":"say \"tag_name\": \"9.9.9\" here"}"#,
            b"{\"tag_name\": \"\xff\xfe\"}",
            b"<html>rate limited</html>",
            b"{\"tag_name\" \"1.0.0\"}",
        ];
        for body in bad {
            assert_eq!(parse_latest(body), None, "{:?}", String::from_utf8_lossy(body));
        }
        // Invalid UTF-8 elsewhere in the body does not hide the tag.
        assert_eq!(parse_latest(b"{\"body\":\"\xff\",\"tag_name\":\"1.0.0\"}"), Some([1, 0, 0]));
    }

    #[test]
    fn the_install_question_is_asked_only_on_a_new_interactive_install() {
        assert_eq!(setup(None, false, false), Setup::Ask);
        assert_eq!(setup(None, true, false), Setup::Keep, "--quiet asks nothing and keeps the setting");
        assert_eq!(setup(None, false, true), Setup::Keep, "an update asks nothing and keeps the setting");
        assert_eq!(setup(None, true, true), Setup::Keep, "Update now's own install");
        for (quiet, installed) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(setup(Some(true), quiet, installed), Setup::Set(true));
            assert_eq!(setup(Some(false), quiet, installed), Setup::Set(false));
        }
    }

    #[test]
    fn a_releases_exe_and_its_url_come_from_the_numbers() {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
        assert_eq!(asset_name([1, 2, 3]), format!("rexplorer-1.2.3-{arch}.exe"));
        assert_eq!(release_path([1, 0, 10], SUMS), "/CodingDiego/rexplorer/releases/download/v1.0.10/SHA256SUMS.txt");
        assert_eq!(release_path([0, 2, 0], &asset_name([0, 2, 0])), format!("/CodingDiego/rexplorer/releases/download/v0.2.0/rexplorer-0.2.0-{arch}.exe"));
        // Anything but a plain version is refused before any request.
        let asked = Cell::new(false);
        let fetch = |_: &str, _: usize| {
            asked.set(true);
            Err(Failure::Download)
        };
        for bad in ["", "1.0.0-rc.1", "../../x", "1.0.0/../../evil", "https://evil.example/1.0.0"] {
            assert_eq!(attempt(bad, None, fetch), (Err(Failure::Verify), false), "{bad:?}");
        }
        assert!(!asked.get());
        assert_eq!(release_path([1, 5, 0], &bundle_name([1, 5, 0])), "/CodingDiego/rexplorer/releases/download/v1.5.0/rexplorer-1.5.0.sigstore.json");
    }

    #[test]
    fn sha256sums_is_read_strictly() {
        let (a, b) = ("ab".repeat(32), "0F".repeat(32));
        let want_a = [0xab; 32];
        let name = "rexplorer-1.2.3-x64.exe";
        let ok = |t: &str| sum_of(t.as_bytes(), name);
        assert_eq!(ok(&format!("{a}  {name}\n")), Ok(want_a));
        assert_eq!(ok(&format!("{a}  {name}")), Ok(want_a), "no final newline");
        assert_eq!(ok(&format!("{a} *{name}\n")), Ok(want_a), "binary-mode marker");
        assert_eq!(ok(&format!("{b}  x.zip\r\n{a}  {name}\r\n")), Ok(want_a), "CRLF, as Set-Content writes it");
        assert_eq!(ok(&format!("{b}  x.zip\n{b}  rexplorer-1.2.3-x64/rexplorer.exe\n")), Err(Failure::NotPublished), "listed only in a folder");
        assert_eq!(ok(&format!("{a}  rexplorer-1.2.3-arm64.exe\n")), Err(Failure::NotPublished), "another build's exe");
        assert_eq!(ok(&format!("{a}  sub/{name}\n")), Err(Failure::NotPublished), "a path in the name is another file");
        for bad in [
            format!("{}  {name}\n", &a[..62]),
            format!("{a}x  {name}\n"),
            format!("{a}{name}\n"),
            format!("{a}  \n"),
            format!("{a}  {name}\n{b}  {name}\n"),
            format!("{a}  {name}\n{a}  {name}\n"),
            format!("{a}  x.zip\n\n{a}  {name}\n"),
            format!("{a}  {name} extra\n"),
            format!("+{}  {name}\n", &a[1..]),
            format!("{}  {name}\n", "g".repeat(64)),
            format!("{a}  {name}\0\n"),
            format!("{}\u{e9}{}  {name}\n", &a[..10], &a[12..]),
            String::new(),
            "<html>not found</html>".into(),
        ] {
            assert_eq!(ok(&bad), Err(Failure::Verify), "{bad:?}");
        }
        assert_eq!(sum_of(b"\xff\xfe", name), Err(Failure::Verify));
    }

    #[test]
    fn sha256_of_known_bytes() {
        let hex = |h: [u8; 32]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(sha256(b"").unwrap()), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(sha256(b"abc").unwrap()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// A minimal PE header: MZ, e_lfanew, the signature, Machine and Characteristics.
    fn pe(machine: u16, characteristics: u16) -> Vec<u8> {
        let mut b = vec![0u8; 0x80 + 24];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        b[0x96..0x98].copy_from_slice(&characteristics.to_le_bytes());
        b
    }

    #[test]
    fn only_an_exe_for_this_machine_passes() {
        assert!(is_exe_for(&pe(0x8664, 0x0022), 0x8664));
        assert!(is_exe_for(&pe(0xAA64, 0x0022), 0xAA64));
        assert!(!is_exe_for(&pe(0xAA64, 0x0022), 0x8664), "another architecture");
        assert!(!is_exe_for(&pe(0x014c, 0x0102), 0x8664), "x86");
        assert!(!is_exe_for(&pe(0x8664, 0x2022), 0x8664), "a DLL");
        assert!(!is_exe_for(&pe(0x8664, 0x0020), 0x8664), "not marked executable");
        let mut zm = pe(0x8664, 0x0022);
        zm[0] = b'Z';
        assert!(!is_exe_for(&zm, 0x8664));
        let mut far = pe(0x8664, 0x0022);
        far[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!is_exe_for(&far, 0x8664), "e_lfanew past the end");
        assert!(!is_exe_for(&pe(0x8664, 0x0022)[..0x90], 0x8664), "cut short");
        assert!(!is_exe_for(b"", 0x8664));
        let me = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert!(is_exe_for(&me, ARCH.1), "this test exe is one for this machine");
    }

    #[test]
    fn a_body_over_its_cap_fails_whole() {
        // `read` hands out `total` bytes in chunks of up to 1000.
        let reader = |total: usize| {
            let mut left = total;
            move |buf: &mut [u8]| {
                let n = left.min(1000).min(buf.len());
                buf[..n].fill(7);
                left -= n;
                Some(n)
            }
        };
        let later = Instant::now() + DEADLINE;
        assert_eq!(read_capped(reader(5000), 5000, later).map(|b| b.len()), Ok(5000), "exactly the cap");
        assert_eq!(read_capped(reader(5001), 5000, later), Err(true), "one byte more is a failure, not a cut");
        assert_eq!(read_capped(reader(500_000), 5000, later), Err(true), "too long, told apart from a body that did not come");
        assert_eq!(read_capped(reader(0), 5000, later), Ok(vec![]));
        assert_eq!(read_capped(|_: &mut [u8]| None, 5000, later), Err(false), "a read error");
        assert_eq!(read_capped(|b: &mut [u8]| Some(b.len() + 1), usize::MAX, later), Err(false), "a count past the buffer");
        // A body that trickles in, a byte per read, ends at the deadline however small it is.
        let until = Instant::now() + Duration::from_millis(50);
        let trickle = |b: &mut [u8]| {
            std::thread::sleep(Duration::from_millis(5));
            b[0] = 1;
            Some(1)
        };
        assert_eq!(read_capped(trickle, usize::MAX, until), Err(false), "past the deadline");
        assert!(Instant::now() < until + Duration::from_secs(1));
        assert_eq!(read_capped(reader(10), 5000, Instant::now()), Err(false), "a deadline already passed");
        // install_release refuses what a fetch returns over its cap too, before hashing or running anything.
        let big = |path: &str, cap: usize| Ok(vec![0u8; if path.ends_with(SUMS) { cap + 1 } else { 0 }]);
        assert_eq!(attempt("1.2.3", None, big), (Err(Failure::Download), false));
        let name = asset_name([1, 2, 3]);
        let sums = format!("{}  {name}\n", "00".repeat(32));
        let exe = |path: &str, cap: usize| Ok(if path.ends_with(SUMS) { sums.clone().into_bytes() } else { vec![0u8; cap + 1] });
        assert_eq!(attempt("1.2.3", None, exe), (Err(Failure::Download), false));
        assert_eq!((MAX_SUMS, MAX_EXE), (64 << 10, 64 << 20));
    }

    #[test]
    fn a_release_without_the_exe_or_a_wrong_one_installs_nothing() {
        let name = asset_name([1, 2, 3]);
        let me = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let hex = |h: [u8; 32]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let other = hex(sha256(b"something else").unwrap());
        let cases: [(String, Vec<u8>, Failure); 4] = [
            // 1.0.0's list: zips and folder paths only, so no request for an exe.
            (format!("{other}  rexplorer-1.2.3-x64.zip\r\n{other}  rexplorer-1.2.3-x64/rexplorer.exe\r\n"), vec![], Failure::NotPublished),
            (format!("{other}  {name}\n"), me.clone(), Failure::Verify),
            (format!("{}  {name}\n", hex(sha256(b"MZ not a PE").unwrap())), b"MZ not a PE".to_vec(), Failure::Verify),
            (format!("{}  {name}\n", hex(sha256(&me).unwrap())), vec![], Failure::NotPublished),
        ];
        for (i, (sums, exe, want)) in cases.into_iter().enumerate() {
            let got = attempt("1.2.3", None, |path: &str, _| {
                if path.ends_with(SUMS) {
                    Ok(sums.clone().into_bytes())
                } else if exe.is_empty() {
                    // The exe's own 404, as for releases up to 1.1.0.
                    assert!(i == 3, "case {i}: the exe is never asked for when the list lacks it");
                    Err(Failure::NotPublished)
                } else {
                    Ok(exe.clone())
                }
            });
            assert_eq!(got, (Err(want), false), "case {i}");
        }
    }

    /// One real, read-only request (run by hand): v1.0.0's SHA256SUMS.txt through `download`, redirect included.
    #[test]
    #[ignore]
    fn live_sha256sums_of_1_0_0() {
        let body = download(&release_path([1, 0, 0], SUMS), MAX_SUMS).unwrap();
        let text = String::from_utf8(body.clone()).unwrap();
        println!("{text}");
        // The real cap path: a body over the cap is `cap + 1` zero bytes, never a part of the file and never an error.
        assert_eq!(download(&release_path([1, 0, 0], SUMS), body.len() - 1), Ok(vec![0; body.len()]));
        assert_eq!(download(&release_path([1, 0, 0], SUMS), body.len()), Ok(body.clone()));
        for zip in ["rexplorer-1.0.0-x64.zip", "rexplorer-1.0.0-arm64.zip"] {
            assert!(sum_of(&body, zip).is_ok(), "{zip} listed");
        }
        assert_eq!(sum_of(&body, &asset_name([1, 0, 0])), Err(Failure::NotPublished), "1.0.0 has no bare exe");
    }

    #[test]
    fn update_now_never_offers_an_older_version_than_the_installed_one() {
        assert_eq!(is_newer("1.2.0", "1.1.0"), Some(true));
        assert_eq!(is_newer("1.2.0", "1.2.0-rc.1"), Some(true), "the release after its candidate");
        assert_eq!(is_newer("1.1.0", "1.2.0"), Some(false));
        assert_eq!(is_newer("1.1.0", "1.1.0"), Some(false));
        assert_eq!(is_newer("1.1.0", "1.2.0-rc.1"), Some(false), "a newer pre-release is installed");
        assert_eq!(is_newer("1.1.0", ""), None);
        assert_eq!(is_newer("1.1.0", "junk"), None);
        assert_eq!(is_newer("1.1.0-rc.1", "1.0.0"), None);
    }

    #[test]
    fn a_check_lasts_a_day() {
        let now = SystemTime::now();
        assert!(fresh(now - Duration::from_secs(3600), now));
        assert!(!fresh(now - DAY, now));
        assert!(!fresh(now + Duration::from_secs(60), now), "a stamp from the future is stale");
    }

    #[test]
    fn a_fresh_stamp_answers_without_asking() {
        let d = scratch("fresh");
        let never = || -> Fetched { panic!("a request while the last check is under a day old") };
        stamp(&d, "9.9.9\n", Duration::from_secs(3600));
        assert_eq!(auto_check(true, &d, "0.1.4", never), Some("9.9.9".into()));
        assert_eq!(auto_check(true, &d, "9.9.9", never), None);
        for junk in ["", "https://evil.example", "1.0.0-rc1"] {
            stamp(&d, junk, Duration::ZERO);
            assert_eq!(auto_check(true, &d, "0.1.4", never), None, "{junk:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_daily_check_asks_nothing_with_the_setting_off() {
        let d = scratch("off");
        let never = || -> Fetched { panic!("a request with the update check off") };
        assert_eq!(auto_check(false, &d, "0.1.4", never), None);
        assert!(!d.join(STAMP).exists(), "and writes nothing");
        // Not even when the last check is old, or its answer is still fresh.
        let old = stamp(&d, "9.9.9", 3 * DAY);
        assert_eq!(auto_check(false, &d, "0.1.4", never), None);
        assert_eq!((std::fs::read_to_string(d.join(STAMP)).unwrap(), std::fs::metadata(d.join(STAMP)).unwrap().modified().unwrap()), ("9.9.9".into(), old));
        stamp(&d, "9.9.9", Duration::ZERO);
        assert_eq!(auto_check(false, &d, "0.1.4", never), None, "off means no notice either");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_daily_check_asks_once_a_day_through_the_given_fetch() {
        let d = scratch("daily");
        let asked = Cell::new(0);
        let answer = |a: Fetched| {
            asked.set(asked.get() + 1);
            a
        };
        let never = || -> Fetched { panic!("a second request within a day") };
        // No stamp yet: one request, and its answer lasts the day.
        assert_eq!(auto_check(true, &d, "0.1.4", || answer(latest("9.9.9"))), Some("9.9.9".into()));
        assert_eq!((asked.get(), std::fs::read_to_string(d.join(STAMP)).unwrap()), (1, "9.9.9".into()));
        assert_eq!(auto_check(true, &d, "0.1.4", never), Some("9.9.9".into()));
        // A day later: one more, and a failed one waits a day too.
        for failed in [Fetched::Failed, Fetched::Limited(Some(1_800_000_000)), Fetched::Body(b"<html>".to_vec())] {
            stamp(&d, "9.9.9", 2 * DAY);
            let before = asked.get();
            assert_eq!(auto_check(true, &d, "0.1.4", || answer(failed.clone())), None, "{failed:?}");
            assert_eq!((asked.get() - before, std::fs::read_to_string(d.join(STAMP)).unwrap()), (1, String::new()), "{failed:?}");
            assert_eq!(auto_check(true, &d, "0.1.4", never), None, "{failed:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn check_now_asks_once_whatever_the_stamp_says_and_reports_what_came() {
        let d = scratch("now");
        let asked = Cell::new(0);
        let now = |current: &str, a: Fetched| {
            check_now(&d, current, || {
                asked.set(asked.get() + 1);
                a
            })
        };
        // A check made a minute ago does not answer for this one.
        stamp(&d, "9.9.9", Duration::from_secs(60));
        assert_eq!(now("1.4.1", latest("1.5.0")), Checked::Newer("1.5.0".into()));
        assert_eq!((asked.get(), std::fs::read_to_string(d.join(STAMP)).unwrap()), (1, "1.5.0".into()), "one request; its answer is the day's");
        assert_eq!(auto_check(true, &d, "1.4.1", || -> Fetched { panic!("the daily check asks again") }), Some("1.5.0".into()));
        assert_eq!(now("1.5.0", latest("1.5.0")), Checked::Current);
        assert_eq!(now("1.6.0", latest("1.5.0")), Checked::Ahead("1.5.0".into()));
        assert_eq!(now("1.5.0-rc.1", latest("1.5.0")), Checked::Newer("1.5.0".into()), "a candidate is told about its release");
        assert_eq!(now("1.5.1-rc.1", latest("1.5.0")), Checked::Ahead("1.5.0".into()));
        assert_eq!(now("junk", latest("1.5.0")), Checked::Current);
        // A failure says which, and leaves the stamp as it was: its text and its time.
        let failures = [
            (Fetched::Failed, Checked::Offline),
            (Fetched::Limited(Some(1_800_000_000)), Checked::RateLimited(Some(1_800_000_000))),
            (Fetched::Limited(None), Checked::RateLimited(None)),
            (Fetched::Body(b"<html>rate limited</html>".to_vec()), Checked::Malformed),
            (Fetched::Body(b"{\"tag_name\":\"v1.5.0-rc.1\"}".to_vec()), Checked::Malformed),
            (Fetched::Body(Vec::new()), Checked::Malformed),
        ];
        let state = || std::fs::metadata(d.join(STAMP)).and_then(|m| m.modified()).ok().map(|t| (t, std::fs::read_to_string(d.join(STAMP)).unwrap()));
        for (fetched, want) in &failures {
            let before = Some((stamp(&d, "1.4.0", 2 * DAY), "1.4.0".to_string()));
            assert_eq!(now("1.4.1", fetched.clone()), *want);
            assert_eq!(state(), before, "{want:?}");
            std::fs::remove_file(d.join(STAMP)).unwrap();
            assert_eq!(now("1.4.1", fetched.clone()), *want);
            assert_eq!(state(), None, "{want:?}: no stamp is made");
        }
        assert_eq!(asked.get(), 6 + 2 * failures.len());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_rate_limit_is_403_or_429_with_nothing_left() {
        assert_eq!(limited(403, Some("0"), Some("1800000000")), Some(Some(1_800_000_000)));
        assert_eq!(limited(429, Some(" 0 "), Some(" 1800000000\r\n")), Some(Some(1_800_000_000)));
        assert_eq!(limited(403, Some("0"), None), Some(None));
        for junk in ["", "soon", "+5", "-5", "1.5", "99999999999999999999999"] {
            assert_eq!(limited(403, Some("0"), Some(junk)), Some(None), "{junk:?}");
        }
        // 403 for another reason, or a limit that is not used up.
        assert_eq!(limited(403, None, Some("1800000000")), None);
        assert_eq!(limited(403, Some("12"), Some("1800000000")), None);
        assert_eq!(limited(403, Some("00"), None), None);
        for status in [200, 301, 404, 500] {
            assert_eq!(limited(status, Some("0"), Some("1800000000")), None, "{status}");
        }
    }

    #[test]
    fn a_download_is_redirected_only_to_githubs_own_hosts() {
        for host in ["github.com", "GitHub.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com", "a.b-c.githubusercontent.com"] {
            assert!(redirect_host_ok(host), "{host}");
        }
        let lookalikes = [
            "",
            "githubusercontent.com",
            ".githubusercontent.com",
            "evilgithubusercontent.com",
            "release-assets-githubusercontent.com",
            "release-assets.githubusercontent.com.evil.example",
            "release-assets.githubusercontent.com.",
            "release-assets.githubusercontent.co",
            "release-assets.githubusercontent.com:443",
            "a..githubusercontent.com",
            "a b.githubusercontent.com",
            "a@b.githubusercontent.com",
            "evil.example/.githubusercontent.com",
            "evil.example#.githubusercontent.com",
            "evil.example?.githubusercontent.com",
            "evil.example\\.githubusercontent.com",
            "github.com.evil.example",
            "github.com.",
            "xgithub.com",
            "evil-github.com",
            "api.github.com",
            "g\u{456}thub.com",
            "release-assets.g\u{456}thubusercontent.com",
            "127.0.0.1",
            "localhost",
        ];
        for host in lookalikes {
            assert!(!redirect_host_ok(host), "{host}");
        }
        // The Location GitHub answers a release download with, in shape.
        let asset = "https://release-assets.githubusercontent.com/github-production-release-asset/1412914627/0a1b?sp=r&sig=x%2By%3D&response-content-disposition=attachment%3B%20filename%3Drexplorer-1.4.1-x64.exe";
        let target = redirect_target(asset).unwrap();
        assert_eq!(target.0, "release-assets.githubusercontent.com");
        assert_eq!(format!("https://{}{}", target.0, target.1), asset, "the path and query as they came");
        assert_eq!(redirect_target("https://github.com/a/b#part"), Some(("github.com".into(), "/a/b".into())));
        assert_eq!(redirect_target("HTTPS://GitHub.com:443/a"), Some(("GitHub.com".into(), "/a".into())));
        for refused in [
            "",
            "/CodingDiego/rexplorer/releases/download/v1.4.1/x",
            "//github.com/x",
            "http://github.com/x",
            "http://release-assets.githubusercontent.com/x",
            "ftp://github.com/x",
            "file:///C:/Windows/System32/calc.exe",
            "https://github.com:8443/x",
            "https://release-assets.githubusercontent.com:80/x",
            "https://user@github.com/x",
            "https://user:secret@release-assets.githubusercontent.com/x",
            "https://github.com@evil.example/x",
            "https://github.com:443@evil.example/x",
            "https://evil.example/github.com",
            "https://evil.example/?https://github.com/",
            "https://evil.example#@github.com/",
            "https://release-assets.githubusercontent.com.evil.example/x",
            "https://evilgithubusercontent.com/x",
            "https://127.0.0.1/x",
            "https:///x",
        ] {
            assert_eq!(redirect_target(refused), None, "{refused}");
        }
        // However WinHTTP reads an odd URL, the host it would connect to is one of GitHub's or the redirect is refused.
        for odd in ["https://github.com\\@evil.example/x", "https://evil.example\\@github.com/x", "https://github.com%2f@evil.example/x", "https://github.com\t.evil.example/x", "https://evil.example\u{ff0f}.githubusercontent.com/x"] {
            assert!(redirect_target(odd).is_none_or(|(host, _)| redirect_host_ok(&host) && !host.contains("evil")), "{odd}: {:?}", redirect_target(odd));
        }
    }

    #[test]
    fn only_a_version_newer_than_this_build_and_the_installed_copy_is_asked_for() {
        let asked = Cell::new(false);
        let fetch = |_: &str, _: usize| {
            asked.set(true);
            Err(Failure::Download)
        };
        let go = |version: &str, running: &str, installed: Option<&str>| {
            install_with(version, running, installed, fetch, |_, _, _, _| Ok(()), |_, _| panic!("the installer ran"))
        };
        let refused = [
            ("1.4.1", "1.4.1", None),
            ("1.3.0", "1.4.1", None),
            ("1.4.1", "1.4.2-rc.1", None),
            ("1.5.0", "junk", None),
            ("1.5.0", "1.4.1", Some("1.5.0")),
            ("1.5.0", "1.4.1", Some("1.6.0")),
            ("1.5.0", "1.4.1", Some("1.5.1-rc.1")),
            ("1.4.1", "1.4.1", Some("junk")),
        ];
        for (version, running, installed) in refused {
            assert_eq!(go(version, running, installed), Err(Failure::NotNewer), "{version} over {running}, installed {installed:?}");
        }
        // An Apps entry that names no version is not "already installed": that copy would be told so for ever.
        for unreadable in ["", "junk", "1.4.1 ", " 1.4.1", "1.4.1.0", "v", "1.4.x"] {
            assert_eq!(go("1.5.0", "1.4.1", Some(unreadable)), Err(Failure::Verify), "{unreadable:?}");
        }
        assert!(!asked.get(), "refused before any request");
        for (version, running, installed) in [("1.5.0", "1.4.1", None), ("1.5.0", "1.4.1", Some("1.4.1")), ("1.5.0", "1.5.0-rc.1", Some("1.5.0-rc.1")), ("1.5.0", "1.4.1", Some("1.3.0"))] {
            asked.set(false);
            assert_eq!(go(version, running, installed), Err(Failure::Download), "{version} over {running}, installed {installed:?}");
            assert!(asked.get());
        }
    }

    #[test]
    fn nothing_runs_unless_the_hash_and_the_provenance_both_pass() {
        let (v, exe) = ([9, 8, 7], me());
        let hash = sha256(&exe).unwrap();
        // The result, whether the provenance was asked about, and whether the installer was reached.
        let go = |r: &Release, proven: Result<(), Reject>| {
            let (asked, ran) = (Cell::new(false), Cell::new(false));
            let verify = |bundle: &[u8], sha: &[u8; 32], version: [u32; 3], arch: &str| {
                asked.set(true);
                assert_eq!((bundle, *sha, version, arch), (&b"the bundle"[..], hash, v, ARCH.0), "the bytes that would run, not the list's word");
                proven
            };
            let run = |bytes: &[u8], sha: &[u8; 32]| {
                ran.set(true);
                assert!(bytes == exe && *sha == hash);
                Ok(())
            };
            (install_with("9.8.7", "1.0.0", None, r.fetch(), verify, run), asked.get(), ran.get())
        };
        let good = || Release::of(v, &exe, b"the bundle");
        assert_eq!(go(&good(), Ok(())), (Ok(()), true, true));
        let mut other = exe.clone();
        other[0x40] ^= 1;
        let rows = [
            ("no hash list", Release { sums: Err(Failure::NotPublished), ..good() }, Failure::NotPublished),
            ("the hash list does not come", Release { sums: Err(Failure::Download), ..good() }, Failure::Download),
            ("the hash list is too long", Release { sums: Ok(vec![b'0'; MAX_SUMS + 1]), ..good() }, Failure::Download),
            ("the hash list is malformed", Release { sums: Ok(b"<html>".to_vec()), ..good() }, Failure::Verify),
            ("no exe", Release { exe: Err(Failure::NotPublished), ..good() }, Failure::NotPublished),
            ("the exe does not come", Release { exe: Err(Failure::Download), ..good() }, Failure::Download),
            ("other bytes than the list names", Release { exe: Ok(other), ..good() }, Failure::Verify),
            ("no bundle", Release { bundle: Err(Failure::NotPublished), ..good() }, Failure::Verify),
            ("the bundle does not come", Release { bundle: Err(Failure::Download), ..good() }, Failure::Download),
        ];
        for (what, release, want) in &rows {
            assert_eq!(go(release, Ok(())), (Err(*want), false, false), "{what}");
        }
        // Whatever the provenance check refuses for, the installer is not reached.
        use Reject::*;
        for why in [Shape, Time, Certificate, Identity, Signature, LogEntry, Inclusion, Subject] {
            assert_eq!(go(&good(), Err(why)), (Err(Failure::Provenance(why)), true, false));
        }
        // The installer's own failure comes back as it is.
        let failing = install_with("9.8.7", "1.0.0", None, good().fetch(), |_, _, _, _| Ok(()), |_, _| Err(Failure::Install));
        assert_eq!(failing, Err(Failure::Install));
    }

    #[test]
    fn the_real_provenance_check_refuses_a_build_no_release_workflow_made() {
        let recorded = include_bytes!("attest/rexplorer-1.4.1.sigstore.json");
        let exe = me();
        let go = |version: &str, bundle: &[u8]| {
            let release = Release::of(parse_version(version).unwrap(), &exe, bundle);
            install_with(version, "1.0.0", None, release.fetch(), attest::verify, |_, _| panic!("the installer ran"))
        };
        // 1.4.1's genuine bundle, served beside other bytes under its exe's name and a hash list made to match.
        assert_eq!(go("1.4.1", recorded), Err(Failure::Provenance(Reject::Subject)));
        // The same release offered as a newer one.
        assert_eq!(go("1.4.2", recorded), Err(Failure::Provenance(Reject::Identity)));
        assert_eq!(go("1.4.1", b""), Err(Failure::Provenance(Reject::Shape)));
        assert_eq!(go("1.4.1", b"<html>Not Found</html>"), Err(Failure::Provenance(Reject::Shape)));
        let mut long = recorded.to_vec();
        long.resize(attest::MAX_BUNDLE + 1, b' ');
        assert_eq!(go("1.4.1", &long), Err(Failure::Provenance(Reject::Shape)), "over its cap");
        // What `download` hands back for a body over the cap: the same refusal, not a download to try again.
        assert_eq!(go("1.4.1", &vec![0; attest::MAX_BUNDLE + 1]), Err(Failure::Provenance(Reject::Shape)));
    }

    #[test]
    fn the_log_line_names_the_version_and_the_outcome_only() {
        assert_eq!(log_line("1.5.0", &Ok(())), "update 1.5.0: installed");
        assert_eq!(log_line("v1.5.0", &Err(Failure::Provenance(Reject::Identity))), "update 1.5.0: Provenance(Identity)");
        assert_eq!(log_line("1.5.0", &Err(Failure::Verify)), "update 1.5.0: Verify");
        assert_eq!(log_line("1.5", &Err(Failure::NotNewer)), "update 1.5.0: NotNewer");
        // Only numbers get through from the version, whatever it was.
        assert_eq!(log_line(r"C:\Users\someone\1.5.0", &Err(Failure::Download)), "update ?: Download");
        assert_eq!(log_line("1.5.0\nforged line", &Err(Failure::Install)), "update ?: Install");
    }

    /// Real, read-only requests (run by hand): the latest release's exe, its line in SHA256SUMS.txt and its
    /// provenance, through `fetch_latest`, `download` (redirect included) and `attest::verify`. Nothing is written
    /// or run. Releases up to 1.4.1 have no bundle among their files: theirs comes from GitHub's attestation API.
    #[test]
    #[ignore]
    fn live_latest_release_is_proven() {
        use windows::Data::Json::JsonObject;
        let Fetched::Body(body) = fetch_latest() else { panic!("no answer from api.github.com") };
        let v = parse_latest(&body).unwrap();
        let name = asset_name(v);
        let listed = sum_of(&download(&release_path(v, SUMS), MAX_SUMS).unwrap(), &name).unwrap();
        let exe = download(&release_path(v, &name), MAX_EXE).unwrap();
        let hash = sha256(&exe).unwrap();
        assert!(hash == listed && is_exe_for(&exe, ARCH.1));
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        let (bundle, from) = match download(&release_path(v, &bundle_name(v)), attest::MAX_BUNDLE) {
            Ok(b) => (b, "the release's own file"),
            Err(Failure::NotPublished) => {
                let path = format!("/repos/CodingDiego/rexplorer/attestations/sha256:{hex}");
                let Some(Answer::Body(answer)) = request(HOST, &path, MAX_BODY, Instant::now() + CHECK_DEADLINE) else { panic!("no attestation for {hex}") };
                let answer = JsonObject::Parse(&windows::core::HSTRING::from(String::from_utf8(answer).unwrap())).unwrap();
                let bundle = answer.GetNamedArray(&"attestations".into()).unwrap().GetObjectAt(0).unwrap().GetNamedObject(&"bundle".into()).unwrap();
                (bundle.Stringify().unwrap().to_string().into_bytes(), "GitHub's attestation API")
            }
            Err(e) => panic!("{e:?}"),
        };
        println!("rexplorer {} {name}: {} bytes, sha256 {hex}; bundle of {} bytes from {from}", format(v), exe.len(), bundle.len());
        assert_eq!(attest::verify(&bundle, &hash, v, ARCH.0), Ok(()));
        let mut other = hash;
        other[0] ^= 1;
        assert_eq!(attest::verify(&bundle, &other, v, ARCH.0), Err(Reject::Subject));
        assert_eq!(attest::verify(&bundle, &hash, [v[0], v[1], v[2] + 1], ARCH.0), Err(Reject::Identity));
    }
}
