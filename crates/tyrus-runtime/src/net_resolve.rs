//! Asynchronous system name resolution for `tyrus:net`.

use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use crate::types::TyrusArray;
use std::ffi::{c_char, CStr};
use std::net::ToSocketAddrs;

fn promise_rejection(promise: *mut TyrusPromise, code: &'static str) {
    let message = alloc_string(code);
    unsafe { crate::tyrus_promise_reject_pending(promise, message) };
}

fn resolve_host(host: &str) -> Result<Vec<String>, &'static str> {
    let mut addresses = Vec::new();
    let resolved = (host, 0).to_socket_addrs().map_err(|_| "ERR_NET_RESOLVE")?;
    for address in resolved {
        let text = address.ip().to_string();
        if !addresses.contains(&text) {
            addresses.push(text);
        }
    }
    if addresses.is_empty() {
        return Err("ERR_NET_RESOLVE");
    }
    Ok(addresses)
}

unsafe fn fulfill_string_array(promise: *mut TyrusPromise, values: Vec<String>) {
    let mut strings = Vec::<*mut c_char>::with_capacity(values.len());
    for value in values {
        let string = alloc_string(&value);
        if string.is_null() {
            for previous in strings {
                libc::free(previous.cast());
            }
            promise_rejection(promise, "ERR_NET_ALLOCATION_FAILED");
            return;
        }
        strings.push(string);
    }
    let array = Box::new(TyrusArray {
        data: strings.as_mut_ptr().cast(),
        length: strings.len(),
        capacity: strings.capacity(),
    });
    std::mem::forget(strings);
    crate::tyrus_promise_fulfill_owned(
        promise,
        Box::into_raw(array).cast(),
        Some(crate::async_payload::tyrus_drop_async_string_array),
    );
}

/// Resolves a host through the operating system resolver without blocking the
/// async executor. The promise fulfills with unique textual IPv4/IPv6 results.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_resolve(host: *const c_char) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Ok(host) = (if host.is_null() {
        Err(())
    } else {
        CStr::from_ptr(host)
            .to_str()
            .map(str::to_owned)
            .map_err(|_| ())
    }) else {
        crate::tyrus_promise_retain(promise);
        let address = promise as usize;
        executor().spawn(async move {
            let promise = address as *mut TyrusPromise;
            promise_rejection(promise, "ERR_NET_INVALID_HOST");
            crate::tyrus_promise_free(promise);
        });
        return promise;
    };
    crate::tyrus_promise_retain(promise);
    let address = promise as usize;
    executor().spawn(async move {
        let result = tokio::task::spawn_blocking(move || resolve_host(&host)).await;
        let promise = address as *mut TyrusPromise;
        match result {
            Ok(Ok(values)) => fulfill_string_array(promise, values),
            Ok(Err(code)) => promise_rejection(promise, code),
            Err(_) => promise_rejection(promise, "ERR_NET_RESOLVE"),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

#[cfg(test)]
mod tests {
    use super::tyrus_net_resolve;
    use crate::promise::{tyrus_promise_await, tyrus_promise_free};
    use std::ffi::CString;

    #[test]
    fn resolves_localhost_without_blocking_the_calling_thread() {
        let host = CString::new("localhost").unwrap();
        let promise = unsafe { tyrus_net_resolve(host.as_ptr()) };
        unsafe { crate::wait_until_settled(promise) };
        let payload = unsafe { tyrus_promise_await(promise) };
        assert!(!payload.is_null());
        unsafe { tyrus_promise_free(promise) };
    }
}
