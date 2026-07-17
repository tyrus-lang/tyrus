//! Allocation-aware wrappers used only by Criterion benchmarks.

use crate::crypto::{
    rsts_crypto_cipher_aes_decrypt_bytes, rsts_crypto_cipher_aes_encrypt,
    rsts_crypto_digest_sha256, rsts_crypto_hmac_sha256,
};
use crate::types::RstsArray;
use std::ffi::c_void;
use std::ptr;

unsafe extern "C" {
    fn free(pointer: *mut c_void);
}

unsafe fn take_array(array: RstsArray) -> Vec<u8> {
    let value = if array.length == 0 {
        Vec::new()
    } else {
        std::slice::from_raw_parts(array.data, array.length).to_vec()
    };
    free(array.data.cast());
    value
}

pub fn sha256(data: &[u8]) -> Vec<u8> {
    let mut output = RstsArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    unsafe {
        rsts_crypto_digest_sha256(data.as_ptr(), data.len(), &mut output);
        take_array(output)
    }
}

pub fn hmac_sha256(data: &[u8], key: &[u8]) -> Vec<u8> {
    let mut output = RstsArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    unsafe {
        rsts_crypto_hmac_sha256(
            data.as_ptr(),
            data.len(),
            key.as_ptr(),
            key.len(),
            &mut output,
        );
        take_array(output)
    }
}

pub fn aes_round_trip(data: &[u8], aad: &[u8]) -> Vec<u8> {
    let key = [0x5a; 32];
    let mut encrypted = RstsArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    unsafe {
        rsts_crypto_cipher_aes_encrypt(
            data.as_ptr(),
            data.len(),
            key.as_ptr(),
            key.len(),
            aad.as_ptr(),
            aad.len(),
            &mut encrypted,
        );
        let mut decrypted = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        rsts_crypto_cipher_aes_decrypt_bytes(
            encrypted.data,
            encrypted.length,
            key.as_ptr(),
            key.len(),
            aad.as_ptr(),
            aad.len(),
            &mut decrypted,
        );
        free(encrypted.data.cast());
        take_array(decrypted)
    }
}

pub fn aes_encrypt_one_shot(data: &[u8], aad: &[u8]) -> Vec<u8> {
    use aes_gcm::{
        aead::{Aead, Payload},
        Aes256Gcm, KeyInit, Nonce,
    };
    let cipher = Aes256Gcm::new_from_slice(&[0x5a; 32]).unwrap();
    cipher
        .encrypt(&Nonce::from([0x42; 12]), Payload { msg: data, aad })
        .unwrap()
}

pub fn aes_encrypt_in_place(data: &mut Vec<u8>, aad: &[u8]) {
    use aes_gcm::{aead::AeadInOut, Aes256Gcm, KeyInit, Nonce};
    let cipher = Aes256Gcm::new_from_slice(&[0x5a; 32]).unwrap();
    cipher
        .encrypt_in_place(&Nonce::from([0x42; 12]), aad, data)
        .unwrap();
}

pub fn argon2id(password: &[u8]) -> String {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let salt = SaltString::encode_b64(b"benchmark-salt!").unwrap();
    let params = argon2::Params::new(65_536, 3, 4, Some(32)).unwrap();
    let algorithm =
        argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    algorithm
        .hash_password(password, &salt)
        .unwrap()
        .to_string()
}
