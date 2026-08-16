use super::*;
use axum::body::to_bytes;
use tower::ServiceExt;

static HEALTH_BODY: &[u8] = b"{ \"status\": \"ok\" }\0";
static NOT_FOUND_BODY: &[u8] = b"{ \"error\": \"not found\" }\0";

unsafe extern "C" fn health_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    (*response).status = 200;
    (*response).body = HEALTH_BODY.as_ptr().cast();
    ptr::null_mut()
}

unsafe extern "C" fn cookie_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    (*response).status = 200;
    (*response).body = HEALTH_BODY.as_ptr().cast();
    let name = CString::new("session").unwrap();
    let value = CString::new("abc").unwrap();
    assert_eq!(
        tyrus_http_reply_set_cookie(response, name.as_ptr(), value.as_ptr()),
        0
    );
    let preview = CString::new("preview").unwrap();
    assert_eq!(tyrus_http_reply_clear_cookie(response, preview.as_ptr()), 0);
    ptr::null_mut()
}

unsafe extern "C" fn expected_error_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    let error = CString::new("not_found").unwrap();
    let message = CString::new("User not found").unwrap();
    assert_eq!(
        tyrus_http_reply_error(response, 404, error.as_ptr(), message.as_ptr()),
        0
    );
    ptr::null_mut()
}

unsafe extern "C" fn invalid_response_handler(
    _: *const HttpRequest,
    _: *mut HttpResponse,
) -> *mut TyrusPromise {
    ptr::null_mut()
}

unsafe extern "C" fn validation_error_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    let message = CString::new("Invalid request body").unwrap();
    tyrus_http_set_validation_error(response, 400, message.as_ptr());
    ptr::null_mut()
}

unsafe extern "C" fn not_found_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    (*response).status = 404;
    (*response).body = NOT_FOUND_BODY.as_ptr().cast();
    ptr::null_mut()
}

static FORBIDDEN_BODY: &[u8] = b"{ \"error\": \"forbidden\" }\0";

unsafe extern "C" fn allow_pre_handler(_: *const HttpRequest, _: *mut HttpResponse) -> i32 {
    // Produces no response: the chain continues.
    0
}

unsafe extern "C" fn deny_pre_handler(_: *const HttpRequest, response: *mut HttpResponse) -> i32 {
    (*response).status = 403;
    (*response).body = FORBIDDEN_BODY.as_ptr().cast();
    // Produced a response: short-circuit the chain.
    1
}

unsafe extern "C" fn echo_request_parts_handler(
    request: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    let request = &*request;
    let params = CStr::from_ptr(request.params).to_str().unwrap();
    let query = CStr::from_ptr(request.query).to_str().unwrap();
    let headers = CStr::from_ptr(request.headers).to_str().unwrap();
    let cookies = CStr::from_ptr(request.cookies).to_str().unwrap();
    let body = format!(
        "{{\"params\":{params},\"query\":{query},\"headers\":{headers},\"cookies\":{cookies}}}"
    );
    (*response).status = 200;
    // Generated handlers build the body themselves and hand ownership to the
    // runtime, which frees it once the response is serialized. This fixture
    // stands in for one, so it follows the same contract.
    (*response).body = CString::new(body).unwrap().into_raw();
    tyrus_http_own_response_body((*response).body);
    ptr::null_mut()
}

unsafe extern "C" fn delayed_health_handler(
    _: *const HttpRequest,
    response: *mut HttpResponse,
) -> *mut TyrusPromise {
    let promise = tyrus_promise_pending();
    tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    let response_address = response as usize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let response = response_address as *mut HttpResponse;
        let promise = promise_address as *mut TyrusPromise;
        unsafe {
            (*response).status = 200;
            (*response).body = HEALTH_BODY.as_ptr().cast();
            tyrus_promise_fulfill(promise, ptr::null_mut(), None);
            tyrus_promise_free(promise);
        }
    });
    promise
}

fn native_array(values: &[*const c_char]) -> TyrusStringArray {
    TyrusStringArray {
        data: values.as_ptr(),
        length: values.len(),
        capacity: values.len(),
    }
}

