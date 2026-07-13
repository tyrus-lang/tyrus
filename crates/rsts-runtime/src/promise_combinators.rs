//! Callback-driven Promise combinators. They never block or poll in a loop.

use crate::promise::{
    promise_error_string, rejected_aggregate, rsts_promise_take_payload, RstsPromise,
    RstsPromiseDrop, RSTS_PROMISE_FULFILLED, RSTS_PROMISE_PENDING,
};
use crate::{
    rsts_promise_free, rsts_promise_fulfill, rsts_promise_on_settle,
    rsts_promise_propagate_failure, rsts_promise_retain, rsts_promise_state,
};
use std::ffi::{c_void, CString};
use std::ptr;
use std::sync::{Arc, Mutex};

unsafe extern "C" {
    fn free(value: *mut c_void);
    fn malloc(size: usize) -> *mut c_void;
}

const MAX_COMBINATOR_INPUTS: usize = 1_000_000;

#[repr(C)]
pub struct RstsOwnedPromisePayload {
    pub value: *mut c_void,
    pub drop_value: RstsPromiseDrop,
}

unsafe impl Send for RstsOwnedPromisePayload {}

#[repr(C)]
pub struct RstsPromisePayloadList {
    pub items: *mut RstsOwnedPromisePayload,
    pub len: usize,
}

#[repr(C)]
pub struct RstsSettledPromisePayload {
    pub state: i32,
    pub value: *mut c_void,
    pub drop_value: RstsPromiseDrop,
    pub error: *mut std::ffi::c_char,
}

#[repr(C)]
pub struct RstsSettledPromiseList {
    pub items: *mut RstsSettledPromisePayload,
    pub len: usize,
}

#[repr(C)]
struct RstsArray {
    data: *mut c_void,
    len: usize,
    capacity: usize,
}

struct TypedAllContext {
    element_size: usize,
    drop_array: RstsPromiseDrop,
}

struct TypedAllSettledContext {
    element_size: usize,
    result_size: usize,
    payload_offset: usize,
    fulfilled_value_offset: usize,
    rejected_reason_offset: usize,
    drop_array: RstsPromiseDrop,
}

unsafe extern "C" fn drop_typed_all_context(context: *mut c_void) {
    drop(Box::from_raw(context.cast::<TypedAllContext>()));
}

unsafe extern "C" fn drop_typed_all_settled_context(context: *mut c_void) {
    drop(Box::from_raw(context.cast::<TypedAllSettledContext>()));
}

unsafe extern "C" fn materialize_typed_all(
    value: *mut c_void,
    context: *mut c_void,
) -> *mut RstsPromise {
    let list = &mut *value.cast::<RstsPromisePayloadList>();
    let context = &*context.cast::<TypedAllContext>();
    let Some(byte_len) = list.len.checked_mul(context.element_size) else {
        return crate::rsts_promise_reject(c"Promise.all result is too large".as_ptr());
    };
    let data = if byte_len == 0 {
        ptr::null_mut()
    } else {
        malloc(byte_len)
    };
    if byte_len != 0 && data.is_null() {
        return crate::rsts_promise_reject(c"Promise.all could not allocate its result".as_ptr());
    }
    for index in 0..list.len {
        let item = &mut *list.items.add(index);
        if item.value.is_null() {
            free(data);
            return crate::rsts_promise_reject(c"Promise.all received an empty payload".as_ptr());
        }
        ptr::copy_nonoverlapping(
            item.value.cast::<u8>(),
            data.cast::<u8>().add(index * context.element_size),
            context.element_size,
        );
        free(item.value);
        item.value = ptr::null_mut();
        item.drop_value = None;
    }
    let array = Box::new(RstsArray {
        data,
        len: list.len,
        capacity: list.len,
    });
    crate::rsts_promise_resolve(Box::into_raw(array).cast(), context.drop_array)
}

