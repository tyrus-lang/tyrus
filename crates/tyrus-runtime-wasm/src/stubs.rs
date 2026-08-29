//! Stubs for modules unavailable in the WASM sandbox.
//! All functions return an error indicator or safe default.

use tyrus_string::TyrusString;

/// An optional payload as it crosses the ABI: a pointer to a slot holding the
/// value, or null for absence. Mirrors `os::BoxedPayload` on the native side.
pub(crate) type BoxedPayload = *mut std::ffi::c_void;

/// Boxes a `string` the way `os::box_optional_string` does natively: a slot
/// holding the value, with null standing for absence. The size comes from the
/// type so the two sides cannot drift.
fn box_value_string(value: &str) -> BoxedPayload {
    // Declared rather than reached through `libc`, which has no `malloc` for
    // `wasm32-unknown-unknown`: on wasm this resolves to this crate's own
    // export over `dlmalloc`, and on the host — where these tests run — to the
    // system's. The box is freed with `free`, so it has to come from the
    // matching allocator, which is exactly what the C symbols guarantee.
    extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }
    let storage = unsafe { malloc(std::mem::size_of::<TyrusString>()) } as *mut TyrusString;
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::write(storage, crate::strings::alloc_string(value)) };
    storage.cast()
}
use std::ffi::{c_char, c_void};
use std::ptr;

// ── format string processor ─────────────────────────────────────────────────

/// Trait for writing formatted bytes — implemented by stdout/stderr targets and
/// by a memory buffer for `snprintf`/`sprintf`.
///
/// Only the libc shims use these, and those exist solely on `wasm32`: defining
/// them on the host would hijack the test process's own libc.
#[cfg(target_arch = "wasm32")]
pub(crate) trait ByteSink {
    unsafe fn write_slice(&mut self, bytes: &[u8]);
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub(crate) enum OutputTarget {
    Stdout,
    Stderr,
}

#[cfg(target_arch = "wasm32")]
impl ByteSink for OutputTarget {
    #[inline]
    unsafe fn write_slice(&mut self, bytes: &[u8]) {
        match self {
            OutputTarget::Stdout => crate::output::write_stdout(bytes),
            OutputTarget::Stderr => crate::output::write_stderr(bytes),
        }
    }
}

/// Writer that appends to a fixed-size memory buffer, tracking bytes written.
#[cfg(target_arch = "wasm32")]
struct BufWriter {
    ptr: *mut u8,
    capacity: usize,
    pos: usize,
}

#[cfg(target_arch = "wasm32")]
impl ByteSink for BufWriter {
    #[inline]
    unsafe fn write_slice(&mut self, bytes: &[u8]) {
        let remaining = self.capacity.saturating_sub(self.pos);
        let copy_len = bytes.len().min(remaining);
        if copy_len > 0 {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr.add(self.pos), copy_len);
        }
        self.pos += bytes.len();
    }
}

/// Write an i64 as a decimal string to any sink. Returns bytes written.
#[cfg(target_arch = "wasm32")]
unsafe fn emit_i64(sink: &mut impl ByteSink, mut val: i64) -> i32 {
    let mut buf = [0u8; 24];
    let mut pos = 24;
    let negative = val < 0;
    if negative {
        val = -val;
    }
    let mut n = val as u64;
    if n == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while n > 0 {
            pos -= 1;
            buf[pos] = b'0' + (n % 10) as u8;
            n /= 10;
        }
    }
    if negative {
        pos -= 1;
        buf[pos] = b'-';
    }
    let len = 24 - pos;
    sink.write_slice(&buf[pos..24]);
    len as i32
}

