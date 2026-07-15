//! Native crypto runtime functions exposed via C ABI for `rsts:crypto`.

use super::*;
use sha2::Digest;
use std::ffi::CStr;

// ─── Helpers ───

fn cstr_to_string(ptr: *const c_char) -> Result<String, ()> {
    if ptr.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}

unsafe fn array_bytes(arr: *const RstsArray) -> &'static [u8] {
    let arr = &*arr;
    std::slice::from_raw_parts(arr.data, arr.length)
}

fn vec_to_array(mut data: Vec<u8>) -> *mut RstsArray {
    let len = data.len();
    let cap = data.capacity();
    let ptr = data.as_mut_ptr();
    std::mem::forget(data);
    Box::into_raw(Box::new(RstsArray {
        data: ptr,
        length: len,
        capacity: cap,
    }))
}

fn string_to_cstr(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cstr) => cstr.into_raw(),
        Err(_) => CString::new("").unwrap().into_raw(),
    }
}

// ─── Root exports ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_timing_safe_equal(
    a_ptr: *const u8,
    a_len: usize,
    b_ptr: *const u8,
    b_len: usize,
) -> i32 {
    if a_len != b_len || a_ptr.is_null() || b_ptr.is_null() {
        return 0;
    }
    let a = unsafe { std::slice::from_raw_parts(a_ptr, a_len) };
    let b = unsafe { std::slice::from_raw_parts(b_ptr, b_len) };
    use subtle::ConstantTimeEq;
    if a.ct_eq(b).into() {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn rsts_crypto_encode_utf8(str_ptr: *const c_char) -> *mut RstsArray {
    let s = cstr_to_string(str_ptr).unwrap_or_default();
    vec_to_array(s.into_bytes())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_decode_utf8(arr: *const RstsArray) -> *mut c_char {
    let bytes = unsafe { array_bytes(arr) };
    match std::str::from_utf8(bytes) {
        Ok(s) => string_to_cstr(s.to_owned()),
        Err(_) => string_to_cstr(String::new()),
    }
}

// ─── HMAC ───

#[no_mangle]
pub extern "C" fn rsts_crypto_hmac_sha256(
    data_ptr: *const c_char,
    key_ptr: *const c_char,
) -> *mut RstsArray {
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let key = cstr_to_string(key_ptr).unwrap_or_default();
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha256>;
    let mut mac =
        H::new_from_slice(key.as_bytes()).unwrap_or_else(|_| H::new_from_slice(&[]).unwrap());
    mac.update(data.as_bytes());
    vec_to_array(mac.finalize().into_bytes().to_vec())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_hmac_sha384(
    data_ptr: *const c_char,
    key_ptr: *const c_char,
) -> *mut RstsArray {
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let key = cstr_to_string(key_ptr).unwrap_or_default();
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha384>;
    let mut mac =
        H::new_from_slice(key.as_bytes()).unwrap_or_else(|_| H::new_from_slice(&[]).unwrap());
    mac.update(data.as_bytes());
    vec_to_array(mac.finalize().into_bytes().to_vec())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_hmac_sha512(
    data_ptr: *const c_char,
    key_ptr: *const c_char,
) -> *mut RstsArray {
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let key = cstr_to_string(key_ptr).unwrap_or_default();
    use hmac::{Hmac, KeyInit, Mac};
    type H = Hmac<sha2::Sha512>;
    let mut mac =
        H::new_from_slice(key.as_bytes()).unwrap_or_else(|_| H::new_from_slice(&[]).unwrap());
    mac.update(data.as_bytes());
    vec_to_array(mac.finalize().into_bytes().to_vec())
}

// ─── Digest ───

#[no_mangle]
pub extern "C" fn rsts_crypto_digest_sha256(data_ptr: *const c_char) -> *mut RstsArray {
    use sha2::{Digest, Sha256};
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let mut h = Sha256::new();
    h.update(data.as_bytes());
    vec_to_array(h.finalize().to_vec())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_digest_sha384(data_ptr: *const c_char) -> *mut RstsArray {
    use sha2::{Digest, Sha384};
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let mut h = Sha384::new();
    h.update(data.as_bytes());
    vec_to_array(h.finalize().to_vec())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_digest_sha512(data_ptr: *const c_char) -> *mut RstsArray {
    use sha2::{Digest, Sha512};
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let mut h = Sha512::new();
    h.update(data.as_bytes());
    vec_to_array(h.finalize().to_vec())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_digest_md5(data_ptr: *const c_char) -> *mut RstsArray {
    use md5::{Digest, Md5};
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let mut h = Md5::new();
    h.update(data.as_bytes());
    vec_to_array(h.finalize().to_vec())
}

// ─── Rand ───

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
    string_to_cstr(ulid::Ulid::gen().to_string())
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_random_bytes(length: u32) -> *mut RstsArray {
    let mut buf = vec![0u8; length as usize];
    if getrandom::fill(&mut buf).is_err() {
        unsafe { rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr()) };
    }
    vec_to_array(buf)
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_random_int(min: i64, max: i64) -> i64 {
    rand::random_range(min..=max)
}

#[no_mangle]
pub extern "C" fn rsts_crypto_rand_random_float() -> f64 {
    rand::random_range(0.0..1.0)
}

// ─── Cipher (AES-256-GCM) ───

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_encrypt(
    data_ptr: *const c_char,
    key_ptr: *const u8,
    key_len: i64,
) -> *mut RstsArray {
    use aes_gcm::{
        aead::{Aead, Nonce},
        Aes256Gcm, KeyInit,
    };
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    if key_len != 32 {
        unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_KEY_SIZE: expected 32 bytes".as_ptr()) };
    }
    let key = unsafe { std::slice::from_raw_parts(key_ptr, key_len as usize) };
    let cipher = Aes256Gcm::new_from_slice(key).expect("valid 32-byte key");
    let mut nonce_bytes = [0u8; 12];
    if getrandom::fill(&mut nonce_bytes).is_err() {
        unsafe { rsts_panic(c"ERR_CRYPTO_RANDOM_FAILED".as_ptr()) };
    }
    let nonce = Nonce::<Aes256Gcm>::from(nonce_bytes);
    match cipher.encrypt(&nonce, data.as_bytes()) {
        Ok(mut ct) => {
            let mut result = nonce_bytes.to_vec();
            result.append(&mut ct);
            vec_to_array(result)
        }
        Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_ENCRYPTION_FAILED".as_ptr()) },
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_decrypt_str(
    ct_arr: *const RstsArray,
    key_arr: *const RstsArray,
) -> *mut c_char {
    use aes_gcm::{
        aead::{Aead, Nonce},
        Aes256Gcm, KeyInit,
    };
    let ct = unsafe { array_bytes(ct_arr) };
    let key = unsafe { array_bytes(key_arr) };
    if key.len() != 32 {
        unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_KEY_SIZE: expected 32 bytes".as_ptr()) };
    }
    if ct.len() < 12 + 16 {
        unsafe { rsts_panic(c"ERR_CRYPTO_DECRYPTION_FAILED: ciphertext too short".as_ptr()) };
    }
    let cipher = Aes256Gcm::new_from_slice(key).expect("valid 32-byte key");
    let nonce: &Nonce<Aes256Gcm> = (&ct[..12]).try_into().expect("validated 12-byte nonce");
    match cipher.decrypt(nonce, &ct[12..]) {
        Ok(pt) => match String::from_utf8(pt) {
            Ok(s) => string_to_cstr(s),
            Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_UTF8".as_ptr()) },
        },
        Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_DECRYPTION_FAILED: tag mismatch".as_ptr()) },
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_cipher_aes_decrypt_bytes(
    ct_arr: *const RstsArray,
    key_arr: *const RstsArray,
) -> *mut RstsArray {
    use aes_gcm::{
        aead::{Aead, Nonce},
        Aes256Gcm, KeyInit,
    };
    let ct = unsafe { array_bytes(ct_arr) };
    let key = unsafe { array_bytes(key_arr) };
    if key.len() != 32 {
        unsafe { rsts_panic(c"ERR_CRYPTO_INVALID_KEY_SIZE: expected 32 bytes".as_ptr()) };
    }
    if ct.len() < 12 + 16 {
        unsafe { rsts_panic(c"ERR_CRYPTO_DECRYPTION_FAILED: ciphertext too short".as_ptr()) };
    }
    let cipher = Aes256Gcm::new_from_slice(key).expect("valid 32-byte key");
    let nonce: &Nonce<Aes256Gcm> = (&ct[..12]).try_into().expect("validated 12-byte nonce");
    match cipher.decrypt(nonce, &ct[12..]) {
        Ok(pt) => vec_to_array(pt),
        Err(_) => unsafe { rsts_panic(c"ERR_CRYPTO_DECRYPTION_FAILED: tag mismatch".as_ptr()) },
    }
}

// ─── Argon2 ───

#[no_mangle]
pub extern "C" fn rsts_crypto_argon2_hash(
    password_ptr: *const c_char,
) -> *mut promise::RstsPromise {
    let password = match cstr_to_string(password_ptr) {
        Ok(s) => s,
        Err(_) => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid password".as_ptr())
            }
        }
    };
    let promise = crate::rsts_promise_pending();
    unsafe { crate::rsts_promise_retain(promise) };
    let addr = promise as usize;
    executor().spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            use argon2::password_hash::{rand_core::OsRng, PasswordHasher, SaltString};
            let salt = SaltString::generate(&mut OsRng);
            let params = argon2::Params::new(65536, 3, 4, None).unwrap();
            let a2 =
                argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
            a2.hash_password(password.as_bytes(), &salt)
                .map(|h| h.to_string())
                .map_err(|e| format!("ERR_CRYPTO_ARGON2_FAILED: {e}"))
        })
        .await
        .unwrap();
        let p = addr as *mut promise::RstsPromise;
        match result {
            Ok(hash) => {
                let c = string_to_cstr(hash);
                unsafe {
                    crate::rsts_promise_fulfill(p, c as *mut std::ffi::c_void, None);
                    crate::rsts_promise_free(p);
                }
            }
            Err(msg) => {
                let c = string_to_cstr(msg);
                unsafe {
                    crate::rsts_promise_reject_pending(p, c);
                    crate::rsts_promise_free(p);
                }
            }
        }
    });
    promise
}

#[no_mangle]
pub extern "C" fn rsts_crypto_argon2_verify(
    hash_ptr: *const c_char,
    password_ptr: *const c_char,
) -> *mut promise::RstsPromise {
    let hash = match cstr_to_string(hash_ptr) {
        Ok(s) => s,
        Err(_) => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid hash".as_ptr())
            }
        }
    };
    let password = match cstr_to_string(password_ptr) {
        Ok(s) => s,
        Err(_) => {
            return unsafe {
                rsts_promise_reject(c"ERR_CRYPTO_ARGON2_FAILED: invalid password".as_ptr())
            }
        }
    };
    let promise = crate::rsts_promise_pending();
    unsafe { crate::rsts_promise_retain(promise) };
    let addr = promise as usize;
    executor().spawn(async move {
        let result = tokio::task::spawn_blocking(move || {
            use argon2::password_hash::{PasswordHash, PasswordVerifier};
            let parsed =
                PasswordHash::new(&hash).map_err(|e| format!("ERR_CRYPTO_ARGON2_FAILED: {e}"))?;
            let a2 = argon2::Argon2::default();
            Ok(a2.verify_password(password.as_bytes(), &parsed).is_ok())
        })
        .await
        .unwrap();
        let p = addr as *mut promise::RstsPromise;
        match result {
            Ok(matched) => {
                let v = if matched { 1i32 } else { 0i32 };
                let b = Box::into_raw(Box::new(v)) as *mut std::ffi::c_void;
                unsafe {
                    crate::rsts_promise_fulfill(p, b, None);
                    crate::rsts_promise_free(p);
                }
            }
            Err(msg) => {
                let c = string_to_cstr(msg);
                unsafe {
                    crate::rsts_promise_reject_pending(p, c);
                    crate::rsts_promise_free(p);
                }
            }
        }
    });
    promise
}

// ─── JWT ───

#[no_mangle]
pub extern "C" fn rsts_crypto_jwt_sign(
    payload_ptr: *const c_char,
    secret_ptr: *const c_char,
) -> *mut c_char {
    let payload_str = cstr_to_string(payload_ptr).unwrap_or_default();
    let secret = cstr_to_string(secret_ptr).unwrap_or_default();
    let mut claims: serde_json::Value = match serde_json::from_str(&payload_str) {
        Ok(v) => v,
        Err(_) => return string_to_cstr(String::new()),
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if claims.get("exp").is_none() {
        claims["exp"] = serde_json::Value::Number(now.into());
    }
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
        Err(_) => string_to_cstr(String::new()),
    }
}

#[no_mangle]
pub extern "C" fn rsts_crypto_jwt_verify(
    token_ptr: *const c_char,
    secret_ptr: *const c_char,
) -> *mut c_char {
    let token = cstr_to_string(token_ptr).unwrap_or_default();
    let secret = cstr_to_string(secret_ptr).unwrap_or_default();
    let validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    let result = match jsonwebtoken::decode::<serde_json::Value>(
        &token,
        &jsonwebtoken::DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    ) {
        Ok(data) => serde_json::to_string(&data.claims).unwrap_or_default(),
        Err(_) => String::new(),
    };
    string_to_cstr(result)
}

#[no_mangle]
pub extern "C" fn rsts_crypto_jwt_decode(token_ptr: *const c_char) -> *mut c_char {
    let token = cstr_to_string(token_ptr).unwrap_or_default();
    let mut validation = jsonwebtoken::Validation::default();
    validation.validate_exp = false;
    validation.validate_aud = false;
    let result = match jsonwebtoken::decode::<serde_json::Value>(
        &token,
        &jsonwebtoken::DecodingKey::from_secret(b""),
        &validation,
    ) {
        Ok(data) => serde_json::to_string(&data.claims).unwrap_or_default(),
        Err(_) => String::new(),
    };
    string_to_cstr(result)
}

// ─── DigestStream ───

enum DigestStreamInner {
    Sha256(sha2::Sha256),
    Sha384(sha2::Sha384),
    Sha512(sha2::Sha512),
    Md5(md5::Md5),
}

pub struct DigestStream {
    inner: DigestStreamInner,
}

#[no_mangle]
pub extern "C" fn rsts_crypto_digest_create(algorithm_ptr: *const c_char) -> *mut DigestStream {
    let alg = cstr_to_string(algorithm_ptr).unwrap_or_default();
    let inner = match alg.to_lowercase().as_str() {
        "sha384" => DigestStreamInner::Sha384(sha2::Sha384::new()),
        "sha512" => DigestStreamInner::Sha512(sha2::Sha512::new()),
        "md5" => DigestStreamInner::Md5(md5::Md5::new()),
        _ => DigestStreamInner::Sha256(sha2::Sha256::new()),
    };
    Box::into_raw(Box::new(DigestStream { inner }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_update(
    stream: *mut DigestStream,
    data_ptr: *const c_char,
) {
    if stream.is_null() {
        return;
    }
    let data = cstr_to_string(data_ptr).unwrap_or_default();
    let s = &mut *stream;
    match &mut s.inner {
        DigestStreamInner::Sha256(h) => h.update(data.as_bytes()),
        DigestStreamInner::Sha384(h) => h.update(data.as_bytes()),
        DigestStreamInner::Sha512(h) => h.update(data.as_bytes()),
        DigestStreamInner::Md5(h) => h.update(data.as_bytes()),
    };
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_digest(
    stream: *mut DigestStream,
) -> *mut RstsArray {
    if stream.is_null() {
        return vec_to_array(Vec::new());
    }
    let s = &mut *stream;
    let hash = match &s.inner {
        DigestStreamInner::Sha256(h) => h.clone().finalize().to_vec(),
        DigestStreamInner::Sha384(h) => h.clone().finalize().to_vec(),
        DigestStreamInner::Sha512(h) => h.clone().finalize().to_vec(),
        DigestStreamInner::Md5(h) => h.clone().finalize().to_vec(),
    };
    vec_to_array(hash)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_reset(stream: *mut DigestStream) {
    if stream.is_null() {
        return;
    }
    let s = &mut *stream;
    match &mut s.inner {
        DigestStreamInner::Sha256(h) => *h = sha2::Sha256::new(),
        DigestStreamInner::Sha384(h) => *h = sha2::Sha384::new(),
        DigestStreamInner::Sha512(h) => *h = sha2::Sha512::new(),
        DigestStreamInner::Md5(h) => *h = md5::Md5::new(),
    };
}

#[no_mangle]
pub unsafe extern "C" fn rsts_crypto_digest_stream_free(stream: *mut DigestStream) {
    if !stream.is_null() {
        drop(Box::from_raw(stream));
    }
}
