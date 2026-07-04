//! Native array storage and C ABI operations.

use super::*;

extern "C" {
    fn realloc(pointer: *mut c_void, size: usize) -> *mut c_void;
}

unsafe fn validate_array(array: *const RstsArray, element_size: usize) -> Result<(), ()> {
    let array = array.as_ref().ok_or(())?;
    let length = array.length;
    let byte_length = length.checked_mul(element_size).ok_or(())?;
    if byte_length > 0 && array.data.is_null() {
        return Err(());
    }
    Ok(())
}

unsafe fn ensure_array_capacity(
    array: &mut RstsArray,
    required: usize,
    element_size: usize,
) -> Result<(), ()> {
    let capacity = array.capacity;
    if required <= capacity {
        return Ok(());
    }
    let capacity = capacity.max(4).checked_mul(2).ok_or(())?.max(required);
    let bytes = capacity.checked_mul(element_size).ok_or(())?;
    let data = realloc(array.data.cast(), bytes).cast::<u8>();
    if data.is_null() {
        return Err(());
    }
    array.data = data;
    array.capacity = capacity;
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_push(
    array: *mut RstsArray,
    value: *const u8,
    element_size: usize,
) -> i64 {
    let (Some(array), Some(length)) = (array.as_mut(), array.as_ref().map(|array| array.length))
    else {
        return -1;
    };
    if value.is_null() || ensure_array_capacity(array, length + 1, element_size).is_err() {
        return -1;
    }
    std::ptr::copy_nonoverlapping(value, array.data.add(length * element_size), element_size);
    array.length += 1;
    array.length as i64
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_unshift(
    array: *mut RstsArray,
    value: *const u8,
    element_size: usize,
) -> i64 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let length = array.length;
    if value.is_null() || ensure_array_capacity(array, length + 1, element_size).is_err() {
        return -1;
    }
    std::ptr::copy(
        array.data,
        array.data.add(element_size),
        length * element_size,
    );
    std::ptr::copy_nonoverlapping(value, array.data, element_size);
    array.length += 1;
    array.length as i64
}

fn normalize_index(index: i64, length: usize) -> usize {
    if index < 0 {
        (length as i64 + index).max(0) as usize
    } else {
        (index as usize).min(length)
    }
}

unsafe fn array_values_equal(left: *const u8, right: *const u8, size: usize, kind: i32) -> bool {
    if kind == 1 {
        let left = *(left.cast::<*const c_char>());
        let right = *(right.cast::<*const c_char>());
        return !left.is_null()
            && !right.is_null()
            && CStr::from_ptr(left).to_bytes() == CStr::from_ptr(right).to_bytes();
    }
    std::slice::from_raw_parts(left, size) == std::slice::from_raw_parts(right, size)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_index_of(
    array: *const RstsArray,
    value: *const u8,
    element_size: usize,
    kind: i32,
    reverse: bool,
) -> i64 {
    let Some(array) = array.as_ref() else {
        return -1;
    };
    let length = array.length;
    if value.is_null() || validate_array(array, element_size).is_err() {
        return -1;
    }
    let indices: Box<dyn Iterator<Item = usize>> = if reverse {
        Box::new((0..length).rev())
    } else {
        Box::new(0..length)
    };
    for index in indices {
        if array_values_equal(
            array.data.add(index * element_size),
            value,
            element_size,
            kind,
        ) {
            return index as i64;
        }
    }
    -1
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_unique(
    array: *const RstsArray,
    element_size: usize,
    kind: i32,
) -> i64 {
    let Some(array) = array.as_ref() else {
        return 0;
    };
    let length = array.length;
    if validate_array(array, element_size).is_err() {
        return 0;
    }
    for left in 0..length {
        for right in left + 1..length {
            if array_values_equal(
                array.data.add(left * element_size),
                array.data.add(right * element_size),
                element_size,
                kind,
            ) {
                return 0;
            }
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_reverse(array: *mut RstsArray, element_size: usize) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let length = array.length;
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let mut temporary = vec![0_u8; element_size];
    for left in 0..length / 2 {
        let right = length - left - 1;
        let left_pointer = array.data.add(left * element_size);
        let right_pointer = array.data.add(right * element_size);
        std::ptr::copy_nonoverlapping(left_pointer, temporary.as_mut_ptr(), element_size);
        std::ptr::copy_nonoverlapping(right_pointer, left_pointer, element_size);
        std::ptr::copy_nonoverlapping(temporary.as_ptr(), right_pointer, element_size);
    }
    0
}

unsafe fn copy_array_range(
    array: *const RstsArray,
    start: i64,
    end: i64,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    let (Some(array), Some(output)) = (array.as_ref(), output.as_mut()) else {
        return -1;
    };
    let length = array.length;
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let start = normalize_index(start, length);
    let end = normalize_index(end, length).max(start);
    let count = end - start;
    let mut data: *mut u8 = std::ptr::null_mut();
    if count > 0 {
        data = realloc(std::ptr::null_mut(), count * element_size).cast();
        if data.is_null() {
            return -1;
        }
        std::ptr::copy_nonoverlapping(
            array.data.add(start * element_size),
            data,
            count * element_size,
        );
    }
    *output = RstsArray {
        data,
        length: count,
        capacity: count,
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_slice(
    array: *const RstsArray,
    start: i64,
    end: i64,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    copy_array_range(array, start, end, element_size, output)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_concat(
    left: *const RstsArray,
    right: *const RstsArray,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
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
        std::ptr::null_mut()
    } else {
        realloc(std::ptr::null_mut(), length * element_size).cast::<u8>()
    };
    if length > 0 && data.is_null() {
        return -1;
    }
    if left_length > 0 {
        std::ptr::copy_nonoverlapping(left.data, data, left_length * element_size);
    }
    if right_length > 0 {
        std::ptr::copy_nonoverlapping(
            right.data,
            data.add(left_length * element_size),
            right_length * element_size,
        );
    }
    *output = RstsArray {
        data,
        length,
        capacity: length,
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_fill(
    array: *mut RstsArray,
    value: *const u8,
    start: i64,
    end: i64,
    element_size: usize,
) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let length = array.length;
    if value.is_null() || validate_array(array, element_size).is_err() {
        return -1;
    }
    for index in normalize_index(start, length)..normalize_index(end, length) {
        std::ptr::copy_nonoverlapping(value, array.data.add(index * element_size), element_size);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_copy_within(
    array: *mut RstsArray,
    target: i64,
    start: i64,
    end: i64,
    element_size: usize,
) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let length = array.length;
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let target = normalize_index(target, length);
    let start = normalize_index(start, length);
    let count =
        (normalize_index(end, length).saturating_sub(start)).min(length.saturating_sub(target));
    if count > 0 {
        std::ptr::copy(
            array.data.add(start * element_size),
            array.data.add(target * element_size),
            count * element_size,
        );
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_with(
    array: *const RstsArray,
    index: i64,
    value: *const u8,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    let Some(array_ref) = array.as_ref() else {
        return -1;
    };
    let length = array_ref.length;
    let normalized = if index < 0 {
        (length as i64 + index) as usize
    } else {
        index as usize
    };
    if (index < 0 && length as i64 + index < 0)
        || normalized >= length
        || copy_array_range(array, 0, length as i64, element_size, output) != 0
    {
        return -1;
    }
    let Some(output) = output.as_mut() else {
        return -1;
    };
    std::ptr::copy_nonoverlapping(
        value,
        output.data.add(normalized as usize * element_size),
        element_size,
    );
    0
}

/// `array.at(index)` — a freshly allocated copy of the element at `index`
/// (negative indices count from the end), or null when out of bounds. The
/// nullable pointer matches the compiler's `T?` representation.
#[no_mangle]
pub unsafe extern "C" fn rsts_array_at(
    array: *const RstsArray,
    index: i64,
    element_size: usize,
) -> *mut u8 {
    let Some(array) = array.as_ref() else {
        return std::ptr::null_mut();
    };
    let length = array.length as i64;
    let resolved = if index < 0 { length + index } else { index };
    if resolved < 0 || resolved >= length || validate_array(array, element_size).is_err() {
        return std::ptr::null_mut();
    }
    let storage = realloc(std::ptr::null_mut(), element_size.max(1)).cast::<u8>();
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(
        array.data.add(resolved as usize * element_size),
        storage,
        element_size,
    );
    storage
}

/// `array.keys()` — a new `usize[]` holding `0..length`.
#[no_mangle]
pub unsafe extern "C" fn rsts_array_keys(array: *const RstsArray, output: *mut RstsArray) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let length = array.as_ref().map_or(0, |array| array.length);
    let element_size = std::mem::size_of::<usize>();
    let data = if length == 0 {
        std::ptr::null_mut()
    } else {
        realloc(std::ptr::null_mut(), length * element_size).cast::<u8>()
    };
    if length > 0 && !data.is_null() {
        let slots = data.cast::<usize>();
        for index in 0..length {
            *slots.add(index) = index;
        }
    }
    *output = RstsArray {
        data,
        length,
        capacity: length,
    };
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_join(
    array: *const RstsArray,
    separator: *const c_char,
) -> *mut c_char {
    let Some(array) = array.as_ref() else {
        return std::ptr::null_mut();
    };
    let length = array.length;
    let Ok(separator) = text(separator) else {
        return std::ptr::null_mut();
    };
    if validate_array(array, std::mem::size_of::<*const c_char>()).is_err() {
        return std::ptr::null_mut();
    }
    if length == 0 {
        return CString::new("").unwrap().into_raw();
    }
    let values = std::slice::from_raw_parts(array.data.cast::<*const c_char>(), length);
    let mut joined = String::new();
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            joined.push_str(&separator);
        }
        let Ok(value) = text(*value) else {
            return std::ptr::null_mut();
        };
        joined.push_str(&value);
    }
    CString::new(joined).map_or(std::ptr::null_mut(), CString::into_raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_unique_numeric_arrays() {
        let unique = vec![1_i32, 2, 3];
        let duplicate = vec![1_i32, 2, 1];
        let unique_array = RstsArray {
            data: unique.as_ptr() as *mut u8,
            length: unique.len(),
            capacity: unique.len(),
        };
        let duplicate_array = RstsArray {
            data: duplicate.as_ptr() as *mut u8,
            length: duplicate.len(),
            capacity: duplicate.len(),
        };
        unsafe {
            assert_eq!(
                rsts_array_unique(&unique_array, std::mem::size_of::<i32>(), 0),
                1
            );
            assert_eq!(
                rsts_array_unique(&duplicate_array, std::mem::size_of::<i32>(), 0),
                0
            );
        }
    }

    #[test]
    fn validates_unique_string_arrays() {
        let alpha = CString::new("alpha").unwrap();
        let beta = CString::new("beta").unwrap();
        let duplicate_alpha = CString::new("alpha").unwrap();
        let unique = vec![alpha.as_ptr(), beta.as_ptr()];
        let duplicate = vec![alpha.as_ptr(), duplicate_alpha.as_ptr()];
        let unique_array = RstsArray {
            data: unique.as_ptr() as *mut u8,
            length: unique.len(),
            capacity: unique.len(),
        };
        let duplicate_array = RstsArray {
            data: duplicate.as_ptr() as *mut u8,
            length: duplicate.len(),
            capacity: duplicate.len(),
        };
        unsafe {
            assert_eq!(
                rsts_array_unique(&unique_array, std::mem::size_of::<*const c_char>(), 1),
                1
            );
            assert_eq!(
                rsts_array_unique(&duplicate_array, std::mem::size_of::<*const c_char>(), 1),
                0
            );
        }
    }
}
