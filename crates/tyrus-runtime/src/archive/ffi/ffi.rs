use super::{
    list, pack, unpack, ArchiveFailure, ArchiveResult, EntryInfo, PackOptions, Summary,
    UnpackOptions, ERR_ALLOCATION_FAILED, ERR_INVALID_OPTION,
};
use crate::abi::TyrusArray;
use crate::executor::executor;
use crate::promise::TyrusPromise;
use crate::strings::alloc_string;
use std::ffi::c_void;
use tyrus_string::TyrusString;

/// Layout of `PackOptions` as the compiler lowers it: every field is optional,
/// so each is a pointer to its value, null when the field was omitted.
#[repr(C)]
pub struct PackOptionsFfi {
    pub level: *const i32,
    pub overwrite: *const bool,
    pub exclude: *const TyrusArray,
    pub prefix: *const TyrusString,
    pub reproducible: *const bool,
    pub timeout_ms: *const u64,
}

#[repr(C)]
pub struct UnpackOptionsFfi {
    pub overwrite: *const bool,
    pub strip_components: *const u32,
    pub max_entries: *const u64,
    pub max_bytes: *const u64,
    pub max_ratio: *const u32,
    pub timeout_ms: *const u64,
}

#[repr(C)]
pub struct ArchiveSummaryFfi {
    pub entries: u64,
    pub bytes: u64,
}

#[repr(C)]
pub struct ArchiveEntryFfi {
    pub name: TyrusString,
    pub kind: i32,
    pub size: u64,
    pub compressed_size: *mut u64,
}

/// Layout of `ArchiveError`. `entry` is a `string?`, boxed like every
/// optional: a `malloc`ed `TyrusString`, or null when absent.
#[repr(C)]
pub struct ArchiveErrorFfi {
    pub code: TyrusString,
    pub message: TyrusString,
    pub entry: *mut TyrusString,
}

/// The tag a typed `catch (error: ArchiveError)` compares against: FNV-1a of
/// the type's spelling, the same hash the compiler assigns to thrown types.
pub(crate) const ARCHIVE_ERROR_TAG: u64 = fnv1a(b"ArchiveError");

const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        index += 1;
    }
    hash
}

unsafe fn owned_text(value: &TyrusString) -> Option<String> {
    (!value.is_null()).then(|| crate::path::resolve(value.as_str()))
}

unsafe fn read_string_array(array: *const TyrusArray) -> Vec<String> {
    let Some(array) = array.as_ref() else {
        return Vec::new();
    };
    if array.data.is_null() {
        return Vec::new();
    }
    std::slice::from_raw_parts(array.data.cast::<TyrusString>(), array.length)
        .iter()
        .filter(|value| !value.is_null())
        .map(|value| value.as_str().to_owned())
        .collect()
}

unsafe fn read_pack_options(options: *const PackOptionsFfi) -> PackOptions {
    let Some(options) = options.as_ref() else {
        return PackOptions::default();
    };
    PackOptions {
        level: options.level.as_ref().copied(),
        overwrite: options.overwrite.as_ref().copied().unwrap_or(false),
        exclude: read_string_array(options.exclude),
        prefix: options
            .prefix
            .as_ref()
            .filter(|prefix| !prefix.is_null())
            .map(|prefix| prefix.as_str().to_owned()),
        reproducible: options.reproducible.as_ref().copied().unwrap_or(false),
        timeout_ms: options.timeout_ms.as_ref().copied(),
    }
}

unsafe fn read_unpack_options(options: *const UnpackOptionsFfi) -> UnpackOptions {
    let Some(options) = options.as_ref() else {
        return UnpackOptions::default();
    };
    UnpackOptions {
        overwrite: options.overwrite.as_ref().copied().unwrap_or(false),
        strip_components: options.strip_components.as_ref().copied().unwrap_or(0),
        max_entries: options.max_entries.as_ref().copied(),
        max_bytes: options.max_bytes.as_ref().copied(),
        max_ratio: options.max_ratio.as_ref().copied(),
        timeout_ms: options.timeout_ms.as_ref().copied(),
    }
}

unsafe extern "C" fn drop_archive_error(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let error = value.cast::<ArchiveErrorFfi>();
    std::ptr::replace(&mut (*error).code, TyrusString::null()).release();
    std::ptr::replace(&mut (*error).message, TyrusString::null()).release();
    let entry = (*error).entry;
    if !entry.is_null() {
        std::ptr::replace(entry, TyrusString::null()).release();
        libc::free(entry.cast());
    }
    libc::free(value);
}

unsafe fn box_optional_string(value: &str) -> *mut TyrusString {
    let string = alloc_string(value);
    if string.is_null() {
        return std::ptr::null_mut();
    }
    let storage = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if storage.is_null() {
        string.release();
        return std::ptr::null_mut();
    }
    std::ptr::write(storage, string);
    storage
}

