//! The release workflow's gate (.github/workflows/release.yml): the provenance check "Update now" makes
//! (`attest::verify`), run on the exes a release is about to publish and the bundle the same run just made. A
//! Sigstore format or key change then stops the release, instead of publishing one no installed copy will take.
//! Usage: cargo run --release -p rexplorer-core --example verify_release -- <version> <x64|arm64> <exe> <bundle>
//! Exit 0 only when the bundle proves the exe; 1 when it does not; 2 for anything else. The exe is read, never run.
use std::process::ExitCode;

use rexplorer_core::{attest, update};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [version, arch, exe, bundle] = args.as_slice() else {
        eprintln!("usage: verify_release <version> <x64|arm64> <exe> <bundle>");
        return ExitCode::from(2);
    };
    let Some(v) = update::parse_version(version) else {
        eprintln!("{version} is not a release version (1.2.3)");
        return ExitCode::from(2);
    };
    let read = |path: &String| std::fs::read(path).map_err(|e| eprintln!("{path}: {e}"));
    let (Ok(exe_bytes), Ok(bundle_bytes)) = (read(exe), read(bundle)) else { return ExitCode::from(2) };
    let Some(hash) = update::sha256(&exe_bytes) else { return ExitCode::from(2) };
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    match attest::verify(&bundle_bytes, &hash, v, arch) {
        Ok(()) => {
            println!("proven: {exe} ({hex}) is rexplorer-{version}-{arch}.exe of v{version}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            // On stdout, as the verdict it is: the release workflow reads it.
            println!("refused ({why:?}): {bundle} does not prove {exe} ({hex}) as rexplorer-{version}-{arch}.exe of v{version}");
            ExitCode::from(1)
        }
    }
}
