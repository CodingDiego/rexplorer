//! "Update now" from a found version to an installed copy, without the network: the downloads are local bytes
//! (this build's exe, a SHA256SUMS.txt made for it and 1.4.1's recorded provenance bundle), and the real
//! `--install --quiet` installs into a scratch folder and a scratch registry base, as the tests in
//! crates/core/src/install.rs do; `--uninstall --quiet` ends it.
//!
//! No release workflow built this exe, so `install_release` itself can only refuse it here. The runs that install it
//! go through `install_release_unproven` (core's `test-seams` feature, on for this crate's tests alone), which is
//! `install_release` with the provenance answer given by the test.
use rexplorer_core::attest::Reject;
use rexplorer_core::update::{self, Failure};

/// 1.4.1's bundle, as GitHub recorded it: genuine, and of another exe and another version.
const BUNDLE: &[u8] = include_bytes!("../../core/src/attest/rexplorer-1.4.1.sigstore.json");

const RELEASE: &str = "/CodingDiego/rexplorer/releases/download/v9.8.7/";

/// The release v9.8.7 as `install_release` downloads it; any other request fails the test.
fn serve<'a>(sums: &'a str, name: &'a str, exe: &'a [u8]) -> impl Fn(&str, usize) -> Result<Vec<u8>, Failure> + 'a {
    move |path, _| match path.strip_prefix(RELEASE) {
        Some("SHA256SUMS.txt") => Ok(sums.as_bytes().to_vec()),
        Some(f) if f == name => Ok(exe.to_vec()),
        Some("rexplorer-9.8.7.sigstore.json") => Ok(BUNDLE.to_vec()),
        _ => panic!("unexpected request {path}"),
    }
}

/// `install_release` for a release whose provenance the test vouches for.
fn install_vouched(fetch: impl Fn(&str, usize) -> Result<Vec<u8>, Failure>) -> Result<(), Failure> {
    update::install_release_unproven("9.8.7", fetch, |_, _, _, _| Ok(()))
}

/// This build's exe run with `args` under the scratch environment: whether it exited 0.
fn rexplorer(args: &[&str]) -> bool {
    std::process::Command::new(env!("CARGO_BIN_EXE_rexplorer")).args(args).status().unwrap().success()
}

fn reg(args: &[&str]) -> bool {
    let exe = std::path::Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\reg.exe");
    std::process::Command::new(exe).args(args).output().unwrap().status.success()
}