/// Rejects with the structured `code`/`message` every `catch` can read, and
/// attaches the full `ArchiveError`, `entry` included, for a typed catch.
/// Both texts are static literals; only `entry` allocates, and a failed
/// allocation just leaves it absent.
unsafe fn reject(promise: *mut TyrusPromise, failure: &ArchiveFailure) {
    let error = libc::malloc(std::mem::size_of::<ArchiveErrorFfi>()).cast::<ArchiveErrorFfi>();
    if !error.is_null() {
        std::ptr::write(
            error,
            ArchiveErrorFfi {
                code: TyrusString::literal(failure.code),
                message: TyrusString::literal(failure.message()),
                entry: failure
                    .entry
                    .as_deref()
                    .map_or(std::ptr::null_mut(), |entry| box_optional_string(entry)),
            },
        );
        crate::tyrus_promise_attach_thrown(
            promise,
            ARCHIVE_ERROR_TAG,
            error.cast(),
            Some(drop_archive_error),
        );
    }
    crate::tyrus_promise_reject_pending_structured(
        promise,
        TyrusString::literal(failure.code),
        TyrusString::literal(failure.message()),
    );
}

unsafe extern "C" fn drop_summary(value: *mut c_void) {
    libc::free(value);
}

unsafe fn fulfill_summary(promise: *mut TyrusPromise, summary: Summary) {
    let payload =
        libc::malloc(std::mem::size_of::<ArchiveSummaryFfi>()).cast::<ArchiveSummaryFfi>();
    if payload.is_null() {
        reject(promise, &ArchiveFailure::new(ERR_ALLOCATION_FAILED));
        return;
    }
    std::ptr::write(
        payload,
        ArchiveSummaryFfi {
            entries: summary.entries,
            bytes: summary.bytes,
        },
    );
    crate::tyrus_promise_fulfill_owned(promise, payload.cast(), Some(drop_summary));
}

unsafe fn release_entries(data: *mut ArchiveEntryFfi, length: usize) {
    for index in 0..length {
        let entry = data.add(index);
        std::ptr::replace(&mut (*entry).name, TyrusString::null()).release();
        if !(*entry).compressed_size.is_null() {
            libc::free((*entry).compressed_size.cast());
        }
    }
    libc::free(data.cast());
}

unsafe extern "C" fn drop_entry_array(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let array = &*value.cast::<TyrusArray>();
    if !array.data.is_null() {
        release_entries(array.data.cast(), array.length);
    }
    libc::free(value);
}

unsafe fn build_entry(info: &EntryInfo) -> Option<ArchiveEntryFfi> {
    let name = alloc_string(&info.name);
    if name.is_null() {
        return None;
    }
    let compressed_size = match info.compressed_size {
        Some(size) => {
            let slot = libc::malloc(std::mem::size_of::<u64>()).cast::<u64>();
            if slot.is_null() {
                name.release();
                return None;
            }
            std::ptr::write(slot, size);
            slot
        }
        None => std::ptr::null_mut(),
    };
    Some(ArchiveEntryFfi {
        name,
        kind: info.kind as i32,
        size: info.size,
        compressed_size,
    })
}

unsafe fn fulfill_entries(promise: *mut TyrusPromise, entries: &[EntryInfo]) {
    let allocation_failed = || ArchiveFailure::new(ERR_ALLOCATION_FAILED);
    let bytes = std::mem::size_of::<ArchiveEntryFfi>() * entries.len().max(1);
    let data = libc::malloc(bytes).cast::<ArchiveEntryFfi>();
    if data.is_null() {
        reject(promise, &allocation_failed());
        return;
    }
    for (index, info) in entries.iter().enumerate() {
        let Some(entry) = build_entry(info) else {
            release_entries(data, index);
            reject(promise, &allocation_failed());
            return;
        };
        std::ptr::write(data.add(index), entry);
    }
    let array = libc::malloc(std::mem::size_of::<TyrusArray>()).cast::<TyrusArray>();
    if array.is_null() {
        release_entries(data, entries.len());
        reject(promise, &allocation_failed());
        return;
    }
    std::ptr::write(
        array,
        TyrusArray {
            data: data.cast(),
            length: entries.len(),
            capacity: entries.len().max(1),
        },
    );
    crate::tyrus_promise_fulfill_owned(promise, array.cast(), Some(drop_entry_array));
}

/// Runs `work` on the blocking pool and settles `promise` with its outcome.
/// Archive work is disk- and CPU-bound, so it never runs on the executor
/// threads that poll the program's own async functions.
unsafe fn settle_in_background<T, W, F>(work: W, fulfill: F) -> *mut TyrusPromise
where
    T: Send + 'static,
    W: FnOnce() -> ArchiveResult<T> + Send + 'static,
    F: FnOnce(*mut TyrusPromise, T) + Send + 'static,
{
    let promise = crate::tyrus_promise_pending();
    crate::tyrus_promise_retain(promise);
    let address = promise as usize;
    executor().spawn(async move {
        let outcome = tokio::task::spawn_blocking(work).await;
        let promise = address as *mut TyrusPromise;
        match outcome {
            Ok(Ok(value)) => fulfill(promise, value),
            Ok(Err(failure)) => reject(promise, &failure),
            Err(_) => reject(promise, &ArchiveFailure::new(super::ERR_IO)),
        }
        crate::tyrus_promise_free(promise);
    });
    promise
}

