//! Asynchronous system name resolution for `tyrus:net`.

use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use crate::types::TyrusArray;
use std::ffi::{c_char, CStr};
use std::net::{IpAddr, ToSocketAddrs};

unsafe fn timeout_duration(timeout_ms: *const u64) -> Option<std::time::Duration> {
    timeout_ms
        .as_ref()
        .map(|value| std::time::Duration::from_millis(*value))
}

fn promise_rejection(promise: *mut TyrusPromise, code: &'static str) {
    let (code, message) = match code {
        "ERR_NET_INVALID_HOST" => (c"ERR_NET_INVALID_HOST", c"the host name is invalid"),
        "ERR_NET_INVALID_ADDRESS" => (
            c"ERR_NET_INVALID_ADDRESS",
            c"the network address is invalid",
        ),
        "ERR_NET_RESOLVE" => (c"ERR_NET_RESOLVE", c"the host could not be resolved"),
        "ERR_NET_REVERSE_LOOKUP" => (c"ERR_NET_REVERSE_LOOKUP", c"reverse name lookup failed"),
        "ERR_NET_TIMEOUT" => (c"ERR_NET_TIMEOUT", c"name resolution timed out"),
        "ERR_NET_UNSUPPORTED" => (c"ERR_NET_UNSUPPORTED", c"reverse lookup is unavailable"),
        "ERR_NET_ALLOCATION_FAILED" => (
            c"ERR_NET_ALLOCATION_FAILED",
            c"network memory allocation failed",
        ),
        _ => (c"ERR_NET", c"the network operation failed"),
    };
    unsafe {
        crate::tyrus_promise_reject_pending_structured(promise, code.as_ptr(), message.as_ptr())
    };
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

#[cfg(unix)]
fn reverse_ip(address: &str) -> Result<String, &'static str> {
    use std::mem::size_of;

    let address = address
        .parse::<IpAddr>()
        .map_err(|_| "ERR_NET_INVALID_ADDRESS")?;
    let mut host = [0 as c_char; 1025];
    let (socket, length) = match address {
        IpAddr::V4(address) => {
            let socket = libc::sockaddr_in {
                sin_family: libc::AF_INET as _,
                sin_port: 0,
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(address.octets()),
                },
                sin_zero: [0; 8],
            };
            let length = size_of::<libc::sockaddr_in>() as libc::socklen_t;
            (socket, length)
        }
        IpAddr::V6(address) => {
            let socket = libc::sockaddr_in6 {
                sin6_family: libc::AF_INET6 as _,
                sin6_port: 0,
                sin6_flowinfo: 0,
                sin6_addr: libc::in6_addr {
                    s6_addr: address.octets(),
                },
                sin6_scope_id: 0,
            };
            let mut output = String::new();
            let result = unsafe {
                libc::getnameinfo(
                    (&socket as *const libc::sockaddr_in6).cast(),
                    size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                    host.as_mut_ptr(),
                    host.len() as libc::socklen_t,
                    std::ptr::null_mut(),
                    0,
                    libc::NI_NAMEREQD,
                )
            };
            if result != 0 {
                return Err("ERR_NET_REVERSE_LOOKUP");
            }
            let name = unsafe { CStr::from_ptr(host.as_ptr()) }
                .to_str()
                .map_err(|_| "ERR_NET_REVERSE_LOOKUP")?;
            output.push_str(name);
            return Ok(output);
        }
    };
    let result = unsafe {
        libc::getnameinfo(
            (&socket as *const libc::sockaddr_in).cast(),
            length,
            host.as_mut_ptr(),
            host.len() as libc::socklen_t,
            std::ptr::null_mut(),
            0,
            libc::NI_NAMEREQD,
        )
    };
    if result != 0 {
        return Err("ERR_NET_REVERSE_LOOKUP");
    }
    unsafe { CStr::from_ptr(host.as_ptr()) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| "ERR_NET_REVERSE_LOOKUP")
}

#[cfg(not(unix))]
fn reverse_ip(_address: &str) -> Result<String, &'static str> {
    Err("ERR_NET_UNSUPPORTED")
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
pub unsafe extern "C" fn tyrus_net_resolve(
    host: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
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
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let address = promise as usize;
    executor().spawn(async move {
        let lookup = tokio::task::spawn_blocking(move || resolve_host(&host));
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, lookup).await {
                Ok(result) => result,
                Err(_) => {
                    reject_and_free(address, "ERR_NET_TIMEOUT").await;
                    return;
                }
            }
        } else {
            lookup.await
        };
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

async fn reject_and_free(address: usize, code: &'static str) {
    let promise = address as *mut TyrusPromise;
    promise_rejection(promise, code);
    unsafe { crate::tyrus_promise_free(promise) };
}

/// Performs a reverse lookup through the platform name service without
/// blocking the async executor.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_reverse_lookup(
    address: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Ok(address) = (if address.is_null() {
        Err(())
    } else {
        CStr::from_ptr(address)
            .to_str()
            .map(str::to_owned)
            .map_err(|_| ())
    }) else {
        crate::tyrus_promise_retain(promise);
        let address = promise as usize;
        executor().spawn(async move {
            let promise = address as *mut TyrusPromise;
            promise_rejection(promise, "ERR_NET_INVALID_ADDRESS");
            crate::tyrus_promise_free(promise);
        });
        return promise;
    };
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let lookup = tokio::task::spawn_blocking(move || reverse_ip(&address));
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, lookup).await {
                Ok(result) => result,
                Err(_) => {
                    reject_and_free(promise_address, "ERR_NET_TIMEOUT").await;
                    return;
                }
            }
        } else {
            lookup.await
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(Ok(name)) => unsafe {
                let value = alloc_string(&name);
                let slot = Box::into_raw(Box::new(value));
                crate::tyrus_promise_fulfill_owned(
                    promise,
                    slot.cast(),
                    Some(crate::async_payload::tyrus_drop_async_string),
                );
            },
            Ok(Err(code)) => promise_rejection(promise, code),
            Err(_) => promise_rejection(promise, "ERR_NET_REVERSE_LOOKUP"),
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
        let promise = unsafe { tyrus_net_resolve(host.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(promise) };
        let payload = unsafe { tyrus_promise_await(promise) };
        assert!(!payload.is_null());
        unsafe { tyrus_promise_free(promise) };
    }

    #[test]
    fn rejects_invalid_reverse_lookup_addresses() {
        let address = CString::new("not-an-ip").unwrap();
        let promise =
            unsafe { super::tyrus_net_reverse_lookup(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(promise) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(promise) },
            crate::TYRUS_PROMISE_REJECTED
        );
        let message = unsafe { crate::tyrus_promise_error_code(promise) };
        let message = unsafe { std::ffi::CStr::from_ptr(message) };
        assert_eq!(message.to_str().unwrap(), "ERR_NET_INVALID_ADDRESS");
        unsafe { crate::tyrus_promise_free(promise) };
    }
}