unsafe extern "C" fn materialize_typed_all_settled(
    value: *mut c_void,
    context: *mut c_void,
) -> *mut RstsPromise {
    let list = &mut *value.cast::<RstsSettledPromiseList>();
    let context = &*context.cast::<TypedAllSettledContext>();
    let Some(byte_len) = list.len.checked_mul(context.result_size) else {
        return crate::rsts_promise_reject(c"Promise.allSettled result is too large".as_ptr());
    };
    let data = if byte_len == 0 {
        ptr::null_mut()
    } else {
        malloc(byte_len)
    };
    if byte_len != 0 && data.is_null() {
        return crate::rsts_promise_reject(
            c"Promise.allSettled could not allocate its result".as_ptr(),
        );
    }
    if byte_len != 0 {
        ptr::write_bytes(data, 0, byte_len);
    }
    for index in 0..list.len {
        let item = &mut *list.items.add(index);
        let target = data.cast::<u8>().add(index * context.result_size);
        if item.state == RSTS_PROMISE_FULFILLED {
            *target = 0;
            *target
                .add(context.payload_offset)
                .cast::<*const std::ffi::c_char>() = c"fulfilled".as_ptr();
            if !item.value.is_null() {
                ptr::copy_nonoverlapping(
                    item.value.cast::<u8>(),
                    target.add(context.fulfilled_value_offset),
                    context.element_size,
                );
                free(item.value);
                item.value = ptr::null_mut();
                item.drop_value = None;
            }
        } else {
            *target = 1;
            *target
                .add(context.payload_offset)
                .cast::<*const std::ffi::c_char>() = c"rejected".as_ptr();
            *target
                .add(context.rejected_reason_offset)
                .cast::<*mut std::ffi::c_char>() = item.error;
            item.error = ptr::null_mut();
        }
    }
    let array = Box::new(RstsArray {
        data,
        len: list.len,
        capacity: list.len,
    });
    crate::rsts_promise_resolve(Box::into_raw(array).cast(), context.drop_array)
}

unsafe extern "C" fn drop_settled_list(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let list = Box::from_raw(value.cast::<RstsSettledPromiseList>());
    if list.len == 0 {
        return;
    }
    let items = Vec::from_raw_parts(list.items, list.len, list.len);
    for item in items {
        if !item.value.is_null() {
            if let Some(drop_value) = item.drop_value {
                drop_value(item.value);
            }
        }
        if !item.error.is_null() {
            drop(CString::from_raw(item.error));
        }
    }
}

