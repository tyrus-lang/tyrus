//! Array storage and C ABI operations for WASM runtime.
//!
//! Memory layout matches the native `TyrusArray` exactly.
//! Uses the C allocator (dlmalloc in WASM) for compatibility with generated code.

use crate::types::{free, realloc, text, TyrusArray};
use std::ffi::{c_char, CStr};
use std::ptr;

/// Duplicate a C string (allocates via realloc).
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
unsafe fn strdup(s: *const c_char) -> *mut c_char {
    let len = libc_strlen(s);
    let buf = realloc(ptr::null_mut(), len + 1).cast::<u8>();
    if buf.is_null() {
        return ptr::null_mut();
    }
    ptr::copy_nonoverlapping(s as *const u8, buf, len);
    buf.add(len).write(0);
    buf.cast()
}

unsafe fn libc_strlen(s: *const c_char) -> usize {
    let mut len = 0;
    while *s.add(len) != 0 {
        len += 1;
    }
    len
}

unsafe fn drop_string_elements(array: &mut TyrusArray) {
    if !array.data.is_null() {
        let strings =
            std::slice::from_raw_parts_mut(array.data.cast::<*mut c_char>(), array.length);
        for string in strings {
            if !string.is_null() {
                free((*string).cast());
            }
        }
        free(array.data.cast());
    }
    array.data = ptr::null_mut();
    array.length = 0;
    array.capacity = 0;
}

unsafe fn validate_array(array: *const TyrusArray, element_size: usize) -> Result<(), ()> {
    let a = array.as_ref().ok_or(())?;
    if element_size == 0 {
        return Err(());
    }
    if a.length > a.capacity {
        return Err(());
    }
    if a.capacity > 0 && a.data.is_null() {
        return Err(());
    }
    Ok(())
}

/// Clone a string array (deep copy of string pointers).
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_clone_strings(
    source: *const TyrusArray,
    output: *mut TyrusArray,
) -> i32 {
    let (Some(source), Some(output)) = (source.as_ref(), output.as_mut()) else {
        return -1;
    };
    *output = TyrusArray {
        data: ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    if validate_array(source, std::mem::size_of::<*mut c_char>()).is_err() {
        return -1;
    }
    if source.length == 0 {
        return 0;
    }
    let bytes = match source
        .length
        .checked_mul(std::mem::size_of::<*mut c_char>())
    {
        Some(b) => b,
        None => return -1,
    };
    let data = realloc(ptr::null_mut(), bytes).cast::<*mut c_char>();
    if data.is_null() {
        return -1;
    }
    let src = std::slice::from_raw_parts(source.data.cast::<*const c_char>(), source.length);
    for (i, s) in src.iter().enumerate() {
        let cloned = if s.is_null() {
            ptr::null_mut()
        } else {
            strdup(*s)
        };
        if !s.is_null() && cloned.is_null() {
            let init = std::slice::from_raw_parts_mut(data, i);
            for s in init {
                if !s.is_null() {
                    free((*s).cast());
                }
            }
            free(data.cast());
            return -1;
        }
        data.add(i).write(cloned);
    }
    output.data = data.cast();
    output.length = source.length;
    output.capacity = source.length;
    0
}

/// Drop string array contents (free each string + the buffer).
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_drop_string_contents(array: *mut TyrusArray) {
    if let Some(a) = array.as_mut() {
        drop_string_elements(a);
    }
}

/// Reserve capacity for `additional` more elements of `element_size` bytes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_reserve(
    array: *mut TyrusArray,
    additional: u64,
    element_size: u64,
) -> i32 {
    let additional = additional as usize;
    let element_size = element_size as usize;
    let Some(a) = array.as_mut() else {
        return -1;
    };
    if element_size == 0 {
        return -1;
    }
    let needed = match a.length.checked_add(additional) {
        Some(n) => n,
        None => return -1,
    };
    if needed <= a.capacity {
        return 0;
    }
    let new_cap = needed.max(a.capacity * 2).max(4);
    let bytes = match new_cap.checked_mul(element_size) {
        Some(b) => b,
        None => return -1,
    };
    let new_data = realloc(a.data.cast(), bytes).cast::<u8>();
    if new_data.is_null() {
        return -1;
    }
    a.data = new_data;
    a.capacity = new_cap;
    0
}

/// Push an element (raw bytes) to the end of the array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_push(
    array: *mut TyrusArray,
    element: *const u8,
    element_size: u64,
) -> i64 {
    let element_size = element_size as usize;
    let Some(_a) = array.as_mut() else {
        return -1;
    };
    if element_size == 0 || element.is_null() {
        return -1;
    }
    if tyrus_array_reserve(array, 1, element_size as u64) != 0 {
        return -1;
    }
    let a = &mut *array;
    ptr::copy_nonoverlapping(element, a.data.add(a.length * element_size), element_size);
    a.length += 1;
    0
}

