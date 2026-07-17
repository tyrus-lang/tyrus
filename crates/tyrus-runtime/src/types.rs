//! Stable C-compatible layouts shared by runtime subsystems.

use super::*;

#[repr(C)]
pub struct HttpRequest {
    pub method: *const c_char,
    pub path: *const c_char,
    pub body: *const c_char,
    pub params: *const c_char,
    pub query: *const c_char,
    pub headers: *const c_char,
    pub cookies: *const c_char,
}

#[repr(C)]
pub struct HttpResponse {
    pub status: i32,
    pub body: *const c_char,
    pub cookies: *const c_char,
}

#[repr(C)]
pub struct HttpError {
    pub status: i32,
    pub error: *const c_char,
    pub message: *const c_char,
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

pub type HttpHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse);

/// A route `preHandler`. It receives the request and a response slot to fill and
/// returns `1` when it produced a response (short-circuiting the chain) or `0` to
/// let the next `preHandler` — or the handler — run.
pub type HttpPreHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse) -> i32;

pub struct HttpRouter {
    pub(super) router: Router,
    pub(super) cors: Option<CorsLayer>,
}

pub(super) fn text(value: *const c_char) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}
