//! Native crypto runtime functions exposed via C ABI for `rsts:crypto`.
//!
//! # FFI safety contract
//!
//! Generated callers must pass live, correctly aligned pointers for the duration of each call.
//! C strings must be NUL-terminated, byte pointers may be null only when their length is zero,
//! and output pointers must address writable `RstsArray` storage. This module validates nullness
//! and resource limits before dereferencing, but no native callee can prove that a non-null raw
//! pointer belongs to a live allocation.

use super::*;
use sha2::Digest;
use std::ffi::CStr;
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock};
use zeroize::Zeroizing;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(pointer: *mut c_void);
}

const MAX_CRYPTO_INPUT: usize = 64 * 1024 * 1024;
const MAX_RANDOM_BYTES: usize = 16 * 1024 * 1024;
const MAX_PASSWORD_BYTES: usize = 1024;
const MAX_PHC_BYTES: usize = 4096;
const MAX_JWT_BYTES: usize = 1024 * 1024;
const MAX_JWT_SECRET_BYTES: usize = 64 * 1024;
const ARGON2_MEMORY_COST: u32 = 65_536;
const ARGON2_TIME_COST: u32 = 3;
const ARGON2_PARALLELISM: u32 = 4;
const ARGON2_SALT_LENGTH: usize = 16;
const ARGON2_OUTPUT_LENGTH: usize = 32;
const AES_KEY_LENGTH: usize = 32;
const AES_NONCE_LENGTH: usize = 12;
const AES_TAG_LENGTH: usize = 16;
const AES_ENVELOPE_HEADER: &[u8; 6] = b"RSTS\x01\x01";

// ─── Helpers ───

unsafe fn cstr_to_string(ptr: *const c_char) -> Result<String, ()> {
    if ptr.is_null() {
        return Err(());
    }
    let value = CStr::from_ptr(ptr);
    if value.to_bytes().len() > MAX_CRYPTO_INPUT {
        return Err(());
    }
    value.to_str().map(str::to_owned).map_err(|_| ())
}

fn argon2_slots() -> &'static Arc<tokio::sync::Semaphore> {
    static SLOTS: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    SLOTS.get_or_init(|| Arc::new(tokio::sync::Semaphore::new(4)))
}

pub(crate) struct CheckedBytes {
    data: *const u8,
    length: usize,
}

impl std::ops::Deref for CheckedBytes {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        if self.length == 0 {
            &[]
        } else {
            // SAFETY: `CheckedBytes` can only be created by the unsafe FFI adapter after null and
            // length validation; the generated caller guarantees the allocation remains live.
            unsafe { std::slice::from_raw_parts(self.data, self.length) }
        }
    }
}

impl AsRef<[u8]> for CheckedBytes {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

pub(crate) unsafe fn bytes_from_raw(data: *const u8, length: usize) -> Result<CheckedBytes, ()> {
    if length > MAX_CRYPTO_INPUT || (length > 0 && data.is_null()) {
        return Err(());
    }
    Ok(CheckedBytes { data, length })
}

fn decode_utf8(bytes: &[u8]) -> Result<&str, ()> {
    std::str::from_utf8(bytes).map_err(|_| ())
}

unsafe fn write_array(output: *mut RstsArray, data: &[u8]) {
    let Some(output) = output.as_mut() else {
        rsts_panic(c"ERR_CRYPTO_INVALID_OUTPUT".as_ptr());
    };
    if data.is_empty() {
        *output = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    let allocation = malloc(data.len()).cast::<u8>();
    if allocation.is_null() {
        rsts_panic(c"ERR_CRYPTO_ALLOCATION_FAILED".as_ptr());
    }
    ptr::copy_nonoverlapping(data.as_ptr(), allocation, data.len());
    *output = RstsArray {
        data: allocation,
        length: data.len(),
        capacity: data.len(),
    };
}

fn string_to_cstr(s: String) -> *mut c_char {
    let value = match CString::new(s) {
        Ok(value) => value,
        Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_NUL".as_ptr()) },
    };
    let bytes = value.as_bytes_with_nul();
    unsafe {
        let allocation = malloc(bytes.len()).cast::<c_char>();
        if allocation.is_null() {
            rsts_panic(c"ERR_CRYPTO_ALLOCATION_FAILED".as_ptr());
        }
        ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), allocation, bytes.len());
        allocation
    }
}

unsafe fn fulfill_string(promise: *mut promise::RstsPromise, value: String) {
    let string = string_to_cstr(value);
    let slot = malloc(std::mem::size_of::<*mut c_char>()).cast::<*mut c_char>();
    if slot.is_null() {
        free(string.cast());
        rsts_panic(c"ERR_CRYPTO_ALLOCATION_FAILED".as_ptr());
    }
    slot.write(string);
    crate::rsts_promise_fulfill_owned(
        promise,
        slot.cast(),
        Some(crate::async_payload::rsts_drop_async_string),
    );
}

unsafe fn fulfill_bool(promise: *mut promise::RstsPromise, value: bool) {
    let slot = malloc(1).cast::<u8>();
    if slot.is_null() {
        rsts_panic(c"ERR_CRYPTO_ALLOCATION_FAILED".as_ptr());
    }
    slot.write(u8::from(value));
    crate::rsts_promise_fulfill_owned(
        promise,
        slot.cast(),
        Some(crate::async_payload::rsts_drop_async_box),
    );
}

