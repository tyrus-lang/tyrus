//! Native `Set<T>` storage and C ABI operations, backed by a hash set with
//! insertion-order iteration (matching JavaScript `Set`).
//!
//! Each element is canonicalized to a byte vector before hashing: numeric and
//! other `Copy` values use their raw bytes (`kind` 0), while strings use their
//! UTF-8 content (`kind` 1) so equal strings compare equal regardless of pointer
//! identity.

use super::*;
use std::collections::HashSet;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Opaque set handle shared with generated code through a raw pointer.
pub struct RstsSet {
    members: HashSet<Vec<u8>>,
    order: Vec<Vec<u8>>,
    elem_size: usize,
    kind: i32,
}

impl RstsSet {
    /// Canonical byte key for a value pointer: string content for `kind` 1, raw
    /// bytes otherwise.
    unsafe fn key(&self, value: *const u8) -> Option<Vec<u8>> {
        if value.is_null() {
            return None;
        }
        if self.kind == 1 {
            let pointer = *(value.cast::<*const c_char>());
            text(pointer).ok().map(String::into_bytes)
        } else {
            Some(std::slice::from_raw_parts(value, self.elem_size).to_vec())
        }
    }
}

/// Allocates an empty set. `elem_size` is the native size of a value; `kind` is
/// 1 for string values (hash by content) and 0 otherwise (hash by bytes).
#[no_mangle]
pub extern "C" fn rsts_set_new(elem_size: usize, kind: i32) -> *mut RstsSet {
    Box::into_raw(Box::new(RstsSet {
        members: HashSet::new(),
        order: Vec::new(),
        elem_size,
        kind,
    }))
}

/// Inserts `value` if not already present (unique membership).
#[no_mangle]
pub unsafe extern "C" fn rsts_set_add(set: *mut RstsSet, value: *const u8) {
    let Some(set) = set.as_mut() else {
        return;
    };
    let Some(key) = set.key(value) else {
        return;
    };
    if set.members.insert(key.clone()) {
        set.order.push(key);
    }
}

/// Whether `value` is present.
#[no_mangle]
pub unsafe extern "C" fn rsts_set_has(set: *const RstsSet, value: *const u8) -> bool {
    let Some(set) = set.as_ref() else {
        return false;
    };
    match set.key(value) {
        Some(key) => set.members.contains(&key),
        None => false,
    }
}

/// Removes `value`, returning whether it was present.
#[no_mangle]
pub unsafe extern "C" fn rsts_set_delete(set: *mut RstsSet, value: *const u8) -> bool {
    let Some(set) = set.as_mut() else {
        return false;
    };
    let Some(key) = set.key(value) else {
        return false;
    };
    if set.members.remove(&key) {
        set.order.retain(|entry| entry != &key);
        true
    } else {
        false
    }
}

/// The number of elements.
#[no_mangle]
pub unsafe extern "C" fn rsts_set_size(set: *const RstsSet) -> usize {
    set.as_ref().map_or(0, |set| set.members.len())
}

/// Fills `output` with the elements in insertion order. For string sets the
/// array holds freshly allocated C strings; otherwise it holds the raw value
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn rsts_set_values(set: *const RstsSet, output: *mut RstsArray) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let empty = RstsArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    let Some(set) = set.as_ref() else {
        *output = empty;
        return;
    };
    let length = set.order.len();
    let element_size = if set.kind == 1 {
        std::mem::size_of::<*const c_char>()
    } else {
        set.elem_size
    };
    let data = if length == 0 {
        ptr::null_mut()
    } else {
        malloc(length * element_size).cast::<u8>()
    };
    if length > 0 && data.is_null() {
        *output = empty;
        return;
    }
    for (index, entry) in set.order.iter().enumerate() {
        let slot = data.add(index * element_size);
        if set.kind == 1 {
            let owned = CString::new(entry.clone()).unwrap_or_default();
            *slot.cast::<*const c_char>() = owned.into_raw();
        } else {
            std::ptr::copy_nonoverlapping(entry.as_ptr(), slot, set.elem_size);
        }
    }
    *output = RstsArray {
        data,
        length,
        capacity: length,
    };
}

/// Releases a set allocated by `rsts_set_new`.
#[no_mangle]
pub unsafe extern "C" fn rsts_set_free(set: *mut RstsSet) {
    if !set.is_null() {
        drop(Box::from_raw(set));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn add_i32(set: *mut RstsSet, value: i32) {
        rsts_set_add(set, (&value as *const i32).cast());
    }

    unsafe fn has_i32(set: *const RstsSet, value: i32) -> bool {
        rsts_set_has(set, (&value as *const i32).cast())
    }

    #[test]
    fn enforces_uniqueness_and_membership() {
        unsafe {
            let set = rsts_set_new(std::mem::size_of::<i32>(), 0);
            add_i32(set, 1);
            add_i32(set, 1);
            add_i32(set, 2);
            assert_eq!(rsts_set_size(set), 2);
            assert!(has_i32(set, 1));
            assert!(!has_i32(set, 9));
            let value = 1;
            assert!(rsts_set_delete(set, (&value as *const i32).cast()));
            assert!(!has_i32(set, 1));
            assert_eq!(rsts_set_size(set), 1);
            rsts_set_free(set);
        }
    }

    #[test]
    fn hashes_strings_by_content() {
        unsafe {
            let set = rsts_set_new(std::mem::size_of::<*const c_char>(), 1);
            let a = CString::new("alpha").unwrap();
            let a_again = CString::new("alpha").unwrap();
            let b = CString::new("beta").unwrap();
            let a_ptr = a.as_ptr();
            let a2_ptr = a_again.as_ptr();
            let b_ptr = b.as_ptr();
            rsts_set_add(set, (&a_ptr as *const *const c_char).cast());
            rsts_set_add(set, (&a2_ptr as *const *const c_char).cast());
            rsts_set_add(set, (&b_ptr as *const *const c_char).cast());
            assert_eq!(rsts_set_size(set), 2);

            let mut array = RstsArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            rsts_set_values(set, &mut array);
            assert_eq!(array.length, 2);
            let slots = array.data.cast::<*const c_char>();
            // Insertion order is preserved.
            assert_eq!(text(*slots).unwrap(), "alpha");
            assert_eq!(text(*slots.add(1)).unwrap(), "beta");
            rsts_set_free(set);
        }
    }
}
