//! Observable Bubble Sort execution for `tyrus:algorithm`.
//!
//! Each call to `step` performs one adjacent comparison and records the
//! indices, pass number, and whether that comparison swapped the values.

use std::ffi::c_void;
use std::ptr;

use crate::TyrusArray;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

pub struct TyrusBubbleSort {
    original: Vec<i32>,
    values: Vec<i32>,
    index: usize,
    end: usize,
    pass_swapped: bool,
    done: bool,
    last_left: usize,
    last_right: usize,
    last_swapped: bool,
    last_pass: usize,
    passes: usize,
    comparisons: usize,
    swaps: usize,
}

impl TyrusBubbleSort {
    fn new(values: Vec<i32>) -> Self {
        let done = values.len() < 2;
        let end = values.len().saturating_sub(1);
        Self {
            original: values.clone(),
            values,
            index: 0,
            end,
            pass_swapped: false,
            done,
            last_left: 0,
            last_right: 0,
            last_swapped: false,
            last_pass: 0,
            passes: 0,
            comparisons: 0,
            swaps: 0,
        }
    }

    fn step(&mut self) -> bool {
        if self.done {
            return false;
        }
        let left = self.index;
        let right = left + 1;
        let swapped = self.values[left] > self.values[right];
        if swapped {
            self.values.swap(left, right);
            self.pass_swapped = true;
            self.swaps += 1;
        }
        self.last_left = left;
        self.last_right = right;
        self.last_swapped = swapped;
        self.last_pass = self.passes;
        self.comparisons += 1;
        self.index += 1;
        if self.index >= self.end {
            self.passes += 1;
            if !self.pass_swapped || self.end <= 1 {
                self.done = true;
            } else {
                self.end -= 1;
                self.index = 0;
                self.pass_swapped = false;
            }
        }
        true
    }

    fn reset(&mut self) {
        *self = Self::new(self.original.clone());
    }
}

unsafe fn read_values(source: *const TyrusArray) -> Option<Vec<i32>> {
    let source = source.as_ref()?;
    if source.length == 0 {
        return Some(Vec::new());
    }
    if source.data.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts(source.data.cast::<i32>(), source.length).to_vec())
}

unsafe fn write_values(output: *mut TyrusArray, values: &[i32]) -> bool {
    let Some(output) = output.as_mut() else {
        return false;
    };
    let bytes = values.len().saturating_mul(std::mem::size_of::<i32>());
    let data = if bytes == 0 {
        ptr::null_mut()
    } else {
        malloc(bytes).cast::<i32>()
    };
    if bytes != 0 && data.is_null() {
        return false;
    }
    if !values.is_empty() {
        ptr::copy_nonoverlapping(values.as_ptr(), data, values.len());
    }
    *output = TyrusArray {
        data: data.cast(),
        length: values.len(),
        capacity: values.len(),
    };
    true
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_new(source: *const TyrusArray) -> *mut TyrusBubbleSort {
    let Some(values) = read_values(source) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(TyrusBubbleSort::new(values)))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_step(sort: *mut TyrusBubbleSort) -> bool {
    (*sort).step()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_run(
    sort: *mut TyrusBubbleSort,
    output: *mut TyrusArray,
) -> bool {
    let sort = &mut *sort;
    while sort.step() {}
    write_values(output, &sort.values)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_values(
    sort: *const TyrusBubbleSort,
    output: *mut TyrusArray,
) -> bool {
    write_values(output, &(*sort).values)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_done(sort: *const TyrusBubbleSort) -> bool {
    (*sort).done
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_left(sort: *const TyrusBubbleSort) -> usize {
    (*sort).last_left
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_right(sort: *const TyrusBubbleSort) -> usize {
    (*sort).last_right
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_swapped(sort: *const TyrusBubbleSort) -> bool {
    (*sort).last_swapped
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_pass(sort: *const TyrusBubbleSort) -> usize {
    (*sort).last_pass
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_comparisons(sort: *const TyrusBubbleSort) -> usize {
    (*sort).comparisons
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_swaps(sort: *const TyrusBubbleSort) -> usize {
    (*sort).swaps
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_reset(sort: *mut TyrusBubbleSort) {
    (*sort).reset();
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_bubble_sort_free(sort: *mut TyrusBubbleSort) {
    if !sort.is_null() {
        drop(Box::from_raw(sort));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_performs_exactly_one_comparison() {
        let mut sort = TyrusBubbleSort::new(vec![3, 1, 2]);
        assert!(sort.step());
        assert_eq!(sort.values, vec![1, 3, 2]);
        assert_eq!((sort.last_left, sort.last_right), (0, 1));
        assert!(sort.last_swapped);
        assert_eq!(sort.comparisons, 1);
        assert_eq!(sort.swaps, 1);
    }

    #[test]
    fn run_finishes_sorted_and_reset_restores_the_initial_state() {
        let mut sort = TyrusBubbleSort::new(vec![4, 1, 3, 2]);
        while sort.step() {}
        assert_eq!(sort.values, vec![1, 2, 3, 4]);
        assert!(sort.done);
        assert!(!sort.step());
        sort.reset();
        assert_eq!(sort.values, vec![4, 1, 3, 2]);
        assert_eq!(sort.comparisons, 0);
        assert_eq!(sort.swaps, 0);
        assert!(!sort.done);
    }

    #[test]
    fn empty_and_single_value_executions_start_done() {
        assert!(TyrusBubbleSort::new(Vec::new()).done);
        assert!(TyrusBubbleSort::new(vec![1]).done);
    }
}
