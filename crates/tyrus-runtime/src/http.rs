//! Native HTTP routing, handler dispatch, and server lifecycle.

use super::*;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// Response bodies the runtime is responsible for freeing.
///
/// `HttpResponse.body` is a bare `*const c_char` with no ownership bit, and the
/// three kinds of pointer that reach it cannot be told apart by looking: a
/// string literal living in `.rodata`, a `string` the tyrus program owns and
/// frees itself, or a fresh allocation made only to carry this response. So
/// [`finalize_response`] cannot free what it finds there, and until this table
/// existed it freed nothing — every JSON body built for a reply was lost, once
/// per request.
///
/// Whoever allocates a body for a response records it here, and
/// [`finalize_response`] reclaims it after copying the bytes out. A body that
/// was never registered is left exactly as before: untouched.
static OWNED_RESPONSE_BODIES: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());

fn own_response_body(body: *const c_char) {
    if body.is_null() {
        return;
    }
    if let Ok(mut owned) = OWNED_RESPONSE_BODIES.lock() {
        owned.insert(body as usize);
    }
}

/// Free `body` if the runtime allocated it, and forget it either way.
fn release_response_body(body: *const c_char) {
    if body.is_null() {
        return;
    }
    let owned = OWNED_RESPONSE_BODIES
        .lock()
        .map(|mut owned| owned.remove(&(body as usize)))
        .unwrap_or(false);
    if owned {
        unsafe { drop(CString::from_raw(body.cast_mut())) };
    }
}

/// Hand a freshly allocated response body to the runtime, which frees it once
/// the response has been serialized.
///
/// Generated code calls this right after storing a body it built itself (the
/// JSON of a `reply.send(...)` payload, say). A body the program did not
/// allocate for this response — a literal, or a `string` it still owns — must
/// never be passed here.
///
/// # Safety
///
/// `body` must be null or a pointer returned by `CString::into_raw`, not yet
/// freed and not registered twice.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_own_response_body(body: *const c_char) {
    own_response_body(body);
}

/// Point `response.body` at a fresh allocation the runtime owns, reclaiming
/// whatever it owned there before. A handler that first replies and then fails
/// would otherwise strand the first body: nothing else remembers that pointer
/// once the field is overwritten.
unsafe fn set_owned_response_body(response: &mut HttpResponse, body: String) {
    release_response_body(response.body);
    let body = CString::new(body)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
        .cast_const();
    own_response_body(body);
    response.body = body;
}

fn empty_json_object() -> String {
    "{}".to_string()
}

fn http_text_value(value: &str) -> serde_json::Value {
    if value == "true" {
        return serde_json::Value::Bool(true);
    }
    if value == "false" {
        return serde_json::Value::Bool(false);
    }
    if let Ok(value) = value.parse::<i64>() {
        return serde_json::Value::Number(value.into());
    }
    if let Ok(value) = value.parse::<u64>() {
        return serde_json::Value::Number(value.into());
    }
    if let Ok(value) = value.parse::<f64>() {
        if let Some(number) = serde_json::Number::from_f64(value) {
            return serde_json::Value::Number(number);
        }
    }
    serde_json::Value::String(value.to_string())
}

fn object_json(object: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::Value::Object(object).to_string()
}

fn path_params_json(route_path: &str, request_path: &str) -> String {
    let mut object = serde_json::Map::new();
    for (route, value) in route_path.split('/').zip(request_path.split('/')) {
        if let Some(name) = route.strip_prefix(':') {
            if !name.is_empty() {
                object.insert(name.to_string(), http_text_value(value));
            }
        }
    }
    object_json(object)
}

fn query_json(query: &str) -> String {
    let mut object = serde_json::Map::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let mut parts = pair.splitn(2, '=');
        let Some(key) = parts.next().filter(|key| !key.is_empty()) else {
            continue;
        };
        let value = parts.next().unwrap_or_default();
        object.insert(key.to_string(), http_text_value(value));
    }
    object_json(object)
}

fn headers_json(headers: &axum::http::HeaderMap) -> String {
    let mut object = serde_json::Map::new();
    for (name, value) in headers {
        if let Ok(value) = value.to_str() {
            object.insert(
                name.as_str().to_ascii_lowercase(),
                serde_json::Value::String(value.to_string()),
            );
        }
    }
    object_json(object)
}