/// Write a u64 as a decimal string to any sink. Returns bytes written.
#[cfg(target_arch = "wasm32")]
unsafe fn emit_u64(sink: &mut impl ByteSink, mut val: u64) -> i32 {
    let mut buf = [0u8; 24];
    let mut pos = 24;
    if val == 0 {
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while val > 0 {
            pos -= 1;
            buf[pos] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    let len = 24 - pos;
    sink.write_slice(&buf[pos..24]);
    len as i32
}

/// Core printf-style formatter. Processes %s, %d, %u, %lld, %llu, %%.
/// Returns number of bytes written.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string; `varargs` must point to
/// the stack-passed variadic arguments matching the format specifiers.
#[cfg(target_arch = "wasm32")]
unsafe fn format_into(
    sink: &mut impl ByteSink,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    if format.is_null() {
        return 0;
    }
    let mut written = 0i32;
    let mut arg_ptr = varargs as *const u8;
    let mut i = 0;
    loop {
        let ch = *format.add(i) as u8;
        if ch == 0 {
            break;
        }
        if ch == b'%' {
            i += 1;
            let spec = *format.add(i) as u8;
            match spec {
                b's' => {
                    let s_ptr = *(arg_ptr as *const *const c_char);
                    arg_ptr = arg_ptr.add(4);
                    if s_ptr.is_null() {
                        sink.write_slice(b"(null)");
                        written += 7;
                    } else {
                        let mut slen = 0;
                        while *s_ptr.add(slen) != 0 {
                            slen += 1;
                        }
                        if slen > 0 {
                            sink.write_slice(core::slice::from_raw_parts(s_ptr as *const u8, slen));
                        }
                        written += slen as i32;
                    }
                }
                b'd' | b'i' => {
                    let val = *(arg_ptr as *const i32);
                    arg_ptr = arg_ptr.add(4);
                    written += emit_i64(sink, val as i64);
                }
                b'u' => {
                    let val = *(arg_ptr as *const u32);
                    arg_ptr = arg_ptr.add(4);
                    written += emit_u64(sink, val as u64);
                }
                b'l' => {
                    i += 1;
                    let spec2 = *format.add(i) as u8;
                    if spec2 == b'l' {
                        i += 1;
                        let spec3 = *format.add(i) as u8;
                        match spec3 {
                            b'd' | b'i' => {
                                let val = (arg_ptr as *const i64).read_unaligned();
                                arg_ptr = arg_ptr.add(8);
                                written += emit_i64(sink, val);
                            }
                            b'u' => {
                                let val = (arg_ptr as *const u64).read_unaligned();
                                arg_ptr = arg_ptr.add(8);
                                written += emit_u64(sink, val);
                            }
                            _ => {
                                sink.write_slice(b"%ll");
                                written += 3;
                            }
                        }
                    } else {
                        sink.write_slice(b"%");
                        written += 1;
                        sink.write_slice(core::slice::from_ref(&spec2));
                        written += 1;
                    }
                }
                b'%' => {
                    sink.write_slice(b"%");
                    written += 1;
                }
                _ => {
                    sink.write_slice(b"%");
                    written += 1;
                    sink.write_slice(core::slice::from_ref(&spec));
                    written += 1;
                }
            }
        } else {
            let start = i;
            loop {
                let c = *format.add(i) as u8;
                if c == 0 || c == b'%' {
                    break;
                }
                i += 1;
            }
            let slice = core::slice::from_raw_parts(format.add(start) as *const u8, i - start);
            sink.write_slice(slice);
            written += (i - start) as i32;
            continue;
        }
        i += 1;
    }
    written
}

// ── libc stubs needed by codegen ─────────────────────────────────────────────

/// Minimal printf implementation for WASM sandbox.
/// Accepts 2 args because LLVM lowers `printf(ptr, ...)` to `(ptr, ptr) -> i32`
/// on wasm32 — second ptr is the hidden variadic args pointer.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn printf(format: *const c_char, varargs: *const c_void) -> i32 {
    let mut sink = OutputTarget::Stdout;
    format_into(&mut sink, format, varargs)
}

/// Minimal fprintf for WASM sandbox.
/// Accepts 3 args to match LLVM lowering of `fprintf(ptr, ptr, ...)`.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn fprintf(
    _stream: *mut c_void,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    let mut sink = OutputTarget::Stdout;
    format_into(&mut sink, format, varargs)
}

/// Minimal dprintf for WASM sandbox.
/// Matches libc signature: `dprintf(int fd, const char *format, ...)`.
/// fd=2 (stderr) writes to stderr capture; all other fds go to stdout.
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn dprintf(fd: i32, format: *const c_char, varargs: *const c_void) -> i32 {
    let mut sink = if fd == 2 {
        OutputTarget::Stderr
    } else {
        OutputTarget::Stdout
    };
    format_into(&mut sink, format, varargs)
}