unsafe fn invalid_argument() -> *mut TyrusPromise {
    settle_in_background(
        || Err::<(), _>(ArchiveFailure::new(ERR_INVALID_OPTION)),
        |_, ()| {},
    )
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_archive_pack(
    source: TyrusString,
    destination: TyrusString,
    options: *const PackOptionsFfi,
) -> *mut TyrusPromise {
    let (Some(source), Some(destination)) = (owned_text(&source), owned_text(&destination)) else {
        return invalid_argument();
    };
    let options = read_pack_options(options);
    settle_in_background(
        move || pack(&source, &destination, &options),
        |promise, summary| fulfill_summary(promise, summary),
    )
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_archive_list(
    archive: TyrusString,
    options: *const UnpackOptionsFfi,
) -> *mut TyrusPromise {
    let Some(archive) = owned_text(&archive) else {
        return invalid_argument();
    };
    let options = read_unpack_options(options);
    settle_in_background(
        move || list(&archive, &options),
        |promise, entries: Vec<EntryInfo>| fulfill_entries(promise, &entries),
    )
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_archive_unpack(
    archive: TyrusString,
    destination: TyrusString,
    options: *const UnpackOptionsFfi,
) -> *mut TyrusPromise {
    let (Some(archive), Some(destination)) = (owned_text(&archive), owned_text(&destination))
    else {
        return invalid_argument();
    };
    let options = read_unpack_options(options);
    settle_in_background(
        move || unpack(&archive, &destination, &options),
        |promise, summary| fulfill_summary(promise, summary),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_tag_is_the_fnv1a_hash_the_compiler_uses() {
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(ARCHIVE_ERROR_TAG, 0xad09_27d7_b0d9_d151);
    }

    #[test]
    fn a_rejection_carries_code_message_and_entry() {
        let scratch =
            std::env::temp_dir().join(format!("tyrus-archive-ffi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&scratch).unwrap();
        let archive = scratch.join("missing.zip").to_string_lossy().into_owned();
        let destination = scratch.join("out").to_string_lossy().into_owned();
        let promise = unsafe {
            tyrus_archive_unpack(
                TyrusString::lend(&archive).unwrap(),
                TyrusString::lend(&destination).unwrap(),
                std::ptr::null(),
            )
        };
        unsafe { crate::wait_until_settled(promise) };
        assert_eq!(
            unsafe { crate::tyrus_promise_state(promise) },
            crate::TYRUS_PROMISE_REJECTED
        );
        let code = unsafe { crate::tyrus_promise_error_code(promise) };
        assert_eq!(unsafe { code.as_str() }, "ERR_ARCHIVE_NOT_FOUND");
        assert_eq!(
            unsafe { crate::tyrus_promise_error_thrown_tag(promise) },
            ARCHIVE_ERROR_TAG
        );
        let error =
            unsafe { &*crate::tyrus_promise_error_thrown_data(promise).cast::<ArchiveErrorFfi>() };
        assert_eq!(unsafe { error.code.as_str() }, "ERR_ARCHIVE_NOT_FOUND");
        assert!(error.entry.is_null());
        unsafe { crate::tyrus_promise_free(promise) };
        let _ = std::fs::remove_dir_all(scratch);
    }

    #[test]
    fn pack_and_list_fulfill_with_their_payloads() {
        let scratch =
            std::env::temp_dir().join(format!("tyrus-archive-ffi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(scratch.join("src")).unwrap();
        std::fs::write(scratch.join("src/a.txt"), b"hello").unwrap();
        let source = scratch.join("src").to_string_lossy().into_owned();
        let archive = scratch.join("a.tar.gz").to_string_lossy().into_owned();
        let promise = unsafe {
            tyrus_archive_pack(
                TyrusString::lend(&source).unwrap(),
                TyrusString::lend(&archive).unwrap(),
                std::ptr::null(),
            )
        };
        unsafe { crate::wait_until_settled(promise) };
        let summary = unsafe { crate::promise::tyrus_promise_await(promise) };
        let summary = unsafe { &*summary.cast::<ArchiveSummaryFfi>() };
        assert_eq!((summary.entries, summary.bytes), (1, 5));
        unsafe { crate::tyrus_promise_free(promise) };

        let promise =
            unsafe { tyrus_archive_list(TyrusString::lend(&archive).unwrap(), std::ptr::null()) };
        unsafe { crate::wait_until_settled(promise) };
        let array = unsafe { crate::promise::tyrus_promise_await(promise) };
        let array = unsafe { &*array.cast::<TyrusArray>() };
        assert_eq!(array.length, 1);
        let entry = unsafe { &*array.data.cast::<ArchiveEntryFfi>() };
        assert_eq!(unsafe { entry.name.as_str() }, "a.txt");
        assert_eq!(entry.kind, 0);
        assert!(entry.compressed_size.is_null());
        unsafe { crate::tyrus_promise_free(promise) };
        let _ = std::fs::remove_dir_all(scratch);
    }
}
