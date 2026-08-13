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
use tokio::net::TcpStream;
use tokio::sync::Mutex;

pub struct TcpStreamHandle {
    stream: Arc<Mutex<TcpStream>>,
    closed: AtomicBool,
}

fn reject(promise: *mut TyrusPromise, code: &'static str) {
    let message = alloc_string(code);
    unsafe { crate::tyrus_promise_reject_pending(promise, message) };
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

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_connect(address: *const c_char) -> *mut TyrusPromise {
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
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = TcpStream::connect(&address).await;
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(stream) => {
                let handle = Box::into_raw(Box::new(TcpStreamHandle {
                    stream: Arc::new(Mutex::new(stream)),
                    closed: AtomicBool::new(false),
                }));
                let payload = Box::into_raw(Box::new(handle));
                unsafe {
                    crate::tyrus_promise_fulfill_owned(
                        promise,
                        payload.cast(),
                        Some(drop_tcp_stream_payload),
                    );
                }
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
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let mut buffer = vec![0_u8; max_bytes as usize];
        let result = stream.lock().await.read(&mut buffer).await;
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(length) => {
                buffer.truncate(length);
                unsafe { fulfill_u8_array(promise, buffer) };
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
    crate::tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        let result = stream.lock().await.write_all(&bytes).await;
        let promise = promise_address as *mut TyrusPromise;
        match result {
            Ok(()) => {
                let value = Box::into_raw(Box::new(bytes.len() as u64));
                crate::tyrus_promise_fulfill_owned(promise, value.cast(), Some(drop_u64_payload));
            }
            Err(_) => reject(promise, "ERR_NET_WRITE"),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_tcp_stream_close(handle: *mut c_void) {
    if let Some(handle) = handle.cast::<TcpStreamHandle>().as_ref() {
        handle.closed.store(true, Ordering::Release);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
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
        let connect = unsafe { tyrus_net_tcp_connect(address.as_ptr()) };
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
        let write = unsafe { tyrus_net_tcp_stream_write(handle.cast(), &data) };
        unsafe { crate::wait_until_settled(write) };
        let written = unsafe { crate::tyrus_promise_await(write).cast::<u64>().read() };
        assert_eq!(written, 4);
        unsafe { crate::tyrus_promise_free(write) };

        let read = unsafe { tyrus_net_tcp_stream_read(handle.cast(), 4) };
        unsafe { crate::wait_until_settled(read) };
        let read_payload = unsafe { crate::tyrus_promise_await(read) };
        let output = unsafe { &*read_payload.cast::<TyrusArray>() };
        let bytes = unsafe { std::slice::from_raw_parts(output.data, output.length) };
        assert_eq!(bytes, b"pong");
        unsafe { crate::tyrus_promise_free(read) };
        unsafe { tyrus_net_tcp_stream_close(handle.cast()) };
        unsafe { crate::tyrus_promise_free(connect) };
        server.join().unwrap();
    }
}
