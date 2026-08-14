//! Native search and selection algorithms exposed by `tyrus:algorithm`.

use crate::TyrusArray;
unsafe fn read_i32(source: *const TyrusArray) -> Option<Vec<i32>> {
    let source = source.as_ref()?;
    if source.length == 0 {
        return Some(Vec::new());
    }
    if source.data.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts(source.data.cast::<i32>(), source.length).to_vec())
}

fn quickselect(values: &mut [i32], k: usize) -> Option<i32> {
    if k >= values.len() {
        return None;
    }
    let (mut left, mut right) = (0, values.len() - 1);
    loop {
        let pivot = values[(left + right) / 2];
        let (mut i, mut j) = (left, right);
        while i <= j {
            while values[i] < pivot {
                i += 1;
            }
            while values[j] > pivot {
                if j == 0 {
                    break;
                }
                j -= 1;
            }
            if i <= j {
                values.swap(i, j);
                i += 1;
                if j == 0 {
                    break;
                }
                j -= 1;
            }
        }
        if k <= j {
            right = j;
        } else if k >= i {
            left = i;
        } else {
            return Some(values[k]);
        }
    }
}

fn binary_search(values: &[i32], target: i32) -> Option<usize> {
    let (mut low, mut high) = (0, values.len());
    while low < high {
        let middle = low + (high - low) / 2;
        match values[middle].cmp(&target) {
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
            std::cmp::Ordering::Equal => return Some(middle),
        }
    }
    None
}

fn interpolation_search(values: &[i32], target: i32) -> Option<usize> {
    if values.is_empty() {
        return None;
    }
    let (mut low, mut high) = (0usize, values.len() - 1);
    while low <= high && target >= values[low] && target <= values[high] {
        if values[low] == values[high] {
            return (values[low] == target).then_some(low);
        }
        let span = (values[high] as i64 - values[low] as i64) as u64;
        let offset = (target as i64 - values[low] as i64) as u64;
        let position = low + (offset.saturating_mul((high - low) as u64) / span) as usize;
        match values[position].cmp(&target) {
            std::cmp::Ordering::Less => low = position + 1,
            std::cmp::Ordering::Greater => {
                if position == 0 {
                    break;
                }
                high = position - 1;
            }
            std::cmp::Ordering::Equal => return Some(position),
        }
    }
    None
}

fn exponential_search(values: &[i32], target: i32) -> Option<usize> {
    if values.is_empty() {
        return None;
    }
    if values[0] == target {
        return Some(0);
    }
    let mut bound = 1usize;
    while bound < values.len() && values[bound] < target {
        bound = bound.saturating_mul(2);
    }
    let low = bound / 2;
    let high = bound.saturating_add(1).min(values.len());
    binary_search(&values[low..high], target).map(|index| low + index)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_quickselect(
    source: *const TyrusArray,
    k: usize,
    output: *mut i32,
) -> i32 {
    let Some(mut values) = read_i32(source) else {
        return 0;
    };
    let Some(value) = quickselect(&mut values, k) else {
        return 0;
    };
    if output.is_null() {
        return 0;
    }
    output.write(value);
    1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_binary_search(
    source: *const TyrusArray,
    target: i32,
    output: *mut usize,
) -> i32 {
    let Some(values) = read_i32(source) else {
        return 0;
    };
    let Some(value) = binary_search(&values, target) else {
        return 0;
    };
    if output.is_null() {
        return 0;
    }
    output.write(value);
    1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_interpolation_search(
    source: *const TyrusArray,
    target: i32,
    output: *mut usize,
) -> i32 {
    let Some(values) = read_i32(source) else {
        return 0;
    };
    let Some(value) = interpolation_search(&values, target) else {
        return 0;
    };
    if output.is_null() {
        return 0;
    }
    output.write(value);
    1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_algorithm_exponential_search(
    source: *const TyrusArray,
    target: i32,
    output: *mut usize,
) -> i32 {
    let Some(values) = read_i32(source) else {
        return 0;
    };
    let Some(value) = exponential_search(&values, target) else {
        return 0;
    };
    if output.is_null() {
        return 0;
    }
    output.write(value);
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_and_selection_cover_found_missing_and_bounds() {
        let mut values = [7, 1, 4, 9, 2];
        assert_eq!(quickselect(&mut values, 2), Some(4));
        let sorted = [1, 2, 4, 7, 9];
        assert_eq!(binary_search(&sorted, 4), Some(2));
        assert_eq!(binary_search(&sorted, 5), None);
        assert_eq!(interpolation_search(&sorted, 7), Some(3));
        assert_eq!(interpolation_search(&sorted, 6), None);
        assert_eq!(exponential_search(&sorted, 9), Some(4));
        assert_eq!(exponential_search(&sorted, 0), None);
    }
}
