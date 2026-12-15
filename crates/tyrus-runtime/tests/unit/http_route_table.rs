use super::*;
use axum::Router;
use axum::routing::{get, post};

fn axum_accepts(routes: &[(&str, &str)]) -> bool {
    let routes: Vec<(String, String)> = routes
        .iter()
        .map(|(method, path)| ((*method).to_string(), (*path).to_string()))
        .collect();
    std::panic::catch_unwind(move || {
        let mut router: Router = Router::new();
        for (method, path) in &routes {
            router = match method.as_str() {
                "GET" => router.route(path, get(|| async { "" })),
                _ => router.route(path, post(|| async { "" })),
            };
        }
        router
    })
    .is_ok()
}

fn table_accepts(routes: &[(&str, &str)]) -> bool {
    let mut table = RouteTable::default();
    routes
        .iter()
        .all(|(method, path)| table.reserve(method, path).is_ok())
}

#[test]
fn the_table_refuses_exactly_the_routes_that_would_abort_the_server() {
    let cases: &[&[(&str, &str)]] = &[
        &[("GET", "/users"), ("POST", "/users")],
        &[("GET", "/users"), ("GET", "/users")],
        &[("GET", "/users/{id}"), ("POST", "/users/{id}")],
        &[("GET", "/users/{id}"), ("GET", "/users/{name}")],
        &[("GET", "/users/{id}"), ("POST", "/users/{name}")],
        &[("GET", "/users/{id}/posts"), ("GET", "/users/{name}/likes")],
        &[("GET", "/users/{id}"), ("GET", "/users/me")],
        &[("GET", "/users/{id}"), ("GET", "/users/{id}/posts")],
        &[("GET", "/files/{*rest}"), ("GET", "/files/{*path}")],
        &[("GET", "/a/{x}"), ("GET", "/b/{y}")],
        &[("GET", "/users/"), ("GET", "/users")],
        &[("GET", "/a/{x}/b"), ("POST", "/a/{y}/b")],
        &[("GET", "/files/{id}"), ("GET", "/files/{*rest}")],
        &[("GET", "/files/{*rest}"), ("POST", "/files/{id}")],
        &[("GET", "/files/{id}/meta"), ("GET", "/files/{*rest}")],
        &[("GET", "/files/{*rest}"), ("GET", "/files/{id}/meta")],
        &[("GET", "/files/{*rest}"), ("GET", "/files/readme")],
        &[("GET", "/files/{*rest}"), ("GET", "/files")],
        &[
            ("GET", "/files/{id}/{*rest}"),
            ("GET", "/files/{key}/{*path}"),
        ],
    ];
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let verdicts: Vec<(bool, bool)> = cases
        .iter()
        .map(|routes| (table_accepts(routes), axum_accepts(routes)))
        .collect();
    std::panic::set_hook(previous_hook);
    let mismatches: Vec<_> = cases
        .iter()
        .zip(verdicts)
        .filter(|(_, (table, axum))| table != axum)
        .map(|(routes, (_, axum))| (routes, axum))
        .collect();
    assert!(
        mismatches.is_empty(),
        "axum verdicts differ: {mismatches:?}"
    );
}

#[test]
fn a_duplicate_route_names_the_conflict() {
    let mut table = RouteTable::default();
    assert_eq!(table.reserve("GET", "/health"), Ok(()));
    assert_eq!(table.reserve("GET", "/health"), Err(DUPLICATE_ROUTE));
    assert_eq!(
        table
            .reserve("POST", "/users/{name}")
            .and(table.reserve("GET", "/users/{id}")),
        Err(PARAMETER_NAME_CONFLICT)
    );
}

#[test]
fn a_refused_route_reserves_nothing() {
    let mut table = RouteTable::default();
    assert_eq!(table.reserve("GET", "/users/{id}"), Ok(()));
    assert_eq!(
        table.reserve("POST", "/users/{name}"),
        Err(PARAMETER_NAME_CONFLICT)
    );
    assert_eq!(table.reserve("POST", "/users/{id}"), Ok(()));
}

#[test]
fn only_the_first_error_is_kept() {
    let mut table = RouteTable::default();
    assert_eq!(table.first_error(), None);
    table.record_error("ERR_A", "first");
    table.record_error("ERR_B", "second");
    assert_eq!(table.first_error(), Some(("ERR_A", "first")));
}