#[test]
fn update_now_installs_the_checked_exe_into_a_scratch_install() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_rexplorer")).unwrap();
    assert!(exe.len() <= update::MAX_EXE, "{} bytes", exe.len());
    let pid = std::process::id();
    let root = std::env::temp_dir().join(format!("rexplorer-update-now-{pid}"));
    let key = format!(r"HKCU\Software\rexplorer-test-update-now-{pid}");
    let (dir, temp, profile) = (root.join("app"), root.join("temp"), root.join("appdata"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&temp).unwrap();
    // SAFETY: the only test in this binary, so nothing reads the environment meanwhile; the installer inherits it.
    unsafe {
        std::env::set_var("REXPLORER_INSTALL_DIR", &dir);
        std::env::set_var("REXPLORER_REG_BASE", format!(r"{}\Software", &key[5..]));
        std::env::set_var("APPDATA", &profile);
        std::env::set_var("TMP", &temp);
        std::env::set_var("TEMP", &temp);
        // Under a test base without both, install makes no Start menu shortcut.
        std::env::remove_var("REXPLORER_PROGRAMS_DIR");
        std::env::remove_var("REXPLORER_STARTUP_DIR");
    }
    let arp = format!(r"{key}\Software\Microsoft\Windows\CurrentVersion\Uninstall\rexplorer");
    let hex: String = update::sha256(&exe).unwrap().iter().map(|b| format!("{b:02x}")).collect();
    let name = update::asset_name([9, 8, 7]);
    let sums = format!("{}  rexplorer-9.8.7-x64.zip\r\n{hex}  {name}\r\n", "00".repeat(32));
    let temp_left = || std::fs::read_dir(&temp).unwrap().count();
    // Update now's folder sits in the install folder; any left behind there is a leak.
    let update_left = || std::fs::read_dir(&dir).map_or(0, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(update::UPDATE_DIR)).count());

    let version = |v: &str| reg(&["query", &arp, "/f", v, "/d", "/e"]);
    let set_version = |v: &str| reg(&["add", &arp, "/v", "DisplayVersion", "/d", v, "/f"]);

    // One byte changed after the list was made: nothing runs, nothing is installed, nothing is left behind.
    let mut tampered = exe.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 1;
    let r = update::install_release("9.8.7", serve(&sums, &name, &tampered));
    let refused = (r, dir.exists(), reg(&["query", &arp]), temp_left());
    // The exe as listed, with a genuine bundle of another release: the hash list alone installs nothing.
    let r = update::install_release("9.8.7", serve(&sums, &name, &exe));
    let unproven = (r, dir.exists(), reg(&["query", &arp]), temp_left());
    // And with no bundle at all.
    let no_bundle = |path: &str, cap: usize| if path.ends_with(".sigstore.json") { Err(Failure::NotPublished) } else { serve(&sums, &name, &exe)(path, cap) };
    let bare = (update::install_release("9.8.7", no_bundle), dir.exists(), temp_left());
    // The release vouched for, but no install folder to run it from: nothing runs and no folder is made.
    let not_installed = (install_vouched(serve(&sums, &name, &exe)), dir.exists(), temp_left());

    let asks = |path: &str, _: usize| -> Result<Vec<u8>, Failure> { panic!("a request for {path} that should not be made") };
    let installed_exe = || std::fs::read(dir.join("rexplorer.exe")).ok();
    let modified = || std::fs::metadata(dir.join("rexplorer.exe")).and_then(|m| m.modified()).ok();
    // Installed as --install --quiet does. An update whose exe is the very copy already installed under its version
    // (another window's update got there first) is done: the installer says so and touches nothing.
    let installed_first = rexplorer(&["--install", "--quiet"]);
    let before = modified();
    let same = (install_vouched(serve(&sums, &name, &exe)), version(env!("CARGO_PKG_VERSION")), modified() == before, update_left(), temp_left());
    // The same version over other bytes is not that, and neither is a newer copy: the installer itself refuses, since
    // it is not newer than what is installed. Nothing changes and its folder goes.
    std::fs::write(dir.join("rexplorer.exe"), "another build").unwrap();
    let other_bytes = (install_vouched(serve(&sums, &name, &exe)), installed_exe() == Some(b"another build".to_vec()), update_left());
    let ahead = set_version("5.0.0");
    let older_installer = (install_vouched(serve(&sums, &name, &exe)), version("5.0.0"), installed_exe() == Some(b"another build".to_vec()), update_left());
    // An Apps entry that names no version: not "already installed", and nothing is asked for.
    let unreadable = (set_version("1.4.1 beta"), update::install_release("9.8.7", asks));
    // Over an older copy it installs: the downloaded exe replaces the installed one and names its own version.
    let older = set_version("0.0.1");
    let first = install_vouched(serve(&sums, &name, &exe));
    let installed = (dir.join("install.txt").is_file(), std::fs::read(dir.join("rexplorer.exe")).ok() == Some(exe.clone()), version(env!("CARGO_PKG_VERSION")));
    let listed = reg(&["query", &arp, "/v", "DisplayVersion"]);
    let left = (update_left(), temp_left(), dir.join("rexplorer.new").exists(), dir.join("rexplorer.exe.bak").exists());
    // --install --quiet keeps the update setting as it is: no profile was written.
    let profile_written = profile.join(r"rexplorer\settings.ini").exists();
    // A newer version installed meanwhile is left alone, before any request.
    let newer = set_version("99.0.0");
    let kept = (update::install_release("9.8.7", asks), version("99.0.0"));
    // The update folder is not part of the installation: an uninstall afterwards leaves nothing.
    let uninstalled = rexplorer(&["--uninstall", "--quiet"]);
    let after = (dir.exists(), reg(&["query", &arp]));

    let _ = reg(&["delete", &key, "/f"]);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(refused, (Err(Failure::Verify), false, false, 0));
    assert_eq!(unproven, (Err(Failure::Provenance(Reject::Identity)), false, false, 0), "listed with its hash, but not proven");
    assert_eq!(bare, (Err(Failure::Verify), false, 0), "a release without a bundle");
    assert_eq!(not_installed, (Err(Failure::Install), false, 0));
    assert!(installed_first, "--install --quiet into the scratch folder");
    assert_eq!(same, (Ok(()), true, true, 0, 0), "the same build already installed: done, the installed exe untouched");
    assert_eq!(other_bytes, (Err(Failure::Install), true, 0), "the same version over another exe: the installer refuses");
    assert_eq!((ahead, older_installer), (true, (Err(Failure::Install), true, true, 0)), "1.4.1 over 5.0.0: the installer refuses");
    assert_eq!(unreadable, (true, Err(Failure::Verify)), "an installed version that is no version");
    assert!(older, "the scratch Apps entry set to an older version");
    assert_eq!(first, Ok(()), "an update over an older installed copy");
    assert_eq!(installed, (true, true, true));
    assert!(listed, "the Apps and Features entry under the scratch base");
    assert_eq!(left, (0, 0, false, false), "the update folder is deleted, nothing goes to %TEMP%, no half-swapped exe");
    assert!(!profile_written);
    assert_eq!((newer, kept), (true, (Err(Failure::NotNewer), true)), "9.8.7 is not installed over 99.0.0");
    assert!(uninstalled, "--uninstall --quiet");
    assert_eq!(after, (false, false), "the install folder and the Apps entry are gone");
}
