use crate::abi::TyrusArray;
use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use std::ffi::c_void;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, watch};
use tyrus_string::TyrusString;

pub struct TcpStreamHandle {
    stream: Arc<Mutex<Option<TcpStream>>>,
    local_address: Option<String>,
    peer_address: Option<String>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

const TCP_STREAM_CHUNK_BYTES: usize = 64 * 1024;
const TCP_STREAM_CAPACITY_BYTES: usize = 256 * 1024;

fn streamed_error() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::NotConnected,
        "the TCP stream was handed to stream()",
    )
}

pub struct TcpListenerHandle {
    listener: Arc<Mutex<TcpListener>>,
    closed: AtomicBool,
    close_signal: watch::Sender<()>,
}

fn rejection_text(code: &'static str) -> (&'static str, &'static str) {
    match code {
        "ERR_NET_CLOSED" => ("ERR_NET_CLOSED", "the TCP resource is closed"),
        "ERR_NET_PERMISSION" => (
            "ERR_NET_PERMISSION",
            "the operating system denied the TCP operation",
        ),
        "ERR_NET_TIMEOUT" => ("ERR_NET_TIMEOUT", "the TCP operation timed out"),
        "ERR_NET_INVALID_ADDRESS" => ("ERR_NET_INVALID_ADDRESS", "the network address is invalid"),
        "ERR_NET_ALLOCATION_FAILED" => (
            "ERR_NET_ALLOCATION_FAILED",
            "network memory allocation failed",
        ),
        "ERR_NET_CONNECT" => ("ERR_NET_CONNECT", "the TCP connection failed"),
        "ERR_NET_CONNECTION_REFUSED" => (
            "ERR_NET_CONNECTION_REFUSED",
            "the TCP connection was refused",
        ),
        "ERR_NET_ADDRESS_IN_USE" => (
            "ERR_NET_ADDRESS_IN_USE",
            "the TCP address is already in use",
        ),
        "ERR_NET_INVALID_DATA" => ("ERR_NET_INVALID_DATA", "the TCP data is invalid"),
        "ERR_NET_BIND" => ("ERR_NET_BIND", "the TCP listener could not bind"),
        "ERR_NET_ACCEPT" => (
            "ERR_NET_ACCEPT",
            "the TCP listener could not accept a connection",
        ),
        "ERR_NET_READ" => ("ERR_NET_READ", "the TCP stream could not be read"),
        "ERR_NET_WRITE" => ("ERR_NET_WRITE", "the TCP stream could not be written"),
        "ERR_NET_SHUTDOWN" => ("ERR_NET_SHUTDOWN", "the TCP stream could not shut down"),
        "ERR_NET_STREAMED" => (
            "ERR_NET_STREAMED",
            "the TCP stream was handed to stream() and is read and written through it",
        ),
        "ERR_NET_BUSY" => (
            "ERR_NET_BUSY",
            "the TCP stream has a read, write or shutdown in progress",
        ),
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

unsafe extern "C" fn drop_tcp_stream_payload(value: *mut c_void) {
    unsafe {
        if value.is_null() {
            return;
        }
        let slot = Box::from_raw(value.cast::<*mut TcpStreamHandle>());
        if !slot.is_null() {
            drop(Box::from_raw(*slot));
        }
    }
}

unsafe extern "C" fn drop_tcp_listener_payload(value: *mut c_void) {
    unsafe {
        if value.is_null() {
            return;
        }
        let slot = Box::from_raw(value.cast::<*mut TcpListenerHandle>());
        if !slot.is_null() {
            drop(Box::from_raw(*slot));
        }
    }
}

unsafe extern "C" fn drop_u8_array_payload(value: *mut c_void) {
    unsafe {
        crate::async_payload::tyrus_drop_async_copy_array(value);
    }
}

unsafe extern "C" fn drop_u64_payload(value: *mut c_void) {
    unsafe {
        crate::async_payload::tyrus_drop_async_box(value);
    }
}

unsafe fn fulfill_u8_array(promise: *mut TyrusPromise, bytes: Vec<u8>) {
    unsafe {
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
}

unsafe fn fulfill_tcp_stream(promise: *mut TyrusPromise, stream: TcpStream) {
    unsafe {
        let (close_signal, _) = watch::channel(());
        let local_address = stream.local_addr().ok().map(|address| address.to_string());
        let peer_address = stream.peer_addr().ok().map(|address| address.to_string());
        let handle = Box::into_raw(Box::new(TcpStreamHandle {
            stream: Arc::new(Mutex::new(Some(stream))),
            local_address,
            peer_address,
            closed: AtomicBool::new(false),
            close_signal,
        }));
        let payload = Box::into_raw(Box::new(handle));
        crate::tyrus_promise_fulfill_owned(promise, payload.cast(), Some(drop_tcp_stream_payload));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_listen(
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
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
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_connect(
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
        let promise = crate::tyrus_promise_pending();
        let Ok(address) = (if address.is_null() {
            Err(())
        } else {
            Ok(address.as_str().to_owned())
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
            {
                crate::tyrus_promise_free(promise)
            };
        });
        promise
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_read(
    handle: *mut c_void,
    max_bytes: u32,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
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
                    match stream.as_mut() {
                        Some(stream) => stream.read(&mut buffer).await,
                        None => Err(streamed_error()),
                    }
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
                    {
                        fulfill_u8_array(promise, buffer)
                    };
                }
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                    reject(promise, "ERR_NET_TIMEOUT");
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
                    reject(promise, "ERR_NET_STREAMED");
                }
                Err(_) => reject(promise, "ERR_NET_READ"),
            }
            {
                crate::tyrus_promise_free(promise)
            };
        });
        promise
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_write(
    handle: *mut c_void,
    data: *const TyrusArray,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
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
                    match stream.as_mut() {
                        Some(stream) => stream.write(&bytes).await,
                        None => Err(streamed_error()),
                    }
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
                    crate::tyrus_promise_fulfill_owned(
                        promise,
                        value.cast(),
                        Some(drop_u64_payload),
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
                    reject(promise, "ERR_NET_STREAMED");
                }
                Err(_) => reject(promise, "ERR_NET_WRITE"),
            }
            crate::tyrus_promise_free(promise);
        });
        promise
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_shutdown(handle: *mut c_void) -> *mut TyrusPromise {
    unsafe {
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
            let result = match stream.lock().await.as_mut() {
                Some(stream) => stream.shutdown().await,
                None => Err(streamed_error()),
            };
            let promise = promise_address as *mut TyrusPromise;
            match result {
                Ok(()) => {
                    crate::tyrus_promise_fulfill(promise, std::ptr::null_mut(), None);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
                    reject(promise, "ERR_NET_STREAMED");
                }
                Err(_) => {
                    reject(promise, "ERR_NET_SHUTDOWN");
                }
            }
            crate::tyrus_promise_free(promise);
        });
        promise
    }
}