unsafe fn reject_promise(promise: *mut promise::RstsPromise, message: String) {
    let message = string_to_cstr(message);
    crate::rsts_promise_reject_pending(promise, message);
    free(message.cast());
}

// ─── Root exports ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_timing_safe_equal(
    a_ptr: *const u8,
    a_len: usize,
    b_ptr: *const u8,
    b_len: usize,
) -> bool {
    if a_len != b_len {
        return false;
    }
    let (Ok(a), Ok(b)) = (bytes_from_raw(a_ptr, a_len), bytes_from_raw(b_ptr, b_len)) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    use subtle::ConstantTimeEq;
    a.ct_eq(&b).into()
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_encode_utf8(str_ptr: *const c_char, output: *mut RstsArray) {
    let Ok(value) = cstr_to_string(str_ptr) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_UTF8".as_ptr());
    };
    write_array(output, value.as_bytes());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_decode_utf8(data: *const u8, length: usize) -> *mut c_char {
    let Ok(bytes) = bytes_from_raw(data, length) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    match decode_utf8(&bytes) {
        Ok(s) => string_to_cstr(s.to_owned()),
        Err(_) => rsts_panic(c"ERR_CRYPTO_INVALID_UTF8".as_ptr()),
    }
}

// ─── HMAC ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_hmac_sha256(
    data_ptr: *const u8,
    data_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    output: *mut RstsArray,
) {
    let (Ok(data), Ok(key)) = (
        bytes_from_raw(data_ptr, data_len),
        bytes_from_raw(key_ptr, key_len),
    ) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let key = Zeroizing::new(key.to_vec());
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha256>;
    let Ok(mut mac) = H::new_from_slice(&key) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_KEY".as_ptr());
    };
    mac.update(&data);
    write_array(output, &mac.finalize().into_bytes());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_hmac_sha384(
    data_ptr: *const u8,
    data_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    output: *mut RstsArray,
) {
    let (Ok(data), Ok(key)) = (
        bytes_from_raw(data_ptr, data_len),
        bytes_from_raw(key_ptr, key_len),
    ) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let key = Zeroizing::new(key.to_vec());
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha384>;
    let Ok(mut mac) = H::new_from_slice(&key) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_KEY".as_ptr());
    };
    mac.update(&data);
    write_array(output, &mac.finalize().into_bytes());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_hmac_sha512(
    data_ptr: *const u8,
    data_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    output: *mut RstsArray,
) {
    let (Ok(data), Ok(key)) = (
        bytes_from_raw(data_ptr, data_len),
        bytes_from_raw(key_ptr, key_len),
    ) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let key = Zeroizing::new(key.to_vec());
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha512>;
    let Ok(mut mac) = H::new_from_slice(&key) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_KEY".as_ptr());
    };
    mac.update(&data);
    write_array(output, &mac.finalize().into_bytes());
}

