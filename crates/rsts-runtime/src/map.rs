//! Native dynamic map (`Record<string, T>`) storage and C ABI operations.
//!
//! Values are stored as opaque byte blobs of a fixed size chosen by the caller
//! (the code generator passes the LLVM size of the value type). Keys are UTF-8
//! strings. Reads return a freshly allocated copy of the value, matching the
//! nullable-pointer representation the compiler uses for `T?`.

use super::*;
use std::collections::HashMap;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Opaque map handle shared with generated code through a raw pointer.
pub struct RstsMap {
    entries: HashMap<String, Box<[u8]>>,
    value_size: usize,
}

/// Allocates an empty map whose values occupy `value_size` bytes each.
#[no_mangle]
pub extern "C" fn rsts_map_new(value_size: usize) -> *mut RstsMap {
    Box::into_raw(Box::new(RstsMap {
        entries: HashMap::new(),
        value_size,
    }))
}

/// Inserts (or overwrites) `key -> value`, copying `value_size` bytes.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_insert(map: *mut RstsMap, key: *const c_char, value: *const u8) {
    let (Some(map), Ok(key)) = (map.as_mut(), text(key)) else {
        return;
    };
    if value.is_null() {
        return;
    }
    let bytes = std::slice::from_raw_parts(value, map.value_size).to_vec();
    map.entries.insert(key, bytes.into_boxed_slice());
}

/// Returns a freshly allocated copy of the value stored at `key`, or null when
/// the key is absent. The layout matches the compiler's `T?` representation.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_get(map: *const RstsMap, key: *const c_char) -> *mut u8 {
    let (Some(map), Ok(key)) = (map.as_ref(), text(key)) else {
        return ptr::null_mut();
    };
    let Some(bytes) = map.entries.get(&key) else {
        return ptr::null_mut();
    };
    let size = map.value_size.max(1);
    let storage = malloc(size).cast::<u8>();
    if storage.is_null() {
        return ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), storage, map.value_size);
    storage
}

/// Whether `key` is present.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_has(map: *const RstsMap, key: *const c_char) -> bool {
    let (Some(map), Ok(key)) = (map.as_ref(), text(key)) else {
        return false;
    };
    map.entries.contains_key(&key)
}

/// Removes `key`, returning whether it was present.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_delete(map: *mut RstsMap, key: *const c_char) -> bool {
    let (Some(map), Ok(key)) = (map.as_mut(), text(key)) else {
        return false;
    };
    map.entries.remove(&key).is_some()
}

/// The number of entries.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_size(map: *const RstsMap) -> usize {
    map.as_ref().map_or(0, |map| map.entries.len())
}

/// Fills `output` with a newly allocated string array of the map's keys.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_keys(map: *const RstsMap, output: *mut RstsArray) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let Some(map) = map.as_ref() else {
        *output = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    };
    let length = map.entries.len();
    let element_size = std::mem::size_of::<*const c_char>();
    let data = if length == 0 {
        ptr::null_mut()
    } else {
        malloc(length * element_size).cast::<u8>()
    };
    if length > 0 && data.is_null() {
        *output = RstsArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    let slots = data.cast::<*const c_char>();
    for (index, key) in map.entries.keys().enumerate() {
        let owned = CString::new(key.as_str()).unwrap_or_default();
        *slots.add(index) = owned.into_raw();
    }
    *output = RstsArray {
        data,
        length,
        capacity: length,
    };
}

/// Releases a map allocated by `rsts_map_new`.
#[no_mangle]
pub unsafe extern "C" fn rsts_map_free(map: *mut RstsMap) {
    if !map.is_null() {
        drop(Box::from_raw(map));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn insert_i32(map: *mut RstsMap, key: &str, value: i32) {
        let key = CString::new(key).unwrap();
        rsts_map_insert(map, key.as_ptr(), (&value as *const i32).cast());
    }

    #[test]
    fn inserts_reads_and_reports_presence() {
        unsafe {
            let map = rsts_map_new(std::mem::size_of::<i32>());
            insert_i32(map, "a", 1);
            insert_i32(map, "b", 2);
            assert_eq!(rsts_map_size(map), 2);

            let present = CString::new("a").unwrap();
            let value = rsts_map_get(map, present.as_ptr());
            assert!(!value.is_null());
            assert_eq!(*value.cast::<i32>(), 1);

            let absent = CString::new("z").unwrap();
            assert!(rsts_map_get(map, absent.as_ptr()).is_null());
            assert!(rsts_map_has(map, present.as_ptr()));
            assert!(!rsts_map_has(map, absent.as_ptr()));

            rsts_map_free(map);
        }
    }

    #[test]
    fn overwrites_and_deletes() {
        unsafe {
            let map = rsts_map_new(std::mem::size_of::<i32>());
            insert_i32(map, "a", 1);
            insert_i32(map, "a", 9);
            let key = CString::new("a").unwrap();
            assert_eq!(*rsts_map_get(map, key.as_ptr()).cast::<i32>(), 9);
            assert_eq!(rsts_map_size(map), 1);
            assert!(rsts_map_delete(map, key.as_ptr()));
            assert!(!rsts_map_delete(map, key.as_ptr()));
            assert_eq!(rsts_map_size(map), 0);
            rsts_map_free(map);
        }
    }

    #[test]
    fn collects_keys() {
        unsafe {
            let map = rsts_map_new(std::mem::size_of::<i32>());
            insert_i32(map, "a", 1);
            insert_i32(map, "b", 2);
            let mut array = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            rsts_map_keys(map, &mut array);
            assert_eq!(array.length, 2);
            let slots = array.data.cast::<*const c_char>();
            let mut keys: Vec<String> = (0..array.length)
                .map(|index| text(*slots.add(index)).unwrap())
                .collect();
            keys.sort();
            assert_eq!(keys, vec!["a".to_string(), "b".to_string()]);
            rsts_map_free(map);
        }
    }
}
