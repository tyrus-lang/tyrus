use crate::abi::TyrusArray;
use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};
use tyrus_string::TyrusString;

fn rejection_text(code: &'static str) -> (&'static str, &'static str) {
    match code {
        "ERR_NET_PERMISSION" => (
            "ERR_NET_PERMISSION",
            "the operating system denied the ICMP operation",
        ),
        "ERR_NET_TIMEOUT" => ("ERR_NET_TIMEOUT", "the network probe timed out"),
        "ERR_NET_INVALID_ADDRESS" => ("ERR_NET_INVALID_ADDRESS", "the network address is invalid"),
        "ERR_NET_RESOLVE" => (
            "ERR_NET_RESOLVE",
            "the probe destination could not be resolved",
        ),
        "ERR_NET_UNSUPPORTED" => (
            "ERR_NET_UNSUPPORTED",
            "ICMP probes are unavailable on this platform",
        ),
        "ERR_NET_PROBE" => ("ERR_NET_PROBE", "the network probe failed"),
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

fn probe_timeout(timeout_ms: *const u64) -> Duration {
    unsafe { timeout_ms.as_ref() }.map_or_else(
        || Duration::from_secs(3),
        |value| Duration::from_millis(*value),
    )
}

fn resolve_ipv4(address: &str) -> Result<Ipv4Addr, &'static str> {
    (address, 0)
        .to_socket_addrs()
        .map_err(|_| "ERR_NET_RESOLVE")?
        .find_map(|address| match address {
            SocketAddr::V4(address) => Some(*address.ip()),
            SocketAddr::V6(_) => None,
        })
        .ok_or("ERR_NET_UNSUPPORTED")
}

#[cfg(target_os = "linux")]
struct Socket(libc::c_int);

#[cfg(target_os = "linux")]
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { libc::close(self.0) };
    }
}

#[cfg(target_os = "linux")]
fn errno_code() -> &'static str {
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::EPERM | libc::EACCES) => "ERR_NET_PERMISSION",
        Some(libc::ETIMEDOUT | libc::EAGAIN) => "ERR_NET_TIMEOUT",
        _ => "ERR_NET_PROBE",
    }
}

#[cfg(target_os = "linux")]
fn sockaddr(address: Ipv4Addr, port: u16) -> libc::sockaddr_in {
    libc::sockaddr_in {
        sin_family: libc::AF_INET as _,
        sin_port: port.to_be(),
        sin_addr: libc::in_addr {
            s_addr: u32::from_ne_bytes(address.octets()),
        },
        sin_zero: [0; 8],
    }
}

#[cfg(target_os = "linux")]
fn set_timeout(fd: libc::c_int, timeout: Duration) -> Result<(), &'static str> {
    let timeout = libc::timeval {
        tv_sec: timeout.as_secs() as _,
        tv_usec: timeout.subsec_micros() as _,
    };
    let result = unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            (&timeout as *const libc::timeval).cast(),
            std::mem::size_of::<libc::timeval>() as _,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(errno_code())
    }
}

#[cfg(target_os = "linux")]
fn checksum(bytes: &[u8]) -> u16 {
    let mut sum = 0_u32;
    for chunk in bytes.chunks(2) {
        sum += u16::from_be_bytes([chunk[0], *chunk.get(1).unwrap_or(&0)]) as u32;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(target_os = "linux")]
fn ping_ipv4(address: Ipv4Addr, timeout: Duration) -> Result<u64, &'static str> {
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) };
    if fd < 0 {
        return Err(errno_code());
    }
    let socket = Socket(fd);
    set_timeout(socket.0, timeout)?;
    let target = sockaddr(address, 0);
    if unsafe {
        libc::connect(
            socket.0,
            (&target as *const libc::sockaddr_in).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as _,
        )
    } != 0
    {
        return Err(errno_code());
    }
    let mut packet = [0_u8; 8];
    packet[0] = 8;
    packet[5] = 1;
    let checksum = checksum(&packet).to_be_bytes();
    packet[2..4].copy_from_slice(&checksum);
    let started = Instant::now();
    if unsafe { libc::send(socket.0, packet.as_ptr().cast(), packet.len(), 0) }
        != packet.len() as isize
    {
        return Err(errno_code());
    }
    let mut response = [0_u8; 1024];
    if unsafe { libc::recv(socket.0, response.as_mut_ptr().cast(), response.len(), 0) } < 0 {
        return Err(errno_code());
    }
    Ok(started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64)
}

