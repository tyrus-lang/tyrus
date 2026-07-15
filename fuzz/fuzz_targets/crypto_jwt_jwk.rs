#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| rsts_runtime::crypto_fuzz::jwt_and_jwk(data));