// ─── Digest ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_sha256(
    data_ptr: *const u8,
    data_len: usize,
    output: *mut RstsArray,
) {
    use sha2::{Digest, Sha256};
    let Ok(data) = bytes_from_raw(data_ptr, data_len) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let mut h = Sha256::new();
    h.update(data);
    write_array(output, &h.finalize());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_sha384(
    data_ptr: *const u8,
    data_len: usize,
    output: *mut RstsArray,
) {
    use sha2::{Digest, Sha384};
    let Ok(data) = bytes_from_raw(data_ptr, data_len) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let mut h = Sha384::new();
    h.update(data);
    write_array(output, &h.finalize());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_sha512(
    data_ptr: *const u8,
    data_len: usize,
    output: *mut RstsArray,
) {
    use sha2::{Digest, Sha512};
    let Ok(data) = bytes_from_raw(data_ptr, data_len) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let mut h = Sha512::new();
    h.update(data);
    write_array(output, &h.finalize());
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_md5(
    data_ptr: *const u8,
    data_len: usize,
    output: *mut RstsArray,
) {
    use md5::{Digest, Md5};
    let Ok(data) = bytes_from_raw(data_ptr, data_len) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let mut h = Md5::new();
    h.update(data);
    write_array(output, &h.finalize());
}

// ─── Rand ───

fn validate_random_bytes_length(length: usize) -> Result<(), &'static str> {
    if length > MAX_RANDOM_BYTES {
        Err("ERR_CRYPTO_RANDOM_LIMIT")
    } else {
        Ok(())
    }
}

fn validate_random_int_range(min: i64, max: i64) -> Result<(), &'static str> {
    if min > max {
        Err("ERR_CRYPTO_INVALID_RANGE")
    } else {
        Ok(())
    }
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_uuidv7() -> *mut c_char {
    string_to_cstr(uuid::Uuid::now_v7().to_string())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_uuidv4() -> *mut c_char {
    string_to_cstr(uuid::Uuid::new_v4().to_string())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_ulid() -> *mut c_char {
    static GENERATOR: OnceLock<Mutex<ulid::Generator>> = OnceLock::new();
    let Ok(mut generator) = GENERATOR
        .get_or_init(|| Mutex::new(ulid::Generator::new()))
        .lock()
    else {
        unsafe { rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr()) };
    };
    match generator.generate() {
        Ok(value) => string_to_cstr(value.to_string()),
        Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr()) },
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_rand_random_bytes(length: u32, output: *mut RstsArray) {
    let length = length as usize;
    if validate_random_bytes_length(length).is_err() {
        rsts_panic(c"ERR_CRYPTO_RANDOM_LIMIT".as_ptr());
    }
    let mut buf = Zeroizing::new(vec![0u8; length]);
    if getrandom::fill(&mut buf).is_err() {
        rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr());
    }
    write_array(output, &buf);
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_random_int(min: i64, max: i64) -> i64 {
    if validate_random_int_range(min, max).is_err() {
        unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_RANGE".as_ptr()) };
    }
    rand::random_range(min..=max)
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_random_float() -> f64 {
    rand::random_range(0.0..1.0)
}

// ─── Cipher (AES-256-GCM) ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_encrypt(
    data_ptr: *const u8,
    data_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    aad_ptr: *const u8,
    aad_len: usize,
    output: *mut RstsArray,
) {
    use aes_gcm::{
        aead::{Aead, Nonce, Payload},
        Aes256Gcm, KeyInit,
    };
    let (Ok(data), Ok(key), Ok(aad)) = (
        bytes_from_raw(data_ptr, data_len),
        bytes_from_raw(key_ptr, key_len),
        bytes_from_raw(aad_ptr, aad_len),
    ) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    if key.len() != AES_KEY_LENGTH {
        rsts_panic(c"ERR_CRYPTO_INVALID_KEY_SIZE".as_ptr());
    }
    let key = Zeroizing::new(key.to_vec());
    let Ok(cipher) = Aes256Gcm::new_from_slice(&key) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_KEY_SIZE".as_ptr());
    };
    let mut nonce_bytes = Zeroizing::new([0u8; AES_NONCE_LENGTH]);
    if getrandom::fill(&mut *nonce_bytes).is_err() {
        rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr());
    }
    let nonce = Nonce::<Aes256Gcm>::from(*nonce_bytes);
    let mut authenticated_data = Vec::with_capacity(AES_ENVELOPE_HEADER.len() + aad.len());
    authenticated_data.extend_from_slice(AES_ENVELOPE_HEADER);
    authenticated_data.extend_from_slice(&aad);
    match cipher.encrypt(
        &nonce,
        Payload {
            msg: &data,
            aad: &authenticated_data,
        },
    ) {
        Ok(mut ct) => {
            let mut result =
                Vec::with_capacity(AES_ENVELOPE_HEADER.len() + AES_NONCE_LENGTH + ct.len());
            result.extend_from_slice(AES_ENVELOPE_HEADER);
            result.extend_from_slice(nonce_bytes.as_slice());
            result.append(&mut ct);
            write_array(output, &result);
        }
        Err(_) => rsts_panic(c"ERR_CRYPTO_ENCRYPTION_FAILED".as_ptr()),
    }
}

pub(crate) fn decrypt_aes_bytes(
    envelope: &[u8],
    key: &[u8],
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>, &'static CStr> {
    use aes_gcm::{
        aead::{Aead, Nonce, Payload},
        Aes256Gcm, KeyInit,
    };
    if key.len() != AES_KEY_LENGTH {
        return Err(c"ERR_CRYPTO_INVALID_KEY_SIZE");
    }
    let minimum = AES_ENVELOPE_HEADER.len() + AES_NONCE_LENGTH + AES_TAG_LENGTH;
    if envelope.len() < minimum || !envelope.starts_with(AES_ENVELOPE_HEADER) {
        return Err(c"ERR_CRYPTO_INVALID_ENVELOPE");
    }
    let nonce_start = AES_ENVELOPE_HEADER.len();
    let ciphertext_start = nonce_start + AES_NONCE_LENGTH;
    let nonce: &Nonce<Aes256Gcm> = envelope[nonce_start..ciphertext_start]
        .try_into()
        .map_err(|_| c"ERR_CRYPTO_INVALID_ENVELOPE")?;
    let key = Zeroizing::new(key.to_vec());
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| c"ERR_CRYPTO_INVALID_KEY_SIZE")?;
    let mut authenticated_data = Vec::with_capacity(AES_ENVELOPE_HEADER.len() + aad.len());
    authenticated_data.extend_from_slice(AES_ENVELOPE_HEADER);
    authenticated_data.extend_from_slice(aad);
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: &envelope[ciphertext_start..],
                aad: &authenticated_data,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| c"ERR_CRYPTO_DECRYPTION_FAILED")
}

