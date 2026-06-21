use axum::body::{to_bytes, Body};
use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method, Response, StatusCode};
use axum::routing::{any, connect, delete, get, head, options, patch, post, put, trace};
use axum::Router;
use std::ffi::c_void;
use std::ffi::{c_char, CStr, CString};
use std::net::SocketAddr;
use std::ptr;
use std::time::Duration;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, Any, CorsLayer, ExposeHeaders};

const MAX_REQUEST_BODY: usize = 1024 * 1024;

#[repr(C)]
pub struct HttpRequest {
    pub method: *const c_char,
    pub path: *const c_char,
    pub body: *const c_char,
}

#[repr(C)]
pub struct HttpResponse {
    pub status: i32,
    pub body: *const c_char,
}

#[repr(C)]
pub struct RstsStringArray {
    pub data: *const *const c_char,
    pub length: i64,
    pub capacity: i64,
}

#[repr(C)]
pub struct RstsArray {
    pub data: *mut u8,
    pub length: i64,
    pub capacity: i64,
}

extern "C" {
    fn realloc(pointer: *mut c_void, size: usize) -> *mut c_void;
}

unsafe fn validate_array(array: *const RstsArray, element_size: usize) -> Result<(), ()> {
    let array = array.as_ref().ok_or(())?;
    let length = usize::try_from(array.length).map_err(|_| ())?;
    let byte_length = length.checked_mul(element_size).ok_or(())?;
    if byte_length > 0 && array.data.is_null() {
        return Err(());
    }
    Ok(())
}