#[tokio::test]
async fn dispatches_registered_routes_and_fallbacks() {
    let router = tyrus_http_router_new();
    let health = CString::new("/health").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                health.as_ptr(),
                Some(health_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
        assert_eq!(
            tyrus_http_router_fallback(router, Some(not_found_handler)),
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

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn waits_for_async_handler_before_finalizing_response() {
    let router = tyrus_http_router_new();
    let path = CString::new("/async-health").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                path.as_ptr(),
                Some(delayed_health_handler),
                -1,
                ptr::null(),
                0,
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };
    let response = app
        .oneshot(
            Request::builder()
                .uri("/async-health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body.as_ref(), b"{ \"status\": \"ok\" }");
    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn enforces_per_route_body_limit() {
    let router = tyrus_http_router_new();
    let limited = CString::new("/limited").unwrap();
    let default = CString::new("/default").unwrap();
    unsafe {
        // 10-byte limit on `/limited`; server default (-1) on `/default`.
        assert_eq!(
            tyrus_http_router_post(
                router,
                limited.as_ptr(),
                Some(health_handler),
                10,
                std::ptr::null(),
                0
            ),
            0
        );
        assert_eq!(
            tyrus_http_router_post(
                router,
                default.as_ptr(),
                Some(health_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    // A 100-byte body exceeds the 10-byte route limit and is rejected with 413.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/limited")
                .body(Body::from("x".repeat(100)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // The same body is accepted on the default-limit route.
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/default")
                .body(Body::from("x".repeat(100)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn pre_handler_chain_short_circuits() {
    let router = tyrus_http_router_new();
    let denied = CString::new("/denied").unwrap();
    let allowed = CString::new("/allowed").unwrap();
    // `/denied`: allow then deny — the deny preHandler produces a 403 and the
    // handler never runs. `/allowed`: allow passes through, so the handler runs.
    let deny_chain: [HttpPreHandler; 2] = [allow_pre_handler, deny_pre_handler];
    let allow_chain: [HttpPreHandler; 1] = [allow_pre_handler];
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                denied.as_ptr(),
                Some(health_handler),
                -1,
                deny_chain.as_ptr(),
                deny_chain.len()
            ),
            0
        );
        assert_eq!(
            tyrus_http_router_get(
                router,
                allowed.as_ptr(),
                Some(health_handler),
                -1,
                allow_chain.as_ptr(),
                allow_chain.len()
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/denied")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        to_bytes(response.into_body(), 1024).await.unwrap().as_ref(),
        b"{ \"error\": \"forbidden\" }"
    );

    let response = app
        .oneshot(
            Request::builder()
                .uri("/allowed")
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

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn exposes_route_request_parts_as_json() {
    let router = tyrus_http_router_new();
    let route = CString::new("/users/:id").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                route.as_ptr(),
                Some(echo_request_parts_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .oneshot(
            Request::builder()
                .uri("/users/42?active=true&page=2")
                .header("authorization", "Bearer token")
                .header("cookie", "session=abc; theme=dark")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let body = std::str::from_utf8(body.as_ref()).unwrap();
    assert!(body.contains(r#""params":{"id":42}"#));
    assert!(body.contains(r#""query":{"active":true,"page":2}"#));
    assert!(body.contains(r#""authorization":"Bearer token""#));
    assert!(body.contains(r#""cookies":{"session":"abc","theme":"dark"}"#));

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn sends_reply_cookie_metadata_as_set_cookie_headers() {
    let router = tyrus_http_router_new();
    let route = CString::new("/cookies").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                route.as_ptr(),
                Some(cookie_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .oneshot(
            Request::builder()
                .uri("/cookies")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert!(cookies.iter().any(|cookie| cookie == "session=abc"));
    assert!(cookies
        .iter()
        .any(|cookie| cookie == "preview=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT"));

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn sends_reply_error_as_standard_json() {
    let router = tyrus_http_router_new();
    let route = CString::new("/expected-error").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                route.as_ptr(),
                Some(expected_error_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .oneshot(
            Request::builder()
                .uri("/expected-error")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(
        std::str::from_utf8(body.as_ref()).unwrap(),
        r#"{"error":"not_found","message":"User not found","statusCode":404}"#
    );

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn hides_unexpected_handler_errors_behind_internal_server_error() {
    let router = tyrus_http_router_new();
    let route = CString::new("/unexpected").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                route.as_ptr(),
                Some(invalid_response_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .oneshot(
            Request::builder()
                .uri("/unexpected")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(
        std::str::from_utf8(body.as_ref()).unwrap(),
        r#"{"error":"internal_server_error","message":"Internal server error","statusCode":500}"#
    );

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn sends_http_validation_errors_as_standard_json() {
    let router = tyrus_http_router_new();
    let route = CString::new("/validation-error").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                route.as_ptr(),
                Some(validation_error_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
    }
    let app = unsafe { (*router).router.clone() };

    let response = app
        .oneshot(
            Request::builder()
                .uri("/validation-error")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(
        std::str::from_utf8(body.as_ref()).unwrap(),
        r#"{"error":"validation","issues":[],"message":"Invalid request body","statusCode":400}"#
    );

    unsafe { tyrus_http_router_free(router) };
}

#[tokio::test]
async fn handles_cors_preflight_requests() {
    let router = tyrus_http_router_new();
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
            tyrus_http_router_get(
                router,
                health.as_ptr(),
                Some(health_handler),
                -1,
                std::ptr::null(),
                0
            ),
            0
        );
        assert_eq!(tyrus_http_router_cors(router, &cors), 0);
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
    unsafe { tyrus_http_router_free(router) };
}

#[test]
fn rejects_credentialed_wildcard_cors() {
    let router = tyrus_http_router_new();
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
        assert_eq!(tyrus_http_router_cors(router, &cors), -1);
        tyrus_http_router_free(router);
    }
}

#[test]
fn rejects_routes_without_an_absolute_path() {
    let router = tyrus_http_router_new();
    let invalid = CString::new("health").unwrap();
    unsafe {
        assert_eq!(
            tyrus_http_router_get(
                router,
                invalid.as_ptr(),
                Some(health_handler),
                -1,
                std::ptr::null(),
                0
            ),
            -1
        );
        tyrus_http_router_free(router);
    }
}
