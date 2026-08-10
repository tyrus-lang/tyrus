//! Stable C-compatible layouts shared by runtime subsystems.

use super::*;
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
pub struct HttpResponse {
    pub status: i32,
    pub body: TyrusString,
    pub cookies: TyrusString,
}

// The HTTP runtime transfers this response slot across an await boundary only
// while the generated handler owns exclusive write access. Promise settlement
// synchronizes the worker writes before Axum reads the final fields.
unsafe impl Send for HttpResponse {}

#[repr(C)]
pub struct HttpError {
    pub status: i32,
    pub error: TyrusString,
    pub message: TyrusString,
}

#[repr(C)]
pub struct TyrusStringArray {
    pub data: *const *const c_char,
    pub length: usize,
    pub capacity: usize,
}

#[repr(C)]
pub struct TyrusArray {
    pub data: *mut u8,
    pub length: usize,
    pub capacity: usize,
}

#[repr(C)]
pub struct CorsOptions {
    pub origin: TyrusStringArray,
    pub methods: TyrusStringArray,
    pub allowed_headers: TyrusStringArray,
    pub exposed_headers: TyrusStringArray,
    pub credentials: bool,
    pub max_age: i32,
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

pub(super) fn text(value: TyrusString) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}
