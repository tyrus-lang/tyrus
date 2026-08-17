//! Map operations for WASM runtime.

use crate::types::{realloc, text, TyrusMap};
use std::ffi::c_char;
use std::ptr;

/// Create a new map with the given key/value sizes and key kind.
///
/// key_kind: 0=raw bytes, 1=string, 2=f32, 3=f64
#[no_mangle]
pub extern "C" fn tyrus_map_new(
    key_size: usize,
    key_kind: i32,
    value_size: usize,
) -> *mut TyrusMap {
    let map = TyrusMap {
        values: std::collections::HashMap::new(),
        order: Vec::new(),
        key_size,
        key_kind,
        value_size,
        grouped_element_size: None,
    };
    Box::into_raw(Box::new(map))
}

/// Create a new grouped map.
#[no_mangle]
pub extern "C" fn tyrus_map_new_grouped(
    key_size: usize,
    key_kind: i32,
    value_size: usize,
    element_size: usize,
) -> *mut TyrusMap {
    let map = TyrusMap {
        values: std::collections::HashMap::new(),
        order: Vec::new(),
        key_size,
        key_kind,
        value_size,
        grouped_element_size: Some(element_size),
    };
    Box::into_raw(Box::new(map))
}

/// Canonicalize a key pointer into a byte vector.
unsafe fn canonical_key(map: &TyrusMap, key: *const u8) -> Option<Vec<u8>> {
    if key.is_null() {
        return None;
    }
    if map.key_kind == 1 {
        let ptr = *(key.cast::<*const c_char>());
        text(ptr).ok().map(String::into_bytes)
    } else if map.key_kind == 2 {
        let value = *(key.cast::<f32>());
        let bits = if value == 0.0 { 0 } else { value.to_bits() };
        Some((bits as u32).to_ne_bytes().to_vec())
    } else if map.key_kind == 3 {
        let value = *(key.cast::<f64>());
        let bits = if value == 0.0 { 0 } else { value.to_bits() };
        Some(bits.to_ne_bytes().to_vec())
    } else {
        Some(std::slice::from_raw_parts(key, map.key_size).to_vec())
    }
}

/// Insert a key-value pair.
///
/// # Safety
/// `key` and `value` must be valid pointers for their respective sizes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_insert(map: *mut TyrusMap, key: *const u8, value: *const u8) {
    let Some(m) = map.as_mut() else { return };
    let Some(k) = canonical_key(m, key) else {
        return;
    };
    let val = if value.is_null() {
        vec![0u8; m.value_size]
    } else {
        std::slice::from_raw_parts(value, m.value_size).to_vec()
    };
    if !m.values.contains_key(&k) {
        m.order.push(k.clone());
    }
    m.values.insert(k, val);
}

/// Get a pointer to the value for `key`. Returns null if not found.
///
/// # Safety
/// `key` must be a valid pointer for the map's key kind.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_get(map: *const TyrusMap, key: *const u8) -> *mut u8 {
    let Some(m) = map.as_ref() else {
        return ptr::null_mut();
    };
    let Some(k) = canonical_key(m, key) else {
        return ptr::null_mut();
    };
    match m.values.get(&k) {
        Some(v) => v.as_ptr() as *mut u8,
        None => ptr::null_mut(),
    }
}

/// Returns true if the map contains `key`.
///
/// # Safety
/// `key` must be a valid pointer for the map's key kind.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_has(map: *const TyrusMap, key: *const u8) -> bool {
    let Some(m) = map.as_ref() else {
        return false;
    };
    let Some(k) = canonical_key(m, key) else {
        return false;
    };
    m.values.contains_key(&k)
}

/// Delete a key. Returns true if the key existed.
///
/// # Safety
/// `key` must be a valid pointer for the map's key kind.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_delete(map: *mut TyrusMap, key: *const u8) -> bool {
    let Some(m) = map.as_mut() else {
        return false;
    };
    let Some(k) = canonical_key(m, key) else {
        return false;
    };
    m.order.retain(|o| o != &k);
    m.values.remove(&k).is_some()
}

/// Get the number of entries.
#[no_mangle]
pub extern "C" fn tyrus_map_size(map: *const TyrusMap) -> usize {
    match unsafe { map.as_ref() } {
        Some(m) => m.values.len(),
        None => 0,
    }
}

/// Get all keys as a TyrusArray of opaque bytes.
///
/// # Safety
/// `output` must be a valid writable TyrusArray.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_keys(
    map: *const TyrusMap,
    output: *mut crate::types::TyrusArray,
) {
    let Some(m) = map.as_ref() else { return };
    let Some(_out) = output.as_mut() else { return };
    let key_size = m.key_size;
    let count = m.order.len();
    let byte_len = count * key_size;
    let data = if byte_len == 0 {
        ptr::null_mut()
    } else {
        let buf = realloc(ptr::null_mut(), byte_len).cast::<u8>();
        if buf.is_null() {
            return;
        }
        for (i, k) in m.order.iter().enumerate() {
            let dst = buf.add(i * key_size);
            let copy_len = k.len().min(key_size);
            ptr::copy_nonoverlapping(k.as_ptr(), dst, copy_len);
        }
        buf
    };
    *output = crate::types::TyrusArray {
        data,
        length: count,
        capacity: count,
    };
}

/// Get all values as a TyrusArray of opaque bytes.
///
/// # Safety
/// `output` must be a valid writable TyrusArray.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_values(
    map: *const TyrusMap,
    output: *mut crate::types::TyrusArray,
) {
    let Some(m) = map.as_ref() else { return };
    let Some(_out) = output.as_mut() else { return };
    let value_size = m.value_size;
    let count = m.order.len();
    let byte_len = count * value_size;
    let data = if byte_len == 0 {
        ptr::null_mut()
    } else {
        let buf = realloc(ptr::null_mut(), byte_len).cast::<u8>();
        if buf.is_null() {
            return;
        }
        for (i, k) in m.order.iter().enumerate() {
            if let Some(v) = m.values.get(k) {
                let dst = buf.add(i * value_size);
                let copy_len = v.len().min(value_size);
                ptr::copy_nonoverlapping(v.as_ptr(), dst, copy_len);
            }
        }
        buf
    };
    *output = crate::types::TyrusArray {
        data,
        length: count,
        capacity: count,
    };
}

/// Free the map and all its memory.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_free(map: *mut TyrusMap) {
    if !map.is_null() {
        drop(Box::from_raw(map));
    }
}

/// Push a value to a grouped map entry (array of values per key).
///
/// # Safety
/// `key` and `value` must be valid pointers for their respective sizes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_map_group_push(
    map: *mut TyrusMap,
    key: *const u8,
    value: *const u8,
) {
    let Some(m) = map.as_mut() else { return };
    let Some(k) = canonical_key(m, key) else {
        return;
    };
    let elem_size = m.grouped_element_size.unwrap_or(m.value_size);
    let val = if value.is_null() {
        vec![0u8; elem_size]
    } else {
        std::slice::from_raw_parts(value, elem_size).to_vec()
    };
    if let Some(existing) = m.values.get_mut(&k) {
        existing.extend_from_slice(&val);
    } else {
        m.order.push(k.clone());
        m.values.insert(k, val);
    }
}
