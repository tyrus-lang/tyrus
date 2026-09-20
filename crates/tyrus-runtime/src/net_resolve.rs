//! Asynchronous system name resolution for `tyrus:net`.

use crate::abi::TyrusArray;
use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use std::ffi::{c_char, CStr};
use std::net::{IpAddr, ToSocketAddrs};
use tyrus_string::TyrusString;

unsafe fn timeout_duration(timeout_ms: *const u64) -> Option<std::time::Duration> {
    timeout_ms
        .as_ref()
        .map(|value| std::time::Duration::from_millis(*value))
}

/// The stable code and the message a rejection carries for `code`; a code
/// without its own entry is the generic `ERR_NET`.
fn rejection_text(code: &'static str) -> (&'static str, &'static str) {
    match code {
        "ERR_NET_INVALID_HOST" => ("ERR_NET_INVALID_HOST", "the host name is invalid"),
        "ERR_NET_INVALID_ADDRESS" => ("ERR_NET_INVALID_ADDRESS", "the network address is invalid"),
        "ERR_NET_RESOLVE" => ("ERR_NET_RESOLVE", "the host could not be resolved"),
        "ERR_NET_REVERSE_LOOKUP" => ("ERR_NET_REVERSE_LOOKUP", "reverse name lookup failed"),
        "ERR_NET_TIMEOUT" => ("ERR_NET_TIMEOUT", "name resolution timed out"),
        "ERR_NET_UNSUPPORTED" => ("ERR_NET_UNSUPPORTED", "reverse lookup is unavailable"),
        "ERR_NET_ALLOCATION_FAILED" => (
            "ERR_NET_ALLOCATION_FAILED",
            "network memory allocation failed",
        ),
        _ => ("ERR_NET", "the network operation failed"),
    }
}

fn promise_rejection(promise: *mut TyrusPromise, code: &'static str) {
    let (code, message) = rejection_text(code);
    unsafe {
        crate::tyrus_promise_reject_pending_structured(
            promise,
            TyrusString::literal(code),
            TyrusString::literal(message),
        )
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
    let mut strings = Vec::<TyrusString>::with_capacity(values.len());
    for value in values {
        let string = alloc_string(&value);
        if string.is_null() {
            for previous in strings {
                let previous = previous;
                previous.release();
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
    host: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Ok(host) = (if host.is_null() {
        Err(())
    } else {
        Ok(host.as_str().to_owned())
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
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Ok(address) = (if address.is_null() {
        Err(())
    } else {
        Ok(address.as_str().to_owned())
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

    #[test]
    fn every_code_this_file_rejects_with_has_its_own_message() {
        // A code missing from `rejection_text` rejects as the generic
        // `ERR_NET`, and the program never learns what failed.
        let source = include_str!("net_resolve.rs");
        let mut unmapped = Vec::new();
        for (index, _) in source.match_indices("\"ERR_NET_") {
            let rest = &source[index + 1..];
            let Some(end) = rest.find('"') else {
                continue;
            };
            let code = &rest[..end];
            if code.ends_with('_')
                || !code
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
            {
                continue;
            }
            // `include_str!` hands back a `&'static str`, and a slice of one is
            // still `'static`, so the `&'static str` this asks for is already in
            // hand. Boxing and leaking a copy to get it left one allocation per
            // code behind, which LeakSanitizer reports as a leak because it is one.
            if super::rejection_text(code).0 != code {
                unmapped.push(code);
            }
        }
        assert!(
            unmapped.is_empty(),
            "codes without their own message: {unmapped:?}"
        );
    }

    use tyrus_string::TyrusString;

    #[test]
    fn resolves_localhost_without_blocking_the_calling_thread() {
        let host = TyrusString::literal("localhost");
        let promise = unsafe { tyrus_net_resolve(host.borrow(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(promise) };
        let payload = unsafe { tyrus_promise_await(promise) };
        assert!(!payload.is_null());
        unsafe { tyrus_promise_free(promise) };
    }

    #[test]
    fn rejects_invalid_reverse_lookup_addresses() {
        let address = TyrusString::literal("not-an-ip");
        let promise =
            unsafe { super::tyrus_net_reverse_lookup(address.borrow(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(promise) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(promise) },
            crate::TYRUS_PROMISE_REJECTED
        );
        let message = unsafe { crate::tyrus_promise_error_code(promise) };
        let message = unsafe { message.as_str() };
        assert_eq!(message, "ERR_NET_INVALID_ADDRESS");
        unsafe { crate::tyrus_promise_free(promise) };
    }
}
