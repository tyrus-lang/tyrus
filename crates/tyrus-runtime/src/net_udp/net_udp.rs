use crate::abi::TyrusArray;
use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use std::ffi::c_void;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::net::UdpSocket;
use tokio::sync::{Mutex, watch};
use tyrus_string::TyrusString;

const MAX_UDP_DATAGRAM_BYTES: usize = 65_507;

pub struct UdpSocketHandle {
    socket: Arc<Mutex<UdpSocket>>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

#[repr(C)]
pub struct TyrusUdpPacket {
    pub data: TyrusArray,
    pub address: TyrusString,
}

fn rejection_text(code: &'static str) -> (&'static str, &'static str) {
    match code {
        "ERR_NET_CLOSED" => ("ERR_NET_CLOSED", "the UDP socket is closed"),
        "ERR_NET_PERMISSION" => (
            "ERR_NET_PERMISSION",
            "the operating system denied the UDP operation",
        ),
        "ERR_NET_INVALID_TTL" => ("ERR_NET_INVALID_TTL", "UDP TTL must be between 1 and 255"),
        "ERR_NET_OPTION" => ("ERR_NET_OPTION", "the UDP socket option is not supported"),
        "ERR_NET_TIMEOUT" => ("ERR_NET_TIMEOUT", "the UDP operation timed out"),
        "ERR_NET_INVALID_ADDRESS" => ("ERR_NET_INVALID_ADDRESS", "the network address is invalid"),
        "ERR_NET_INVALID_DATA" => ("ERR_NET_INVALID_DATA", "the UDP datagram is invalid"),
        "ERR_NET_ALLOCATION_FAILED" => (
            "ERR_NET_ALLOCATION_FAILED",
            "network memory allocation failed",
        ),
        "ERR_NET_BIND" => ("ERR_NET_BIND", "the UDP socket could not bind"),
        "ERR_NET_RESOLVE" => ("ERR_NET_RESOLVE", "the host could not be resolved"),
        "ERR_NET_SEND" => ("ERR_NET_SEND", "the UDP datagram could not be sent"),
        "ERR_NET_RECEIVE" => ("ERR_NET_RECEIVE", "the UDP datagram could not be received"),
        "ERR_NET_UNSUPPORTED" => ("ERR_NET_UNSUPPORTED", "the network probe is unavailable"),
        _ => ("ERR_NET", "the network operation failed"),
    }
}

fn reject(promise: *mut TyrusPromise, code: &'static str) {
    let (code, message) = rejection_text(code);
    unsafe {
        crate::tyrus_promise_reject_pending_structured(
            promise,
            TyrusString::literal(code),
            TyrusString::literal(message),
        )
    };
}
unsafe fn timeout_duration(timeout_ms: *const u64) -> Option<std::time::Duration> {
    unsafe {
        timeout_ms
            .as_ref()
            .map(|value| std::time::Duration::from_millis(*value))
    }
}

unsafe extern "C" fn drop_udp_socket_payload(value: *mut c_void) {
    unsafe {
        if !value.is_null() {
            let slot = Box::from_raw(value.cast::<*mut UdpSocketHandle>());
            if !slot.is_null() {
                drop(Box::from_raw(*slot));
            }
        }
    }
}
unsafe extern "C" fn drop_udp_packet_payload(value: *mut c_void) {
    unsafe {
        if value.is_null() {
            return;
        }
        let packet = Box::from_raw(value.cast::<TyrusUdpPacket>());
        if !packet.data.data.is_null() {
            libc::free(packet.data.data.cast());
        }
        if !packet.address.is_null() {
            packet.address.release();
        }
    }
}
unsafe extern "C" fn drop_u64_payload(value: *mut c_void) {
    unsafe {
        crate::async_payload::tyrus_drop_async_box(value);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_bind(address: TyrusString) -> *mut TyrusPromise {
    unsafe {
        let promise = crate::tyrus_promise_pending();
        let Ok(address) = (if address.is_null() {
            Err(())
        } else {
            Ok(address.as_str().to_owned())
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
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_send_to(
    handle: *mut c_void,
    data: *const TyrusArray,
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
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
            Ok(address.as_str().to_owned())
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
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_receive_from(
    handle: *mut c_void,
    max_bytes: u32,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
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
}

unsafe fn udp_option_result(
    handle: *mut c_void,
    operation: impl FnOnce(&UdpSocket) -> std::io::Result<()> + Send + 'static,
) -> *mut TyrusPromise {
    unsafe {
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
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_set_broadcast(
    handle: *mut c_void,
    enabled: bool,
) -> *mut TyrusPromise {
    unsafe { udp_option_result(handle, move |socket| socket.set_broadcast(enabled)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_set_ttl(handle: *mut c_void, ttl: u32) -> *mut TyrusPromise {
    unsafe {
        if !(1..=255).contains(&ttl) {
            let promise = crate::tyrus_promise_pending();
            reject(promise, "ERR_NET_INVALID_TTL");
            return promise;
        }
        udp_option_result(handle, move |socket| socket.set_ttl(ttl))
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_local_address(handle: *mut c_void) -> TyrusString {
    unsafe {
        let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() else {
            return TyrusString::null();
        };
        let Ok(socket) = handle.socket.try_lock() else {
            return TyrusString::null();
        };
        socket
            .local_addr()
            .ok()
            .map_or_else(TyrusString::null, |address| {
                alloc_string(&address.to_string())
            })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_close(handle: *mut c_void) {
    unsafe {
        if let Some(handle) = handle.cast::<UdpSocketHandle>().as_ref() {
            handle.closed.store(true, Ordering::Release);
            let _ = handle.close_signal.send(());
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_udp_socket_free(handle: *mut c_void) {
    unsafe {
        if !handle.is_null() {
            drop(Box::from_raw(handle.cast::<UdpSocketHandle>()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn promise_error_code(promise: *mut TyrusPromise) -> String {
        let code = unsafe { crate::tyrus_promise_error_code(promise) };
        let value = unsafe { code.as_str().to_owned() };
        unsafe { code.release() };
        value
    }

    fn promise_error_message(promise: *mut TyrusPromise) -> String {
        let message = unsafe { crate::tyrus_promise_error_message(promise) };
        let value = unsafe { message.as_str().to_owned() };
        unsafe { message.release() };
        value
    }
    use tyrus_string::TyrusString;

    #[test]
    fn every_code_this_file_rejects_with_has_its_own_message() {
        let source = include_str!("net_udp.rs");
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

    unsafe fn promise_handle(promise: *mut TyrusPromise) -> Option<*mut UdpSocketHandle> {
        unsafe {
            crate::wait_until_settled(promise);
            if crate::tyrus_promise_state(promise) != crate::TYRUS_PROMISE_FULFILLED {
                return None;
            }
            Some(*(crate::tyrus_promise_await(promise).cast::<*mut UdpSocketHandle>()))
        }
    }

    #[test]
    fn sends_and_receives_a_loopback_datagram() {
        let bind_address = TyrusString::literal("127.0.0.1:0");
        let first = unsafe { tyrus_net_udp_bind(bind_address.borrow()) };
        let Some(first_handle) = (unsafe { promise_handle(first) }) else {
            assert_eq!(promise_error_code(first), "ERR_NET_PERMISSION");
            unsafe { crate::tyrus_promise_free(first) };
            return;
        };
        let first_address = unsafe { tyrus_net_udp_local_address(first_handle.cast()) };
        let first_address = unsafe {
            let value = first_address.as_str().to_owned();
            first_address.release();
            value
        };

        let second = unsafe { tyrus_net_udp_bind(bind_address.borrow()) };
        let Some(second_handle) = (unsafe { promise_handle(second) }) else {
            assert_eq!(promise_error_code(second), "ERR_NET_PERMISSION");
            unsafe {
                crate::tyrus_promise_free(second);
                tyrus_net_udp_close(first_handle.cast());
                crate::tyrus_promise_free(first);
            }
            return;
        };
        let second_address = unsafe { tyrus_net_udp_local_address(second_handle.cast()) };
        let second_address = unsafe {
            let value = second_address.as_str().to_owned();
            second_address.release();
            value
        };

        let mut bytes = *b"ping";
        let data = TyrusArray {
            data: bytes.as_mut_ptr(),
            length: bytes.len(),
            capacity: bytes.len(),
        };
        let destination = crate::strings::alloc_string(&second_address);
        let send = unsafe {
            tyrus_net_udp_send_to(
                first_handle.cast(),
                &data,
                destination.borrow(),
                std::ptr::null(),
            )
        };
        unsafe { destination.release() };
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
        assert_eq!(unsafe { packet.address.as_str() }, first_address);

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
        let bind_address = TyrusString::literal("127.0.0.1:0");
        let bind = unsafe { tyrus_net_udp_bind(bind_address.borrow()) };
        let Some(handle) = (unsafe { promise_handle(bind) }) else {
            assert_eq!(promise_error_code(bind), "ERR_NET_PERMISSION");
            unsafe { crate::tyrus_promise_free(bind) };
            return;
        };
        let timeout = 5_u64;
        let receive = unsafe { tyrus_net_udp_receive_from(handle.cast(), 16, &timeout) };
        unsafe { crate::wait_until_settled(receive) };
        assert_eq!(promise_error_code(receive), "ERR_NET_TIMEOUT");
        unsafe { crate::tyrus_promise_free(receive) };

        let pending = unsafe { tyrus_net_udp_receive_from(handle.cast(), 16, std::ptr::null()) };
        unsafe { tyrus_net_udp_close(handle.cast()) };
        unsafe { crate::wait_until_settled(pending) };
        assert_eq!(promise_error_code(pending), "ERR_NET_RECEIVE");
        unsafe {
            crate::tyrus_promise_free(pending);
            crate::tyrus_promise_free(bind);
        }
    }

    #[test]
    fn configures_broadcast_and_ttl_on_a_loopback_socket() {
        let bind_address = TyrusString::literal("127.0.0.1:0");
        let bind = unsafe { tyrus_net_udp_bind(bind_address.borrow()) };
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
        assert_eq!(promise_error_code(invalid_ttl), "ERR_NET_INVALID_TTL");
        unsafe {
            crate::tyrus_promise_free(broadcast);
            crate::tyrus_promise_free(ttl);
            crate::tyrus_promise_free(invalid_ttl);
            tyrus_net_udp_close(handle.cast());
            crate::tyrus_promise_free(bind);
        }
    }

    #[test]
    fn probes_reject_invalid_destinations_with_structured_errors() {
        let address = TyrusString::literal("not a host\n");
        let ping = unsafe { crate::tyrus_net_ping(address.borrow(), std::ptr::null()) };
        let trace = unsafe { crate::tyrus_net_traceroute(address.borrow(), std::ptr::null()) };
        for promise in [ping, trace] {
            unsafe { crate::wait_until_settled(promise) };
            assert_eq!(promise_error_code(promise), "ERR_NET_RESOLVE");
            assert_eq!(
                promise_error_message(promise),
                "the probe destination could not be resolved"
            );
            unsafe { crate::tyrus_promise_free(promise) };
        }
    }
}