unsafe fn tcp_stream_address(handle: *mut c_void, peer: bool) -> TyrusString {
    unsafe {
        let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
            return TyrusString::null();
        };
        let address = if peer {
            handle.peer_address.as_deref()
        } else {
            handle.local_address.as_deref()
        };
        address.map_or_else(TyrusString::null, alloc_string)
    }
}

unsafe extern "C" fn drop_duplex_stream_payload(value: *mut c_void) {
    unsafe {
        if value.is_null() {
            return;
        }
        let stream = *Box::from_raw(value.cast::<*const crate::stream::TyrusDuplexStream>());
        crate::stream::tyrus_duplex_stream_free(stream);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_duplex(handle: *mut c_void) -> *mut TyrusPromise {
    unsafe {
        let promise = crate::tyrus_promise_pending();
        let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() else {
            reject(promise, "ERR_NET_CLOSED");
            return promise;
        };
        if handle.closed.load(Ordering::Acquire) {
            reject(promise, "ERR_NET_CLOSED");
            return promise;
        }
        let taken = match handle.stream.try_lock() {
            Ok(mut stream) => stream.take(),
            Err(_) => {
                reject(promise, "ERR_NET_BUSY");
                return promise;
            }
        };
        let Some(socket) = taken else {
            reject(promise, "ERR_NET_STREAMED");
            return promise;
        };
        let (mut read_half, mut write_half) = socket.into_split();
        let (readable, producer) = crate::stream::byte_readable_stream(TCP_STREAM_CAPACITY_BYTES);
        let (writable, consumer) = crate::stream::byte_writable_stream(TCP_STREAM_CAPACITY_BYTES);
        executor().spawn(async move {
            loop {
                let mut chunk = vec![0_u8; TCP_STREAM_CHUNK_BYTES];
                match read_half.read(&mut chunk).await {
                    Ok(0) => {
                        producer.close();
                        return;
                    }
                    Ok(length) => {
                        chunk.truncate(length);
                        if producer.write(chunk).await.is_err() {
                            return;
                        }
                    }
                    Err(_) => {
                        producer.fail();
                        return;
                    }
                }
            }
        });
        executor().spawn(async move {
            loop {
                match consumer.read().await {
                    Ok(Some(chunk)) => {
                        if write_half.write_all(&chunk).await.is_err() {
                            consumer.fail();
                            return;
                        }
                    }
                    Ok(None) => {
                        match write_half.shutdown().await {
                            Ok(()) => consumer.close(),
                            Err(_) => consumer.fail(),
                        }
                        return;
                    }
                    Err(_) => return,
                }
            }
        });
        let duplex = crate::stream::tyrus_duplex_stream_new(readable, writable);
        crate::stream::tyrus_readable_stream_free(readable);
        crate::stream::tyrus_writable_stream_free(writable);
        let payload = Box::into_raw(Box::new(duplex));
        crate::tyrus_promise_fulfill_owned(
            promise,
            payload.cast(),
            Some(drop_duplex_stream_payload),
        );
        promise
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_local_address(handle: *mut c_void) -> TyrusString {
    unsafe { tcp_stream_address(handle, false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_peer_address(handle: *mut c_void) -> TyrusString {
    unsafe { tcp_stream_address(handle, true) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_close(handle: *mut c_void) {
    unsafe {
        if let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() {
            handle.closed.store(true, Ordering::Release);
            let _ = handle.close_signal.send(());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_stream_free(handle: *mut c_void) {
    unsafe {
        if !handle.is_null() {
            drop(Box::from_raw(handle.cast::<TcpStreamHandle>()));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_listener_accept(
    handle: *mut c_void,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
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
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_listener_local_address(handle: *mut c_void) -> TyrusString {
    unsafe {
        let Some(handle) = handle.cast::<TcpListenerHandle>().as_ref() else {
            return TyrusString::null();
        };
        let Ok(listener) = handle.listener.try_lock() else {
            return TyrusString::null();
        };
        listener
            .local_addr()
            .ok()
            .map_or_else(TyrusString::null, |address| {
                alloc_string(&address.to_string())
            })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_listener_close(handle: *mut c_void) {
    unsafe {
        if let Some(handle) = handle.cast::<TcpListenerHandle>().as_ref() {
            handle.closed.store(true, Ordering::Release);
            let _ = handle.close_signal.send(());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_tcp_listener_free(handle: *mut c_void) {
    unsafe {
        if !handle.is_null() {
            drop(Box::from_raw(handle.cast::<TcpListenerHandle>()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream as StdTcpStream};
    use std::thread;
    use tyrus_string::TyrusString;

    #[test]
    fn every_code_this_file_rejects_with_has_its_own_message() {
        let source = include_str!("net_tcp.rs");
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
        let address = crate::strings::alloc_string(&address.to_string());
        let connect = unsafe { tyrus_net_tcp_connect(address.borrow(), std::ptr::null()) };
        unsafe { address.release() };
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

    #[tokio::test]
    async fn duplex_stream_half_close_keeps_the_read_side_alive() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = [0_u8; 4];
            stream.read_exact(&mut input).unwrap();
            assert_eq!(&input, b"ping");
            stream.write_all(b"pong").unwrap();
            let mut eof_probe = [0_u8; 1];
            assert_eq!(stream.read(&mut eof_probe).unwrap(), 0);
        });

        let address = crate::strings::alloc_string(&address.to_string());
        let connect = unsafe { tyrus_net_tcp_connect(address.borrow(), std::ptr::null()) };
        unsafe { address.release() };
        unsafe { crate::wait_until_settled(connect) };
        let payload = unsafe { crate::tyrus_promise_await(connect) };
        assert!(!payload.is_null());
        let handle = unsafe { *(payload.cast::<*mut TcpStreamHandle>()) };
        let duplex_promise = unsafe { tyrus_net_tcp_stream_duplex(handle.cast()) };
        unsafe { crate::wait_until_settled(duplex_promise) };
        let duplex_payload = unsafe { crate::tyrus_promise_await(duplex_promise) };
        assert!(!duplex_payload.is_null());
        let duplex = unsafe { *(duplex_payload.cast::<*const crate::stream::TyrusDuplexStream>()) };

        let readable = unsafe { crate::stream::tyrus_duplex_stream_readable(duplex) };
        let writable = unsafe { crate::stream::tyrus_duplex_stream_writable(duplex) };
        unsafe {
            crate::stream::write_byte_stream(writable, b"ping".to_vec())
                .await
                .unwrap();
            crate::stream::close_byte_writable_stream(writable)
                .await
                .unwrap();
        }
        let response = unsafe { crate::stream::read_byte_stream(readable).await.unwrap() };
        assert_eq!(response, Some(b"pong".to_vec()));
        let eof = unsafe { crate::stream::read_byte_stream(readable).await.unwrap() };
        assert_eq!(eof, None);

        unsafe {
            crate::stream::tyrus_readable_stream_free(readable);
            crate::stream::tyrus_writable_stream_free(writable);
            crate::tyrus_promise_free(duplex_promise);
            tyrus_net_tcp_stream_close(handle.cast());
            crate::tyrus_promise_free(connect);
        }
        server.join().unwrap();
    }

    #[test]
    fn listens_accepts_and_reports_its_local_address() {
        let address = TyrusString::literal("127.0.0.1:0");
        let listen = unsafe { tyrus_net_tcp_listen(address.borrow(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(listen) };
        let payload = unsafe { crate::tyrus_promise_await(listen) };
        assert!(!payload.is_null());
        let handle = unsafe { *(payload.cast::<*mut TcpListenerHandle>()) };
        let local = unsafe { tyrus_net_tcp_listener_local_address(handle.cast()) };
        assert!(!local.is_null());
        let local = unsafe {
            let text = local.as_str().to_owned();
            local.release();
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
            unsafe { address.release() };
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
        let address = TyrusString::literal("127.0.0.1:0");
        let listen = unsafe { tyrus_net_tcp_listen(address.borrow(), std::ptr::null()) };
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
        let address = crate::strings::alloc_string(&address.to_string());
        let connect = unsafe { tyrus_net_tcp_connect(address.borrow(), std::ptr::null()) };
        unsafe { address.release() };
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
        let address = crate::strings::alloc_string(&address.to_string());
        let connect = unsafe { tyrus_net_tcp_connect(address.borrow(), std::ptr::null()) };
        unsafe { address.release() };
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
        assert_eq!(unsafe { message.as_str() }, "ERR_NET_TIMEOUT");
        unsafe { crate::tyrus_promise_free(read) };
        unsafe { tyrus_net_tcp_stream_close(handle.cast()) };
        unsafe { crate::tyrus_promise_free(connect) };
        server.join().unwrap();
    }
}
