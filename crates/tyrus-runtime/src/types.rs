//! Stable C-compatible layouts shared by runtime subsystems.

use super::*;
use crate::temporal::Instant;
use std::ffi::c_void;
use tyrus_string::TyrusString;

#[repr(C)]
pub struct HttpRequest {
    pub method: TyrusString,
    pub path: TyrusString,
    pub body: TyrusString,
    pub params: TyrusString,
    pub query: TyrusString,
    pub headers: TyrusString,
    pub cookies: TyrusString,
}

#[repr(C)]
pub struct HttpBody {
    pub tag: u8,
    pub padding: [u8; 7],
    pub payload: [u64; 3],
}

impl HttpBody {
    pub const fn empty_text() -> Self {
        Self {
            tag: 0,
            padding: [0; 7],
            payload: [0; 3],
        }
    }

    pub fn from_text(text: TyrusString) -> Self {
        let mut body = Self::empty_text();
        unsafe {
            body.payload.as_mut_ptr().cast::<TyrusString>().write(text);
        }
        body
    }

    pub unsafe fn text(&self) -> Option<&TyrusString> {
        (self.tag == 0).then(|| &*self.payload.as_ptr().cast::<TyrusString>())
    }

    pub unsafe fn bytes(&self) -> Option<(*mut u8, usize)> {
        if self.tag != 1 {
            return None;
        }
        let data = self.payload[0] as *mut u8;
        let length = self.payload[1] as usize;
        Some((data, length))
    }

    pub unsafe fn release(&mut self) {
        match self.tag {
            0 => {
                let text = &mut *self.payload.as_mut_ptr().cast::<TyrusString>();
                std::mem::replace(text, TyrusString::null()).release();
            }
            1 => {
                let data = self.payload[0] as *mut c_void;
                if !data.is_null() {
                    libc::free(data);
                }
            }
            _ => {}
        }
        *self = Self::empty_text();
    }
}

#[repr(C)]
pub struct HttpResponse {
    pub status: i32,
    pub body: HttpBody,
    pub content_type: *const TyrusString,
    pub cookies: TyrusString,
}

impl HttpResponse {
    /// The state a route starts from. The status is the one a handler that
    /// never chose is answered with, which is why the checker requires
    /// `status(...)` before `send(...)`.
    pub const fn empty() -> Self {
        Self {
            status: 500,
            body: HttpBody::empty_text(),
            content_type: std::ptr::null(),
            cookies: TyrusString::null(),
        }
    }

    /// Releases everything this response owns, leaving it empty.
    ///
    /// # Safety
    ///
    /// No other writer may hold a pointer into this response.
    pub unsafe fn release(&mut self) {
        self.body.release();
        if !self.content_type.is_null() {
            let content_type = &mut *(self.content_type as *mut TyrusString);
            std::mem::replace(content_type, TyrusString::null()).release();
            // Allocated by `malloc`, matching the optional box generated code
            // builds for the same field.
            libc::free(self.content_type.cast_mut().cast());
            self.content_type = std::ptr::null();
        }
        std::mem::replace(&mut self.cookies, TyrusString::null()).release();
    }
}

// The HTTP runtime transfers this response slot across an await boundary only
// while the generated handler owns exclusive write access. Promise settlement
// synchronizes the worker writes before Axum reads the final fields.
unsafe impl Send for HttpResponse {}

#[repr(C)]
pub struct CorsOptions {
    pub origin: TyrusStringArray,
    pub methods: TyrusStringArray,
    pub allowed_headers: TyrusStringArray,
    pub exposed_headers: TyrusStringArray,
    pub credentials: bool,
    pub max_age: i32,
}

/// Optional cookie attributes. Each nullable pointer is the language ABI for
/// an omitted option field, and points to a live value for the duration of the
/// native reply call.
#[repr(C)]
pub struct CookieOptions {
    pub domain: *const TyrusString,
    pub path: *const TyrusString,
    pub max_age: *const i64,
    pub secure: *const bool,
    pub http_only: *const bool,
    pub same_site: *const TyrusString,
}

/// Cache metadata supplied with `reply.send(body, { cache })`.
#[repr(C)]
pub struct HttpCacheOptions {
    pub etag: TyrusString,
    pub weak: *const bool,
    pub last_modified: *const Instant,
    pub control: *const TyrusString,
}

/// Optional response metadata supplied with `reply.send`.
#[repr(C)]
pub struct HttpReplyOptions {
    pub cache: *const HttpCacheOptions,
}

/// A generated route wrapper. Synchronous handlers return null; asynchronous
/// handlers return their owned `Promise<void>` handle for the HTTP runtime to await.
pub type HttpHandler =
    unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse) -> *mut TyrusPromise;

/// A route `preHandler`. It receives the request and a response slot to fill and
/// returns `1` when it produced a response (short-circuiting the chain) or `0` to
/// let the next `preHandler` — or the handler — run.
pub type HttpPreHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse) -> i32;

pub struct HttpRouter {
    pub(super) router: Router,
    pub(super) cors: Option<CorsLayer>,
}

pub(super) fn text(value: &TyrusString) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    Ok(unsafe { value.as_str() }.to_owned())
}
