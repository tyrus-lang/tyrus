use super::*;

/// A route registered with a literal path on a `const` router, kept per block
/// so that a later registration in the same block, which always runs after it,
/// can be compared with it.
#[derive(Clone)]
pub(super) struct RegisteredRoute {
    router: String,
    router_scope: usize,
    method: String,
    path: String,
    span: Span,
}

impl TypeChecker {
    pub(super) fn check_duplicate_http_route(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) {
        let ExprKind::Ident(router) = &object.kind else {
            return;
        };
        let Some(Expr {
            kind: ExprKind::StrLit(path),
            span,
        }) = args.first()
        else {
            return;
        };
        let Some(router_scope) = self
            .scopes
            .iter()
            .rposition(|scope| scope.get(router).is_some_and(|symbol| !symbol.mutable))
        else {
            return;
        };
        if self.scopes[router_scope + 1..]
            .iter()
            .any(|scope| scope.contains_key(router))
        {
            return;
        }
        let method = method.to_ascii_uppercase();
        let shape = route_shape(path);
        let Some(block) = self.http_routes.last_mut() else {
            return;
        };
        let earlier = block
            .iter()
            .find(|route| {
                route.router == *router
                    && route.router_scope == router_scope
                    && route_shape(&route.path) == shape
                    && (route.method == method || route.path != *path)
            })
            .cloned();
        let Some(earlier) = earlier else {
            block.push(RegisteredRoute {
                router: router.clone(),
                router_scope,
                method,
                path: path.clone(),
                span: *span,
            });
            return;
        };
        let (message, help) = if earlier.path == *path {
            (
                format!("route `{method} {path}` is registered twice on `{router}`"),
                format!(
                    "`{router}` serves one handler for each method and path, and `listen` fails with `ERR_HTTP_ROUTE_CONFLICT` while both are registered; remove one of the `{method} {path}` routes or give it another path"
                ),
            )
        } else {
            (
                format!(
                    "route `{method} {path}` names the path parameters of `{} {}` differently on `{router}`",
                    earlier.method, earlier.path
                ),
                format!(
                    "a path position takes one parameter name on a router, and `listen` fails with `ERR_HTTP_ROUTE_CONFLICT` while both are registered; write `{}` here as well",
                    earlier.path
                ),
            )
        };
        self.error_at_with_help("E3120", message, *span, vec![help]);
        if let Some(last) = self.diagnostics.last_mut() {
            last.related.push((
                earlier.span,
                format!(
                    "`{} {}` is first registered here",
                    earlier.method, earlier.path
                ),
            ));
        }
    }
}

fn route_shape(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if segment.starts_with(':') {
                ":"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}
