//! Async UDP sockets and capability-gated network probes.

use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use crate::types::TyrusArray;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::net::UdpSocket;
use tokio::sync::{watch, Mutex};

const MAX_UDP_DATAGRAM_BYTES: usize = 65_507;

pub struct UdpSocketHandle {
    socket: Arc<Mutex<UdpSocket>>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

#[repr(C)]
pub struct TyrusUdpPacket {
    pub data: TyrusArray,
    pub address: *mut c_char,
}

fn reject(promise: *mut TyrusPromise, code: &'static str) {
    let (code, message) = match code {
        "ERR_NET_CLOSED" => (c"ERR_NET_CLOSED", c"the UDP socket is closed"),
        "ERR_NET_PERMISSION" => (
            c"ERR_NET_PERMISSION",
            c"the operating system denied the UDP operation",
        ),
        "ERR_NET_INVALID_TTL" => (c"ERR_NET_INVALID_TTL", c"UDP TTL must be between 1 and 255"),
        "ERR_NET_OPTION" => (c"ERR_NET_OPTION", c"the UDP socket option is not supported"),
        "ERR_NET_TIMEOUT" => (c"ERR_NET_TIMEOUT", c"the UDP operation timed out"),
        "ERR_NET_INVALID_ADDRESS" => (
            c"ERR_NET_INVALID_ADDRESS",
            c"the network address is invalid",
        ),
        "ERR_NET_INVALID_DATA" => (c"ERR_NET_INVALID_DATA", c"the UDP datagram is invalid"),
        "ERR_NET_ALLOCATION_FAILED" => (
            c"ERR_NET_ALLOCATION_FAILED",
            c"network memory allocation failed",
        ),
        "ERR_NET_BIND" => (c"ERR_NET_BIND", c"the UDP socket could not bind"),
        "ERR_NET_SEND" => (c"ERR_NET_SEND", c"the UDP datagram could not be sent"),
        "ERR_NET_RECEIVE" => (
            c"ERR_NET_RECEIVE",
            c"the UDP datagram could not be received",
        ),
        "ERR_NET_UNSUPPORTED" => (c"ERR_NET_UNSUPPORTED", c"the network probe is unavailable"),
        _ => (c"ERR_NET", c"the network operation failed"),
    };
    unsafe {
        crate::tyrus_promise_reject_pending_structured(promise, code.as_ptr(), message.as_ptr())
    };
}
unsafe fn timeout_duration(timeout_ms: *const u64) -> Option<std::time::Duration> {
    timeout_ms
        .as_ref()
        .map(|value| std::time::Duration::from_millis(*value))
}

unsafe extern "C" fn drop_udp_socket_payload(value: *mut c_void) {
    if !value.is_null() {
        let slot = Box::from_raw(value.cast::<*mut UdpSocketHandle>());
        if !slot.is_null() {
            drop(Box::from_raw(*slot));
        }
    }
}
unsafe extern "C" fn drop_udp_packet_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let packet = Box::from_raw(value.cast::<TyrusUdpPacket>());
    if !packet.data.data.is_null() {
        libc::free(packet.data.data.cast());
    }
    if !packet.address.is_null() {
        drop(CString::from_raw(packet.address));
    }
}
unsafe extern "C" fn drop_u64_payload(value: *mut c_void) {
    crate::async_payload::tyrus_drop_async_box(value);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_bind(address: *const c_char) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Ok(address) = (if address.is_null() {
        Err(())
    } else {
        CStr::from_ptr(address)
            .to_str()
            .map(str::to_owned)
            .map_err(|_| ())
    }) else {
        reject(promise, "ERR_NET_INVALID_ADDRESS");
        return promise;
    };
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        match UdpSocket::bind(&address).await {
            Ok(socket) => {
                let (close_signal, _) = watch::channel(());
                let handle = Box::into_raw(Box::new(UdpSocketHandle {
                    socket: Arc::new(Mutex::new(socket)),
                    closed: AtomicBool::new(false),
                    close_signal,
                }));
                let payload = Box::into_raw(Box::new(handle));
                crate::tyrus_promise_fulfill_owned(
                    promise_address as *mut TyrusPromise,
                    payload.cast(),
                    Some(drop_udp_socket_payload),
                );
            }
            Err(error) => {
                let code = if error.kind() == std::io::ErrorKind::PermissionDenied {
                    "ERR_NET_PERMISSION"
                } else {
                    "ERR_NET_BIND"
                };
                reject(promise_address as *mut TyrusPromise, code);
            }
        }
        crate::tyrus_promise_free(promise_address as *mut TyrusPromise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_send_to(
    handle: *mut c_void,
    data: *const TyrusArray,
    address: *const c_char,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    let Some(data) = data.as_ref() else {
        reject(promise, "ERR_NET_INVALID_DATA");
        return promise;
    };
    let Ok(address) = (if address.is_null() {
        Err(())
    } else {
        CStr::from_ptr(address)
            .to_str()
            .map(str::to_owned)
            .map_err(|_| ())
    }) else {
        reject(promise, "ERR_NET_INVALID_ADDRESS");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    if data.length > 0 && data.data.is_null() {
        reject(promise, "ERR_NET_INVALID_DATA");
        return promise;
    }
    if data.length > MAX_UDP_DATAGRAM_BYTES {
        reject(promise, "ERR_NET_INVALID_DATA");
        return promise;
    }
    let bytes = std::slice::from_raw_parts(data.data.cast::<u8>(), data.length).to_vec();
    let socket = Arc::clone(&handle.socket);
    let mut close_signal = handle.close_signal.subscribe();
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move { let operation = async { tokio::select! { result = async { socket.lock().await.send_to(&bytes, &address).await } => result, changed = close_signal.changed() => { let _ = changed; Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "UDP socket closed")) } } }; let result = if let Some(timeout) = timeout { tokio::time::timeout(timeout, operation).await.unwrap_or_else(|_| Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "UDP send timeout"))) } else { operation.await }; let promise = promise_address as *mut TyrusPromise; match result { Ok(sent) => { let value = Box::into_raw(Box::new(sent as u64)); crate::tyrus_promise_fulfill_owned(promise, value.cast(), Some(drop_u64_payload)); }, Err(error) if error.kind() == std::io::ErrorKind::TimedOut => reject(promise, "ERR_NET_TIMEOUT"), Err(_) => reject(promise, "ERR_NET_SEND") } crate::tyrus_promise_free(promise); });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_receive_from(
    handle: *mut c_void,
    max_bytes: u32,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    if max_bytes as usize > MAX_UDP_DATAGRAM_BYTES {
        reject(promise, "ERR_NET_INVALID_DATA");
        return promise;
    }
    let socket = Arc::clone(&handle.socket);
    let mut close_signal = handle.close_signal.subscribe();
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move { let mut buffer = vec![0_u8; max_bytes as usize]; let operation = async { tokio::select! { result = async { socket.lock().await.recv_from(&mut buffer).await } => result, changed = close_signal.changed() => { let _ = changed; Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "UDP socket closed")) } } }; let result = if let Some(timeout) = timeout { tokio::time::timeout(timeout, operation).await.unwrap_or_else(|_| Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "UDP receive timeout"))) } else { operation.await }; let promise = promise_address as *mut TyrusPromise; match result { Ok((length, address)) => { buffer.truncate(length); let data: *mut u8 = if buffer.is_empty() { std::ptr::null_mut() } else { let allocation = libc::malloc(buffer.len()).cast::<u8>(); if allocation.is_null() { reject(promise, "ERR_NET_ALLOCATION_FAILED"); crate::tyrus_promise_free(promise); return; } std::ptr::copy_nonoverlapping(buffer.as_ptr(), allocation, buffer.len()); allocation }; let address = alloc_string(&address.to_string()); if address.is_null() { if !data.is_null() { libc::free(data.cast()); } reject(promise, "ERR_NET_ALLOCATION_FAILED"); crate::tyrus_promise_free(promise); return; } let packet = Box::new(TyrusUdpPacket { data: TyrusArray { data, length: buffer.len(), capacity: buffer.len() }, address }); crate::tyrus_promise_fulfill_owned(promise, Box::into_raw(packet).cast(), Some(drop_udp_packet_payload)); }, Err(error) if error.kind() == std::io::ErrorKind::TimedOut => reject(promise, "ERR_NET_TIMEOUT"), Err(_) => reject(promise, "ERR_NET_RECEIVE") } crate::tyrus_promise_free(promise); });
    promise
}