unsafe fn ensure_array_capacity(
    array: &mut RstsArray,
    required: usize,
    element_size: usize,
) -> Result<(), ()> {
    let capacity = usize::try_from(array.capacity).map_err(|_| ())?;
    if required <= capacity {
        return Ok(());
    }
    let capacity = capacity.max(4).checked_mul(2).ok_or(())?.max(required);
    let bytes = capacity.checked_mul(element_size).ok_or(())?;
    let data = realloc(array.data.cast(), bytes).cast::<u8>();
    if data.is_null() {
        return Err(());
    }
    array.data = data;
    array.capacity = capacity as i64;
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_push(
    array: *mut RstsArray,
    value: *const u8,
    element_size: usize,
) -> i64 {
    let (Some(array), Some(length)) = (
        array.as_mut(),
        array
            .as_ref()
            .and_then(|array| usize::try_from(array.length).ok()),
    ) else {
        return -1;
    };
    if value.is_null() || ensure_array_capacity(array, length + 1, element_size).is_err() {
        return -1;
    }
    std::ptr::copy_nonoverlapping(value, array.data.add(length * element_size), element_size);
    array.length += 1;
    array.length
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_unshift(
    array: *mut RstsArray,
    value: *const u8,
    element_size: usize,
) -> i64 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if value.is_null() || ensure_array_capacity(array, length + 1, element_size).is_err() {
        return -1;
    }
    std::ptr::copy(
        array.data,
        array.data.add(element_size),
        length * element_size,
    );
    std::ptr::copy_nonoverlapping(value, array.data, element_size);
    array.length += 1;
    array.length
}

fn normalize_index(index: i64, length: usize) -> usize {
    if index < 0 {
        (length as i64 + index).max(0) as usize
    } else {
        (index as usize).min(length)
    }
}

unsafe fn array_values_equal(left: *const u8, right: *const u8, size: usize, kind: i32) -> bool {
    if kind == 1 {
        let left = *(left.cast::<*const c_char>());
        let right = *(right.cast::<*const c_char>());
        return !left.is_null()
            && !right.is_null()
            && CStr::from_ptr(left).to_bytes() == CStr::from_ptr(right).to_bytes();
    }
    std::slice::from_raw_parts(left, size) == std::slice::from_raw_parts(right, size)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_index_of(
    array: *const RstsArray,
    value: *const u8,
    element_size: usize,
    kind: i32,
    reverse: bool,
) -> i64 {
    let Some(array) = array.as_ref() else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if value.is_null() || validate_array(array, element_size).is_err() {
        return -1;
    }
    let indices: Box<dyn Iterator<Item = usize>> = if reverse {
        Box::new((0..length).rev())
    } else {
        Box::new(0..length)
    };
    for index in indices {
        if array_values_equal(
            array.data.add(index * element_size),
            value,
            element_size,
            kind,
        ) {
            return index as i64;
        }
    }
    -1
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_reverse(array: *mut RstsArray, element_size: usize) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let mut temporary = vec![0_u8; element_size];
    for left in 0..length / 2 {
        let right = length - left - 1;
        let left_pointer = array.data.add(left * element_size);
        let right_pointer = array.data.add(right * element_size);
        std::ptr::copy_nonoverlapping(left_pointer, temporary.as_mut_ptr(), element_size);
        std::ptr::copy_nonoverlapping(right_pointer, left_pointer, element_size);
        std::ptr::copy_nonoverlapping(temporary.as_ptr(), right_pointer, element_size);
    }
    0
}

unsafe fn copy_array_range(
    array: *const RstsArray,
    start: i64,
    end: i64,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    let (Some(array), Some(output)) = (array.as_ref(), output.as_mut()) else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let start = normalize_index(start, length);
    let end = normalize_index(end, length).max(start);
    let count = end - start;
    let mut data: *mut u8 = std::ptr::null_mut();
    if count > 0 {
        data = realloc(std::ptr::null_mut(), count * element_size).cast();
        if data.is_null() {
            return -1;
        }
        std::ptr::copy_nonoverlapping(
            array.data.add(start * element_size),
            data,
            count * element_size,
        );
    }
    *output = RstsArray {
        data,
        length: count as i64,
        capacity: count as i64,
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_slice(
    array: *const RstsArray,
    start: i64,
    end: i64,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    copy_array_range(array, start, end, element_size, output)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_concat(
    left: *const RstsArray,
    right: *const RstsArray,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    let (Some(left), Some(right), Some(output)) = (left.as_ref(), right.as_ref(), output.as_mut())
    else {
        return -1;
    };
    let (Ok(left_length), Ok(right_length)) =
        (usize::try_from(left.length), usize::try_from(right.length))
    else {
        return -1;
    };
    if validate_array(left, element_size).is_err() || validate_array(right, element_size).is_err() {
        return -1;
    }
    let length = left_length + right_length;
    let data = if length == 0 {
        std::ptr::null_mut()
    } else {
        realloc(std::ptr::null_mut(), length * element_size).cast::<u8>()
    };
    if length > 0 && data.is_null() {
        return -1;
    }
    if left_length > 0 {
        std::ptr::copy_nonoverlapping(left.data, data, left_length * element_size);
    }
    if right_length > 0 {
        std::ptr::copy_nonoverlapping(
            right.data,
            data.add(left_length * element_size),
            right_length * element_size,
        );
    }
    *output = RstsArray {
        data,
        length: length as i64,
        capacity: length as i64,
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_fill(
    array: *mut RstsArray,
    value: *const u8,
    start: i64,
    end: i64,
    element_size: usize,
) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if value.is_null() || validate_array(array, element_size).is_err() {
        return -1;
    }
    for index in normalize_index(start, length)..normalize_index(end, length) {
        std::ptr::copy_nonoverlapping(value, array.data.add(index * element_size), element_size);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_copy_within(
    array: *mut RstsArray,
    target: i64,
    start: i64,
    end: i64,
    element_size: usize,
) -> i32 {
    let Some(array) = array.as_mut() else {
        return -1;
    };
    let Ok(length) = usize::try_from(array.length) else {
        return -1;
    };
    if validate_array(array, element_size).is_err() {
        return -1;
    }
    let target = normalize_index(target, length);
    let start = normalize_index(start, length);
    let count =
        (normalize_index(end, length).saturating_sub(start)).min(length.saturating_sub(target));
    if count > 0 {
        std::ptr::copy(
            array.data.add(start * element_size),
            array.data.add(target * element_size),
            count * element_size,
        );
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_with(
    array: *const RstsArray,
    index: i64,
    value: *const u8,
    element_size: usize,
    output: *mut RstsArray,
) -> i32 {
    let Some(array_ref) = array.as_ref() else {
        return -1;
    };
    let length = array_ref.length;
    let normalized = if index < 0 { length + index } else { index };
    if normalized < 0
        || normalized >= length
        || copy_array_range(array, 0, length, element_size, output) != 0
    {
        return -1;
    }
    let Some(output) = output.as_mut() else {
        return -1;
    };
    std::ptr::copy_nonoverlapping(
        value,
        output.data.add(normalized as usize * element_size),
        element_size,
    );
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_array_join(
    array: *const RstsArray,
    separator: *const c_char,
) -> *mut c_char {
    let Some(array) = array.as_ref() else {
        return std::ptr::null_mut();
    };
    let Ok(length) = usize::try_from(array.length) else {
        return std::ptr::null_mut();
    };
    let Ok(separator) = text(separator) else {
        return std::ptr::null_mut();
    };
    if validate_array(array, std::mem::size_of::<*const c_char>()).is_err() {
        return std::ptr::null_mut();
    }
    if length == 0 {
        return CString::new("").unwrap().into_raw();
    }
    let values = std::slice::from_raw_parts(array.data.cast::<*const c_char>(), length);
    let mut joined = String::new();
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            joined.push_str(&separator);
        }
        let Ok(value) = text(*value) else {
            return std::ptr::null_mut();
        };
        joined.push_str(&value);
    }
    CString::new(joined).map_or(std::ptr::null_mut(), CString::into_raw)
}

#[repr(C)]
pub struct CorsOptions {
    pub origin: RstsStringArray,
    pub methods: RstsStringArray,
    pub allowed_headers: RstsStringArray,
    pub exposed_headers: RstsStringArray,
    pub credentials: bool,
    pub max_age: i32,
}

pub type HttpHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse);

pub struct HttpRouter {
    router: Router,
    cors: Option<CorsLayer>,
}

fn text(value: *const c_char) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}

async fn invoke(handler: HttpHandler, request: Request) -> Response<Body> {
    let method = request.method().to_string();
    let path = request.uri().path().to_string();
    let body = match to_bytes(request.into_body(), MAX_REQUEST_BODY).await {
        Ok(body) => body,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::PAYLOAD_TOO_LARGE)
                .header("content-type", "application/json; charset=utf-8")
                .body(Body::from(r#"{ "error": "request body is too large" }"#))
                .unwrap();
        }
    };
    let method = CString::new(method).unwrap();
    let path = CString::new(path).unwrap();
    let body = CString::new(body.as_ref()).unwrap_or_else(|_| CString::new("").unwrap());
    let request = HttpRequest {
        method: method.as_ptr(),
        path: path.as_ptr(),
        body: body.as_ptr(),
    };
    let mut response = HttpResponse {
        status: 500,
        body: ptr::null(),
    };
    unsafe { handler(&request, &mut response) };
    let body = text(response.body);
    let status = if body.is_ok() {
        u16::try_from(response.status)
            .ok()
            .and_then(|status| StatusCode::from_u16(status).ok())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    let body =
        body.unwrap_or_else(|_| r#"{ "error": "handler returned an invalid body" }"#.to_string());
    Response::builder()
        .status(status)
        .header("content-type", "application/json; charset=utf-8")
        .body(Body::from(body))
        .unwrap()
}

#[no_mangle]
pub extern "C" fn rsts_http_router_new() -> *mut HttpRouter {
    Box::into_raw(Box::new(HttpRouter {
        router: Router::new(),
        cors: None,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_http_router_free(router: *mut HttpRouter) {
    if !router.is_null() {
        drop(Box::from_raw(router));
    }
}

unsafe fn add_route(
    router: *mut HttpRouter,
    path: *const c_char,
    handler: Option<HttpHandler>,
    method: Method,
) -> i32 {
    let (Some(router), Some(handler), Ok(path)) = (router.as_mut(), handler, text(path)) else {
        return -1;
    };
    if !path.starts_with('/') {
        eprintln!("error: HTTP route `{path}` must start with `/`");
        return -1;
    }
    let service = move |request| invoke(handler, request);
    let current = std::mem::take(&mut router.router);
    router.router = match method {
        Method::GET => current.route(&path, get(service)),
        Method::POST => current.route(&path, post(service)),
        Method::PUT => current.route(&path, put(service)),
        Method::PATCH => current.route(&path, patch(service)),
        Method::DELETE => current.route(&path, delete(service)),
        Method::HEAD => current.route(&path, head(service)),
        Method::OPTIONS => current.route(&path, options(service)),
        Method::CONNECT => current.route(&path, connect(service)),
        Method::TRACE => current.route(&path, trace(service)),
        _ => return -1,
    };
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use tower::ServiceExt;

    static HEALTH_BODY: &[u8] = b"{ \"status\": \"ok\" }\0";
    static NOT_FOUND_BODY: &[u8] = b"{ \"error\": \"not found\" }\0";

    unsafe extern "C" fn health_handler(_: *const HttpRequest, response: *mut HttpResponse) {
        (*response).status = 200;
        (*response).body = HEALTH_BODY.as_ptr().cast();
    }

    unsafe extern "C" fn not_found_handler(_: *const HttpRequest, response: *mut HttpResponse) {
        (*response).status = 404;
        (*response).body = NOT_FOUND_BODY.as_ptr().cast();
    }

    fn native_array(values: &[*const c_char]) -> RstsStringArray {
        RstsStringArray {
            data: values.as_ptr(),
            length: values.len() as i64,
            capacity: values.len() as i64,
        }
    }

    #[tokio::test]
    async fn dispatches_registered_routes_and_fallbacks() {
        let router = rsts_http_router_new();
        let health = CString::new("/health").unwrap();
        unsafe {
            assert_eq!(
                rsts_http_router_get(router, health.as_ptr(), Some(health_handler)),
                0
            );
            assert_eq!(
                rsts_http_router_fallback(router, Some(not_found_handler)),
                0
            );
        }
        let app = unsafe { (*router).router.clone() };

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), 1024).await.unwrap().as_ref(),
            b"{ \"status\": \"ok\" }"
        );

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/missing")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        unsafe { rsts_http_router_free(router) };
    }

    #[tokio::test]
    async fn handles_cors_preflight_requests() {
        let router = rsts_http_router_new();
        let health = CString::new("/health").unwrap();
        let origin = CString::new("http://localhost:5173").unwrap();
        let get = CString::new("GET").unwrap();
        let post = CString::new("POST").unwrap();
        let options = CString::new("OPTIONS").unwrap();
        let content_type = CString::new("Content-Type").unwrap();
        let authorization = CString::new("Authorization").unwrap();
        let origins = [origin.as_ptr()];
        let methods = [get.as_ptr(), post.as_ptr(), options.as_ptr()];
        let allowed_headers = [content_type.as_ptr(), authorization.as_ptr()];
        let cors = CorsOptions {
            origin: native_array(&origins),
            methods: native_array(&methods),
            allowed_headers: native_array(&allowed_headers),
            exposed_headers: native_array(&[]),
            credentials: true,
            max_age: 3600,
        };
        unsafe {
            assert_eq!(
                rsts_http_router_get(router, health.as_ptr(), Some(health_handler)),
                0
            );
            assert_eq!(rsts_http_router_cors(router, &cors), 0);
        }
        let app = unsafe {
            (*router)
                .router
                .clone()
                .layer((*router).cors.clone().unwrap())
        };
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/health")
                    .header("origin", "http://localhost:5173")
                    .header("access-control-request-method", "GET")
                    .header("access-control-request-headers", "content-type")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("access-control-allow-origin")
                .unwrap(),
            "http://localhost:5173"
        );
        assert_eq!(
            response
                .headers()
                .get("access-control-allow-credentials")
                .unwrap(),
            "true"
        );
        unsafe { rsts_http_router_free(router) };
    }

    #[test]
    fn rejects_credentialed_wildcard_cors() {
        let router = rsts_http_router_new();
        let wildcard = CString::new("*").unwrap();
        let wildcard_values = [wildcard.as_ptr()];
        let cors = CorsOptions {
            origin: native_array(&wildcard_values),
            methods: native_array(&wildcard_values),
            allowed_headers: native_array(&wildcard_values),
            exposed_headers: native_array(&[]),
            credentials: true,
            max_age: 0,
        };
        unsafe {
            assert_eq!(rsts_http_router_cors(router, &cors), -1);
            rsts_http_router_free(router);
        }
    }

    #[test]
    fn rejects_routes_without_an_absolute_path() {
        let router = rsts_http_router_new();
        let invalid = CString::new("health").unwrap();
        unsafe {
            assert_eq!(
                rsts_http_router_get(router, invalid.as_ptr(), Some(health_handler)),
                -1
            );
            rsts_http_router_free(router);
        }
    }
}

macro_rules! route_function {
    ($name:ident, $method:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            router: *mut HttpRouter,
            path: *const c_char,
            handler: Option<HttpHandler>,
        ) -> i32 {
            add_route(router, path, handler, $method)
        }
    };
}

route_function!(rsts_http_router_get, Method::GET);
route_function!(rsts_http_router_post, Method::POST);
route_function!(rsts_http_router_put, Method::PUT);
route_function!(rsts_http_router_patch, Method::PATCH);
route_function!(rsts_http_router_delete, Method::DELETE);
route_function!(rsts_http_router_head, Method::HEAD);
route_function!(rsts_http_router_options, Method::OPTIONS);
route_function!(rsts_http_router_connect, Method::CONNECT);
route_function!(rsts_http_router_trace, Method::TRACE);

#[no_mangle]
pub unsafe extern "C" fn rsts_http_router_all(
    router: *mut HttpRouter,
    path: *const c_char,
    handler: Option<HttpHandler>,
) -> i32 {
    let (Some(router), Some(handler), Ok(path)) = (router.as_mut(), handler, text(path)) else {
        return -1;
    };
    if !path.starts_with('/') {
        eprintln!("error: HTTP route `{path}` must start with `/`");
        return -1;
    }
    let current = std::mem::take(&mut router.router);
    router.router = current.route(&path, any(move |request| invoke(handler, request)));
    0
}

fn string_array(value: &RstsStringArray, name: &str) -> Result<Vec<String>, String> {
    let length = usize::try_from(value.length)
        .map_err(|_| format!("CORS {name} array has an invalid length"))?;
    let capacity = usize::try_from(value.capacity)
        .map_err(|_| format!("CORS {name} array has an invalid capacity"))?;
    if length > capacity || (length > 0 && value.data.is_null()) {
        return Err(format!("CORS {name} array has an invalid native layout"));
    }
    let values = if length == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(value.data, length) }
    };
    values
        .iter()
        .map(|value| text(*value).map_err(|_| format!("CORS {name} contains invalid UTF-8")))
        .collect()
}

fn cors_layer(options: &CorsOptions) -> Result<CorsLayer, String> {
    let origins = string_array(&options.origin, "origin")?;
    let methods = string_array(&options.methods, "methods")?;
    let allowed_headers = string_array(&options.allowed_headers, "allowedHeaders")?;
    let exposed_headers = string_array(&options.exposed_headers, "exposedHeaders")?;
    let uses_wildcard = [&origins, &methods, &allowed_headers]
        .iter()
        .any(|values| values.iter().any(|value| value == "*"));
    if options.credentials && uses_wildcard {
        return Err(
            "CORS credentials cannot be combined with wildcard origin, methods, or headers"
                .to_string(),
        );
    }

    let mut layer = CorsLayer::new().allow_credentials(options.credentials);
    layer = if origins.as_slice() == ["*"] {
        layer.allow_origin(Any)
    } else {
        let origins = origins
            .iter()
            .map(|value| {
                value
                    .parse::<HeaderValue>()
                    .map_err(|_| format!("invalid CORS origin `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if origins.is_empty() {
            return Err("CORS origin cannot be empty".to_string());
        }
        layer.allow_origin(AllowOrigin::list(origins))
    };
    layer = if methods.as_slice() == ["*"] {
        layer.allow_methods(Any)
    } else {
        let methods = methods
            .iter()
            .map(|value| {
                Method::from_bytes(value.as_bytes())
                    .map_err(|_| format!("invalid CORS method `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        layer.allow_methods(AllowMethods::list(methods))
    };
    layer = if allowed_headers.as_slice() == ["*"] {
        layer.allow_headers(Any)
    } else {
        let headers = allowed_headers
            .iter()
            .map(|value| {
                value
                    .parse::<HeaderName>()
                    .map_err(|_| format!("invalid CORS allowed header `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        layer.allow_headers(AllowHeaders::list(headers))
    };
    if !exposed_headers.is_empty() {
        let headers = exposed_headers
            .iter()
            .map(|value| {
                value
                    .parse::<HeaderName>()
                    .map_err(|_| format!("invalid CORS exposed header `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        layer = layer.expose_headers(ExposeHeaders::list(headers));
    }
    if options.max_age > 0 {
        layer = layer.max_age(Duration::from_secs(options.max_age as u64));
    }
    Ok(layer)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_http_router_cors(
    router: *mut HttpRouter,
    options: *const CorsOptions,
) -> i32 {
    let (Some(router), Some(options)) = (router.as_mut(), options.as_ref()) else {
        return -1;
    };
    match cors_layer(options) {
        Ok(layer) => {
            router.cors = Some(layer);
            0
        }
        Err(error) => {
            eprintln!("error: {error}");
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_http_router_fallback(
    router: *mut HttpRouter,
    handler: Option<HttpHandler>,
) -> i32 {
    let (Some(router), Some(handler)) = (router.as_mut(), handler) else {
        return -1;
    };
    let current = std::mem::take(&mut router.router);
    router.router = current.fallback(move |request| invoke(handler, request));
    0
}

#[no_mangle]
pub unsafe extern "C" fn rsts_http_router_listen(router: *mut HttpRouter, port: i32) -> i32 {
    let Some(router) = router.as_ref() else {
        return -1;
    };
    let Ok(port) = u16::try_from(port) else {
        eprintln!("error: invalid HTTP port {port}");
        return -1;
    };
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let listener = match tokio::net::TcpListener::bind(address).await {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                eprintln!("error: http://localhost:{port} is already in use");
                return -1;
            }
            Err(error) => {
                eprintln!("error: could not start HTTP server: {error}");
                return -1;
            }
        };
        println!("Server started at http://localhost:{port}");
        let app = match &router.cors {
            Some(cors) => router.router.clone().layer(cors.clone()),
            None => router.router.clone(),
        };
        match axum::serve(listener, app).await {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: HTTP server failed: {error}");
                -1
            }
        }
    })
}