/// Push a string element to the end of a string array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_push_owned_string(
    array: *mut TyrusArray,
    element: *mut c_char,
) -> i64 {
    tyrus_array_push(
        array,
        element.cast(),
        std::mem::size_of::<*mut c_char>() as u64,
    )
}

/// Pop the last element. Returns a pointer to a freshly allocated copy.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_pop(array: *mut TyrusArray, element_size: u64) -> *mut u8 {
    let element_size = element_size as usize;
    let Some(a) = array.as_mut() else {
        return ptr::null_mut();
    };
    if a.length == 0 || element_size == 0 || validate_array(array, element_size).is_err() {
        return ptr::null_mut();
    }
    a.length -= 1;
    let offset = a.length * element_size;
    let storage = realloc(ptr::null_mut(), element_size.max(1)).cast::<u8>();
    if !storage.is_null() {
        ptr::copy_nonoverlapping(a.data.add(offset), storage, element_size);
    }
    storage
}

/// Shift: remove the first element and return a copy.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_shift(array: *mut TyrusArray, element_size: u64) -> *mut u8 {
    let element_size = element_size as usize;
    let Some(a) = array.as_mut() else {
        return ptr::null_mut();
    };
    if a.length == 0 || element_size == 0 || validate_array(array, element_size).is_err() {
        return ptr::null_mut();
    }
    let storage = realloc(ptr::null_mut(), element_size.max(1)).cast::<u8>();
    if storage.is_null() {
        return ptr::null_mut();
    }
    ptr::copy_nonoverlapping(a.data, storage, element_size);
    let remaining = (a.length - 1) * element_size;
    ptr::copy(a.data.add(element_size), a.data, remaining);
    a.length -= 1;
    storage
}

/// Return a pointer to the element at `index` (negative indexes from end).
/// Returns null if out of bounds. Does NOT allocate — points into the array buffer.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_at(
    array: *const TyrusArray,
    index: i64,
    element_size: u64,
) -> *mut u8 {
    let element_size = element_size as usize;
    let Some(a) = array.as_ref() else {
        return ptr::null_mut();
    };
    let length = a.length as i64;
    let resolved = if index < 0 { length + index } else { index };
    if resolved < 0 || resolved >= length || validate_array(array, element_size).is_err() {
        return ptr::null_mut();
    }
    // Return a freshly allocated copy (matching native behavior).
    let storage = realloc(ptr::null_mut(), element_size.max(1)).cast::<u8>();
    if storage.is_null() {
        return ptr::null_mut();
    }
    ptr::copy_nonoverlapping(
        a.data.add(resolved as usize * element_size),
        storage,
        element_size,
    );
    storage
}

/// Return the index of the first element matching `element`, or -1.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_index_of(
    array: *const TyrusArray,
    element: *const u8,
    element_size: u64,
    _element_kind: i32,
    _last: bool,
) -> i64 {
    let element_size = element_size as usize;
    let Some(a) = array.as_ref() else {
        return -1;
    };
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    for i in 0..a.length {
        let offset = i * element_size;
        if std::slice::from_raw_parts(a.data.add(offset), element_size)
            == std::slice::from_raw_parts(element, element_size)
        {
            return i as i64;
        }
    }
    -1
}

/// Count elements equal to `element`.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_count_equal(
    array: *const TyrusArray,
    element: *const u8,
    element_size: u64,
    _element_kind: i32,
) -> i64 {
    let element_size = element_size as usize;
    let Some(a) = array.as_ref() else {
        return 0;
    };
    if validate_array(array, element_size).is_err() {
        return 0;
    }
    let mut count = 0i64;
    for i in 0..a.length {
        let offset = i * element_size;
        if std::slice::from_raw_parts(a.data.add(offset), element_size)
            == std::slice::from_raw_parts(element, element_size)
        {
            count += 1;
        }
    }
    count
}

/// Reverse the array in-place.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_reverse(array: *mut TyrusArray, element_size: u64) -> i32 {
    let element_size = element_size as usize;
    let Some(a) = array.as_mut() else {
        return -1;
    };
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let mut tmp = vec![0u8; element_size];
    let mut left = 0;
    let mut right = a.length.saturating_sub(1);
    while left < right {
        let l_off = left * element_size;
        let r_off = right * element_size;
        ptr::copy_nonoverlapping(a.data.add(l_off), tmp.as_mut_ptr(), element_size);
        ptr::copy_nonoverlapping(a.data.add(r_off), a.data.add(l_off), element_size);
        ptr::copy_nonoverlapping(tmp.as_ptr(), a.data.add(r_off), element_size);
        left += 1;
        right -= 1;
    }
    0
}