/// Minimal sprintf for WASM sandbox.
/// Writes formatted output to `buf`. Processes format specifiers like printf.
///
/// # Safety
/// `buf` must be writable, `format` must be valid.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn sprintf(
    buf: *mut c_char,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    if buf.is_null() {
        return 0;
    }
    let mut sink = BufWriter {
        ptr: buf as *mut u8,
        capacity: usize::MAX,
        pos: 0,
    };
    let written = format_into(&mut sink, format, varargs);
    *buf.add(sink.pos) = 0;
    written
}

/// Minimal snprintf for WASM sandbox.
/// LLVM declares `snprintf(ptr, i64, ptr, ...)` — size is i64 on wasm32.
/// When buf is null or size is 0, returns the number of bytes that would
/// have been written (measurement mode used by template strings).
///
/// # Safety
/// `format` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn snprintf(
    buf: *mut c_char,
    size: i64,
    format: *const c_char,
    varargs: *const c_void,
) -> i32 {
    let cap = size.max(0) as usize;
    if format.is_null() {
        return 0;
    }
    if buf.is_null() || cap == 0 {
        let mut sink = BufWriter {
            ptr: buf as *mut u8,
            capacity: 0,
            pos: 0,
        };
        return format_into(&mut sink, format, varargs);
    }
    let mut sink = BufWriter {
        ptr: buf as *mut u8,
        capacity: cap.saturating_sub(1),
        pos: 0,
    };
    let written = format_into(&mut sink, format, varargs);
    *buf.add(sink.pos.min(cap - 1)) = 0;
    written
}

/// Minimal puts for WASM sandbox.
/// Writes the string plus a newline to the stdout capture buffer.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn puts(s: *const c_char) -> i32 {
    if !s.is_null() {
        let mut len = 0;
        while *s.add(len) != 0 {
            len += 1;
        }
        if len > 0 {
            crate::output::write_stdout(core::slice::from_raw_parts(s as *const u8, len));
        }
        crate::output::write_stdout(b"\n");
    }
    0
}

/// Minimal putchar for WASM sandbox.
/// Writes the character to the stdout capture buffer.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn putchar(c: i32) -> i32 {
    let byte = (c & 0xFF) as u8;
    crate::output::write_stdout(core::slice::from_ref(&byte));
    c
}

/// Minimal malloc for WASM sandbox (delegates to dlmalloc via std::alloc).
///
/// # Safety
/// `size` must be a valid allocation size.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> *mut c_void {
    use std::alloc::{alloc, Layout};
    let layout = Layout::from_size_align_unchecked(size.max(1), 1);
    alloc(layout).cast()
}

/// Minimal free for WASM sandbox — no-op.
///
/// The WASM sandbox is ephemeral (one program execution per instance) and the
/// browser reclaims all memory when the `WebAssembly.Instance` is destroyed.
/// A real `dealloc` requires the original `Layout`, which C's `free` never
/// receives; using a wrong layout corrupts dlmalloc's heap metadata, causing
/// traps on subsequent allocations.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn free(_ptr: *mut c_void) {}

/// Minimal realloc for WASM sandbox.
/// Since `free` is a no-op (no layout tracking), we allocate new memory and
/// copy the old contents rather than calling Rust's `realloc` with a wrong
/// layout.
///
/// # Safety
/// `ptr` must be null or a previously returned allocation.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    use std::alloc::{alloc, Layout};
    if ptr.is_null() {
        let layout = Layout::from_size_align_unchecked(size.max(1), 1);
        alloc(layout).cast()
    } else {
        let new_layout = Layout::from_size_align_unchecked(size.max(1), 1);
        let new_ptr = alloc(new_layout);
        if !new_ptr.is_null() {
            core::ptr::copy_nonoverlapping(ptr as *const u8, new_ptr, size);
        }
        new_ptr.cast()
    }
}

/// Minimal calloc for WASM sandbox.
/// Codegen declares `calloc(usize, usize) -> ptr` — must match `usize` width.
///
/// # Safety
/// `nmemb` and `size` must be valid.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn calloc(nmemb: usize, size: usize) -> *mut c_void {
    use std::alloc::{alloc_zeroed, Layout};
    let total = (nmemb as u64).saturating_mul(size as u64) as usize;
    let layout = Layout::from_size_align_unchecked(total.max(1), 1);
    alloc_zeroed(layout).cast()
}

