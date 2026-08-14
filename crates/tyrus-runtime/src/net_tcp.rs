//! Async TCP stream handles for `tyrus:net`.

use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use crate::types::TyrusArray;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex};

pub struct TcpStreamHandle {
    stream: Arc<Mutex<TcpStream>>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

pub struct TcpListenerHandle {
    listener: Arc<Mutex<TcpListener>>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

fn reject(promise: *mut TyrusPromise, code: &'static str) {
    let (code, message) = match code {
        "ERR_NET_CLOSED" => (c"ERR_NET_CLOSED", c"the TCP resource is closed"),
        "ERR_NET_PERMISSION" => (
            c"ERR_NET_PERMISSION",
            c"the operating system denied the TCP operation",
        ),
        "ERR_NET_TIMEOUT" => (c"ERR_NET_TIMEOUT", c"the TCP operation timed out"),
        "ERR_NET_INVALID_ADDRESS" => (
            c"ERR_NET_INVALID_ADDRESS",
            c"the network address is invalid",
        ),
        "ERR_NET_ALLOCATION_FAILED" => (
            c"ERR_NET_ALLOCATION_FAILED",
            c"network memory allocation failed",
        ),
        "ERR_NET_CONNECT" => (c"ERR_NET_CONNECT", c"the TCP connection failed"),
        "ERR_NET_BIND" => (c"ERR_NET_BIND", c"the TCP listener could not bind"),
        "ERR_NET_ACCEPT" => (
            c"ERR_NET_ACCEPT",
            c"the TCP listener could not accept a connection",
        ),
        "ERR_NET_READ" => (c"ERR_NET_READ", c"the TCP stream could not be read"),
        "ERR_NET_WRITE" => (c"ERR_NET_WRITE", c"the TCP stream could not be written"),
        "ERR_NET_SHUTDOWN" => (c"ERR_NET_SHUTDOWN", c"the TCP stream could not shut down"),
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

unsafe extern "C" fn drop_tcp_stream_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let slot = Box::from_raw(value.cast::<*mut TcpStreamHandle>());
    if !slot.is_null() {
        drop(Box::from_raw(*slot));
    }
}

unsafe extern "C" fn drop_tcp_listener_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let slot = Box::from_raw(value.cast::<*mut TcpListenerHandle>());
    if !slot.is_null() {
        drop(Box::from_raw(*slot));
    }
}

unsafe extern "C" fn drop_u8_array_payload(value: *mut c_void) {
    crate::async_payload::tyrus_drop_async_copy_array(value);
}

unsafe extern "C" fn drop_u64_payload(value: *mut c_void) {
    crate::async_payload::tyrus_drop_async_box(value);
}

unsafe fn fulfill_u8_array(promise: *mut TyrusPromise, bytes: Vec<u8>) {
    let data = if bytes.is_empty() {
        std::ptr::null_mut()
    } else {
        let allocation = libc::malloc(bytes.len()).cast::<u8>();
        if allocation.is_null() {
            reject(promise, "ERR_NET_ALLOCATION_FAILED");
            return;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), allocation, bytes.len());
        allocation
    };
    let array = Box::new(TyrusArray {
        data,
        length: bytes.len(),
        capacity: bytes.len(),
    });
    crate::tyrus_promise_fulfill_owned(
        promise,
        Box::into_raw(array).cast(),
        Some(drop_u8_array_payload),
    );
}

unsafe fn fulfill_tcp_stream(promise: *mut TyrusPromise, stream: TcpStream) {
    let (close_signal, _) = watch::channel(());
    let handle = Box::into_raw(Box::new(TcpStreamHandle {
        stream: Arc::new(Mutex::new(stream)),
        closed: AtomicBool::new(false),
        close_signal,
    }));
    let payload = Box::into_raw(Box::new(handle));
    crate::tyrus_promise_fulfill_owned(promise, payload.cast(), Some(drop_tcp_stream_payload));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_listen(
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
        reject(promise, "ERR_NET_INVALID_ADDRESS");
        return promise;
    };
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, TcpListener::bind(&address)).await {
                Ok(result) => result,
                Err(_) => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "TCP bind timeout",
                )),
            }
        } else {
            TcpListener::bind(&address).await
        };
        match result {
            Ok(listener) => {
                let (close_signal, _) = watch::channel(());
                let handle = Box::into_raw(Box::new(TcpListenerHandle {
                    listener: Arc::new(Mutex::new(listener)),
                    closed: AtomicBool::new(false),
                    close_signal,
                }));
                let payload = Box::into_raw(Box::new(handle));
                crate::tyrus_promise_fulfill_owned(
                    promise_address as *mut TyrusPromise,
                    payload.cast(),
                    Some(drop_tcp_listener_payload),
                );
            }
            Err(error) => {
                let code = match error.kind() {
                    std::io::ErrorKind::AddrInUse => "ERR_NET_ADDRESS_IN_USE",
                    std::io::ErrorKind::PermissionDenied => "ERR_NET_PERMISSION",
                    _ => "ERR_NET_BIND",
                };
                reject(promise_address as *mut TyrusPromise, code);
            }
        }
        crate::tyrus_promise_free(promise_address as *mut TyrusPromise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_connect(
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
        let promise_address = promise as usize;
        executor().spawn(async move {
            let promise = promise_address as *mut TyrusPromise;
            reject(promise, "ERR_NET_INVALID_ADDRESS");
            crate::tyrus_promise_free(promise);
        });
        return promise;
    };
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, TcpStream::connect(&address)).await {
                Ok(result) => result,
                Err(_) => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "TCP connect timeout",
                )),
            }
        } else {
            TcpStream::connect(&address).await
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(stream) => {
                fulfill_tcp_stream(promise, stream);
            }
            Err(error) => {
                let code = match error.kind() {
                    std::io::ErrorKind::ConnectionRefused => "ERR_NET_CONNECTION_REFUSED",
                    std::io::ErrorKind::TimedOut => "ERR_NET_TIMEOUT",
                    _ => "ERR_NET_CONNECT",
                };
                reject(promise, code);
            }
        }
        unsafe { crate::tyrus_promise_free(promise) };
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_read(
    handle: *mut c_void,
    max_bytes: u32,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    let stream = Arc::clone(&handle.stream);
    let mut close_signal = handle.close_signal.subscribe();
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let mut buffer = vec![0_u8; max_bytes as usize];
        let operation = async {
            tokio::select! {
            result = async {
                let mut stream = stream.lock().await;
                stream.read(&mut buffer).await
            } => result,
            _ = close_signal.changed() => Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "TCP stream closed",
            )),
            }
        };
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, operation).await {
                Ok(result) => result,
                Err(_) => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "TCP read timeout",
                )),
            }
        } else {
            operation.await
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(length) => {
                buffer.truncate(length);
                unsafe { fulfill_u8_array(promise, buffer) };
            }
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                reject(promise, "ERR_NET_TIMEOUT")
            }
            Err(_) => reject(promise, "ERR_NET_READ"),
        }
        unsafe { crate::tyrus_promise_free(promise) };
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_write(
    handle: *mut c_void,
    data: *const TyrusArray,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    let Some(data) = data.as_ref() else {
        reject(promise, "ERR_NET_INVALID_DATA");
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
    let bytes = std::slice::from_raw_parts(data.data, data.length).to_vec();
    let stream = Arc::clone(&handle.stream);
    let mut close_signal = handle.close_signal.subscribe();
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let operation = async {
            tokio::select! {
            result = async {
                let mut stream = stream.lock().await;
                stream.write(&bytes).await
            } => result,
            _ = close_signal.changed() => Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "TCP stream closed",
            )),
            }
        };
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, operation).await {
                Ok(result) => result,
                Err(_) => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "TCP write timeout",
                )),
            }
        } else {
            operation.await
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(written) => {
                let value = Box::into_raw(Box::new(written as u64));
                crate::tyrus_promise_fulfill_owned(promise, value.cast(), Some(drop_u64_payload));
            }
            Err(_) => reject(promise, "ERR_NET_WRITE"),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_shutdown(handle: *mut c_void) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    let stream = Arc::clone(&handle.stream);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = stream.lock().await.shutdown().await;
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(()) => {
                crate::tyrus_promise_fulfill(promise, std::ptr::null_mut(), None);
            }
            Err(_) => {
                reject(promise, "ERR_NET_SHUTDOWN");
            }
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

unsafe fn tcp_stream_address(handle: *mut c_void, peer: bool) -> *mut c_char {
    let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
        return std::ptr::null_mut();
    };
    let Ok(stream) = handle.stream.try_lock() else {
        return std::ptr::null_mut();
    };
    let address = if peer {
        stream.peer_addr()
    } else {
        stream.local_addr()
    };
    address
        .ok()
        .map(|address| alloc_string(&address.to_string()))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_local_address(handle: *mut c_void) -> *mut c_char {
    tcp_stream_address(handle, false)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_peer_address(handle: *mut c_void) -> *mut c_char {
    tcp_stream_address(handle, true)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_close(handle: *mut c_void) {
    if let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() {
        handle.closed.store(true, Ordering::Release);
        let _ = handle.close_signal.send(());
    }
    // The owning Promise payload remains responsible for dropping the handle;
    // close only makes future operations fail, avoiding a second free when the
    // owning variable leaves scope.
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_free(handle: *mut c_void) {
    if !handle.is_null() {
        drop(Box::from_raw(handle.cast::<TcpStreamHandle>()));
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_listener_accept(
    handle: *mut c_void,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(handle) = handle.cast::<TcpListenerHandle>().as_ref() else {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    };
    if handle.closed.load(Ordering::Acquire) {
        reject(promise, "ERR_NET_CLOSED");
        return promise;
    }
    let listener = Arc::clone(&handle.listener);
    let mut close_signal = handle.close_signal.subscribe();
    let timeout = timeout_duration(timeout_ms);
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let operation = async {
            tokio::select! {
            result = async {
                let listener = listener.lock().await;
                listener.accept().await
            } => result,
            _ = close_signal.changed() => Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "TCP listener closed",
            )),
            }
        };
        let result = if let Some(timeout) = timeout {
            match tokio::time::timeout(timeout, operation).await {
                Ok(result) => result,
                Err(_) => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "TCP accept timeout",
                )),
            }
        } else {
            operation.await
        };
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok((stream, _)) => fulfill_tcp_stream(promise, stream),
            Err(_) => reject(promise, "ERR_NET_ACCEPT"),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_listener_local_address(handle: *mut c_void) -> *mut c_char {
    let Some(handle) = handle.cast::<TcpListenerHandle>().as_ref() else {
        return std::ptr::null_mut();
    };
    let Ok(listener) = handle.listener.try_lock() else {
        return std::ptr::null_mut();
    };
    listener
        .local_addr()
        .ok()
        .map(|address| alloc_string(&address.to_string()))
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_listener_close(handle: *mut c_void) {
    if let Some(handle) = handle.cast::<TcpListenerHandle>().as_ref() {
        handle.closed.store(true, Ordering::Release);
        let _ = handle.close_signal.send(());
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_listener_free(handle: *mut c_void) {
    if !handle.is_null() {
        drop(Box::from_raw(handle.cast::<TcpListenerHandle>()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream as StdTcpStream};
    use std::thread;

    #[test]
    fn connects_reads_writes_and_closes_a_loopback_stream() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = [0_u8; 4];
            stream.read_exact(&mut input).unwrap();
            assert_eq!(&input, b"ping");
            stream.write_all(b"pong").unwrap();
        });
        let address = std::ffi::CString::new(address.to_string()).unwrap();
        let connect = unsafe { tyrus_net_tcp_connect(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(connect) };
        let payload = unsafe { crate::tyrus_promise_await(connect) };
        assert!(!payload.is_null());
        let handle = unsafe { *(payload.cast::<*mut TcpStreamHandle>()) };

        let mut input = *b"ping";
        let data = TyrusArray {
            data: input.as_mut_ptr(),
            length: input.len(),
            capacity: input.len(),
        };
        let write = unsafe { tyrus_net_tcp_stream_write(handle.cast(), &data, std::ptr::null()) };
        unsafe { crate::wait_until_settled(write) };
        let written = unsafe { crate::tyrus_promise_await(write).cast::<u64>().read() };
        assert_eq!(written, 4);
        unsafe { crate::tyrus_promise_free(write) };

        let read = unsafe { tyrus_net_tcp_stream_read(handle.cast(), 4, std::ptr::null()) };
        unsafe { crate::wait_until_settled(read) };
        let read_payload = unsafe { crate::tyrus_promise_await(read) };
        let output = unsafe { &*read_payload.cast::<TyrusArray>() };
        let bytes = unsafe { std::slice::from_raw_parts(output.data, output.length) };
        assert_eq!(bytes, b"pong");
        unsafe { crate::tyrus_promise_free(read) };
        server.join().unwrap();
        let eof = unsafe { tyrus_net_tcp_stream_read(handle.cast(), 4, std::ptr::null()) };
        unsafe { crate::wait_until_settled(eof) };
        let eof_payload = unsafe { crate::tyrus_promise_await(eof) };
        let eof_array = unsafe { &*eof_payload.cast::<TyrusArray>() };
        assert_eq!(eof_array.length, 0);
        unsafe { crate::tyrus_promise_free(eof) };
        unsafe { tyrus_net_tcp_stream_close(handle.cast()) };
        unsafe { crate::tyrus_promise_free(connect) };
    }

    #[test]
    fn listens_accepts_and_reports_its_local_address() {
        let address = std::ffi::CString::new("127.0.0.1:0").unwrap();
        let listen = unsafe { tyrus_net_tcp_listen(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(listen) };
        let payload = unsafe { crate::tyrus_promise_await(listen) };
        assert!(!payload.is_null());
        let handle = unsafe { *(payload.cast::<*mut TcpListenerHandle>()) };
        let local = unsafe { tyrus_net_tcp_listener_local_address(handle.cast()) };
        assert!(!local.is_null());
        let local = unsafe {
            let text = CStr::from_ptr(local).to_str().unwrap().to_owned();
            drop(std::ffi::CString::from_raw(local));
            text
        };

        let client = thread::spawn(move || {
            let mut stream = StdTcpStream::connect(local).unwrap();
            stream.write_all(b"ping").unwrap();
        });
        let accepted = unsafe { tyrus_net_tcp_listener_accept(handle.cast(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(accepted) };
        let accepted_payload = unsafe { crate::tyrus_promise_await(accepted) };
        assert!(!accepted_payload.is_null());
        let stream = unsafe { *(accepted_payload.cast::<*mut TcpStreamHandle>()) };
        let read = unsafe { tyrus_net_tcp_stream_read(stream.cast(), 4, std::ptr::null()) };
        unsafe { crate::wait_until_settled(read) };
        let read_payload = unsafe { crate::tyrus_promise_await(read) };
        let output = unsafe { &*read_payload.cast::<TyrusArray>() };
        let bytes = unsafe { std::slice::from_raw_parts(output.data, output.length) };
        assert_eq!(bytes, b"ping");
        unsafe { crate::tyrus_promise_free(read) };
        for address in [
            unsafe { tyrus_net_tcp_stream_local_address(stream.cast()) },
            unsafe { tyrus_net_tcp_stream_peer_address(stream.cast()) },
        ] {
            assert!(!address.is_null());
            unsafe { drop(std::ffi::CString::from_raw(address)) };
        }
        let shutdown = unsafe { tyrus_net_tcp_stream_shutdown(stream.cast()) };
        unsafe { crate::wait_until_settled(shutdown) };
        assert!(unsafe { crate::tyrus_promise_await(shutdown) }.is_null());
        unsafe { crate::tyrus_promise_free(shutdown) };
        unsafe { crate::tyrus_promise_free(accepted) };
        unsafe { tyrus_net_tcp_listener_close(handle.cast()) };
        unsafe { crate::tyrus_promise_free(listen) };
        client.join().unwrap();
    }

    #[test]
    fn closing_a_listener_wakes_a_pending_accept() {
        let address = std::ffi::CString::new("127.0.0.1:0").unwrap();
        let listen = unsafe { tyrus_net_tcp_listen(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(listen) };
        if unsafe { crate::tyrus_promise_state(listen) } != crate::TYRUS_PROMISE_FULFILLED {
            unsafe { crate::tyrus_promise_free(listen) };
            return;
        }
        let payload = unsafe { crate::tyrus_promise_await(listen) };
        let handle = unsafe { *(payload.cast::<*mut TcpListenerHandle>()) };
        let accept = unsafe { tyrus_net_tcp_listener_accept(handle.cast(), std::ptr::null()) };
        unsafe { tyrus_net_tcp_listener_close(handle.cast()) };
        unsafe { crate::wait_until_settled(accept) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(accept) },
            crate::TYRUS_PROMISE_REJECTED
        );
        unsafe { crate::tyrus_promise_free(accept) };
        unsafe { crate::tyrus_promise_free(listen) };
    }

    #[test]
    fn closing_a_stream_wakes_a_pending_read() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (_stream, _) = listener.accept().unwrap();
            std::thread::sleep(std::time::Duration::from_secs(1));
        });
        let address = std::ffi::CString::new(address.to_string()).unwrap();
        let connect = unsafe { tyrus_net_tcp_connect(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(connect) };
        let payload = unsafe { crate::tyrus_promise_await(connect) };
        let handle = unsafe { *(payload.cast::<*mut TcpStreamHandle>()) };
        let read = unsafe { tyrus_net_tcp_stream_read(handle.cast(), 16, std::ptr::null()) };
        unsafe { tyrus_net_tcp_stream_close(handle.cast()) };
        unsafe { crate::wait_until_settled(read) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(read) },
            crate::TYRUS_PROMISE_REJECTED
        );
        unsafe { crate::tyrus_promise_free(read) };
        unsafe { crate::tyrus_promise_free(connect) };
        server.join().unwrap();
    }

    #[test]
    fn read_timeout_rejects_without_blocking_the_executor() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (_stream, _) = listener.accept().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(100));
        });
        let address = std::ffi::CString::new(address.to_string()).unwrap();
        let connect = unsafe { tyrus_net_tcp_connect(address.as_ptr(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(connect) };
        let payload = unsafe { crate::tyrus_promise_await(connect) };
        let handle = unsafe { *(payload.cast::<*mut TcpStreamHandle>()) };
        let timeout_ms = 5_u64;
        let read = unsafe { tyrus_net_tcp_stream_read(handle.cast(), 16, &timeout_ms) };
        unsafe { crate::wait_until_settled(read) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(read) },
            crate::TYRUS_PROMISE_REJECTED
        );
        let message = unsafe { crate::tyrus_promise_error_code(read) };
        assert_eq!(
            unsafe { CStr::from_ptr(message).to_str().unwrap() },
            "ERR_NET_TIMEOUT"
        );
        unsafe { crate::tyrus_promise_free(read) };
        unsafe { tyrus_net_tcp_stream_close(handle.cast()) };
        unsafe { crate::tyrus_promise_free(connect) };
        server.join().unwrap();
    }
}
