use tyrus_core::parser::Parser;
use tyrus_core::type_checker::{CheckDiagnostic, TypeChecker};

const PRELUDE: &str = "enum HttpStatus { Ok = 200 } interface Health { ok: boolean; } interface UserParams { id: string; } interface NameParams { name: string; }\n";

fn route(method: &str, path: &str) -> String {
    let params = if path.contains(":id") {
        "params: UserParams, "
    } else if path.contains(":name") {
        "params: NameParams, "
    } else {
        ""
    };
    format!(
        "app.{method}('{path}', {{ {params}response: {{ 200: Health }}, handler: (request, reply) => {{ reply.status(HttpStatus.Ok).send({{ ok: true }}); }} }});"
    )
}

fn duplicate_route_diagnostics(body: &str) -> (String, Vec<CheckDiagnostic>) {
    let source = format!("{PRELUDE}{body}");
    let program = Parser::from_source(&source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new()
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E3120")
        .collect();
    (source, diagnostics)
}

#[test]
fn a_route_registered_twice_points_at_both_paths() {
    let body = format!(
        "const app: HttpRouter = __tyrus_http_createRouter();\n{}\n{}\n",
        route("get", "/health"),
        route("get", "/health")
    );
    let (source, diagnostics) = duplicate_route_diagnostics(&body);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(
        diagnostic.message,
        "route `GET /health` is registered twice on `app`"
    );
    let span = diagnostic.span.expect("the second path has a range");
    let second_line = source.rfind("app.get").unwrap();
    assert!(span.start > second_line, "{span:?}");
    assert_eq!(&source[span.start..span.end], "'/health'");
    let (first, label) = &diagnostic.related[0];
    assert!(first.start < second_line);
    assert_eq!(&source[first.start..first.end], "'/health'");
    assert_eq!(label, "`GET /health` is first registered here");
    assert_eq!(
        diagnostic.help,
        vec!["`app` serves one handler for each method and path, and `listen` fails with `ERR_HTTP_ROUTE_CONFLICT` while both are registered; remove one of the `GET /health` routes or give it another path".to_string()]
    );
}

#[test]
fn routes_that_name_one_parameter_differently_conflict_across_methods() {
    let body = format!(
        "const app: HttpRouter = __tyrus_http_createRouter();\n{}\n{}\n",
        route("get", "/users/:id"),
        route("delete", "/users/:name")
    );
    let (_, diagnostics) = duplicate_route_diagnostics(&body);
    let messages: Vec<_> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        vec![
            "route `DELETE /users/:name` names the path parameters of `GET /users/:id` differently on `app`"
        ]
    );
    assert_eq!(
        diagnostics[0].help,
        vec!["a path position takes one parameter name on a router, and `listen` fails with `ERR_HTTP_ROUTE_CONFLICT` while both are registered; write `/users/:id` here as well".to_string()]
    );
}

#[test]
fn routes_that_can_be_served_together_are_accepted() {
    let cases = [
        format!(
            "const app: HttpRouter = __tyrus_http_createRouter();\n{}\n{}\n",
            route("get", "/users/:id"),
            route("delete", "/users/:id")
        ),
        format!(
            "const app: HttpRouter = __tyrus_http_createRouter();\nconst admin: HttpRouter = __tyrus_http_createRouter();\n{}\n{}\n",
            route("get", "/health"),
            route("get", "/health").replacen("app.", "admin.", 1)
        ),
        format!(
            "const app: HttpRouter = __tyrus_http_createRouter();\nconst main = (debug: boolean): void => {{ if (debug) {{ {} }} else {{ {} }} }};\n",
            route("get", "/health"),
            route("get", "/health")
        ),
        format!(
            "const app: HttpRouter = __tyrus_http_createRouter();\n{}\n{}\n",
            route("get", "/users/me"),
            route("get", "/users/:id")
        ),
    ];
    for body in cases {
        let (_, diagnostics) = duplicate_route_diagnostics(&body);
        assert!(diagnostics.is_empty(), "{body}\n{diagnostics:?}");
    }
}