fn cookies_json(headers: &axum::http::HeaderMap) -> String {
    let mut object = serde_json::Map::new();
    let Some(cookie) = headers.get("cookie").and_then(|value| value.to_str().ok()) else {
        return object_json(object);
    };
    for cookie in cookie.split(';') {
        let mut parts = cookie.trim().splitn(2, '=');
        let Some(name) = parts.next().filter(|name| !name.is_empty()) else {
            continue;
        };
        object.insert(
            name.to_string(),
            serde_json::Value::String(parts.next().unwrap_or_default().to_string()),
        );
    }
    object_json(object)
}

fn axum_route_path(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            segment
                .strip_prefix(':')
                .map(|name| format!("{{{name}}}"))
                .unwrap_or_else(|| segment.to_string())
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn http_error_json(status: i32, error: &str, message: &str) -> String {
    serde_json::json!({
        "statusCode": status,
        "error": error,
        "message": message,
    })
    .to_string()
}

fn internal_server_error_response(reason: &str) -> Response<Body> {
    eprintln!("error: internal HTTP handler error: {reason}");
    Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("content-type", "application/json; charset=utf-8")
        .body(Body::from(http_error_json(
            500,
            "internal_server_error",
            "Internal server error",
        )))
        .unwrap()
}

/// Resolves the per-route body limit encoding coming from codegen into the byte
/// count passed to `to_bytes`. `-1` (or any negative value) means "use the server
/// default"; `0` means the limit is disabled (`bodyLimit: "off"`); a positive
/// value is the explicit byte limit.
fn effective_body_limit(body_limit: i64) -> usize {
    match body_limit {
        0 => usize::MAX,
        n if n > 0 => usize::try_from(n).unwrap_or(usize::MAX),
        _ => MAX_REQUEST_BODY,
    }
}

async fn invoke(
    handler: HttpHandler,
    route_path: Option<String>,
    body_limit: i64,
    pre_handlers: Vec<HttpPreHandler>,
    request: Request,
) -> Response<Body> {
    let method = request.method().to_string();
    let path = request.uri().path().to_string();
    let query = request.uri().query().unwrap_or_default().to_string();
    let params = route_path
        .as_deref()
        .map(|route_path| path_params_json(route_path, &path))
        .unwrap_or_else(empty_json_object);
    let query = query_json(&query);
    let headers = headers_json(request.headers());
    let cookies = cookies_json(request.headers());
    let body = match to_bytes(request.into_body(), effective_body_limit(body_limit)).await {
        Ok(body) => body,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::PAYLOAD_TOO_LARGE)
                .header("content-type", "application/json; charset=utf-8")
                .body(Body::from(r#"{ "error": "request body is too large" }"#))
                .unwrap();
        }
    };
    let mut response = Box::new(HttpResponse {
        status: 500,
        body: ptr::null(),
        cookies: ptr::null(),
    });
    // Keep all request-side raw pointers in a scope that ends before the await.
    // Generated async handlers clone their request argument into the owned frame
    // before returning the Promise; only the heap response slot remains live.
    let promise_address = {
        let method = CString::new(method).unwrap();
        let path = CString::new(path).unwrap();
        let body = CString::new(body.as_ref()).unwrap_or_else(|_| CString::new("").unwrap());
        let params = CString::new(params).unwrap_or_else(|_| CString::new("{}").unwrap());
        let query = CString::new(query).unwrap_or_else(|_| CString::new("{}").unwrap());
        let headers = CString::new(headers).unwrap_or_else(|_| CString::new("{}").unwrap());
        let cookies = CString::new(cookies).unwrap_or_else(|_| CString::new("{}").unwrap());
        let request = HttpRequest {
            method: method.as_ptr(),
            path: path.as_ptr(),
            body: body.as_ptr(),
            params: params.as_ptr(),
            query: query.as_ptr(),
            headers: headers.as_ptr(),
            cookies: cookies.as_ptr(),
        };
        // Run the preHandler chain: the first one that produces a response
        // short-circuits and its response is served; the handler never runs.
        for pre_handler in &pre_handlers {
            let mut pre_response = HttpResponse {
                status: 500,
                body: ptr::null(),
                cookies: ptr::null(),
            };
            let produced = unsafe { pre_handler(&request, &mut pre_response) };
            if produced != 0 {
                return finalize_response(pre_response);
            }
        }
        (unsafe { handler(&request, response.as_mut()) }) as usize
    };
    if promise_address != 0 {
        let settled = tokio::task::spawn_blocking(move || unsafe {
            wait_until_settled(promise_address as *mut TyrusPromise)
        })
        .await;
        let promise = promise_address as *mut TyrusPromise;
        let state = match settled {
            Ok(state) => state,
            Err(error) => {
                unsafe { tyrus_promise_free(promise) };
                return internal_server_error_response(&format!(
                    "async handler wait task failed: {error}"
                ));
            }
        };
        if state != TYRUS_PROMISE_FULFILLED {
            let reason = unsafe {
                let message = tyrus_promise_error_message(promise);
                if message.is_null() {
                    format!("async handler failed with state {state}")
                } else {
                    CStr::from_ptr(message).to_string_lossy().into_owned()
                }
            };
            unsafe { tyrus_promise_free(promise) };
            return internal_server_error_response(&reason);
        }
        unsafe { tyrus_promise_free(promise) };
    }
    finalize_response(*response)
}

/// Serializes a handler/preHandler-filled [`HttpResponse`] into the outgoing HTTP
/// response, validating the status and appending any `set-cookie` metadata.
fn finalize_response(response: HttpResponse) -> Response<Body> {
    let body = text(response.body);
    // The bytes are copied out above, so the allocation can go back now — on
    // the invalid-body path too, which returns before using `body`.
    release_response_body(response.body);
    let body = match body {
        Ok(body) => body,
        Err(_) => return internal_server_error_response("handler returned an invalid body"),
    };
    let cookies = text(response.cookies).unwrap_or_default();
    // `response.cookies` needs no ownership table: it is only ever produced by
    // `append_cookie` (`into_raw`) or left null — always safe to reclaim once
    // its content has been copied out above.
    if !response.cookies.is_null() {
        unsafe { drop(CString::from_raw(response.cookies.cast_mut())) };
    }
    let status = match u16::try_from(response.status)
        .ok()
        .and_then(|status| StatusCode::from_u16(status).ok())
    {
        Some(status) => status,
        None => return internal_server_error_response("handler returned an invalid status"),
    };
    let mut response = Response::builder()
        .status(status)
        .header("content-type", "application/json; charset=utf-8")
        .body(Body::from(body))
        .unwrap();
    for cookie in cookies.lines().filter(|cookie| !cookie.trim().is_empty()) {
        if let Ok(value) = HeaderValue::from_str(cookie) {
            response.headers_mut().append("set-cookie", value);
        }
    }
    response
}

#[no_mangle]
pub extern "C" fn tyrus_http_router_new() -> *mut HttpRouter {
    Box::into_raw(Box::new(HttpRouter {
        router: Router::new(),
        cors: None,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_free(router: *mut HttpRouter) {
    if !router.is_null() {
        drop(Box::from_raw(router));
    }
}

/// Reads the codegen-provided array of `preHandler` function pointers into an
/// owned vector. A null pointer or zero length yields an empty chain.
unsafe fn collect_pre_handlers(
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> Vec<HttpPreHandler> {
    if pre_handlers.is_null() || pre_handlers_len == 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(pre_handlers, pre_handlers_len).to_vec()
}

unsafe fn add_route(
    router: *mut HttpRouter,
    path: *const c_char,
    handler: Option<HttpHandler>,
    body_limit: i64,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
    method: Method,
) -> i32 {
    let (Some(router), Some(handler), Ok(path)) = (router.as_mut(), handler, text(path)) else {
        return -1;
    };
    if !path.starts_with('/') {
        eprintln!("error: HTTP route `{path}` must start with `/`");
        return -1;
    }
    let route_path = path.clone();
    let pre_handlers = collect_pre_handlers(pre_handlers, pre_handlers_len);
    let service = move |request| {
        invoke(
            handler,
            Some(route_path.clone()),
            body_limit,
            pre_handlers.clone(),
            request,
        )
    };
    let current = std::mem::take(&mut router.router);
    let axum_path = axum_route_path(&path);
    router.router = match method {
        Method::GET => current.route(&axum_path, get(service)),
        Method::POST => current.route(&axum_path, post(service)),
        Method::PUT => current.route(&axum_path, put(service)),
        Method::PATCH => current.route(&axum_path, patch(service)),
        Method::DELETE => current.route(&axum_path, delete(service)),
        Method::HEAD => current.route(&axum_path, head(service)),
        Method::OPTIONS => current.route(&axum_path, options(service)),
        Method::CONNECT => current.route(&axum_path, connect(service)),
        Method::TRACE => current.route(&axum_path, trace(service)),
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
            body_limit: i64,
            pre_handlers: *const HttpPreHandler,
            pre_handlers_len: usize,
        ) -> i32 {
            add_route(
                router,
                path,
                handler,
                body_limit,
                pre_handlers,
                pre_handlers_len,
                $method,
            )
        }
    };
}

route_function!(tyrus_http_router_get, Method::GET);
route_function!(tyrus_http_router_post, Method::POST);
route_function!(tyrus_http_router_put, Method::PUT);
route_function!(tyrus_http_router_patch, Method::PATCH);
route_function!(tyrus_http_router_delete, Method::DELETE);
route_function!(tyrus_http_router_head, Method::HEAD);
route_function!(tyrus_http_router_options, Method::OPTIONS);
route_function!(tyrus_http_router_connect, Method::CONNECT);
route_function!(tyrus_http_router_trace, Method::TRACE);

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_all(
    router: *mut HttpRouter,
    path: *const c_char,
    handler: Option<HttpHandler>,
    body_limit: i64,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> i32 {
    let (Some(router), Some(handler), Ok(path)) = (router.as_mut(), handler, text(path)) else {
        return -1;
    };
    if !path.starts_with('/') {
        eprintln!("error: HTTP route `{path}` must start with `/`");
        return -1;
    }
    let current = std::mem::take(&mut router.router);
    let route_path = path.clone();
    let pre_handlers = collect_pre_handlers(pre_handlers, pre_handlers_len);
    let axum_path = axum_route_path(&path);
    router.router = current.route(
        &axum_path,
        any(move |request| {
            invoke(
                handler,
                Some(route_path.clone()),
                body_limit,
                pre_handlers.clone(),
                request,
            )
        }),
    );
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_fallback(
    router: *mut HttpRouter,
    handler: Option<HttpHandler>,
) -> i32 {
    let (Some(router), Some(handler)) = (router.as_mut(), handler) else {
        return -1;
    };
    let current = std::mem::take(&mut router.router);
    // The fallback has no route config or preHandlers; it uses the server default.
    router.router = current.fallback(move |request| invoke(handler, None, -1, Vec::new(), request));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_listen(router: *mut HttpRouter, port: i32) -> i32 {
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
pub unsafe extern "C" fn tyrus_http_set_validation_error(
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
    let body = format!(
        "{{\"error\":\"validation\",\"issues\":[],\"message\":{escaped},\"statusCode\":{status}}}"
    );
    response.status = status;
    set_owned_response_body(response, body);
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookie(
    response: *mut HttpResponse,
    name: *const c_char,
    value: *const c_char,
) -> i32 {
    let (Some(response), Ok(name), Ok(value)) = (response.as_mut(), text(name), text(value)) else {
        return -1;
    };
    if !valid_cookie_name(&name) || invalid_cookie_value(&value) {
        return -1;
    }
    append_cookie(response, format!("{name}={value}"));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_clear_cookie(
    response: *mut HttpResponse,
    name: *const c_char,
) -> i32 {
    let (Some(response), Ok(name)) = (response.as_mut(), text(name)) else {
        return -1;
    };
    if !valid_cookie_name(&name) {
        return -1;
    }
    append_cookie(
        response,
        format!("{name}=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT"),
    );
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_error(
    response: *mut HttpResponse,
    status: i32,
    error: *const c_char,
    message: *const c_char,
) -> i32 {
    let (Some(response), Ok(error), Ok(message)) = (response.as_mut(), text(error), text(message))
    else {
        return -1;
    };
    let body = http_error_json(status, &error, &message);
    response.status = status;
    set_owned_response_body(response, body);
    0
}

unsafe fn append_cookie(response: &mut HttpResponse, cookie: String) {
    let mut current = text(response.cookies).unwrap_or_default();
    if !current.is_empty() {
        current.push('\n');
    }
    current.push_str(&cookie);
    // `response.cookies` is only ever produced by this function (via
    // `into_raw`) or left null, so any prior value here is always our own
    // heap allocation, never borrowed/static — safe to reclaim before the
    // overwrite below, unlike `response.body`, which codegen and native
    // handlers can also point at static memory.
    let previous = response.cookies;
    response.cookies = CString::new(current)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
        .cast_const();
    if !previous.is_null() {
        drop(CString::from_raw(previous.cast_mut()));
    }
}

fn valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            matches!(
                byte,
                b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'0'..=b'9' | b'A'..=b'Z' | b'^' | b'_' | b'`' | b'a'..=b'z' | b'|' | b'~'
            )
        })
}

fn invalid_cookie_value(value: &str) -> bool {
    value.bytes().any(|byte| {
        byte < 0x21 || byte == b'"' || byte == b',' || byte == b';' || byte == b'\\' || byte == 0x7f
    })
}
