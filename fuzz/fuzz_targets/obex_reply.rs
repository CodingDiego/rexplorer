//! A Bluetooth receiver's OBEX responses: the transfer ends without a panic, and no packet is longer than the receiver
//! said it takes.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(init: rexplorer_fuzz::init!(), |data: &[u8]| rexplorer_core::fuzz::obex_reply(data));
