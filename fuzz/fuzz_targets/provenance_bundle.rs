//! A release's provenance bundle (`rexplorer-<version>.sigstore.json`), as raw bytes: what "Update now" downloads and
//! hands to `attest::verify` before it installs anything.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(init: rexplorer_fuzz::init!(), |data: &[u8]| rexplorer_core::fuzz::provenance_bundle(data));