unsafe fn udp_option_result(
    handle: *mut c_void,
    operation: impl FnOnce(&UdpSocket) -> std::io::Result<()> + Send + 'static,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    let socket = Arc::clone(&handle.socket);
    let mut close_signal = handle.close_signal.subscribe();
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = tokio::select! {
            result = async {
                let socket = socket.lock().await;
                operation(&socket)
            } => result,
            _ = close_signal.changed() => Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "UDP socket closed")),
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(()) => {
                crate::tyrus_promise_fulfill(promise, std::ptr::null_mut(), None);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                reject(promise, "ERR_NET_CLOSED");
            }
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                reject(promise, "ERR_NET_PERMISSION");
            }
            Err(_) => reject(promise, "ERR_NET_OPTION"),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_set_broadcast(
    handle: *mut c_void,
    enabled: bool,
) -> *mut TyrusPromise {
    udp_option_result(handle, move |socket| socket.set_broadcast(enabled))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_set_ttl(handle: *mut c_void, ttl: u32) -> *mut TyrusPromise {
    if !(1..=255).contains(&ttl) {
        let promise = crate::tyrus_promise_pending();
        reject(promise, "ERR_NET_INVALID_TTL");
        return promise;
    }
    udp_option_result(handle, move |socket| socket.set_ttl(ttl))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_local_address(handle: *mut c_void) -> *mut c_char {
    let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() else {
        return std::ptr::null_mut();
    };
    let Ok(socket) = handle.socket.try_lock() else {
        return std::ptr::null_mut();
    };
    socket
        .local_addr()
        .ok()
        .map(|address| alloc_string(&address.to_string()))
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_close(handle: *mut c_void) {
    if let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() {
        handle.closed.store(true, Ordering::Release);
        let _ = handle.close_signal.send(());
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_udp_socket_free(handle: *mut c_void) {
    if !handle.is_null() {
        drop(Box::from_raw(handle.cast::<UdpSocketHandle>()));
    }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_ping(
    _address: *const c_char,
    _timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    reject(promise, "ERR_NET_UNSUPPORTED");
    promise
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_traceroute(
    _address: *const c_char,
    _timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    reject(promise, "ERR_NET_UNSUPPORTED");
    promise
}

#[no_mangle]
pub extern "C" fn tyrus_net_supports_icmp() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn promise_handle(promise: *mut TyrusPromise) -> Option<*mut UdpSocketHandle> {
        crate::wait_until_settled(promise);
        if crate::tyrus_promise_state(promise) != crate::TYRUS_PROMISE_FULFILLED {
            return None;
        }
        Some(*(crate::tyrus_promise_await(promise).cast::<*mut UdpSocketHandle>()))
    }

    #[test]
    fn sends_and_receives_a_loopback_datagram() {
        let bind_address = std::ffi::CString::new("127.0.0.1:0").unwrap();
        let first = unsafe { tyrus_net_udp_bind(bind_address.as_ptr()) };
        let Some(first_handle) = (unsafe { promise_handle(first) }) else {
            assert_eq!(
                unsafe {
                    CStr::from_ptr(crate::tyrus_promise_error_code(first))
                        .to_str()
                        .unwrap()
                },
                "ERR_NET_PERMISSION"
            );
            unsafe { crate::tyrus_promise_free(first) };
            return;
        };
        let first_address = unsafe { tyrus_net_udp_local_address(first_handle.cast()) };
        let first_address = unsafe {
            let value = CStr::from_ptr(first_address).to_str().unwrap().to_owned();
            drop(std::ffi::CString::from_raw(first_address));
            value
        };

        let second = unsafe { tyrus_net_udp_bind(bind_address.as_ptr()) };
        let Some(second_handle) = (unsafe { promise_handle(second) }) else {
            assert_eq!(
                unsafe {
                    CStr::from_ptr(crate::tyrus_promise_error_code(second))
                        .to_str()
                        .unwrap()
                },
                "ERR_NET_PERMISSION"
            );
            unsafe {
                crate::tyrus_promise_free(second);
                tyrus_net_udp_close(first_handle.cast());
                crate::tyrus_promise_free(first);
            }
            return;
        };
        let second_address = unsafe { tyrus_net_udp_local_address(second_handle.cast()) };
        let second_address = unsafe {
            let value = CStr::from_ptr(second_address).to_str().unwrap().to_owned();
            drop(std::ffi::CString::from_raw(second_address));
            value
        };

        let mut bytes = *b"ping";
        let data = TyrusArray {
            data: bytes.as_mut_ptr(),
            length: bytes.len(),
            capacity: bytes.len(),
        };
        let destination = std::ffi::CString::new(second_address).unwrap();
        let send = unsafe {
            tyrus_net_udp_send_to(
                first_handle.cast(),
                &data,
                destination.as_ptr(),
                std::ptr::null(),
            )
        };
        unsafe { crate::wait_until_settled(send) };
        assert_eq!(
            unsafe { crate::tyrus_promise_await(send).cast::<u64>().read() },
            4
        );

        let receive =
            unsafe { tyrus_net_udp_receive_from(second_handle.cast(), 16, std::ptr::null()) };
        unsafe { crate::wait_until_settled(receive) };
        let packet = unsafe { &*crate::tyrus_promise_await(receive).cast::<TyrusUdpPacket>() };
        let received = unsafe { std::slice::from_raw_parts(packet.data.data, packet.data.length) };
        assert_eq!(received, b"ping");
        assert_eq!(
            unsafe { CStr::from_ptr(packet.address).to_str().unwrap() },
            first_address
        );

        unsafe {
            crate::tyrus_promise_free(receive);
            crate::tyrus_promise_free(send);
            tyrus_net_udp_close(first_handle.cast());
            tyrus_net_udp_close(second_handle.cast());
            crate::tyrus_promise_free(first);
            crate::tyrus_promise_free(second);
        }
    }

    #[test]
    fn receive_timeout_and_close_use_stable_errors() {
        let bind_address = std::ffi::CString::new("127.0.0.1:0").unwrap();
        let bind = unsafe { tyrus_net_udp_bind(bind_address.as_ptr()) };
        let Some(handle) = (unsafe { promise_handle(bind) }) else {
            assert_eq!(
                unsafe {
                    CStr::from_ptr(crate::tyrus_promise_error_code(bind))
                        .to_str()
                        .unwrap()
                },
                "ERR_NET_PERMISSION"
            );
            unsafe { crate::tyrus_promise_free(bind) };
            return;
        };
        let timeout = 5_u64;
        let receive = unsafe { tyrus_net_udp_receive_from(handle.cast(), 16, &timeout) };
        unsafe { crate::wait_until_settled(receive) };
        assert_eq!(
            unsafe {
                CStr::from_ptr(crate::tyrus_promise_error_code(receive))
                    .to_str()
                    .unwrap()
            },
            "ERR_NET_TIMEOUT"
        );
        unsafe { crate::tyrus_promise_free(receive) };

        let pending = unsafe { tyrus_net_udp_receive_from(handle.cast(), 16, std::ptr::null()) };
        unsafe { tyrus_net_udp_close(handle.cast()) };
        unsafe { crate::wait_until_settled(pending) };
        assert_eq!(
            unsafe {
                CStr::from_ptr(crate::tyrus_promise_error_code(pending))
                    .to_str()
                    .unwrap()
            },
            "ERR_NET_RECEIVE"
        );
        unsafe {
            crate::tyrus_promise_free(pending);
            crate::tyrus_promise_free(bind);
        }
    }

    #[test]
    fn configures_broadcast_and_ttl_on_a_loopback_socket() {
        let bind_address = std::ffi::CString::new("127.0.0.1:0").unwrap();
        let bind = unsafe { tyrus_net_udp_bind(bind_address.as_ptr()) };
        let Some(handle) = (unsafe { promise_handle(bind) }) else {
            unsafe { crate::tyrus_promise_free(bind) };
            return;
        };
        let broadcast = unsafe { tyrus_net_udp_set_broadcast(handle.cast(), true) };
        unsafe { crate::wait_until_settled(broadcast) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(broadcast) },
            crate::TYRUS_PROMISE_FULFILLED
        );
        let ttl = unsafe { tyrus_net_udp_set_ttl(handle.cast(), 1) };
        unsafe { crate::wait_until_settled(ttl) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(ttl) },
            crate::TYRUS_PROMISE_FULFILLED
        );
        let invalid_ttl = unsafe { tyrus_net_udp_set_ttl(handle.cast(), 0) };
        unsafe { crate::wait_until_settled(invalid_ttl) };
        assert_eq!(
            unsafe { CStr::from_ptr(crate::tyrus_promise_error_code(invalid_ttl)) }
                .to_str()
                .unwrap(),
            "ERR_NET_INVALID_TTL"
        );
        unsafe {
            crate::tyrus_promise_free(broadcast);
            crate::tyrus_promise_free(ttl);
            crate::tyrus_promise_free(invalid_ttl);
            tyrus_net_udp_close(handle.cast());
            crate::tyrus_promise_free(bind);
        }
    }

    #[test]
    fn probes_report_unavailable_capability_without_faking_success() {
        assert!(!tyrus_net_supports_icmp());
        let address = std::ffi::CString::new("127.0.0.1").unwrap();
        let ping = unsafe { tyrus_net_ping(address.as_ptr(), std::ptr::null()) };
        let trace = unsafe { tyrus_net_traceroute(address.as_ptr(), std::ptr::null()) };
        for promise in [ping, trace] {
            unsafe { crate::wait_until_settled(promise) };
            assert_eq!(
                unsafe {
                    CStr::from_ptr(crate::tyrus_promise_error_code(promise))
                        .to_str()
                        .unwrap()
                },
                "ERR_NET_UNSUPPORTED"
            );
            assert_eq!(
                unsafe {
                    CStr::from_ptr(crate::tyrus_promise_error_message(promise))
                        .to_str()
                        .unwrap()
                },
                "the network probe is unavailable"
            );
            unsafe { crate::tyrus_promise_free(promise) };
        }
    }
}
