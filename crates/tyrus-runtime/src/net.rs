//! Native address parsing for `tyrus:net`.

use crate::strings::alloc_string;
use std::ffi::{c_char, CStr};
use std::net::IpAddr;

#[repr(C)]
pub struct IpAddress {
    pub address: *mut c_char,
    pub family: *mut c_char,
}

fn box_bytes(bytes: &[u8]) -> *mut c_char {
    let allocation = unsafe { libc::malloc(bytes.len()) };
    if allocation.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), allocation.cast::<u8>(), bytes.len());
    }
    allocation.cast()
}

/// Parses a textual IPv4 or IPv6 address and returns an owned `IpAddress?`.
/// Invalid UTF-8, invalid address text and allocation failure all produce the
/// absent optional value; this parser does not perform I/O and does not throw.
#[no_mangle]
pub unsafe extern "C" fn tyrus_net_parse_ip_address(input: *const c_char) -> *mut c_char {
    if input.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(input) = CStr::from_ptr(input).to_str() else {
        return std::ptr::null_mut();
    };
    let Ok(address) = input.parse::<IpAddr>() else {
        return std::ptr::null_mut();
    };
    let family = if address.is_ipv4() { "IPv4" } else { "IPv6" };
    let value = IpAddress {
        address: alloc_string(&address.to_string()),
        family: alloc_string(family),
    };
    if value.address.is_null() || value.family.is_null() {
        if !value.address.is_null() {
            libc::free(value.address.cast());
        }
        if !value.family.is_null() {
            libc::free(value.family.cast());
        }
        return std::ptr::null_mut();
    }
    let bytes = std::slice::from_raw_parts(
        (&value as *const IpAddress).cast::<u8>(),
        std::mem::size_of::<IpAddress>(),
    );
    let result = box_bytes(bytes);
    if result.is_null() {
        libc::free(value.address.cast());
        libc::free(value.family.cast());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::tyrus_net_parse_ip_address;
    use std::ffi::CString;

    #[test]
    fn parses_ipv4_and_ipv6_and_rejects_invalid_text() {
        for (input, expected_family, expected_address) in [
            ("127.0.0.1", "IPv4", "127.0.0.1"),
            ("2001:db8::1", "IPv6", "2001:db8::1"),
        ] {
            let input = CString::new(input).unwrap();
            let result = unsafe { tyrus_net_parse_ip_address(input.as_ptr()) };
            assert!(!result.is_null());
            let value = unsafe { &*result.cast::<super::IpAddress>() };
            let family = unsafe { std::ffi::CStr::from_ptr(value.family) };
            let address = unsafe { std::ffi::CStr::from_ptr(value.address) };
            assert_eq!(family.to_str().unwrap(), expected_family);
            assert_eq!(address.to_str().unwrap(), expected_address);
            unsafe {
                libc::free(value.address.cast());
                libc::free(value.family.cast());
                libc::free(result.cast());
            }
        }
        let invalid = CString::new("not-an-ip").unwrap();
        assert!(unsafe { tyrus_net_parse_ip_address(invalid.as_ptr()) }.is_null());
    }
}
