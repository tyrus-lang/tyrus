use axum::body::{to_bytes, Body};
use axum::extract::Request;
use axum::http::{Method, Response, StatusCode};
use axum::routing::{delete, get, patch, post, put};
use axum::Router;
use std::ffi::{c_char, CStr, CString};
use std::net::SocketAddr;
use std::ptr;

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

pub type HttpHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse);

pub struct HttpRouter {
    router: Router,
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
        match axum::serve(listener, router.router.clone()).await {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: HTTP server failed: {error}");
                -1
            }
        }
    })
}
