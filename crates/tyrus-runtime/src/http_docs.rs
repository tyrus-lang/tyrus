//! `app.docs()`: the OpenAPI document and the Swagger UI page for a router.
//!
//! The compiler describes every route when it registers it, as a JSON fragment
//! built from the route's declared contract (see `tyrus_core::openapi`). The
//! router keeps those fragments, and the document is assembled from them when
//! it is requested, so a route registered after `app.docs()` still appears.
//!
//! Nothing here is served unless the program called `app.docs()`, and every
//! path it adds runs the same `preHandler` chain an HTTP route runs, which is
//! how a program keeps its API description away from anyone it did not mean to
//! show it to.

use crate::types::{HttpPreHandler, HttpRouter};
use axum::http::{header, HeaderMap, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use tyrus_string::TyrusString;

/// The Swagger UI files, copied unmodified from `swagger-ui-dist` (Apache-2.0).
/// They live in a module of their own so a program that never calls
/// `app.docs()` does not link them.
const SWAGGER_UI_BUNDLE: &[u8] = include_bytes!("../assets/swagger-ui/swagger-ui-bundle.js");
const SWAGGER_UI_CSS: &[u8] = include_bytes!("../assets/swagger-ui/swagger-ui.css");

const DEFAULT_DOCS_PATH: &str = "/docs";
const DEFAULT_TITLE: &str = "API";
const DEFAULT_VERSION: &str = "1.0.0";

/// Where a router keeps the descriptions of its routes.
pub(crate) type RouteFragments = Arc<Mutex<Vec<String>>>;

struct DocsInfo {
    title: String,
    version: String,
    description: String,
}

/// Assembles the OpenAPI 3.1 document from route fragments.
///
/// A fragment that is not valid JSON is skipped rather than failing the whole
/// document: the compiler writes every fragment, so one that does not parse is
/// a bug to fix there, and the rest of the API is still worth describing.
fn build_document(fragments: &[String], info: &DocsInfo) -> Value {
    let mut paths = Map::new();
    let mut schemas = Map::new();
    for fragment in fragments {
        let Ok(fragment) = serde_json::from_str::<Value>(fragment) else {
            continue;
        };
        let (Some(path), Some(method)) = (fragment["path"].as_str(), fragment["method"].as_str())
        else {
            continue;
        };
        let entry = paths
            .entry(path.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(operations) = entry {
            operations.insert(method.to_string(), fragment["operation"].clone());
        }
        if let Value::Object(fragment_schemas) = &fragment["schemas"] {
            for (name, schema) in fragment_schemas {
                schemas
                    .entry(name.clone())
                    .or_insert_with(|| schema.clone());
            }
        }
    }
    let mut info_value = json!({ "title": info.title, "version": info.version });
    if !info.description.is_empty() {
        info_value["description"] = Value::String(info.description.clone());
    }
    let mut document = json!({
        "openapi": "3.1.0",
        "info": info_value,
        "paths": paths,
    });
    if !schemas.is_empty() {
        document["components"] = json!({ "schemas": schemas });
    }
    document
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn docs_page(base: &str, title: &str) -> String {
    // The URL is written into a script as a JSON string, so a path the program
    // chose cannot end the string or the script.
    let spec_url = serde_json::to_string(&format!("{base}/openapi.json"))
        .unwrap_or_else(|_| "\"/docs/openapi.json\"".to_string())
        .replace("</", "<\\/");
    let base = escape_html(base);
    let title = escape_html(title);
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<link rel="stylesheet" href="{base}/swagger-ui.css">
</head>
<body>
<div id="swagger-ui"></div>
<script src="{base}/swagger-ui-bundle.js"></script>
<script>
window.ui = SwaggerUIBundle({{ url: {spec_url}, dom_id: "#swagger-ui" }});
</script>
</body>
</html>
"##
    )
}

/// Runs a `preHandler` chain against a request that has no body, returning the
/// response of the first callback that answers.
pub(crate) fn refused_by_pre_handlers(
    pre_handlers: &[HttpPreHandler],
    route_params: &crate::http::RouteParams,
    headers: &HeaderMap,
    uri: &Uri,
    request_id: Option<&str>,
) -> Option<Response> {
    if pre_handlers.is_empty() {
        return None;
    }
    let path = uri.path().to_string();
    let query = crate::http::query_json(uri.query().unwrap_or_default());
    let params = crate::http::path_params_json(route_params, &path);
    let headers_text = crate::http::headers_json(headers);
    let cookies = crate::http::cookies_json(headers);
    let id = request_id.unwrap_or_default().to_string();
    // SAFETY: every source outlives the calls below, which end in this scope.
    let lend = |text: &str| unsafe { TyrusString::lend(text) }.unwrap_or_else(TyrusString::null);
    let request = crate::types::HttpRequest {
        id: lend(&id),
        method: lend("GET"),
        path: lend(&path),
        body: TyrusString::null(),
        params: lend(&params),
        query: lend(&query),
        headers: lend(&headers_text),
        cookies: lend(&cookies),
        raw_body: std::ptr::null(),
        raw_body_length: 0,
        parts: std::ptr::null(),
        parts_length: 0,
        body_stream: std::ptr::null(),
    };
    for pre_handler in pre_handlers {
        let mut response = crate::types::HttpResponse::empty();
        let key: *const crate::types::HttpResponse = &response;
        if unsafe { pre_handler(&request, &mut response) } != 0 {
            return Some(crate::http::finalize_response(
                response, key, false, false, None, None, None,
            ));
        }
    }
    None
}

#[derive(Clone, Copy)]
enum DocsAsset {
    Page,
    Document,
    Stylesheet,
    Script,
}

struct DocsRoute {
    base: String,
    info: DocsInfo,
    fragments: RouteFragments,
    pre_handlers: Vec<HttpPreHandler>,
    route_params: crate::http::RouteParams,
}

fn serve_asset(
    route: &DocsRoute,
    asset: DocsAsset,
    headers: &HeaderMap,
    uri: &Uri,
    request_id: Option<&str>,
) -> Response {
    if let Some(refusal) = refused_by_pre_handlers(
        &route.pre_handlers,
        &route.route_params,
        headers,
        uri,
        request_id,
    ) {
        return refusal;
    }
    match asset {
        DocsAsset::Page => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            docs_page(&route.base, &route.info.title),
        )
            .into_response(),
        DocsAsset::Document => {
            let fragments = match route.fragments.lock() {
                Ok(fragments) => fragments.clone(),
                Err(poisoned) => poisoned.into_inner().clone(),
            };
            let document = build_document(&fragments, &route.info);
            (
                [(header::CONTENT_TYPE, "application/json")],
                document.to_string(),
            )
                .into_response()
        }
        DocsAsset::Stylesheet => (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            SWAGGER_UI_CSS,
        )
            .into_response(),
        DocsAsset::Script => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            SWAGGER_UI_BUNDLE,
        )
            .into_response(),
    }
}