unsafe extern "C" fn drop_payload_list(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let list = Box::from_raw(value.cast::<RstsPromisePayloadList>());
    if list.len == 0 {
        return;
    }
    let items = Vec::from_raw_parts(list.items, list.len, list.len);
    for payload in items {
        if !payload.value.is_null() {
            if let Some(drop_value) = payload.drop_value {
                drop_value(payload.value);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Mode {
    All,
    Race,
    Any,
    AllSettled,
}

struct CombinatorData {
    remaining: usize,
    finished: bool,
    errors: Vec<Option<String>>,
}

struct CombinatorState {
    mode: Mode,
    inputs: Vec<*mut RstsPromise>,
    output: *mut RstsPromise,
    data: Mutex<CombinatorData>,
}

unsafe impl Send for CombinatorState {}
unsafe impl Sync for CombinatorState {}

impl Drop for CombinatorState {
    fn drop(&mut self) {
        unsafe {
            for input in &self.inputs {
                rsts_promise_free(*input);
            }
            rsts_promise_free(self.output);
        }
    }
}

struct WaitContext {
    state: Arc<CombinatorState>,
    index: usize,
}

unsafe extern "C" fn combinator_wake(context: *mut c_void) {
    let context = Box::from_raw(context.cast::<WaitContext>());
    settle_input(&context.state, context.index);
}

unsafe fn fulfill_with_payload(output: *mut RstsPromise, input: *mut RstsPromise) {
    let (value, drop_value) = rsts_promise_take_payload(input);
    rsts_promise_fulfill(output, value, drop_value);
}

unsafe fn settle_input(state: &Arc<CombinatorState>, index: usize) {
    let input = state.inputs[index];
    let input_state = rsts_promise_state(input);
    if input_state == RSTS_PROMISE_PENDING {
        return;
    }
    let mut data = state.data.lock().unwrap_or_else(|error| error.into_inner());
    if data.remaining == 0 {
        return;
    }
    data.remaining -= 1;
    match state.mode {
        Mode::Race if !data.finished => {
            data.finished = true;
            if input_state == RSTS_PROMISE_FULFILLED {
                fulfill_with_payload(state.output, input);
            } else {
                rsts_promise_propagate_failure(input, state.output);
            }
        }
        Mode::All if input_state != RSTS_PROMISE_FULFILLED && !data.finished => {
            data.finished = true;
            rsts_promise_propagate_failure(input, state.output);
        }
        Mode::Any if input_state == RSTS_PROMISE_FULFILLED && !data.finished => {
            data.finished = true;
            fulfill_with_payload(state.output, input);
        }
        Mode::Any if input_state != RSTS_PROMISE_FULFILLED => {
            data.errors[index] = Some(promise_error_string(input));
        }
        _ => {}
    }
    if data.remaining != 0 || data.finished {
        return;
    }
    data.finished = true;
    match state.mode {
        Mode::All => {
            let mut payloads = Vec::new();
            if payloads.try_reserve_exact(state.inputs.len()).is_err() {
                let message = c"Promise.all could not allocate its result";
                crate::rsts_promise_reject_pending(state.output, message.as_ptr());
                return;
            }
            for input in &state.inputs {
                let (value, drop_value) = rsts_promise_take_payload(*input);
                payloads.push(RstsOwnedPromisePayload { value, drop_value });
            }
            let mut payloads = payloads.into_boxed_slice();
            let list = Box::new(RstsPromisePayloadList {
                items: payloads.as_mut_ptr(),
                len: payloads.len(),
            });
            std::mem::forget(payloads);
            rsts_promise_fulfill(
                state.output,
                Box::into_raw(list).cast(),
                Some(drop_payload_list),
            );
        }
        Mode::Any => {
            let errors = data
                .errors
                .iter_mut()
                .map(|error| {
                    error
                        .take()
                        .unwrap_or_else(|| "Promise cancelled".to_string())
                })
                .collect();
            let aggregate = rejected_aggregate(errors);
            rsts_promise_propagate_failure(aggregate, state.output);
            rsts_promise_free(aggregate);
        }
        Mode::AllSettled => {
            let mut entries = Vec::new();
            if entries.try_reserve_exact(state.inputs.len()).is_err() {
                crate::rsts_promise_reject_pending(
                    state.output,
                    c"Promise.allSettled could not allocate its result".as_ptr(),
                );
                return;
            }
            for input in &state.inputs {
                let input_state = rsts_promise_state(*input);
                let (value, drop_value, error) = if input_state == RSTS_PROMISE_FULFILLED {
                    let (value, drop_value) = rsts_promise_take_payload(*input);
                    (value, drop_value, ptr::null_mut())
                } else {
                    let error = CString::new(promise_error_string(*input))
                        .unwrap_or_else(|_| CString::new("Promise rejected").unwrap())
                        .into_raw();
                    (ptr::null_mut(), None, error)
                };
                entries.push(RstsSettledPromisePayload {
                    state: input_state,
                    value,
                    drop_value,
                    error,
                });
            }
            let mut entries = entries.into_boxed_slice();
            let list = Box::new(RstsSettledPromiseList {
                items: entries.as_mut_ptr(),
                len: entries.len(),
            });
            std::mem::forget(entries);
            rsts_promise_fulfill(
                state.output,
                Box::into_raw(list).cast(),
                Some(drop_settled_list),
            );
        }
        Mode::Race => unreachable!(),
    }
}

unsafe fn combinator(inputs: *const *mut RstsPromise, len: usize, mode: Mode) -> *mut RstsPromise {
    if len > MAX_COMBINATOR_INPUTS
        || len
            .checked_mul(std::mem::size_of::<*mut RstsPromise>())
            .is_none()
    {
        return crate::rsts_promise_reject(c"Promise combinator input is too large".as_ptr());
    }
    if len == 0 {
        return match mode {
            Mode::All => {
                let list = Box::new(RstsPromisePayloadList {
                    items: ptr::null_mut(),
                    len: 0,
                });
                crate::rsts_promise_resolve(Box::into_raw(list).cast(), Some(drop_payload_list))
            }
            Mode::AllSettled => {
                let list = Box::new(RstsSettledPromiseList {
                    items: ptr::null_mut(),
                    len: 0,
                });
                crate::rsts_promise_resolve(Box::into_raw(list).cast(), Some(drop_settled_list))
            }
            Mode::Any => rejected_aggregate(Vec::new()),
            Mode::Race => crate::rsts_promise_pending(),
        };
    }
    if inputs.is_null() {
        return crate::rsts_promise_reject(c"Promise combinator received null inputs".as_ptr());
    }
    let inputs = std::slice::from_raw_parts(inputs, len).to_vec();
    let output = crate::rsts_promise_pending();
    rsts_promise_retain(output);
    for input in &inputs {
        rsts_promise_retain(*input);
    }
    let state = Arc::new(CombinatorState {
        mode,
        inputs,
        output,
        data: Mutex::new(CombinatorData {
            remaining: len,
            finished: false,
            errors: vec![None; len],
        }),
    });
    for index in 0..len {
        let context = Box::new(WaitContext {
            state: state.clone(),
            index,
        });
        rsts_promise_on_settle(
            state.inputs[index],
            Some(combinator_wake),
            Box::into_raw(context).cast(),
        );
    }
    drop(state);
    output
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_all(
    inputs: *const *mut RstsPromise,
    len: usize,
) -> *mut RstsPromise {
    combinator(inputs, len, Mode::All)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_race(
    inputs: *const *mut RstsPromise,
    len: usize,
) -> *mut RstsPromise {
    combinator(inputs, len, Mode::Race)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_any(
    inputs: *const *mut RstsPromise,
    len: usize,
) -> *mut RstsPromise {
    combinator(inputs, len, Mode::Any)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_all_settled(
    inputs: *const *mut RstsPromise,
    len: usize,
) -> *mut RstsPromise {
    combinator(inputs, len, Mode::AllSettled)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_all_typed(
    inputs: *const *mut RstsPromise,
    len: usize,
    element_size: usize,
    drop_array: RstsPromiseDrop,
) -> *mut RstsPromise {
    if element_size == 0 {
        return crate::rsts_promise_reject(c"Promise.all requires a sized payload".as_ptr());
    }
    let raw = rsts_promise_all(inputs, len);
    let context = Box::new(TypedAllContext {
        element_size,
        drop_array,
    });
    let output = crate::promise_chains::rsts_promise_then(
        raw,
        Some(materialize_typed_all),
        Box::into_raw(context).cast(),
        Some(drop_typed_all_context),
    );
    rsts_promise_free(raw);
    output
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_all_settled_typed(
    inputs: *const *mut RstsPromise,
    len: usize,
    element_size: usize,
    result_size: usize,
    payload_offset: usize,
    fulfilled_value_offset: usize,
    rejected_reason_offset: usize,
    drop_array: RstsPromiseDrop,
) -> *mut RstsPromise {
    if element_size == 0 || result_size == 0 {
        return crate::rsts_promise_reject(c"Promise.allSettled requires sized payloads".as_ptr());
    }
    let raw = rsts_promise_all_settled(inputs, len);
    let context = Box::new(TypedAllSettledContext {
        element_size,
        result_size,
        payload_offset,
        fulfilled_value_offset,
        rejected_reason_offset,
        drop_array,
    });
    let output = crate::promise_chains::rsts_promise_then(
        raw,
        Some(materialize_typed_all_settled),
        Box::into_raw(context).cast(),
        Some(drop_typed_all_settled_context),
    );
    rsts_promise_free(raw);
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        rsts_promise_error_message, rsts_promise_pending, rsts_promise_reject_pending,
        rsts_promise_resolve, rsts_promise_state, RSTS_PROMISE_REJECTED,
    };
    use std::ffi::CStr;

    unsafe extern "C" fn drop_i32(value: *mut c_void) {
        drop(Box::from_raw(value.cast::<i32>()));
    }

    fn resolved(value: i32) -> *mut RstsPromise {
        rsts_promise_resolve(Box::into_raw(Box::new(value)).cast(), Some(drop_i32))
    }

    unsafe extern "C" fn drop_test_array(value: *mut c_void) {
        let array = Box::from_raw(value.cast::<RstsArray>());
        free(array.data);
    }

    #[test]
    fn typed_combinators_materialize_language_array_layouts() {
        unsafe {
            let inputs = [resolved(20), resolved(22)];
            let output = rsts_promise_all_typed(
                inputs.as_ptr(),
                inputs.len(),
                std::mem::size_of::<i32>(),
                Some(drop_test_array),
            );
            assert_eq!(crate::rsts_async_block_on(output), 0);
            let (payload, drop_payload) = rsts_promise_take_payload(output);
            let array = &*payload.cast::<RstsArray>();
            assert_eq!(array.len, 2);
            assert_eq!(
                std::slice::from_raw_parts(array.data.cast::<i32>(), 2),
                &[20, 22]
            );
            drop_payload.unwrap()(payload);
            rsts_promise_free(output);
            for input in inputs {
                rsts_promise_free(input);
            }

            let settled_inputs = [
                resolved(42),
                crate::rsts_promise_reject(c"expected".as_ptr()),
            ];
            let settled = rsts_promise_all_settled_typed(
                settled_inputs.as_ptr(),
                settled_inputs.len(),
                std::mem::size_of::<i32>(),
                24,
                8,
                16,
                16,
                Some(drop_test_array),
            );
            assert_eq!(crate::rsts_async_block_on(settled), 0);
            let (payload, _) = rsts_promise_take_payload(settled);
            let array = Box::from_raw(payload.cast::<RstsArray>());
            let first = array.data.cast::<u8>();
            let second = first.add(24);
            assert_eq!(*first, 0);
            assert_eq!(*first.add(16).cast::<i32>(), 42);
            assert_eq!(*second, 1);
            let reason = *second.add(16).cast::<*mut std::ffi::c_char>();
            assert_eq!(CStr::from_ptr(reason).to_str().unwrap(), "expected");
            drop(CString::from_raw(reason));
            free(array.data);
            rsts_promise_free(settled);
            for input in settled_inputs {
                rsts_promise_free(input);
            }
        }
    }

    #[test]
    fn all_preserves_input_order_and_transfers_owned_payloads() {
        unsafe {
            let inputs = [resolved(2), resolved(1), resolved(3)];
            let output = rsts_promise_all(inputs.as_ptr(), inputs.len());
            assert_eq!(rsts_promise_state(output), RSTS_PROMISE_FULFILLED);
            let (payload, drop_payload) = rsts_promise_take_payload(output);
            let list = &*payload.cast::<RstsPromisePayloadList>();
            let items = std::slice::from_raw_parts(list.items, list.len);
            let values = items
                .iter()
                .map(|item| *item.value.cast::<i32>())
                .collect::<Vec<_>>();
            assert_eq!(values, vec![2, 1, 3]);
            drop_payload.unwrap()(payload);
            for input in inputs {
                rsts_promise_free(input);
            }
            rsts_promise_free(output);
        }
    }

    #[test]
    fn race_uses_the_first_observed_settlement_and_retains_losers() {
        unsafe {
            let first = rsts_promise_pending();
            let second = rsts_promise_pending();
            let inputs = [first, second];
            let output = rsts_promise_race(inputs.as_ptr(), inputs.len());
            rsts_promise_fulfill(
                second,
                Box::into_raw(Box::new(9_i32)).cast(),
                Some(drop_i32),
            );
            assert_eq!(rsts_promise_state(output), RSTS_PROMISE_FULFILLED);
            let value = crate::rsts_promise_take_value(output);
            assert_eq!(*value.cast::<i32>(), 9);
            drop(Box::from_raw(value.cast::<i32>()));
            rsts_promise_free(output);
            rsts_promise_fulfill(first, Box::into_raw(Box::new(1_i32)).cast(), Some(drop_i32));
            rsts_promise_free(first);
            rsts_promise_free(second);
        }
    }

    #[test]
    fn any_aggregate_error_preserves_rejection_order() {
        unsafe {
            let first = rsts_promise_pending();
            let second = rsts_promise_pending();
            let inputs = [first, second];
            let output = rsts_promise_any(inputs.as_ptr(), inputs.len());
            rsts_promise_reject_pending(second, c"second".as_ptr());
            rsts_promise_reject_pending(first, c"first".as_ptr());
            assert_eq!(rsts_promise_state(output), RSTS_PROMISE_REJECTED);
            assert_eq!(
                CStr::from_ptr(rsts_promise_error_message(output))
                    .to_str()
                    .unwrap(),
                "All promises were rejected"
            );
            assert_eq!(crate::rsts_promise_aggregate_error_count(output), 2);
            assert_eq!(
                CStr::from_ptr(crate::rsts_promise_aggregate_error_at(output, 0))
                    .to_str()
                    .unwrap(),
                "first"
            );
            assert_eq!(
                CStr::from_ptr(crate::rsts_promise_aggregate_error_at(output, 1))
                    .to_str()
                    .unwrap(),
                "second"
            );
            rsts_promise_free(output);
            rsts_promise_free(first);
            rsts_promise_free(second);
        }
    }

    #[test]
    fn all_settled_preserves_input_order_and_each_outcome() {
        unsafe {
            let fulfilled = resolved(7);
            let rejected = rsts_promise_pending();
            rsts_promise_reject_pending(rejected, c"nope".as_ptr());
            let inputs = [fulfilled, rejected];
            let output = rsts_promise_all_settled(inputs.as_ptr(), inputs.len());
            assert_eq!(rsts_promise_state(output), RSTS_PROMISE_FULFILLED);
            let (payload, drop_payload) = rsts_promise_take_payload(output);
            let list = &*payload.cast::<RstsSettledPromiseList>();
            let entries = std::slice::from_raw_parts(list.items, list.len);
            assert_eq!(entries[0].state, RSTS_PROMISE_FULFILLED);
            assert_eq!(*entries[0].value.cast::<i32>(), 7);
            assert_eq!(entries[1].state, RSTS_PROMISE_REJECTED);
            assert_eq!(CStr::from_ptr(entries[1].error).to_str().unwrap(), "nope");
            drop_payload.unwrap()(payload);
            rsts_promise_free(output);
            rsts_promise_free(fulfilled);
            rsts_promise_free(rejected);
        }
    }

    #[test]
    fn empty_inputs_have_stable_semantics() {
        unsafe {
            let all = rsts_promise_all(ptr::null(), 0);
            let any = rsts_promise_any(ptr::null(), 0);
            let race = rsts_promise_race(ptr::null(), 0);
            let settled = rsts_promise_all_settled(ptr::null(), 0);
            assert_eq!(rsts_promise_state(all), RSTS_PROMISE_FULFILLED);
            assert_eq!(rsts_promise_state(any), RSTS_PROMISE_REJECTED);
            assert_eq!(rsts_promise_state(race), RSTS_PROMISE_PENDING);
            assert_eq!(rsts_promise_state(settled), RSTS_PROMISE_FULFILLED);
            rsts_promise_free(all);
            rsts_promise_free(any);
            rsts_promise_free(race);
            rsts_promise_free(settled);
        }
    }

    #[test]
    fn oversized_input_is_rejected_before_pointer_access_or_allocation() {
        unsafe {
            let output = rsts_promise_all(ptr::null(), MAX_COMBINATOR_INPUTS + 1);
            assert_eq!(rsts_promise_state(output), RSTS_PROMISE_REJECTED);
            assert_eq!(
                CStr::from_ptr(rsts_promise_error_message(output))
                    .to_str()
                    .unwrap(),
                "Promise combinator input is too large"
            );
            rsts_promise_free(output);
        }
    }
}