unsafe fn decrypt_aes(
    envelope_ptr: *const u8,
    envelope_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    aad_ptr: *const u8,
    aad_len: usize,
) -> Zeroizing<Vec<u8>> {
    let (Ok(envelope), Ok(key), Ok(aad)) = (
        bytes_from_raw(envelope_ptr, envelope_len),
        bytes_from_raw(key_ptr, key_len),
        bytes_from_raw(aad_ptr, aad_len),
    ) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    decrypt_aes_bytes(&envelope, &key, &aad).unwrap_or_else(|error| rsts_panic(error.as_ptr()))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_decrypt_str(
    envelope_ptr: *const u8,
    envelope_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    aad_ptr: *const u8,
    aad_len: usize,
) -> *mut c_char {
    let plaintext = decrypt_aes(
        envelope_ptr,
        envelope_len,
        key_ptr,
        key_len,
        aad_ptr,
        aad_len,
    );
    let Ok(text) = std::str::from_utf8(&plaintext) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_UTF8".as_ptr());
    };
    string_to_cstr(text.to_owned())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_decrypt_bytes(
    envelope_ptr: *const u8,
    envelope_len: usize,
    key_ptr: *const u8,
    key_len: usize,
    aad_ptr: *const u8,
    aad_len: usize,
    output: *mut RstsArray,
) {
    let plaintext = decrypt_aes(
        envelope_ptr,
        envelope_len,
        key_ptr,
        key_len,
        aad_ptr,
        aad_len,
    );
    write_array(output, &plaintext);
}

// ─── Argon2 ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_argon2_hash(
    password_ptr: *const c_char,
) -> *mut promise::RstsPromise {
    let password = match cstr_to_string(password_ptr) {
        Ok(s) if s.len() <= MAX_PASSWORD_BYTES => Zeroizing::new(s),
        _ => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid password".as_ptr())
            }
        }
    };
    let Ok(permit) = argon2_slots().clone().try_acquire_owned() else {
        return rsts_promise_reject(c"ERR_CRYPTO_ARGON2_BUSY".as_ptr());
    };
    let promise = crate::rsts_promise_pending();
    unsafe { crate::rsts_promise_retain(promise) };
    let addr = promise as usize;
    executor().spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            use argon2::password_hash::{PasswordHasher, SaltString};
            let _permit = permit;
            let mut salt_bytes = Zeroizing::new([0u8; ARGON2_SALT_LENGTH]);
            getrandom::fill(&mut *salt_bytes)
                .map_err(|_| "ERR_CRYPTO_RANDOM_FAILED".to_string())?;
            let salt = SaltString::encode_b64(&*salt_bytes)
                .map_err(|_| "ERR_CRYPTO_ARGON2_FAILED".to_string())?;
            let params = argon2::Params::new(
                ARGON2_MEMORY_COST,
                ARGON2_TIME_COST,
                ARGON2_PARALLELISM,
                Some(ARGON2_OUTPUT_LENGTH),
            )
            .map_err(|_| "ERR_CRYPTO_ARGON2_PARAMETERS".to_string())?;
            let a2 =
                argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
            a2.hash_password(password.as_bytes(), &salt)
                .map(|h| h.to_string())
                .map_err(|e| format!("ERR_CRYPTO_ARGON2_FAILED: {e}"))
        })
        .await
        .map_err(|_| "ERR_CRYPTO_ARGON2_WORKER_FAILED".to_string())
        .and_then(|result| result);
        let p = addr as *mut promise::RstsPromise;
        match result {
            Ok(hash) => unsafe {
                fulfill_string(p, hash);
                crate::rsts_promise_free(p);
            },
            Err(msg) => unsafe {
                reject_promise(p, msg);
                crate::rsts_promise_free(p);
            },
        }
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_argon2_verify(
    hash_ptr: *const c_char,
    password_ptr: *const c_char,
) -> *mut promise::RstsPromise {
    let hash = match cstr_to_string(hash_ptr) {
        Ok(s) if s.len() <= MAX_PHC_BYTES => s,
        _ => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid hash".as_ptr())
            }
        }
    };
    let password = match cstr_to_string(password_ptr) {
        Ok(s) if s.len() <= MAX_PASSWORD_BYTES => Zeroizing::new(s),
        _ => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid password".as_ptr())
            }
        }
    };
    let Ok(permit) = argon2_slots().clone().try_acquire_owned() else {
        return rsts_promise_reject(c"ERR_CRYPTO_ARGON2_BUSY".as_ptr());
    };
    let promise = crate::rsts_promise_pending();
    unsafe { crate::rsts_promise_retain(promise) };
    let addr = promise as usize;
    executor().spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            use argon2::password_hash::{PasswordHash, PasswordVerifier};
            let _permit = permit;
            let parsed =
                PasswordHash::new(&hash).map_err(|e| format!("ERR_CRYPTO_ARGON2_FAILED: {e}"))?;
            let memory = parsed.params.get_decimal("m").unwrap_or(0);
            let iterations = parsed.params.get_decimal("t").unwrap_or(0);
            let parallelism = parsed.params.get_decimal("p").unwrap_or(0);
            if memory == 0
                || memory > 262_144
                || iterations == 0
                || iterations > 10
                || parallelism == 0
                || parallelism > 16
            {
                return Err("ERR_CRYPTO_ARGON2_PARAMETERS".to_string());
            }
            let a2 = argon2::Argon2::default();
            Ok(a2.verify_password(password.as_bytes(), &parsed).is_ok())
        })
        .await
        .map_err(|_| "ERR_CRYPTO_ARGON2_WORKER_FAILED".to_string())
        .and_then(|result| result);
        let p = addr as *mut promise::RstsPromise;
        match result {
            Ok(matched) => unsafe {
                fulfill_bool(p, matched);
                crate::rsts_promise_free(p);
            },
            Err(msg) => unsafe {
                reject_promise(p, msg);
                crate::rsts_promise_free(p);
            },
        }
    });
    promise
}

