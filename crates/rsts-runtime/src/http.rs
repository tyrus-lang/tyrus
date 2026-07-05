//! Native HTTP routing, handler dispatch, and server lifecycle.

use super::*;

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
        eprintln!("Server started at http://localhost:{port}");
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

#[no_mangle]
pub unsafe extern "C" fn rsts_http_set_validation_error(
    response: *mut HttpResponse,
    status: i32,
    message: *const c_char,
) {
    let Some(response) = response.as_mut() else {
        return;
    };
    let message = text(message).unwrap_or_else(|_| "validation failed".to_string());
    let escaped =
        serde_json::to_string(&message).unwrap_or_else(|_| "\"validation failed\"".to_string());
    let body = format!("{{\"error\":\"validation\",\"message\":{escaped}}}");
    response.status = status;
    response.body = CString::new(body)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
        .cast_const();
}
