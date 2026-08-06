//! Runtime services for `tyrus:temporal`.
//!
//! Provides timezone lookup and temporal primitives exposed to generated
//! Tyrus programs through the C ABI.

use super::strings::alloc_string;
use jiff::{tz::TimeZone, Timestamp};
use std::ffi::{c_char, CStr};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instant {
    pub seconds: i64,
    pub nanoseconds: u32,
}

thread_local! {
    static LAST_TEMPORAL_ERROR: std::cell::Cell<Option<(&'static CStr, &'static CStr)>> =
        const { std::cell::Cell::new(None) };
}

fn set_temporal_error(code: &'static CStr, message: &'static CStr) {
    LAST_TEMPORAL_ERROR.with(|slot| slot.set(Some((code, message))));
}

#[repr(C)]
pub struct TemporalErrorTaken {
    pub code: *mut c_char,
    pub message: *mut c_char,
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_temporal_take_error(out: *mut TemporalErrorTaken) {
    LAST_TEMPORAL_ERROR.with(|slot| {
        if let Some((code, message)) = slot.take() {
            if !out.is_null() {
                unsafe {
                    (*out).code = code.as_ptr().cast_mut();
                    (*out).message = message.as_ptr().cast_mut();
                }
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn tyrus_temporal_timezone_from(name: *const c_char) -> i32 {
    if name.is_null() {
        set_temporal_error(
            c"ERR_TEMPORAL_INVALID_TIME_ZONE",
            c"time zone must not be null",
        );
        return 0;
    }
    let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str() else {
        set_temporal_error(
            c"ERR_TEMPORAL_INVALID_TIME_ZONE",
            c"time zone must be valid UTF-8",
        );
        return 0;
    };
    let Some(ordinal) = tyrus_temporal_data::ordinal(name) else {
        set_temporal_error(c"ERR_TEMPORAL_INVALID_TIME_ZONE", c"unknown IANA time zone");
        return 0;
    };
    if TimeZone::get(name).is_err() {
        set_temporal_error(
            c"ERR_TEMPORAL_UNAVAILABLE_TIME_ZONE",
            c"IANA time zone is not available in the runtime database",
        );
        return 0;
    }
    ordinal as i32
}

fn timezone_name(ordinal: i32) -> Option<&'static str> {
    tyrus_temporal_data::name(ordinal)
}

/// Returns the IANA timezone identifier for the given `TimeZone` ordinal,
/// or a null pointer if the ordinal is out of range.
/// The caller owns the returned C string and must free it with `free`.
#[no_mangle]
pub extern "C" fn tyrus_temporal_timezone_name(ordinal: i32) -> *mut c_char {
    let Some(name) = timezone_name(ordinal) else {
        return std::ptr::null_mut();
    };
    alloc_string(name)
}

/// Returns the UTC offset in seconds for the given `TimeZone` ordinal
/// at the specified Unix timestamp (seconds since epoch).
/// A negative offset means the timezone is behind UTC.
/// Returns 0 if the ordinal is out of range.
#[no_mangle]
pub extern "C" fn tyrus_temporal_timezone_offset(ordinal: i32, timestamp: i64) -> i32 {
    let Some(name) = timezone_name(ordinal) else {
        return 0;
    };
    let Ok(tz) = TimeZone::get(name) else {
        return 0;
    };
    let Ok(instant) = Timestamp::from_second(timestamp) else {
        return 0;
    };
    let zoned = instant.to_zoned(tz);
    zoned.offset().seconds()
}

/// Returns the number of supported IANA timezones.
#[no_mangle]
pub extern "C" fn tyrus_temporal_timezone_count() -> i32 {
    tyrus_temporal_data::TIME_ZONE_COUNT as i32
}

fn instant_from_timestamp(timestamp: Timestamp) -> Instant {
    let subsecond = timestamp.subsec_nanosecond();
    // Jiff exposes the fractional part with the sign of the timestamp. Keep
    // the public representation canonical: nanoseconds are always unsigned
    // and therefore negative instants borrow one second.
    let (seconds, nanoseconds) = if subsecond < 0 {
        (
            timestamp.as_second() - 1,
            (subsecond + 1_000_000_000) as u32,
        )
    } else {
        (timestamp.as_second(), subsecond as u32)
    };
    Instant {
        seconds,
        nanoseconds,
    }
}

fn timestamp_from_instant(instant: Instant) -> Result<Timestamp, ()> {
    let nanoseconds = i32::try_from(instant.nanoseconds).map_err(|_| ())?;
    Timestamp::new(instant.seconds, nanoseconds).map_err(|_| ())
}

#[no_mangle]
pub extern "C" fn tyrus_temporal_instant_now() -> Instant {
    instant_from_timestamp(Timestamp::now())
}

#[no_mangle]
pub extern "C" fn tyrus_temporal_instant_from_epoch_milliseconds(milliseconds: i64) -> Instant {
    match Timestamp::from_millisecond(milliseconds) {
        Ok(timestamp) => instant_from_timestamp(timestamp),
        Err(_) => {
            set_temporal_error(
                c"ERR_TEMPORAL_INVALID_INSTANT",
                c"epoch milliseconds are outside the supported instant range",
            );
            Instant {
                seconds: 0,
                nanoseconds: 0,
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn tyrus_temporal_instant_to_epoch_milliseconds(instant: Instant) -> i64 {
    let Ok(timestamp) = timestamp_from_instant(instant) else {
        set_temporal_error(
            c"ERR_TEMPORAL_INVALID_INSTANT",
            c"instant fields are outside the supported range",
        );
        return 0;
    };
    timestamp.as_millisecond()
}

#[no_mangle]
pub extern "C" fn tyrus_temporal_instant_to_string(instant: Instant) -> *mut c_char {
    let Ok(timestamp) = timestamp_from_instant(instant) else {
        set_temporal_error(
            c"ERR_TEMPORAL_INVALID_INSTANT",
            c"instant fields are outside the supported range",
        );
        return std::ptr::null_mut();
    };
    alloc_string(&timestamp.to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        tyrus_temporal_instant_from_epoch_milliseconds,
        tyrus_temporal_instant_to_epoch_milliseconds, tyrus_temporal_instant_to_string,
        tyrus_temporal_timezone_count, tyrus_temporal_timezone_name,
    };
    use std::ffi::CStr;

    #[test]
    fn exposes_paris_from_the_shared_catalog() {
        let mut ordinal = 0..tyrus_temporal_timezone_count();
        let paris = ordinal.find(|ordinal| {
            let pointer = tyrus_temporal_timezone_name(*ordinal);
            if pointer.is_null() {
                return false;
            }
            let name = unsafe { CStr::from_ptr(pointer) }
                .to_string_lossy()
                .into_owned();
            unsafe { libc::free(pointer.cast()) };
            name == "Europe/Paris"
        });

        assert!(paris.is_some());
    }

    #[test]
    fn rejects_unknown_timezone_with_a_stable_error() {
        let name = std::ffi::CString::new("Europe/NotARealZone").unwrap();
        assert_eq!(super::tyrus_temporal_timezone_from(name.as_ptr()), 0);

        let mut taken = super::TemporalErrorTaken {
            code: std::ptr::null_mut(),
            message: std::ptr::null_mut(),
        };
        unsafe { super::tyrus_temporal_take_error(&mut taken) };
        assert_eq!(
            unsafe { CStr::from_ptr(taken.code) }.to_str().unwrap(),
            "ERR_TEMPORAL_INVALID_TIME_ZONE"
        );
        assert_eq!(
            unsafe { CStr::from_ptr(taken.message) }.to_str().unwrap(),
            "unknown IANA time zone"
        );
    }

    #[test]
    fn round_trips_epoch_milliseconds_without_losing_the_millisecond() {
        let instant = tyrus_temporal_instant_from_epoch_milliseconds(-1);
        assert_eq!(tyrus_temporal_instant_to_epoch_milliseconds(instant), -1);
    }

    #[test]
    fn formats_an_instant_as_utc_iso_text() {
        let instant = tyrus_temporal_instant_from_epoch_milliseconds(0);
        let pointer = tyrus_temporal_instant_to_string(instant);
        let text = unsafe { CStr::from_ptr(pointer) }.to_str().unwrap();
        assert_eq!(text, "1970-01-01T00:00:00Z");
        unsafe { libc::free(pointer.cast()) };
    }
}