pub(crate) fn argon2_hash_needs_rehash(hash: &str) -> Result<bool, ()> {
    use argon2::password_hash::PasswordHash;

    if hash.len() > MAX_PHC_BYTES {
        return Err(());
    }
    let parsed = PasswordHash::new(hash).map_err(|_| ())?;
    let salt = parsed.salt.ok_or(())?;
    let output = parsed.hash.as_ref().ok_or(())?;
    let mut decoded_salt = [0u8; 64];
    let salt_length = salt.decode_b64(&mut decoded_salt).map_err(|_| ())?.len();

    Ok(parsed.algorithm.as_str() != "argon2id"
        || parsed.version != Some(0x13)
        || parsed.params.iter().count() != 3
        || parsed.params.get_decimal("m") != Some(ARGON2_MEMORY_COST)
        || parsed.params.get_decimal("t") != Some(ARGON2_TIME_COST)
        || parsed.params.get_decimal("p") != Some(ARGON2_PARALLELISM)
        || salt_length != ARGON2_SALT_LENGTH
        || output.len() != ARGON2_OUTPUT_LENGTH)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_argon2_needs_rehash(hash_ptr: *const c_char) -> bool {
    let hash = cstr_to_string(hash_ptr)
        .ok()
        .filter(|hash| hash.len() <= MAX_PHC_BYTES)
        .unwrap_or_else(|| rsts_panic(c"ERR_CRYPTO_ARGON2_INVALID_HASH".as_ptr()));
    argon2_hash_needs_rehash(&hash)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_ARGON2_INVALID_HASH".as_ptr()))
}

// ─── JWT ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_jwt_sign(
    payload_ptr: *const c_char,
    secret_ptr: *const c_char,
) -> *mut c_char {
    let payload_str = cstr_to_string(payload_ptr)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_INVALID_PAYLOAD".as_ptr()));
    let secret = Zeroizing::new(
        cstr_to_string(secret_ptr)
            .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_INVALID_KEY".as_ptr())),
    );
    if secret.len() < 32 {
        rsts_panic(c"ERR_CRYPTO_JWT_WEAK_KEY".as_ptr());
    }
    if payload_str.len() > MAX_JWT_BYTES || secret.len() > MAX_JWT_SECRET_BYTES {
        rsts_panic(c"ERR_CRYPTO_JWT_INPUT_TOO_LARGE".as_ptr());
    }
    let mut claims: serde_json::Value = match serde_json::from_str(&payload_str) {
        Ok(v) => v,
        Err(_) => rsts_panic(c"ERR_CRYPTO_JWT_INVALID_PAYLOAD".as_ptr()),
    };
    if !claims.is_object() {
        rsts_panic(c"ERR_CRYPTO_JWT_INVALID_PAYLOAD".as_ptr());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_CLOCK_FAILED".as_ptr()))
        .as_secs();
    if claims.get("iat").is_none() {
        claims["iat"] = serde_json::Value::Number(now.into());
    }
    let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    match jsonwebtoken::encode(
        &header,
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    ) {
        Ok(t) => string_to_cstr(t),
        Err(_) => rsts_panic(c"ERR_CRYPTO_JWT_SIGN_FAILED".as_ptr()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_jwt_verify(
    token_ptr: *const c_char,
    secret_ptr: *const c_char,
) -> *mut c_char {
    let token = cstr_to_string(token_ptr)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_MALFORMED".as_ptr()));
    let secret = Zeroizing::new(
        cstr_to_string(secret_ptr)
            .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_INVALID_KEY".as_ptr())),
    );
    if secret.len() < 32 {
        rsts_panic(c"ERR_CRYPTO_JWT_WEAK_KEY".as_ptr());
    }
    if token.len() > MAX_JWT_BYTES || secret.len() > MAX_JWT_SECRET_BYTES {
        rsts_panic(c"ERR_CRYPTO_JWT_INPUT_TOO_LARGE".as_ptr());
    }
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.required_spec_claims.clear();
    let result = match jsonwebtoken::decode::<serde_json::Value>(
        &token,
        &jsonwebtoken::DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    ) {
        Ok(data) if data.claims.is_object() => serde_json::to_string(&data.claims)
            .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_INVALID_CLAIMS".as_ptr())),
        Ok(_) => rsts_panic(c"ERR_CRYPTO_JWT_INVALID_CLAIMS".as_ptr()),
        Err(error) => {
            use jsonwebtoken::errors::ErrorKind;
            let code = match error.kind() {
                ErrorKind::InvalidSignature => c"ERR_CRYPTO_JWT_INVALID_SIGNATURE",
                ErrorKind::ExpiredSignature => c"ERR_CRYPTO_JWT_EXPIRED",
                ErrorKind::InvalidAlgorithm | ErrorKind::MissingAlgorithm => {
                    c"ERR_CRYPTO_JWT_INVALID_ALGORITHM"
                }
                ErrorKind::MissingRequiredClaim(_)
                | ErrorKind::InvalidClaimFormat(_)
                | ErrorKind::InvalidIssuer
                | ErrorKind::InvalidAudience
                | ErrorKind::InvalidSubject
                | ErrorKind::ImmatureSignature => c"ERR_CRYPTO_JWT_INVALID_CLAIMS",
                _ => c"ERR_CRYPTO_JWT_MALFORMED",
            };
            rsts_panic(code.as_ptr())
        }
    };
    string_to_cstr(result)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_jwt_decode_unverified(
    token_ptr: *const c_char,
) -> *mut c_char {
    let token = cstr_to_string(token_ptr)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_MALFORMED".as_ptr()));
    if token.len() > MAX_JWT_BYTES {
        rsts_panic(c"ERR_CRYPTO_JWT_INPUT_TOO_LARGE".as_ptr());
    }
    let result = match jsonwebtoken::dangerous::insecure_decode::<serde_json::Value>(&token) {
        Ok(data) if data.claims.is_object() => serde_json::to_string(&data.claims)
            .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_JWT_INVALID_CLAIMS".as_ptr())),
        Ok(_) => rsts_panic(c"ERR_CRYPTO_JWT_INVALID_CLAIMS".as_ptr()),
        Err(_) => rsts_panic(c"ERR_CRYPTO_JWT_MALFORMED".as_ptr()),
    };
    string_to_cstr(result)
}

// ─── DigestStream ───

enum DigestStreamInner {
    Sha256(sha2::Sha256),
    Sha384(sha2::Sha384),
    Sha512(sha2::Sha512),
}

pub struct DigestStream {
    inner: DigestStreamInner,
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_create(
    algorithm_ptr: *const c_char,
) -> *mut DigestStream {
    let alg = cstr_to_string(algorithm_ptr)
        .unwrap_or_else(|_| rsts_panic(c"ERR_CRYPTO_DIGEST_ALGORITHM".as_ptr()));
    let inner = match alg.to_lowercase().as_str() {
        "sha256" => DigestStreamInner::Sha256(sha2::Sha256::new()),
        "sha384" => DigestStreamInner::Sha384(sha2::Sha384::new()),
        "sha512" => DigestStreamInner::Sha512(sha2::Sha512::new()),
        _ => rsts_panic(c"ERR_CRYPTO_DIGEST_ALGORITHM".as_ptr()),
    };
    Box::into_raw(Box::new(DigestStream { inner }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_update(
    stream: *mut DigestStream,
    data_ptr: *const u8,
    data_len: usize,
) {
    if stream.is_null() {
        rsts_panic(c"ERR_CRYPTO_INVALID_STREAM".as_ptr());
    }
    let Ok(data) = bytes_from_raw(data_ptr, data_len) else {
        rsts_panic(c"ERR_CRYPTO_INVALID_INPUT".as_ptr());
    };
    let s = &mut *stream;
    match &mut s.inner {
        DigestStreamInner::Sha256(h) => h.update(data),
        DigestStreamInner::Sha384(h) => h.update(data),
        DigestStreamInner::Sha512(h) => h.update(data),
    };
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_digest(
    stream: *mut DigestStream,
    output: *mut RstsArray,
) {
    if stream.is_null() {
        rsts_panic(c"ERR_CRYPTO_INVALID_STREAM".as_ptr());
    }
    let s = &mut *stream;
    let hash = match &s.inner {
        DigestStreamInner::Sha256(h) => h.clone().finalize().to_vec(),
        DigestStreamInner::Sha384(h) => h.clone().finalize().to_vec(),
        DigestStreamInner::Sha512(h) => h.clone().finalize().to_vec(),
    };
    write_array(output, &hash);
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_reset(stream: *mut DigestStream) {
    if stream.is_null() {
        rsts_panic(c"ERR_CRYPTO_INVALID_STREAM".as_ptr());
    }
    let s = &mut *stream;
    match &mut s.inner {
        DigestStreamInner::Sha256(h) => *h = sha2::Sha256::new(),
        DigestStreamInner::Sha384(h) => *h = sha2::Sha384::new(),
        DigestStreamInner::Sha512(h) => *h = sha2::Sha512::new(),
    };
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_free(stream: *mut DigestStream) {
    if !stream.is_null() {
        drop(Box::from_raw(stream));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_bytes(value: &str) -> Vec<u8> {
        value
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let text = std::str::from_utf8(pair).unwrap();
                u8::from_str_radix(text, 16).unwrap()
            })
            .collect()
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

    unsafe fn take_string(value: *mut c_char) -> String {
        let string = CStr::from_ptr(value).to_str().unwrap().to_owned();
        free(value.cast());
        string
    }

    #[test]
    fn utf8_round_trip_preserves_unicode() {
        let input = CString::new("Olá, 世界 👋").unwrap();
        let mut encoded = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            rsts_crypto_encode_utf8(input.as_ptr(), &mut encoded);
            let decoded = rsts_crypto_decode_utf8(encoded.data, encoded.length);
            assert_eq!(take_string(decoded), "Olá, 世界 👋");
            free(encoded.data.cast());
        }
    }

    #[test]
    fn utf8_decoder_rejects_invalid_bytes() {
        assert!(decode_utf8(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn sha256_matches_standard_vector_for_abc() {
        let mut output = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            rsts_crypto_digest_sha256(b"abc".as_ptr(), 3, &mut output);
            assert_eq!(
                take_array(output),
                [
                    0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d,
                    0xae, 0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10,
                    0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
                ]
            );
        }
    }

    #[test]
    fn sha2_and_md5_match_published_abc_vectors() {
        unsafe fn digest_with(
            function: unsafe extern "C" fn(*const u8, usize, *mut RstsArray),
        ) -> Vec<u8> {
            let mut output = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            function(b"abc".as_ptr(), 3, &mut output);
            take_array(output)
        }

        unsafe {
            assert_eq!(digest_with(rsts_crypto_digest_sha384), hex_bytes("cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"));
            assert_eq!(digest_with(rsts_crypto_digest_sha512), hex_bytes("ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"));
            assert_eq!(
                digest_with(rsts_crypto_digest_md5),
                hex_bytes("900150983cd24fb0d6963f7d28e17f72")
            );
        }
    }

    #[test]
    fn sha256_distinguishes_empty_input_from_embedded_zero_bytes() {
        unsafe fn digest(data: &[u8]) -> Vec<u8> {
            let mut output = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            rsts_crypto_digest_sha256(data.as_ptr(), data.len(), &mut output);
            take_array(output)
        }

        unsafe {
            assert_eq!(
                digest(&[]),
                hex_bytes("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            );
            assert_eq!(
                digest(&[0]),
                hex_bytes("6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d")
            );
            assert_ne!(digest(&[0, 1, 0]), digest(&[0, 1]));
        }
    }

    #[test]
    fn hmac_sha256_matches_rfc_4231_case_one() {
        let key = [0x0b; 20];
        let mut output = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            rsts_crypto_hmac_sha256(
                b"Hi There".as_ptr(),
                8,
                key.as_ptr(),
                key.len(),
                &mut output,
            );
            assert_eq!(
                take_array(output),
                [
                    0xb0, 0x34, 0x4c, 0x61, 0xd8, 0xdb, 0x38, 0x53, 0x5c, 0xa8, 0xaf, 0xce, 0xaf,
                    0x0b, 0xf1, 0x2b, 0x88, 0x1d, 0xc2, 0x00, 0xc9, 0x83, 0x3d, 0xa7, 0x26, 0xe9,
                    0x37, 0x6c, 0x2e, 0x32, 0xcf, 0xf7,
                ]
            );
        }
    }

    #[test]
    fn hmac_sha384_and_sha512_match_rfc_4231_case_one() {
        unsafe fn hmac_with(
            function: unsafe extern "C" fn(*const u8, usize, *const u8, usize, *mut RstsArray),
        ) -> Vec<u8> {
            let key = [0x0b; 20];
            let mut output = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            function(
                b"Hi There".as_ptr(),
                8,
                key.as_ptr(),
                key.len(),
                &mut output,
            );
            take_array(output)
        }

        unsafe {
            assert_eq!(hmac_with(rsts_crypto_hmac_sha384), hex_bytes("afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6"));
            assert_eq!(hmac_with(rsts_crypto_hmac_sha512), hex_bytes("87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"));
        }
    }

    #[test]
    fn timing_safe_equal_handles_empty_equal_and_different_inputs() {
        unsafe {
            assert!(rsts_crypto_timing_safe_equal(
                ptr::null(),
                0,
                ptr::null(),
                0
            ));
            assert!(rsts_crypto_timing_safe_equal(
                b"same".as_ptr(),
                4,
                b"same".as_ptr(),
                4
            ));
            assert!(!rsts_crypto_timing_safe_equal(
                b"same".as_ptr(),
                4,
                b"diff".as_ptr(),
                4
            ));
            assert!(!rsts_crypto_timing_safe_equal(
                b"a".as_ptr(),
                1,
                b"aa".as_ptr(),
                2
            ));
        }
    }

    #[test]
    fn argon2_rehash_check_validates_phc_and_compares_the_complete_profile() {
        const CURRENT: &str = "$argon2id$v=19$m=65536,t=3,p=4$c29tZXNhbHQxMjM0NTY3OA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        const WEAKER: &str = "$argon2id$v=19$m=32768,t=3,p=4$c29tZXNhbHQxMjM0NTY3OA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        const WRONG_ALGORITHM: &str = "$argon2i$v=19$m=65536,t=3,p=4$c29tZXNhbHQxMjM0NTY3OA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        const SHORT_SALT: &str =
            "$argon2id$v=19$m=65536,t=3,p=4$c2hvcnQ$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

        assert_eq!(argon2_hash_needs_rehash(CURRENT), Ok(false));
        assert_eq!(argon2_hash_needs_rehash(WEAKER), Ok(true));
        assert_eq!(argon2_hash_needs_rehash(WRONG_ALGORITHM), Ok(true));
        assert_eq!(argon2_hash_needs_rehash(SHORT_SALT), Ok(true));
        assert!(argon2_hash_needs_rehash("not-a-phc-string").is_err());
        assert!(argon2_hash_needs_rehash(&"x".repeat(MAX_PHC_BYTES + 1)).is_err());
    }

    #[test]
    fn aes_envelope_authenticates_header_payload_and_aad() {
        let key = [7u8; AES_KEY_LENGTH];
        let aad = b"record:42";
        let plaintext = b"sensitive binary\0payload";
        let mut encrypted = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            rsts_crypto_cipher_aes_encrypt(
                plaintext.as_ptr(),
                plaintext.len(),
                key.as_ptr(),
                key.len(),
                aad.as_ptr(),
                aad.len(),
                &mut encrypted,
            );
            assert!(std::slice::from_raw_parts(encrypted.data, encrypted.length)
                .starts_with(AES_ENVELOPE_HEADER));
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
            assert_eq!(take_array(decrypted), plaintext);
            free(encrypted.data.cast());
        }
    }

    #[test]
    fn aes_rejects_tampering_wrong_aad_wrong_key_and_truncation() {
        let key = [7u8; AES_KEY_LENGTH];
        let wrong_key = [8u8; AES_KEY_LENGTH];
        let aad = b"record:42";
        let mut encrypted = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            rsts_crypto_cipher_aes_encrypt(
                b"authenticated".as_ptr(),
                13,
                key.as_ptr(),
                key.len(),
                aad.as_ptr(),
                aad.len(),
                &mut encrypted,
            );
            let mut envelope = take_array(encrypted);
            assert!(decrypt_aes_bytes(&envelope, &key, b"wrong-aad").is_err());
            assert!(decrypt_aes_bytes(&envelope, &wrong_key, aad).is_err());
            let last = envelope.len() - 1;
            envelope[last] ^= 1;
            assert!(decrypt_aes_bytes(&envelope, &key, aad).is_err());
            assert!(decrypt_aes_bytes(&envelope[..AES_ENVELOPE_HEADER.len()], &key, aad).is_err());
        }
    }

    #[test]
    fn digest_stream_can_digest_reset_and_be_disposed() {
        let algorithm = CString::new("sha256").unwrap();
        unsafe {
            let stream = rsts_crypto_digest_create(algorithm.as_ptr());
            rsts_crypto_digest_stream_update(stream, b"abc".as_ptr(), 3);
            let mut first = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            rsts_crypto_digest_stream_digest(stream, &mut first);
            assert_eq!(take_array(first).len(), 32);
            rsts_crypto_digest_stream_reset(stream);
            let mut empty = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            rsts_crypto_digest_stream_digest(stream, &mut empty);
            assert_eq!(take_array(empty).len(), 32);
            rsts_crypto_digest_stream_free(stream);
        }
    }

    #[test]
    fn jwt_sign_verify_and_unverified_decode_are_explicit() {
        let payload = CString::new(r#"{"sub":"user-42"}"#).unwrap();
        let secret = CString::new("0123456789abcdef0123456789abcdef").unwrap();
        unsafe {
            let token = rsts_crypto_jwt_sign(payload.as_ptr(), secret.as_ptr());
            let verified = rsts_crypto_jwt_verify(token, secret.as_ptr());
            let decoded = rsts_crypto_jwt_decode_unverified(token);
            assert!(take_string(verified).contains(r#""sub":"user-42""#));
            assert!(take_string(decoded).contains(r#""sub":"user-42""#));
            free(token.cast());
        }
    }

    #[test]
    fn random_outputs_respect_format_and_bounds() {
        unsafe {
            let uuid = take_string(rsts_crypto_rand_uuidv4());
            assert_eq!(uuid::Uuid::parse_str(&uuid).unwrap().get_version_num(), 4);
            let uuid = take_string(rsts_crypto_rand_uuidv7());
            assert_eq!(uuid::Uuid::parse_str(&uuid).unwrap().get_version_num(), 7);
            let first = take_string(rsts_crypto_rand_ulid());
            let second = take_string(rsts_crypto_rand_ulid());
            assert!(first < second);
            let mut empty = RstsArray {
                data: ptr::null_mut(),
                length: usize::MAX,
                capacity: usize::MAX,
            };
            rsts_crypto_rand_random_bytes(0, &mut empty);
            assert!(empty.data.is_null());
            assert_eq!((empty.length, empty.capacity), (0, 0));
            for _ in 0..128 {
                assert!((-3..=7).contains(&rsts_crypto_rand_random_int(-3, 7)));
                let value = rsts_crypto_rand_random_float();
                assert!((0.0..1.0).contains(&value));
            }
            assert_eq!(rsts_crypto_rand_random_int(i64::MIN, i64::MIN), i64::MIN);
            assert_eq!(rsts_crypto_rand_random_int(i64::MAX, i64::MAX), i64::MAX);
            for _ in 0..32 {
                let _ = rsts_crypto_rand_random_int(i64::MIN, i64::MAX);
            }
        }
        assert_eq!(validate_random_bytes_length(MAX_RANDOM_BYTES), Ok(()));
        assert_eq!(
            validate_random_bytes_length(MAX_RANDOM_BYTES + 1),
            Err("ERR_CRYPTO_RANDOM_LIMIT")
        );
        assert_eq!(
            validate_random_int_range(7, -3),
            Err("ERR_CRYPTO_INVALID_RANGE")
        );
    }

    #[test]
    fn ulid_generation_is_unique_under_concurrency() {
        let values = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    (0..64)
                        .map(|_| unsafe { take_string(rsts_crypto_rand_ulid()) })
                        .collect::<Vec<_>>()
                })
            })
            .flat_map(|thread| thread.join().unwrap())
            .collect::<Vec<_>>();
        let unique = values.iter().collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), values.len());
    }
}
