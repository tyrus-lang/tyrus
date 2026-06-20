use axum::body::{to_bytes, Body};
use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method, Response, StatusCode};
use axum::routing::{any, connect, delete, get, head, options, patch, post, put, trace};
use axum::Router;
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
pub struct CorsOptions {
    pub origin: *const c_char,
    pub methods: *const c_char,
    pub allowed_headers: *const c_char,
    pub exposed_headers: *const c_char,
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
        let methods = CString::new("GET, POST, OPTIONS").unwrap();
        let allowed_headers = CString::new("Content-Type, Authorization").unwrap();
        let exposed_headers = CString::new("").unwrap();
        let cors = CorsOptions {
            origin: origin.as_ptr(),
            methods: methods.as_ptr(),
            allowed_headers: allowed_headers.as_ptr(),
            exposed_headers: exposed_headers.as_ptr(),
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
        let empty = CString::new("").unwrap();
        let cors = CorsOptions {
            origin: wildcard.as_ptr(),
            methods: wildcard.as_ptr(),
            allowed_headers: wildcard.as_ptr(),
            exposed_headers: empty.as_ptr(),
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

fn comma_separated(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
}

fn cors_layer(options: &CorsOptions) -> Result<CorsLayer, String> {
    let origin = text(options.origin).map_err(|_| "invalid CORS origin".to_string())?;
    let methods = text(options.methods).map_err(|_| "invalid CORS methods".to_string())?;
    let allowed_headers =
        text(options.allowed_headers).map_err(|_| "invalid CORS allowed headers".to_string())?;
    let exposed_headers =
        text(options.exposed_headers).map_err(|_| "invalid CORS exposed headers".to_string())?;
    let uses_wildcard = [&origin, &methods, &allowed_headers]
        .iter()
        .any(|value| value.trim() == "*");
    if options.credentials && uses_wildcard {
        return Err(
            "CORS credentials cannot be combined with wildcard origin, methods, or headers"
                .to_string(),
        );
    }

    let mut layer = CorsLayer::new().allow_credentials(options.credentials);
    layer = if origin.trim() == "*" {
        layer.allow_origin(Any)
    } else {
        let origins = comma_separated(&origin)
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
    layer = if methods.trim() == "*" {
        layer.allow_methods(Any)
    } else {
        let methods = comma_separated(&methods)
            .map(|value| {
                Method::from_bytes(value.as_bytes())
                    .map_err(|_| format!("invalid CORS method `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        layer.allow_methods(AllowMethods::list(methods))
    };
    layer = if allowed_headers.trim() == "*" {
        layer.allow_headers(Any)
    } else {
        let headers = comma_separated(&allowed_headers)
            .map(|value| {
                value
                    .parse::<HeaderName>()
                    .map_err(|_| format!("invalid CORS allowed header `{value}`"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        layer.allow_headers(AllowHeaders::list(headers))
    };
    if !exposed_headers.trim().is_empty() {
        let headers = comma_separated(&exposed_headers)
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