fn text_or(value: &TyrusString, default: &str) -> Result<String, ()> {
    if value.is_null() {
        return Ok(default.to_string());
    }
    let text = crate::types::text(value)?;
    Ok(if text.is_empty() {
        default.to_string()
    } else {
        text
    })
}

/// Keeps the description of one route. The compiler calls this right after it
/// registers the route.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_describe(
    router: *mut HttpRouter,
    fragment: TyrusString,
) -> i32 {
    let (Some(router), Ok(fragment)) = (unsafe { router.as_mut() }, crate::types::text(&fragment))
    else {
        return -1;
    };
    match router.openapi_fragments.lock() {
        Ok(mut fragments) => fragments.push(fragment),
        Err(poisoned) => poisoned.into_inner().push(fragment),
    }
    0
}

/// `app.docs({ path?, title?, version?, description?, preHandler? })`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn tyrus_http_router_docs(
    router: *mut HttpRouter,
    path: TyrusString,
    title: TyrusString,
    version: TyrusString,
    description: TyrusString,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> i32 {
    let Some(router) = (unsafe { router.as_mut() }) else {
        return -1;
    };
    let (Ok(base), Ok(title), Ok(version), Ok(description)) = (
        text_or(&path, DEFAULT_DOCS_PATH),
        text_or(&title, DEFAULT_TITLE),
        text_or(&version, DEFAULT_VERSION),
        text_or(&description, ""),
    ) else {
        eprintln!("error: `app.docs` options must be valid UTF-8");
        return -1;
    };
    let base = base.trim_end_matches('/').to_string();
    if !base.starts_with('/') {
        eprintln!("error: `app.docs` path `{base}` must start with `/`");
        return -1;
    }
    let route = Arc::new(DocsRoute {
        route_params: crate::http::RouteParams::parse(&base),
        base: base.clone(),
        info: DocsInfo {
            title,
            version,
            description,
        },
        fragments: Arc::clone(&router.openapi_fragments),
        pre_handlers: if pre_handlers.is_null() || pre_handlers_len == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(pre_handlers, pre_handlers_len) }.to_vec()
        },
    });
    let mut current = std::mem::take(&mut router.router);
    for (suffix, asset) in [
        ("", DocsAsset::Page),
        ("/openapi.json", DocsAsset::Document),
        ("/swagger-ui.css", DocsAsset::Stylesheet),
        ("/swagger-ui-bundle.js", DocsAsset::Script),
    ] {
        let route = Arc::clone(&route);
        current = current.route(
            &format!("{base}{suffix}"),
            axum::routing::get(
                move |headers: HeaderMap,
                      uri: Uri,
                      request_id: Option<axum::Extension<crate::http::RequestId>>| {
                    let route = Arc::clone(&route);
                    async move {
                        let request_id = request_id.map(|axum::Extension(id)| id.0);
                        serve_asset(&route, asset, &headers, &uri, request_id.as_deref())
                    }
                },
            ),
        );
    }
    router.router = current;
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    fn fragment(path: &str, method: &str, schema: &str) -> String {
        json!({
            "path": path,
            "method": method,
            "operation": { "responses": { "200": { "description": "OK" } } },
            "schemas": { schema: { "type": "object" } },
        })
        .to_string()
    }

    async fn get(
        router: &HttpRouter,
        path: &str,
        header: Option<(&str, &str)>,
    ) -> (StatusCode, String, String) {
        let mut request = axum::http::Request::get(path);
        if let Some((name, value)) = header {
            request = request.header(name, value);
        }
        let response = router
            .router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let body = axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap();
        (
            status,
            content_type,
            String::from_utf8_lossy(&body).into_owned(),
        )
    }

    #[test]
    fn a_document_merges_the_operations_and_schemas_of_every_route() {
        let fragments = vec![
            fragment("/users", "get", "User"),
            fragment("/users", "post", "User"),
            fragment("/health", "get", "Health"),
            "not json".to_string(),
        ];
        let document = build_document(
            &fragments,
            &DocsInfo {
                title: "Users API".to_string(),
                version: "2.0.0".to_string(),
                description: String::new(),
            },
        );
        assert_eq!(document["openapi"], "3.1.0");
        assert_eq!(document["info"]["title"], "Users API");
        assert!(document["info"].get("description").is_none());
        assert!(document["paths"]["/users"].get("get").is_some());
        assert!(document["paths"]["/users"].get("post").is_some());
        assert!(document["paths"]["/health"].get("get").is_some());
        assert!(document["components"]["schemas"].get("User").is_some());
        assert!(document["components"]["schemas"].get("Health").is_some());
    }

    #[test]
    fn the_docs_page_cannot_be_broken_out_of_by_its_title_or_path() {
        let page = docs_page("/docs", "<script>alert(1)</script>");
        assert!(!page.contains("<script>alert(1)</script>"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains(r#"url: "/docs/openapi.json""#));
    }

    #[tokio::test]
    async fn docs_serve_the_document_page_and_assets_with_routes_added_later() {
        let router = crate::http::tyrus_http_router_new();
        let router_ref = unsafe { &mut *router };
        unsafe {
            let base = TyrusString::literal("/reference/");
            let title = TyrusString::literal("Users API");
            assert_eq!(
                tyrus_http_router_docs(
                    router,
                    base,
                    title,
                    TyrusString::null(),
                    TyrusString::null(),
                    std::ptr::null(),
                    0,
                ),
                0
            );
            let described = fragment("/users/{id}", "get", "User");
            assert_eq!(
                tyrus_http_router_describe(
                    router,
                    TyrusString::literal(Box::leak(described.into_boxed_str()))
                ),
                0
            );
        }

        let (status, content_type, body) = get(router_ref, "/reference/openapi.json", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(content_type, "application/json");
        let document: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(document["info"]["title"], "Users API");
        assert_eq!(document["info"]["version"], DEFAULT_VERSION);
        assert!(document["paths"]["/users/{id}"].get("get").is_some());

        let (status, content_type, body) = get(router_ref, "/reference", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(content_type.starts_with("text/html"));
        assert!(body.contains("/reference/swagger-ui-bundle.js"));

        let (status, content_type, body) =
            get(router_ref, "/reference/swagger-ui-bundle.js", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(content_type.starts_with("text/javascript"));
        assert_eq!(body.len(), SWAGGER_UI_BUNDLE.len());

        unsafe { crate::http::tyrus_http_router_free(router) };
    }

    unsafe extern "C" fn require_docs_token(
        request: *const crate::types::HttpRequest,
        response: *mut crate::types::HttpResponse,
    ) -> i32 {
        if unsafe { (*request).headers.as_str() }.contains("x-docs-token") {
            return 0;
        }
        unsafe {
            (*response).status = 403;
            (*response).body = crate::types::HttpBody::from_text(TyrusString::literal("forbidden"));
        }
        1
    }

    #[tokio::test]
    async fn a_pre_handler_guards_every_docs_path() {
        let router = crate::http::tyrus_http_router_new();
        let router_ref = unsafe { &mut *router };
        let pre_handlers: [HttpPreHandler; 1] = [require_docs_token];
        unsafe {
            assert_eq!(
                tyrus_http_router_docs(
                    router,
                    TyrusString::null(),
                    TyrusString::null(),
                    TyrusString::null(),
                    TyrusString::null(),
                    pre_handlers.as_ptr(),
                    pre_handlers.len(),
                ),
                0
            );
        }
        for path in [
            "/docs",
            "/docs/openapi.json",
            "/docs/swagger-ui.css",
            "/docs/swagger-ui-bundle.js",
        ] {
            let (status, _, _) = get(router_ref, path, None).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{path} was served without the token"
            );
        }
        let (status, _, _) = get(
            router_ref,
            "/docs/openapi.json",
            Some(("x-docs-token", "yes")),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        unsafe { crate::http::tyrus_http_router_free(router) };
    }
}