/// Minimal strdup for WASM sandbox.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strdup(s: *const c_char) -> *mut c_char {
    if s.is_null() {
        return ptr::null_mut();
    }
    let mut len = 0;
    while *s.add(len) != 0 {
        len += 1;
    }
    let buf = malloc(len + 1);
    if buf.is_null() {
        return ptr::null_mut();
    }
    ptr::copy_nonoverlapping(s, buf.cast(), len + 1);
    buf.cast()
}

/// Minimal strcmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid NUL-terminated C strings.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcmp(a: *const c_char, b: *const c_char) -> i32 {
    if a.is_null() || b.is_null() {
        return 0;
    }
    let mut i = 0;
    loop {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Minimal strncmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid NUL-terminated C strings.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> i32 {
    if a.is_null() || b.is_null() {
        return 0;
    }
    for i in 0..n {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == 0 {
            return 0;
        }
    }
    0
}

/// Minimal strlen for WASM sandbox.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strlen(s: *const c_char) -> usize {
    if s.is_null() {
        return 0;
    }
    let mut i = 0;
    while *s.add(i) != 0 {
        i += 1;
    }
    i
}

/// Minimal strcpy for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcpy(dst: *mut c_char, src: *const c_char) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strcat for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable and NUL-terminated.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strcat(dst: *mut c_char, src: *const c_char) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut end = 0;
    while *dst.add(end) != 0 {
        end += 1;
    }
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(end + i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strncat for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable and NUL-terminated.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncat(dst: *mut c_char, src: *const c_char, n: usize) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut end = 0;
    while *dst.add(end) != 0 {
        end += 1;
    }
    let mut i = 0;
    while i < n {
        let c = *src.add(i);
        *dst.add(end + i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

/// Minimal strncpy for WASM sandbox.
///
/// # Safety
/// `src` must be a valid NUL-terminated C string, `dst` must be writable with `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn strncpy(dst: *mut c_char, src: *const c_char, n: usize) -> *mut c_char {
    if dst.is_null() || src.is_null() {
        return dst;
    }
    let mut i = 0;
    while i < n {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    while i < n {
        *dst.add(i) = 0;
        i += 1;
    }
    dst
}

/// Minimal memcpy for WASM sandbox.
///
/// # Safety
/// `dst` and `src` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    core::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n);
    dst
}

/// Minimal memmove for WASM sandbox.
///
/// # Safety
/// `dst` and `src` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    core::ptr::copy(src as *const u8, dst as *mut u8, n);
    dst
}

/// Minimal memset for WASM sandbox.
///
/// # Safety
/// `dst` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut c_void, c: i32, n: usize) -> *mut c_void {
    core::ptr::write_bytes(dst as *mut u8, c as u8, n);
    dst
}

/// Minimal memcmp for WASM sandbox.
///
/// # Safety
/// Both `a` and `b` must be valid for `n` bytes.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    let a = a as *const u8;
    let b = b as *const u8;
    for i in 0..n {
        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
    }
    0
}

/// Minimal abs for WASM sandbox.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn abs(x: i32) -> i32 {
    x.abs()
}

/// Minimal labs for WASM sandbox.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn labs(x: i64) -> i64 {
    x.abs()
}

/// fflush stub — no-op in WASM sandbox (output is captured immediately).
///
/// # Safety
/// `stream` is ignored.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn fflush(_stream: *mut c_void) -> i32 {
    0
}

/// perror stub — writes to stderr in WASM sandbox.
///
/// # Safety
/// `msg` must be a valid NUL-terminated C string or null.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn perror(msg: *const c_char) {
    if !msg.is_null() && *msg != 0 {
        let mut sink = OutputTarget::Stderr;
        sink.write_slice(b"error: ");
        let mut len = 0;
        while *msg.add(len) != 0 {
            len += 1;
        }
        sink.write_slice(std::slice::from_raw_parts(msg as *const u8, len));
        sink.write_slice(b"\n");
    }
}