#[cfg(target_os = "linux")]
fn traceroute_ipv4(address: Ipv4Addr, timeout: Duration) -> Result<Vec<String>, &'static str> {
    let icmp_fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
    if icmp_fd < 0 {
        return Err(errno_code());
    }
    let icmp = Socket(icmp_fd);
    set_timeout(icmp.0, timeout)?;
    let udp_fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_UDP) };
    if udp_fd < 0 {
        return Err(errno_code());
    }
    let udp = Socket(udp_fd);
    let mut hops = Vec::new();
    for ttl in 1_i32..=30 {
        if unsafe {
            libc::setsockopt(
                udp.0,
                libc::IPPROTO_IP,
                libc::IP_TTL,
                (&ttl as *const i32).cast(),
                std::mem::size_of::<i32>() as _,
            )
        } != 0
        {
            return Err(errno_code());
        }
        let target = sockaddr(address, 33_434_u16.saturating_add(ttl as u16));
        let payload = [0_u8; 1];
        if unsafe {
            libc::sendto(
                udp.0,
                payload.as_ptr().cast(),
                payload.len(),
                0,
                (&target as *const libc::sockaddr_in).cast(),
                std::mem::size_of::<libc::sockaddr_in>() as _,
            )
        } < 0
        {
            return Err(errno_code());
        }
        let mut source: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        let mut source_len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
        let mut packet = [0_u8; 1500];
        let received = unsafe {
            libc::recvfrom(
                icmp.0,
                packet.as_mut_ptr().cast(),
                packet.len(),
                0,
                (&mut source as *mut libc::sockaddr_in).cast(),
                &mut source_len,
            )
        };
        if received < 0 {
            if errno_code() == "ERR_NET_TIMEOUT" {
                hops.push("*".to_string());
                continue;
            }
            return Err(errno_code());
        }
        let hop = Ipv4Addr::from(source.sin_addr.s_addr.to_ne_bytes()).to_string();
        hops.push(hop);
        let header_len = ((packet[0] & 0x0f) as usize).saturating_mul(4);
        if received as usize > header_len && packet[header_len] == 3 {
            break;
        }
    }
    Ok(hops)
}

#[cfg(not(target_os = "linux"))]
fn ping_ipv4(_address: Ipv4Addr, _timeout: Duration) -> Result<u64, &'static str> {
    Err("ERR_NET_UNSUPPORTED")
}

#[cfg(not(target_os = "linux"))]
fn traceroute_ipv4(_address: Ipv4Addr, _timeout: Duration) -> Result<Vec<String>, &'static str> {
    Err("ERR_NET_UNSUPPORTED")
}

