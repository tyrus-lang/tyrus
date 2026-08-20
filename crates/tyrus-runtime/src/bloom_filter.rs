//! Native Bloom filter runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! `tyrus_bloom_filter_new(k, m)` builds a filter with `k` hash functions over
//! `m` bits (both must be greater than zero); `insert` sets the `k` bit
//! positions of a key, `contains` checks them all and never reports a false
//! negative. Keys are NUL-terminated strings. The handle is heap-allocated and
//! owned by the caller, which releases it through `tyrus_bloom_filter_free`.

use std::ffi::{CStr, CString};

use crate::tyrus_panic;

fn panic_invalid(what: &str) -> ! {
    let message = CString::new(format!("tyrus runtime error: BloomFilter {what}")).unwrap();
    unsafe { tyrus_panic(message.as_ptr()) }
}

/// FNV-1a 64-bit hash of `bytes` starting from `offset`.
fn fnv1a(bytes: &[u8], offset: u64) -> u64 {
    let mut hash = offset;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x1_0000_0001_b3);
    }
    hash
}

/// Opaque bloom-filter handle shared with generated code through a raw
/// pointer.
///
/// `words` stores the `num_bits`-wide bit array (ceil(num_bits / 64) 64-bit
/// words); a key's `k` positions are derived by double hashing two FNV-1a
/// hashes (`g_i = h1 + i*h2`), so all `k` probes are cheap and independent of
/// the key length.
pub struct TyrusBloomFilter {
    k: usize,
    num_bits: usize,
    words: Vec<u64>,
}

impl TyrusBloomFilter {
    fn probes(&self, key: &[u8]) -> impl Iterator<Item = usize> {
        let k = self.k;
        let num_bits = self.num_bits;
        let h1 = fnv1a(key, 0xcbf2_9ce4_8422_2325);
        // The second hash is forced odd so the double-hashing stride never
        // degenerates to zero regardless of the key.
        let h2 = fnv1a(key, 0x9e37_79b9_7f4a_7c15) | 1;
        (0..k).map(move |i| ((h1 as u128 + i as u128 * h2 as u128) % num_bits as u128) as usize)
    }

    fn insert_bytes(&mut self, key: &[u8]) {
        for bit in self.probes(key) {
            self.words[bit / 64] |= 1 << (bit % 64);
        }
    }

    fn contains_bytes(&self, key: &[u8]) -> bool {
        self.probes(key)
            .all(|bit| self.words[bit / 64] & (1 << (bit % 64)) != 0)
    }
}

/// Builds a bloom filter with `k` hash functions over `m` bits. Returns a
/// heap-allocated handle the caller owns.
#[no_mangle]
pub unsafe extern "C" fn tyrus_bloom_filter_new(k: usize, m: usize) -> *mut TyrusBloomFilter {
    if k == 0 {
        panic_invalid("requires k > 0 hash functions");
    }
    if m == 0 {
        panic_invalid("requires m > 0 bits");
    }
    let words = vec![0u64; m.div_ceil(64)];
    Box::into_raw(Box::new(TyrusBloomFilter {
        k,
        num_bits: m,
        words,
    }))
}

/// Inserts `key` into the filter by setting its `k` bit positions.
#[no_mangle]
pub unsafe extern "C" fn tyrus_bloom_filter_insert(
    bf: *mut TyrusBloomFilter,
    key: *const std::ffi::c_char,
) {
    let bf = &mut *bf;
    if key.is_null() {
        panic_invalid("insert key is null");
    }
    let key = CStr::from_ptr(key).to_bytes();
    bf.insert_bytes(key);
}

/// Returns whether `key` may have been inserted. Never yields a false
/// negative, but may yield a false positive.
#[no_mangle]
pub unsafe extern "C" fn tyrus_bloom_filter_contains(
    bf: *const TyrusBloomFilter,
    key: *const std::ffi::c_char,
) -> bool {
    let bf = &*bf;
    if key.is_null() {
        panic_invalid("contains key is null");
    }
    let key = CStr::from_ptr(key).to_bytes();
    bf.contains_bytes(key)
}

/// Frees the bloom-filter handle and all of its allocations.
#[no_mangle]
pub unsafe extern "C" fn tyrus_bloom_filter_free(bf: *mut TyrusBloomFilter) {
    if !bf.is_null() {
        drop(Box::from_raw(bf));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_filter_reports_false() {
        let bf = TyrusBloomFilter {
            k: 4,
            num_bits: 1 << 16,
            words: vec![0; (1 << 16) / 64],
        };
        assert!(!bf.contains_bytes(b"anything"));
    }

    #[test]
    fn inserted_keys_are_always_found() {
        let bf = unsafe { tyrus_bloom_filter_new(4, 1 << 16) };
        let keys = ["apple", "app", "banana", "strawberry", "tyrus", ""];
        unsafe {
            for key in keys {
                let c = CString::new(key).unwrap();
                tyrus_bloom_filter_insert(bf, c.as_ptr());
            }
            for key in keys {
                let c = CString::new(key).unwrap();
                assert!(tyrus_bloom_filter_contains(bf, c.as_ptr()));
            }
            tyrus_bloom_filter_free(bf);
        }
    }

    #[test]
    fn absent_keys_hit_all_zero_bits() {
        // A large filter with a handful of keys leaves most positions clear,
        // so a small unrelated key must report false (hashing is
        // deterministic, so this is not probabilistic).
        let bf = unsafe { tyrus_bloom_filter_new(3, 1 << 20) };
        unsafe {
            for key in ["alpha", "beta", "gamma", "delta"] {
                let c = CString::new(key).unwrap();
                tyrus_bloom_filter_insert(bf, c.as_ptr());
            }
            for key in ["epsilon", "omega"] {
                let c = CString::new(key).unwrap();
                assert!(!tyrus_bloom_filter_contains(bf, c.as_ptr()));
            }
            tyrus_bloom_filter_free(bf);
        }
    }

    #[test]
    fn insert_is_idempotent() {
        let bf = unsafe { tyrus_bloom_filter_new(5, 512) };
        unsafe {
            let key = CString::new("repeat").unwrap();
            for _ in 0..10 {
                tyrus_bloom_filter_insert(bf, key.as_ptr());
            }
            assert!(tyrus_bloom_filter_contains(bf, key.as_ptr()));
            let other = CString::new("absent").unwrap();
            assert!(!tyrus_bloom_filter_contains(bf, other.as_ptr()));
            tyrus_bloom_filter_free(bf);
        }
    }

    #[test]
    fn probes_stay_in_bounds_for_small_filters() {
        let bf = unsafe { tyrus_bloom_filter_new(3, 1) };
        unsafe {
            let key = CString::new("tight").unwrap();
            tyrus_bloom_filter_insert(bf, key.as_ptr());
            assert!(tyrus_bloom_filter_contains(bf, key.as_ptr()));
            tyrus_bloom_filter_free(bf);
        }
    }

    #[test]
    fn empty_filter_in_word_math() {
        let bf = unsafe { tyrus_bloom_filter_new(2, 64) };
        unsafe {
            let key = CString::new("word").unwrap();
            tyrus_bloom_filter_insert(bf, key.as_ptr());
            assert!(tyrus_bloom_filter_contains(bf, key.as_ptr()));
            tyrus_bloom_filter_free(bf);
        }
    }
}