/// exit stub — triggers a WASM trap in the sandbox.
///
/// # Safety
/// `code` is the exit code (ignored — trap is unconditional).
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn exit(_code: i32) -> ! {
    crate::panic::tyrus_panic(c"exit() called in WASM sandbox".as_ptr());
}

// ── FS stubs ────────────────────────────────────────────────────────────────

macro_rules! fs_stub {
    ($name:ident, $ret:ty, $default:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(_: *const c_char, _: *const c_char) -> $ret {
            $default
        }
    };
}

fs_stub!(tyrus_fs_read_file, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_read_file_sync, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_write_file, i32, -1);
fs_stub!(tyrus_fs_write_file_sync, i32, -1);
fs_stub!(tyrus_fs_append_file, i32, -1);
fs_stub!(tyrus_fs_exists, i64, 0);
fs_stub!(tyrus_fs_stat, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_metadata, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_mkdir, i32, -1);
fs_stub!(tyrus_fs_rm, i32, -1);
fs_stub!(tyrus_fs_remove_all, i32, -1);
fs_stub!(tyrus_fs_mv, i32, -1);
fs_stub!(tyrus_fs_cp, i32, -1);
fs_stub!(tyrus_fs_readdir, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_glob, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_search, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_temp_dir, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_temp_file, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_resolve_path, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_canonicalize, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_chmod, i32, -1);
fs_stub!(tyrus_fs_chown, i32, -1);
fs_stub!(tyrus_fs_hard_link, i32, -1);
fs_stub!(tyrus_fs_symlink, i32, -1);
fs_stub!(tyrus_fs_readlink, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_diff, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_disk_usage, i64, -1);
fs_stub!(tyrus_fs_mime, *mut c_char, ptr::null_mut());
fs_stub!(tyrus_fs_atomic_write, i32, -1);
fs_stub!(tyrus_fs_watch, i32, -1);
fs_stub!(tyrus_fs_watcher_close, i32, -1);