unsafe fn fulfill_string_array(promise: *mut TyrusPromise, values: Vec<String>) {
    unsafe {
        let mut strings = Vec::<TyrusString>::with_capacity(values.len());
        for value in values {
            let string = alloc_string(&value);
            if string.is_null() {
                for previous in strings {
                    previous.release();
                }
                reject(promise, "ERR_NET_PROBE");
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
}

unsafe fn input(address: TyrusString) -> Result<String, &'static str> {
    unsafe {
        if address.is_null() {
            return Err("ERR_NET_INVALID_ADDRESS");
        }
        Ok(address.as_str().to_owned())
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_ping(
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
        let promise = crate::tyrus_promise_pending();
        let address = match input(address) {
            Ok(address) => address,
            Err(code) => {
                reject(promise, code);
                return promise;
            }
        };
        let timeout = probe_timeout(timeout_ms);
        crate::tyrus_promise_retain(promise);
        let promise_address = promise as usize;
        executor().spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                resolve_ipv4(&address).and_then(|address| ping_ipv4(address, timeout))
            })
            .await;
            let promise = promise_address as *mut TyrusPromise;
            match result {
                Ok(Ok(rtt)) => {
                    let value = Box::into_raw(Box::new(rtt));
                    crate::tyrus_promise_fulfill_owned(
                        promise,
                        value.cast(),
                        Some(crate::async_payload::tyrus_drop_async_box),
                    );
                }
                Ok(Err(code)) => reject(promise, code),
                Err(_) => reject(promise, "ERR_NET_PROBE"),
            }
            crate::tyrus_promise_free(promise);
        });
        promise
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_net_traceroute(
    address: TyrusString,
    timeout_ms: *const u64,
) -> *mut TyrusPromise {
    unsafe {
        let promise = crate::tyrus_promise_pending();
        let address = match input(address) {
            Ok(address) => address,
            Err(code) => {
                reject(promise, code);
                return promise;
            }
        };
        let timeout = probe_timeout(timeout_ms);
        crate::tyrus_promise_retain(promise);
        let promise_address = promise as usize;
        executor().spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                resolve_ipv4(&address).and_then(|address| traceroute_ipv4(address, timeout))
            })
            .await;
            let promise = promise_address as *mut TyrusPromise;
            match result {
                Ok(Ok(hops)) => fulfill_string_array(promise, hops),
                Ok(Err(code)) => reject(promise, code),
                Err(_) => reject(promise, "ERR_NET_PROBE"),
            }
            crate::tyrus_promise_free(promise);
        });
        promise
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tyrus_net_supports_icmp() -> bool {
    #[cfg(target_os = "linux")]
    {
        let ping = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) };
        let trace = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
        if ping >= 0 {
            unsafe { libc::close(ping) };
        }
        if trace >= 0 {
            unsafe { libc::close(trace) };
        }
        ping >= 0 && trace >= 0
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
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

    #[test]
    fn every_code_this_file_rejects_with_has_its_own_message() {
        let source = include_str!("net_probe.rs");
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
    fn probe_input_is_validated_before_the_background_operation() {
        let address = TyrusString::literal("invalid host\n");
        let ping = unsafe { tyrus_net_ping(address.borrow(), std::ptr::null()) };
        let trace = unsafe { tyrus_net_traceroute(address.borrow(), std::ptr::null()) };
        for promise in [ping, trace] {
            unsafe { crate::wait_until_settled(promise) };
            assert_eq!(promise_error_code(promise), "ERR_NET_RESOLVE");
            unsafe { crate::tyrus_promise_free(promise) };
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_icmp_capability_matches_ping_socket_access() {
        let ping = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) };
        let trace = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
        let expected = ping >= 0 && trace >= 0;
        if ping >= 0 {
            unsafe { libc::close(ping) };
        }
        if trace >= 0 {
            unsafe { libc::close(trace) };
        }
        assert_eq!(tyrus_net_supports_icmp(), expected);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ping_loopback_when_the_ping_socket_is_permitted() {
        let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) };
        if fd < 0 {
            return;
        }
        unsafe { libc::close(fd) };
        let address = TyrusString::literal("127.0.0.1");
        let timeout = 1_000_u64;
        let promise = unsafe { tyrus_net_ping(address.borrow(), &timeout) };
        unsafe { crate::wait_until_settled(promise) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(promise) },
            crate::TYRUS_PROMISE_FULFILLED
        );
        let _rtt = unsafe { crate::tyrus_promise_await(promise).cast::<u64>().read() };
        unsafe { crate::tyrus_promise_free(promise) };
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn traceroute_loopback_when_full_probe_capability_is_permitted() {
        if !tyrus_net_supports_icmp() {
            return;
        }
        let address = TyrusString::literal("127.0.0.1");
        let timeout = 1_000_u64;
        let promise = unsafe { tyrus_net_traceroute(address.borrow(), &timeout) };
        unsafe { crate::wait_until_settled(promise) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(promise) },
            crate::TYRUS_PROMISE_FULFILLED
        );
        let array = unsafe { &*crate::tyrus_promise_await(promise).cast::<TyrusArray>() };
        assert!(!array.data.is_null());
        assert_ne!(array.length, 0);
        unsafe { crate::tyrus_promise_free(promise) };
    }
}