/// Fill the array with `count` copies of `element`.
///
/// # Safety
/// `element_size` must match the array's element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_fill(
    array: *mut TyrusArray,
    count: u64,
    element: *const u8,
    element_size: u64,
) -> i32 {
    let count = count as usize;
    let element_size = element_size as usize;
    let Some(_a) = array.as_mut() else {
        return -1;
    };
    if element_size == 0 || element.is_null() {
        return -1;
    }
    if tyrus_array_reserve(array, count as u64, element_size as u64) != 0 {
        return -1;
    }
    let a = &mut *array;
    for _i in 0..count {
        ptr::copy_nonoverlapping(element, a.data.add(a.length * element_size), element_size);
        a.length += 1;
    }
    0
}

/// Fill a string array with `count` copies of `element`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_fill_owned_string(
    array: *mut TyrusArray,
    count: u64,
    element: *mut c_char,
) -> i32 {
    tyrus_array_fill(
        array,
        count,
        element.cast(),
        std::mem::size_of::<*mut c_char>() as u64,
    )
}

/// Get the number of elements in the array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_length(array: *const TyrusArray) -> usize {
    match array.as_ref() {
        Some(a) => a.length,
        None => 0,
    }
}

/// Get the capacity of the array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_capacity(array: *const TyrusArray) -> usize {
    match array.as_ref() {
        Some(a) => a.capacity,
        None => 0,
    }
}

/// Join string array elements with a separator.
///
/// # Safety
/// `separator` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_join(
    array: *const TyrusArray,
    separator: *const c_char,
) -> *mut c_char {
    let Some(a) = array.as_ref() else {
        return ptr::null_mut();
    };
    let sep = text(separator).unwrap_or_default();
    let elem_size = std::mem::size_of::<*mut c_char>();
    if validate_array(array, elem_size).is_err() {
        return ptr::null_mut();
    }
    let strs = std::slice::from_raw_parts(a.data.cast::<*const c_char>(), a.length);
    let mut result = String::new();
    for (i, s) in strs.iter().enumerate() {
        if i > 0 {
            result.push_str(&sep);
        }
        if !s.is_null() {
            if let Ok(t) = CStr::from_ptr(*s).to_str() {
                result.push_str(t);
            }
        }
    }
    crate::types::alloc_c_string(&result)
}

/// Concatenate two arrays of non-string elements.
///
/// # Safety
/// Both array pointers must be valid or null. `element_size` must match the
/// actual element size.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_concat(
    left: *const TyrusArray,
    right: *const TyrusArray,
    element_size: u64,
    output: *mut TyrusArray,
) -> i32 {
    let element_size = element_size as usize;
    let (Some(left), Some(right), Some(output)) = (left.as_ref(), right.as_ref(), output.as_mut())
    else {
        return -1;
    };
    let (left_length, right_length) = (left.length, right.length);
    if validate_array(left, element_size).is_err() || validate_array(right, element_size).is_err() {
        return -1;
    }
    let length = left_length + right_length;
    let data = if length == 0 {
        ptr::null_mut()
    } else {
        realloc(ptr::null_mut(), length * element_size).cast::<u8>()
    };
    if length > 0 && data.is_null() {
        return -1;
    }
    if left_length > 0 {
        ptr::copy_nonoverlapping(left.data, data, left_length * element_size);
    }
    if right_length > 0 {
        ptr::copy_nonoverlapping(
            right.data,
            data.add(left_length * element_size),
            right_length * element_size,
        );
    }
    *output = TyrusArray {
        data,
        length,
        capacity: length,
    };
    0
}

/// Concatenate two `string[]` arrays (deep copy of owned string pointers).
///
/// # Safety
/// Both array pointers must be valid or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_array_concat_owned_strings(
    left: *const TyrusArray,
    right: *const TyrusArray,
    output: *mut TyrusArray,
) -> i32 {
    let (Some(left), Some(right)) = (left.as_ref(), right.as_ref()) else {
        return -1;
    };
    let elem_size = std::mem::size_of::<*mut c_char>();
    if validate_array(left, elem_size).is_err() || validate_array(right, elem_size).is_err() {
        return -1;
    }
    let length = left.length + right.length;
    let data = if length == 0 {
        ptr::null_mut()
    } else {
        realloc(ptr::null_mut(), length * elem_size).cast::<*mut c_char>()
    };
    if length > 0 && data.is_null() {
        return -1;
    }
    let out_slice = std::slice::from_raw_parts_mut(data, length);
    let mut written = 0;
    for source in [left, right] {
        let strs = std::slice::from_raw_parts(source.data.cast::<*const c_char>(), source.length);
        for s in strs {
            if s.is_null() {
                out_slice[written] = ptr::null_mut();
            } else {
                let len = libc_strlen(*s);
                let buf = realloc(ptr::null_mut(), len + 1).cast::<u8>();
                if buf.is_null() {
                    out_slice[written] = ptr::null_mut();
                } else {
                    ptr::copy_nonoverlapping(*s as *const u8, buf, len);
                    buf.add(len).write(0);
                    out_slice[written] = buf.cast();
                }
            }
            written += 1;
        }
    }
    *output = TyrusArray {
        data: data.cast(),
        length,
        capacity: length,
    };
    0
}