// ── OS stubs ────────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_system_name() -> TyrusString {
    crate::types::alloc_value_string("WebAssembly")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_release() -> TyrusString {
    crate::types::alloc_value_string("unknown")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_hostname() -> TyrusString {
    crate::types::alloc_value_string("playground")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_user_name() -> TyrusString {
    crate::types::alloc_value_string("user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_whoami() -> BoxedPayload {
    box_value_string("user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_home_dir() -> TyrusString {
    crate::types::alloc_value_string("/home/user")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_temp_dir() -> TyrusString {
    crate::types::alloc_value_string("/tmp")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_language() -> TyrusString {
    crate::types::alloc_value_string("en")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_locale() -> TyrusString {
    crate::types::alloc_value_string("en-US")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_uptime() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_total_mem() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_free_mem() -> u64 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_battery() -> BoxedPayload {
    box_value_string("{}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clipboard_read() -> BoxedPayload {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_terminal_size() -> BoxedPayload {
    box_value_string("{\"width\":80,\"height\":24}")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clear_error() {}

// ── Process stubs ───────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_process_cwd() -> TyrusString {
    crate::types::alloc_value_string("/")
}

// ── Env stubs ───────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_init(_path: TyrusString) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_init_sealed(_project: TyrusString, _fingerprint: TyrusString) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_env_get_str(_: TyrusString) -> TyrusString {
    // The empty string rather than the null one: the generated boilerplate
    // compares the result straight away, and the null value has no buffer to
    // compare. This owns nothing, so releasing it is a no-op.
    TyrusString::literal("")
}

// ── HTTP stubs ──────────────────────────────────────────────────────────────

// ── Crypto stubs ────────────────────────────────────────────────────────────

macro_rules! crypto_stub_ret_null {
    ($name:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name() -> *mut c_char {
            ptr::null_mut()
        }
    };
}

crypto_stub_ret_null!(tyrus_crypto_take_error);
crypto_stub_ret_null!(tyrus_crypto_clear_error);

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_random_float() -> f64 {
    0.0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_uuidv4() -> TyrusString {
    crate::types::alloc_value_string("00000000-0000-0000-0000-000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_uuidv7() -> TyrusString {
    crate::types::alloc_value_string("00000000-0000-0000-0000-000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_rand_ulid() -> TyrusString {
    crate::types::alloc_value_string("00000000000000000000000000")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_crypto_decode_utf8(_: *const u8, _: usize) -> TyrusString {
    TyrusString::null()
}

// ── Tasks stubs ─────────────────────────────────────────────────────────────

// ── CLI stubs ───────────────────────────────────────────────────────────────

/// Writes a `string` value's bytes to the playground's captured output.
///
/// The native side writes through libc's `FILE*` so its bytes interleave
/// correctly with the generated code's own `printf` calls. There is no `FILE*`
/// here: the sandbox collects both streams in its own buffers, which the host
/// reads out after the run. What has to match is the *length* rule — write the
/// recorded byte count, not up to a terminator, since the buffer has none.
///
/// # Safety
///
/// `value` must be a valid `string` value or the null one.
#[no_mangle]
pub unsafe extern "C" fn tyrus_print_str(value: TyrusString, fd: i32) {
    let bytes = value.byte_len();
    if value.is_null() || bytes == 0 {
        return;
    }
    let text = unsafe { std::slice::from_raw_parts(value.as_raw_ptr(), bytes) };
    unsafe {
        if fd == 2 {
            crate::output::write_stderr(text);
        } else {
            crate::output::write_stdout(text);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stdout_lock_begin() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stdout_lock_end() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stderr_lock_begin() {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_stderr_lock_end() {}

// ── Style stubs ─────────────────────────────────────────────────────────────

// ── Figlet stub ─────────────────────────────────────────────────────────────

// ── Promise stubs (minimal — needed for linking) ────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_new() -> *mut c_void {
    ptr::null_mut()
}

// ── Async stubs ─────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_async_task_wake(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_box(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_string(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_copy_array(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_async_string_array(_: *mut c_void) {}

#[no_mangle]
pub unsafe extern "C" fn tyrus_drop_promise_closure_context(_: *mut c_void) {}

// ── Regex stubs (basic — real regex needs a WASM-compatible crate) ───────────

// ── Net stubs ───────────────────────────────────────────────────────────────

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_parse_ip_address(_: TyrusString) -> *mut c_char {
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_net_parse_socket_address(_: TyrusString) -> *mut c_char {
    ptr::null_mut()
}

// ── setjmp / longjmp for WASM try/catch ────────────────────────────────────
//
// WASM doesn't have native setjmp/longjmp. The codegen uses them for
// try/catch: _setjmp saves a jmp_buf, returns 0 on first call; longjmp
// restores and causes _setjmp to return non-zero.
//
// For the WASM sandbox (ephemeral instance, single-threaded), we implement
// this via a thread-local jmp_buf that stores the "return slot" pointer.
// _setjmp stores a pointer to its own return-value slot; longjmp writes the
// desired value there and uses `core::hint::unreachable_unchecked` to unwind
// back to the setjmp site. Because WASM doesn't support computed gotos, we
// use a simpler approach: _setjmp always returns 0 on first call and longjmp
// triggers a trap. For full try/catch support the codegen should use a
// different strategy on wasm32 (e.g., error codes), but for the playground
// this is sufficient since temporal stubs never actually error.

#[no_mangle]
pub unsafe extern "C" fn _setjmp(_buf: *mut c_void) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn longjmp(_buf: *mut c_void, _val: i32) {
    // WASM trap: try/catch across function boundaries is not supported
    // in the playground sandbox. Temporal stubs never error, so this
    // path should not be reached during normal execution.
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    std::process::abort();
}

// ── Asynchronous runtime configuration ────────────────────────────────────
//
// The sandbox runs the program on a single browser thread, so there is no
// worker pool to size and no executor to shut down. Both calls are emitted
// unconditionally by codegen, so they exist here as no-ops rather than as
// unavailable stubs: a program that never spawns anything must not be told it
// used something the sandbox cannot provide.

#[no_mangle]
pub extern "C" fn tyrus_runtime_configure_worker_threads(_threads: u64) {}

#[no_mangle]
pub extern "C" fn tyrus_runtime_pending_tasks() -> u64 {
    0
}

#[no_mangle]
pub extern "C" fn tyrus_runtime_shutdown() {}
