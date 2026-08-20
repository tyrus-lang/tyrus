//! Every API the playground sandbox cannot provide.
//!
//! These carry the *native* signature — that is the whole point. Codegen
//! declares each runtime function once and calls it on both targets, so a
//! stub that disagrees is not a stub at all: `wasm-ld` replaces it with one
//! that traps, and the program dies on `unreachable` instead of reaching the
//! graceful path below. `tests/abi_parity.rs` is what keeps them honest.
//!
//! See [`crate::sandbox`] for how the failure is reported.

#![allow(
    unused_variables,
    reason = "a stub takes the native parameters and uses none of them"
)]

use crate::abi::*;
use crate::handles::*;
use crate::panic::tyrus_panic;
use crate::sandbox::{unavailable, FS_ERROR, OS_ERROR};
use std::ffi::{c_char, c_void};

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_async_block_on(promise: *mut TyrusPromise) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `blockOn` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_free(task: *mut TyrusAsyncTask) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `taskFree` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_new(
    poll: TyrusAsyncPoll,
    drop_frame: TyrusAsyncDropFrame,
    frame: *mut c_void,
    result: *mut TyrusPromise,
) -> *mut TyrusAsyncTask {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `taskNew` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_retain(task: *mut TyrusAsyncTask) -> *mut TyrusAsyncTask {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `taskRetain` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_schedule(task: *mut TyrusAsyncTask) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `taskSchedule` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_console_stderr_color_enabled() -> bool {
    // The sandbox has no console; "no" is the honest answer, not an error.
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_encode_utf8(str_ptr: *const c_char, output: *mut TyrusArray) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `encodeUtf8` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_random_bytes(length: u32, output: *mut TyrusArray) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `randRandomBytes` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_crypto_rand_random_int(min: i64, max: i64) -> i64 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `randRandomInt` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_timing_safe_equal(
    a_ptr: *const u8,
    a_len: usize,
    b_ptr: *const u8,
    b_len: usize,
) -> bool {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `timingSafeEqual` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_aggregate_error(
    aggregate: *mut TyrusAsyncAggregateError,
) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `asyncAggregateError` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_bool(name: *const c_char) -> bool {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `getBool` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_f64(name: *const c_char) -> f64 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `getF64` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_i64(name: *const c_char) -> i64 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `getI64` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_u64(name: *const c_char) -> u64 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `getU64` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_env_require(
    name: *const c_char,
    type_code: u32,
    message: *const c_char,
) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `require` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_figlet(text: *const c_char, font: *const c_char) -> *mut c_char {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `figlet` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_fs_take_error(out: *mut FsErrorTaken) {
    if out.is_null() {
        return;
    }
    FS_ERROR.take_into(
        std::ptr::addr_of_mut!((*out).code),
        std::ptr::addr_of_mut!((*out).message),
    );
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_own_response_body(body: *const c_char) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `ownResponseBody` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_clear_cookie(
    response: *mut HttpResponse,
    name: *const c_char,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `replyClearCookie` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_error(
    response: *mut HttpResponse,
    status: i32,
    error: *const c_char,
    message: *const c_char,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `replyError` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookie(
    response: *mut HttpResponse,
    name: *const c_char,
    value: *const c_char,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `replySetCookie` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_all(
    router: *mut HttpRouter,
    path: *const c_char,
    handler: Option<HttpHandler>,
    body_limit: i64,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `all` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_cors(
    router: *mut HttpRouter,
    options: *const CorsOptions,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `cors` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_fallback(
    router: *mut HttpRouter,
    handler: Option<HttpHandler>,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `fallback` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_free(router: *mut HttpRouter) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `free` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_listen(router: *mut HttpRouter, port: i32) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `listen` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_http_router_new() -> *mut HttpRouter {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `new` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_set_validation_error(
    response: *mut HttpResponse,
    status: i32,
    message: *const c_char,
) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `setValidationError` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_ping(
    address: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `ping` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_resolve(
    host: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `resolve` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_reverse_lookup(
    address: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `reverseLookup` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_net_supports_icmp() -> bool {
    // The sandbox has no net; "no" is the honest answer, not an error.
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_traceroute(
    address: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `traceroute` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_accessible_color_contrast(
    fg: *const ColorFfi,
    bg: *const ColorFfi,
) -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "accessibleColorContrast");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_allow_sleep() -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "allowSleep");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_arch() -> i32 {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "arch");
    0
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clipboard_write(text: *const c_char) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "clipboardWrite");
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpu_temp(unit: *const c_char) -> *mut c_char {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "cpuTemp");
    std::ptr::null_mut()
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpus(out_array: *mut TyrusArray) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "cpus");
    if let Some(out) = out_array.as_mut() {
        out.data = std::ptr::null_mut();
        out.length = 0;
        out.capacity = 0;
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_has_capability(capability: i32) -> bool {
    // The sandbox has no os; "no" is the honest answer, not an error.
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_is_dark_mode() -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "isDarkMode");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_is_screen_locked() -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "isScreenLocked");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_is_session_locked() -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "isSessionLocked");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_load_avg(out_array: *mut TyrusArray) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "loadAvg");
    if let Some(out) = out_array.as_mut() {
        out.data = std::ptr::null_mut();
        out.length = 0;
        out.capacity = 0;
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_network_interfaces(out_array: *mut TyrusArray) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "networkInterfaces");
    if let Some(out) = out_array.as_mut() {
        out.data = std::ptr::null_mut();
        out.length = 0;
        out.capacity = 0;
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_notify(
    title: *const c_char,
    body: *const c_char,
    options: *const NotifyOptionsFfi,
) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "notify");
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_open_url(url: *const c_char) -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "openUrl");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_platform() -> i32 {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "platform");
    0
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_prevent_sleep() -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "preventSleep");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_os_request_attention(critical: bool) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "requestAttention");
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_reveal_in_folder(path: *const c_char) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "revealInFolder");
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_system_fonts(out_array: *mut TyrusArray) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "systemFonts");
    if let Some(out) = out_array.as_mut() {
        out.data = std::ptr::null_mut();
        out.length = 0;
        out.capacity = 0;
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_take_error(out: *mut OsErrorTaken) {
    if out.is_null() {
        return;
    }
    OS_ERROR.take_into(
        std::ptr::addr_of_mut!((*out).code),
        std::ptr::addr_of_mut!((*out).message),
    );
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_trash(path: *const c_char) -> bool {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "trash");
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_user_info(out: *mut UserInfo) {
    unavailable!(OS_ERROR, "ERR_OS_UNAVAILABLE", "userInfo");
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_argv(out_array: *mut TyrusArray) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `argv` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_cpu_usage(out: *mut CpuUsage) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `cpuUsage` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_memory_usage(out: *mut MemoryUsage) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `memoryUsage` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_process_pid() -> u32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `pid` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_process_ppid() -> u32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `ppid` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_process_uptime() -> u64 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `uptime` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_at(
    promise: *const TyrusPromise,
    index: usize,
) -> *const c_char {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `aggregateErrorAt` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_count(
    promise: *const TyrusPromise,
) -> usize {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `aggregateErrorCount` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_clone_aggregate_error(
    promise: *const TyrusPromise,
) -> *mut TyrusAsyncAggregateError {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `cloneAggregateError` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_error_code(promise: *const TyrusPromise) -> *const c_char {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `errorCode` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_error_message(
    promise: *const TyrusPromise,
) -> *const c_char {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `errorMessage` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_free(promise: *mut TyrusPromise) {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `free` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_fulfill(
    promise: *mut TyrusPromise,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `fulfill` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_fulfill_owned(
    promise: *mut TyrusPromise,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `fulfillOwned` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_promise_pending() -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `pending` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_propagate_failure(
    source: *const TyrusPromise,
    target: *mut TyrusPromise,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `propagateFailure` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject(message: *const c_char) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `reject` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject_pending(
    promise: *mut TyrusPromise,
    message: *const c_char,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `rejectPending` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_promise_resolve(
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `resolve` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_promise_resolve_void() -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `resolveVoid` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_retain(promise: *mut TyrusPromise) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `retain` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_state(promise: *const TyrusPromise) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `state` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_take_value(promise: *mut TyrusPromise) -> *mut c_void {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `takeValue` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_value_ptr(promise: *const TyrusPromise) -> *mut c_void {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `valuePtr` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_stdout_is_terminal() -> bool {
    // The sandbox has no stdout; "no" is the honest answer, not an error.
    false
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_style(
    open: *const c_char,
    text: *const c_char,
    close: *const c_char,
) -> *mut c_char {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `style` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub unsafe extern "C" fn tyrus_tasks_cancel(
    promise: *mut TyrusPromise,
    reason: *const std::ffi::c_char,
) -> i32 {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `cancel` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}

/// Unavailable in the sandbox — see the module docs.
#[no_mangle]
pub extern "C" fn tyrus_tasks_sleep(milliseconds: u64) -> *mut TyrusPromise {
    // SAFETY: the message is a static C string literal.
    unsafe {
        tyrus_panic(
            c"tyrus runtime error: `sleep` is not available in the playground sandbox, which runs your program in the browser with no operating system, filesystem or network access"
                .as_ptr(),
        )
    }
}
