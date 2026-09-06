//! Lint rule implementations. Each rule reads the shared [`LintContext`] and
//! returns raw diagnostics; the engine attaches the configured severity.

use crate::{LintContext, LintFix, RuleDiagnostic, SpannedToken};
use std::collections::HashSet;
use std::ops::Range;
use tyrus_core::analysis::SymbolKind;
use tyrus_core::ast::{Expr, ExprKind, Item, Program, Stmt, StmtKind, Type};
use tyrus_core::lexer::Token;

/// Dispatch a rule by name.
pub fn run(rule: &str, ctx: &LintContext) -> Vec<RuleDiagnostic> {
    match rule {
        "api-no-verb-in-path" => api_no_verb_in_path(ctx),
        "api-prefer-plural-resources" => api_prefer_plural_resources(ctx),
        "api-prefer-resource-nouns" => api_prefer_resource_nouns(ctx),
        "controller-no-try-catch" => controller_no_try_catch(ctx),
        "http-no-raw-status-code" => http_no_raw_status_code(ctx),
        "no-layer-skip" => no_layer_skip(ctx),
        "no-unused-vars" => no_unused_vars(ctx),
        "no-unused-imports" => no_unused_imports(ctx),
        "no-unused-functions" => no_unused_functions(ctx),
        "no-duplicate-imports" => no_duplicate_imports(ctx),
        "no-upward-imports" => no_upward_imports(ctx),
        "prefer-const" => prefer_const(ctx),
        "no-shadow" => no_shadow(ctx),
        "no-null-literal" => no_null_literal(ctx),
        "no-force-unwrap" => no_force_unwrap(ctx),
        "no-unreachable-code" => no_unreachable_code(ctx),
        "no-unsafe-finally" => no_unsafe_finally(ctx),
        "no-empty-catch" => no_empty_catch(ctx),
        "no-empty-block" => no_empty_block(ctx),
        "use-caught-error" => use_caught_error(ctx),
        "no-duplicate-case" => no_duplicate_case(ctx),
        "prefer-nullish-coalescing" => prefer_nullish_coalescing(ctx),
        "no-unnecessary-await" => no_unnecessary_await(ctx),
        "no-unnecessary-allocation" => no_unnecessary_allocation(ctx),
        "no-uninitialized-variable" => no_uninitialized_variable(ctx),
        "no-string-concat-in-loop" => no_string_concat_in_loop(ctx),
        "repository-no-http-error" => repository_no_http_error(ctx),
        "route-no-business-logic" => route_no_business_logic(ctx),
        "service-no-reply" => service_no_reply(ctx),
        _ => Vec::new(),
    }
}

// ── Symbol-based rules ────────────────────────────────────────────────────────

const HTTP_ROUTE_METHODS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "head", "options", "connect", "trace", "all",
];

const PATH_VERBS: &[&str] = &[
    "add", "create", "delete", "edit", "fetch", "get", "list", "remove", "save", "search", "set",
    "update",
];

const SINGLETON_RESOURCES: &[&str] = &[
    "auth", "health", "login", "logout", "me", "metrics", "ping", "profile", "status",
];

#[derive(Debug, Clone)]
struct RoutePath<'a> {
    path: &'a str,
    range: Range<usize>,
}

fn route_paths<'a>(ctx: &'a LintContext) -> Vec<RoutePath<'a>> {
    let mut paths = Vec::new();
    let tokens = ctx.tokens;
    for index in 0..tokens.len() {
        if !matches!(tokens[index].token, Token::Dot) {
            continue;
        }
        let is_route_method = matches!(tokens.get(index + 1).map(|token| &token.token), Some(Token::Ident(method)) if HTTP_ROUTE_METHODS.contains(&method.as_str()));
        if !is_route_method
            || !matches!(
                tokens.get(index + 2).map(|token| &token.token),
                Some(Token::LParen)
            )
        {
            continue;
        }
        let Some(path_token) = tokens.get(index + 3) else {
            continue;
        };
        let Token::StringLit(path) = &path_token.token else {
            continue;
        };
        if !path.starts_with('/') {
            continue;
        }
        paths.push(RoutePath {
            path,
            range: path_token.range.clone(),
        });
    }
    paths
}

fn route_static_segments(path: &str) -> Vec<&str> {
    path.trim_matches('/')
        .split('/')
        .filter(|segment| !segment.is_empty())
        .filter(|segment| !segment.starts_with(':') && !segment.starts_with('{'))
        .collect()
}

fn segment_starts_with_verb(segment: &str) -> Option<&'static str> {
    let original = segment.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let normalized = segment
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
        .to_ascii_lowercase();
    PATH_VERBS.iter().copied().find(|verb| {
        normalized == *verb
            || normalized
                .strip_prefix(*verb)
                .is_some_and(|rest| rest.starts_with('-') || rest.starts_with('_'))
            || original.strip_prefix(*verb).is_some_and(|rest| {
                rest.chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_uppercase())
            })
    })
}

fn api_no_verb_in_path(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    route_paths(ctx)
        .into_iter()
        .filter_map(|route| {
            let verb = route_static_segments(route.path)
                .into_iter()
                .find_map(segment_starts_with_verb)?;
            Some(RuleDiagnostic {
                range: route.range,
                message: format!("avoid action verb `{verb}` in HTTP route path"),
                help: Some(
                    "model the route as a resource path and choose the action with the HTTP method"
                        .to_string(),
                ),
                note: None,
                fix: None,
            })
        })
        .collect()
}

fn api_prefer_resource_nouns(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    route_paths(ctx)
        .into_iter()
        .filter_map(|route| {
            let first = route_static_segments(route.path).into_iter().next()?;
            let verb = segment_starts_with_verb(first)?;
            Some(RuleDiagnostic {
                range: route.range,
                message: format!("HTTP route path should start with a resource noun, not `{verb}`"),
                help: Some("prefer paths such as `/users`, `/products`, or `/orders`".to_string()),
                note: None,
                fix: None,
            })
        })
        .collect()
}

fn api_prefer_plural_resources(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    route_paths(ctx)
        .into_iter()
        .filter_map(|route| {
            let first = route_static_segments(route.path).into_iter().next()?;
            let lower = first.to_ascii_lowercase();
            if lower.ends_with('s')
                || SINGLETON_RESOURCES.contains(&lower.as_str())
                || segment_starts_with_verb(first).is_some()
            {
                return None;
            }
            Some(RuleDiagnostic {
                range: route.range,
                message: format!("prefer plural resource name `{first}s` in HTTP route path"),
                help: Some(
                    "use plural collection names such as `/users` for REST resources".to_string(),
                ),
                note: None,
                fix: None,
            })
        })
        .collect()
}

fn http_no_raw_status_code(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for index in 0..tokens.len() {
        if !matches!(tokens[index].token, Token::Dot) {
            continue;
        }
        let is_status_call = matches!(tokens.get(index + 1).map(|token| &token.token), Some(Token::Ident(method)) if method == "status")
            && matches!(
                tokens.get(index + 2).map(|token| &token.token),
                Some(Token::LParen)
            );
        if !is_status_call {
            continue;
        }
        let Some(status_token) = tokens.get(index + 3) else {
            continue;
        };
        let Token::IntLit(status) = status_token.token else {
            continue;
        };
        let help = http_status_member(status)
            .map(|member| format!("use `reply.status(HttpStatus.{member})` instead"))
            .unwrap_or_else(|| {
                "use a named `HttpStatus` member instead of a raw number".to_string()
            });
        diagnostics.push(RuleDiagnostic {
            range: status_token.range.clone(),
            message: format!("avoid raw HTTP status code `{status}`"),
            help: Some(help),
            note: None,
            fix: None,
        });
    }
    diagnostics
}

fn http_status_member(status: i128) -> Option<&'static str> {
    match status {
        200 => Some("Ok"),
        201 => Some("Created"),
        202 => Some("Accepted"),
        204 => Some("NoContent"),
        400 => Some("BadRequest"),
        401 => Some("Unauthorized"),
        403 => Some("Forbidden"),
        404 => Some("NotFound"),
        409 => Some("Conflict"),
        422 => Some("UnprocessableEntity"),
        500 => Some("InternalServerError"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ApiLayer {
    Routes,
    Controllers,
    Services,
    Repositories,
}

impl ApiLayer {
    fn label(self) -> &'static str {
        match self {
            ApiLayer::Routes => "routes",
            ApiLayer::Controllers => "controllers",
            ApiLayer::Services => "services",
            ApiLayer::Repositories => "repositories",
        }
    }
}

fn current_api_layer(ctx: &LintContext) -> Option<ApiLayer> {
    ctx.file.and_then(|file| {
        file.components()
            .find_map(|component| layer_from_segment(&component.as_os_str().to_string_lossy()))
    })
}

fn layer_from_segment(segment: &str) -> Option<ApiLayer> {
    match segment {
        "routes" => Some(ApiLayer::Routes),
        "controllers" => Some(ApiLayer::Controllers),
        "services" => Some(ApiLayer::Services),
        "repositories" => Some(ApiLayer::Repositories),
        _ => None,
    }
}

fn import_api_layer(source: &str) -> Option<ApiLayer> {
    source
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != "." && *segment != "..")
        .find_map(layer_from_segment)
}

fn api_layer_imports<'a>(
    ctx: &'a LintContext,
) -> Vec<(&'a tyrus_core::analysis::Symbol, ApiLayer)> {
    ctx.analysis
        .symbols
        .iter()
        .filter_map(|symbol| {
            if symbol.kind != SymbolKind::Import {
                return None;
            }
            let source = symbol.import_source.as_deref()?;
            let layer = import_api_layer(source)?;
            Some((symbol, layer))
        })
        .collect()
}

fn controller_no_try_catch(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    if current_api_layer(ctx) != Some(ApiLayer::Controllers) {
        return Vec::new();
    }
    ctx.tokens
        .iter()
        .filter(|token| matches!(token.token, Token::Try | Token::Catch))
        .map(|token| RuleDiagnostic {
            range: token.range.clone(),
            message: "controller module should not catch expected errors".to_string(),
            help: Some(
                "let the service return domain results or throw domain errors, then map them at the controller boundary"
                    .to_string(),
            ),
            note: None,
            fix: None,
        })
        .collect()
}

fn no_layer_skip(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let Some(current) = current_api_layer(ctx) else {
        return Vec::new();
    };
    api_layer_imports(ctx)
        .into_iter()
        .filter_map(|(symbol, target)| {
            let skips_layer = matches!(
                (current, target),
                (
                    ApiLayer::Routes,
                    ApiLayer::Services | ApiLayer::Repositories
                ) | (ApiLayer::Controllers, ApiLayer::Repositories)
            );
            skips_layer.then(|| RuleDiagnostic {
                range: symbol.declaration.clone(),
                message: format!(
                    "`{}` imports `{}` and skips the expected API layer",
                    current.label(),
                    target.label()
                ),
                help: Some(
                    "depend on the next layer down instead of jumping across API layers"
                        .to_string(),
                ),
                note: None,
                fix: None,
            })
        })
        .collect()
}

fn no_upward_imports(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let Some(current) = current_api_layer(ctx) else {
        return Vec::new();
    };
    api_layer_imports(ctx)
        .into_iter()
        .filter(|(_, target)| *target < current)
        .map(|(symbol, target)| RuleDiagnostic {
            range: symbol.declaration.clone(),
            message: format!(
                "`{}` module must not import upward from `{}`",
                current.label(),
                target.label()
            ),
            help: Some(
                "move shared code to schemas/models or depend only on lower API layers".to_string(),
            ),
            note: None,
            fix: None,
        })
        .collect()
}

fn is_used(ctx: &LintContext, declaration: &Range<usize>) -> bool {
    ctx.analysis
        .references
        .iter()
        .any(|reference| reference.definition.as_ref() == Some(declaration))
}

/// Names of `let x: T;` declarations without an initializer (deferred), anywhere
/// in the program. Such bindings are owned by the compiler's definite-assignment
/// diagnostics, so symbol-based lint rules skip them.
fn deferred_var_names(program: &Program) -> HashSet<String> {
    let mut names = HashSet::new();
    for item in &program.items {
        match item {
            Item::FnDecl { body, .. } => collect_deferred(body, &mut names),
            Item::Stmt(statement) => collect_deferred_stmt(statement, &mut names),
            _ => {}
        }
    }
    names
}

fn collect_deferred(body: &[Stmt], names: &mut HashSet<String>) {
    for statement in body {
        collect_deferred_stmt(statement, names);
    }
}

fn collect_deferred_stmt(statement: &Stmt, names: &mut HashSet<String>) {
    if let Stmt {
        kind: StmtKind::VarDecl {
            name, value: None, ..
        },
        ..
    } = statement
    {
        names.insert(name.clone());
    }
    // Recurse into nested blocks and closure bodies.
    if let Stmt {
        kind:
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }),
        ..
    } = statement
    {
        collect_deferred(then_block, names);
        if let Some(else_block) = else_block {
            collect_deferred(else_block, names);
        }
    }
    match statement.kind() {
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. } => collect_deferred(body, names),
        StmtKind::For {
            init, update, body, ..
        } => {
            collect_deferred_stmt(init, names);
            collect_deferred_stmt(update, names);
            collect_deferred(body, names);
        }
        StmtKind::Switch { cases, default, .. } => {
            cases
                .iter()
                .for_each(|case| collect_deferred(&case.body, names));
            if let Some(default) = default {
                collect_deferred(default, names);
            }
        }
        StmtKind::Match { arms, default, .. } => {
            arms.iter()
                .for_each(|arm| collect_deferred(&arm.body, names));
            if let Some(default) = default {
                collect_deferred(default, names);
            }
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            collect_deferred(try_body, names);
            collect_deferred(catch_body, names);
            if let Some(finally_body) = finally_body {
                collect_deferred(finally_body, names);
            }
        }
        _ => {}
    }
    // Closures declared as values introduce their own deferred bindings.
    for_each_value_expr(statement, &mut |expr| {
        if let ExprKind::ArrowFn { body, .. } = expr.kind() {
            collect_deferred(body, names);
        }
    });
}

fn no_null_literal(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    ctx.tokens
        .iter()
        .filter(|token| matches!(token.token, Token::Null))
        .map(|token| RuleDiagnostic {
            range: token.range.clone(),
            message: "`null` is not a value in tyrus".to_string(),
            help: Some(
                "use `T?` for nullable types and omit optional values instead".to_string(),
            ),
            note: Some(
                "absence is represented by optional fields, optional parameters, and external boundaries"
                    .to_string(),
            ),
            fix: None,
        })
        .collect()
}

/// Apply `visit` to the top-level value expressions a statement holds.
fn for_each_value_expr(statement: &Stmt, visit: &mut dyn FnMut(&Expr)) {
    match statement.kind() {
        StmtKind::VarDecl { value: Some(v), .. }
        | StmtKind::Assign { value: v, .. }
        | StmtKind::Return(Some(v))
        | StmtKind::Throw(v)
        | StmtKind::Expr(v) => visit(v),
        _ => {}
    }
}

/// Surface the compiler's definite-assignment diagnostics (a deferred `let`
/// used before assignment or never assigned) in `tyrus lint`, reusing the shared
/// analysis rather than recomputing the flow.
fn no_uninitialized_variable(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    ctx.analysis
        .diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code == tyrus_core::definite_assignment::USE_BEFORE_ASSIGN
                || (diagnostic.code == tyrus_core::definite_assignment::NEVER_ASSIGNED
                    && diagnostic
                        .message
                        .contains("declared but never assigned a value"))
        })
        .map(|diagnostic| RuleDiagnostic {
            range: diagnostic.range.clone(),
            message: diagnostic.message.clone(),
            help: diagnostic.help.first().cloned(),
            note: None,
            fix: None,
        })
        .collect()
}

fn no_unused_vars(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    // Deferred declarations (`let x: T;`) are handled by the compiler's
    // definite-assignment diagnostics (E0381/E0382), which carry a clearer
    // message than "never used".
    let deferred = deferred_var_names(ctx.program);
    ctx.analysis
        .symbols
        .iter()
        // Exported bindings are public API and may legitimately have no local
        // use, exactly like exported functions.
        .filter(|symbol| {
            symbol.kind == SymbolKind::Variable
                && !symbol.exported
                && !symbol.name.starts_with('_')
                && !deferred.contains(&symbol.name)
        })
        .filter(|symbol| !is_used(ctx, &symbol.declaration))
        .map(|symbol| RuleDiagnostic {
            range: symbol.declaration.clone(),
            message: format!("variable `{}` is never used", symbol.name),
            help: Some(format!(
                "remove the declaration or prefix it with `_{}`",
                symbol.name
            )),
            note: None,
            fix: None,
        })
        .collect()
}

fn no_unused_imports(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    ctx.analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import && !symbol.name.starts_with('_'))
        .filter(|symbol| !is_used(ctx, &symbol.declaration))
        .filter(|symbol| !is_used_as_a_type(ctx, &symbol.name))
        .map(|symbol| RuleDiagnostic {
            range: symbol.declaration.clone(),
            message: format!("import `{}` is never used", symbol.name),
            help: Some("remove the unused import".to_string()),
            note: None,
            fix: None,
        })
        .collect()
}

/// Whether `name` — an imported interface such as `tyrus:os`'s `CpuInfo` —
/// shows up in some *other* symbol's resolved type, even though `name`
/// itself is never spelled out as a token anywhere: `import { CpuInfo,
/// userInfo } from "tyrus:os"; const info = userInfo(); info.username`
/// resolves `.username` through `UserInfo`'s field list without ever
/// writing `UserInfo` in the source, so [`is_used`]'s lexical reference
/// search never finds it. `Symbol.ty` already carries the checker's own
/// resolved type as a display string, populated whether or not the binding
/// has an explicit annotation, so a whole-word match there is enough — no
/// need to walk `Type` structurally.
///
/// Deliberately narrower than "any expression's type mentions `name`
/// anywhere": a bare, unbound `cpus()` — never assigned to a name — already
/// has `"CpuInfo[]"` as its own resolved expression type from `cpus`'s
/// signature alone, with or without a field ever being read, and with or
/// without `CpuInfo` imported at all (an `Array<T>`'s `.length` does not
/// need `T`'s field list) — checking every expression's type would call
/// `CpuInfo` used there too, silently hiding a genuinely unused import.
/// Restricting the search to *named bindings* keeps that case correctly
/// flagged, at the cost of a narrower blind spot symmetrical to the one
/// this closes: `const cores = cpus(); cores.length` (bound, but only ever
/// used through a property `CpuInfo`'s fields have nothing to do with)
/// still reads as "used" here. That trade favors not regressing the exact,
/// common shape (`const x = call(); x.field`) this rule exists to support.
fn is_used_as_a_type(ctx: &LintContext, name: &str) -> bool {
    fn mentions(text: &str, name: &str) -> bool {
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == name)
    }
    ctx.analysis
        .symbols
        .iter()
        .any(|symbol| symbol.kind != SymbolKind::Import && mentions(&symbol.ty, name))
}

fn no_unused_functions(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    // `@test` functions are run by `tyrus test`, not called directly.
    let tests: HashSet<&str> = ctx.program.tests.iter().map(String::as_str).collect();
    ctx.analysis
        .symbols
        .iter()
        .filter(|symbol| {
            symbol.kind == SymbolKind::Function
                && !symbol.exported
                && symbol.name != "main"
                && !symbol.name.starts_with('_')
                && !tests.contains(symbol.name.as_str())
        })
        .filter(|symbol| !is_used(ctx, &symbol.declaration))
        .map(|symbol| RuleDiagnostic {
            range: symbol.declaration.clone(),
            message: format!("function `{}` is never used", symbol.name),
            help: Some("remove it, or export it if it is part of the public API".to_string()),
            note: None,
            fix: None,
        })
        .collect()
}

fn repository_no_http_error(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    if current_api_layer(ctx) != Some(ApiLayer::Repositories) {
        return Vec::new();
    }
    let mut diagnostics = Vec::new();
    for symbol in &ctx.analysis.symbols {
        if symbol.kind == SymbolKind::Import
            && symbol.import_source.as_deref() == Some("tyrus:http")
            && symbol.imported_name.as_deref().unwrap_or(&symbol.name) == "HttpReply"
        {
            diagnostics.push(RuleDiagnostic {
                range: symbol.declaration.clone(),
                message: "repository module should not depend on `HttpReply`".to_string(),
                help: Some(
                    "throw a database/domain error or return null and let the service decide"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    for reference in &ctx.analysis.references {
        if reference.name == "HttpReply" {
            diagnostics.push(RuleDiagnostic {
                range: reference.range.clone(),
                message: "repository module should not construct or use `HttpReply`".to_string(),
                help: Some(
                    "throw a database/domain error or return null and let the service decide"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn route_no_business_logic(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    if current_api_layer(ctx) != Some(ApiLayer::Routes) {
        return Vec::new();
    }
    let mut diagnostics = Vec::new();
    for (symbol, target) in api_layer_imports(ctx) {
        if matches!(target, ApiLayer::Services | ApiLayer::Repositories) {
            diagnostics.push(RuleDiagnostic {
                range: symbol.declaration.clone(),
                message: format!(
                    "route module should not import `{}` directly",
                    target.label()
                ),
                help: Some(
                    "keep route files declarative and call controllers from route handlers"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics.extend(inline_route_handler_diagnostics(ctx));
    diagnostics
}

fn inline_route_handler_diagnostics(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let mut diagnostics = Vec::new();
    for (index, token) in ctx.tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Ident(name) if name == "handler") {
            continue;
        }
        let Some(next) = ctx.tokens.get(index + 1) else {
            continue;
        };
        if !matches!(next.token, Token::Colon) {
            continue;
        }
        let mut depth = 0i32;
        let mut cursor = index + 2;
        while let Some(candidate) = ctx.tokens.get(cursor) {
            match candidate.token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                Token::Comma if depth == 0 => break,
                Token::Arrow => {
                    diagnostics.push(RuleDiagnostic {
                        range: token.range.clone(),
                        message: "route module should not define inline handler business logic".to_string(),
                        help: Some("move the handler body to a controller and reference the controller from the route".to_string()),
                        note: None,
                        fix: None,
                    });
                    break;
                }
                _ => {}
            }
            cursor += 1;
        }
    }
    diagnostics
}

fn service_no_reply(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    if !is_service_file(ctx) {
        return Vec::new();
    }
    let mut diagnostics = Vec::new();
    for symbol in &ctx.analysis.symbols {
        if symbol.kind == SymbolKind::Import
            && symbol.import_source.as_deref() == Some("tyrus:http")
            && matches!(
                symbol.imported_name.as_deref().unwrap_or(&symbol.name),
                "HttpReply" | "HttpStatus"
            )
        {
            diagnostics.push(RuleDiagnostic {
                range: symbol.declaration.clone(),
                message: format!(
                    "service module must not depend on HTTP response API `{}`",
                    symbol.name
                ),
                help: Some(
                    "move response handling to a controller and keep services transport-agnostic"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
        if matches!(symbol.kind, SymbolKind::Parameter | SymbolKind::Variable)
            && symbol.name == "reply"
        {
            diagnostics.push(RuleDiagnostic {
                range: symbol.declaration.clone(),
                message: "service module must not receive or create `reply`".to_string(),
                help: Some("return domain data from the service and let the controller send the HTTP response".to_string()),
                note: None,
                fix: None,
            });
        }
    }
    for reference in &ctx.analysis.references {
        if reference.name == "reply" {
            diagnostics.push(RuleDiagnostic {
                range: reference.range.clone(),
                message: "service module must not use `reply`".to_string(),
                help: Some(
                    "return domain data from the service and let the controller send the HTTP response"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn is_service_file(ctx: &LintContext) -> bool {
    ctx.file.is_some_and(|file| {
        file.components()
            .any(|component| component.as_os_str() == "services")
    })
}

fn no_shadow(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let bindings: Vec<_> = ctx
        .analysis
        .symbols
        .iter()
        .filter(|symbol| matches!(symbol.kind, SymbolKind::Variable | SymbolKind::Parameter))
        .collect();
    let mut diagnostics = Vec::new();
    for inner in &bindings {
        // An outer binding with the same name whose scope strictly contains the
        // inner binding's scope is being shadowed.
        let outer = bindings.iter().find(|outer| {
            outer.name == inner.name
                && outer.declaration != inner.declaration
                && outer.scope.start <= inner.scope.start
                && inner.scope.end <= outer.scope.end
                && (outer.scope.start < inner.scope.start || inner.scope.end < outer.scope.end)
                && outer.declaration.start < inner.declaration.start
        });
        if let Some(outer) = outer {
            let (line, _) = crate::line_column(ctx.source, outer.declaration.start);
            diagnostics.push(RuleDiagnostic {
                range: inner.declaration.clone(),
                message: format!("`{}` shadows a binding from an outer scope", inner.name),
                help: Some("rename one of the bindings to avoid confusion".to_string()),
                note: Some(format!("outer `{}` is declared on line {line}", inner.name)),
                fix: None,
            });
        }
    }
    diagnostics
}

fn prefer_const(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let mutated = collect_mutated_names(ctx.program);
    // A deferred `let x: T;` cannot become `const`, which must be initialized at
    // its declaration — never suggest it.
    let deferred = deferred_var_names(ctx.program);
    let mut diagnostics = Vec::new();
    for symbol in ctx
        .analysis
        .symbols
        .iter()
        // An exported `let` is public mutable API; narrowing it to `const`
        // would change that contract, so leave it alone.
        .filter(|symbol| symbol.kind == SymbolKind::Variable && !symbol.exported)
    {
        if deferred.contains(&symbol.name) {
            continue;
        }
        // Identify `let` declarations: the keyword token precedes the name.
        let Some(let_range) = preceding_let_keyword(ctx.tokens, &symbol.declaration) else {
            continue;
        };
        // A binding is mutated not only by reassignment but also by a mutating
        // method call (`xs.push(…)`) or a mutable borrow (`&mut xs`); any of
        // those requires it to stay `let`.
        if mutated.contains(&symbol.name) {
            continue;
        }
        diagnostics.push(RuleDiagnostic {
            range: symbol.declaration.clone(),
            message: format!("variable `{}` is never reassigned", symbol.name),
            help: Some("use `const` instead of `let`".to_string()),
            note: None,
            fix: Some(LintFix {
                message: "replace `let` with `const`".to_string(),
                range: let_range,
                replacement: "const".to_string(),
            }),
        });
    }
    diagnostics
}

/// The range of a `let` keyword immediately before a declaration name, if any.
fn preceding_let_keyword(
    tokens: &[SpannedToken],
    declaration: &Range<usize>,
) -> Option<Range<usize>> {
    let position = tokens
        .iter()
        .position(|token| token.range == *declaration)?;
    let previous = tokens.get(position.checked_sub(1)?)?;
    matches!(previous.token, Token::Let).then(|| previous.range.clone())
}

/// Methods that mutate their receiver in place. Calling one of these on a
/// binding means the binding must remain `let`, so `prefer-const` skips it.
const MUTATING_METHODS: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "set",
    "add",
    "delete",
    "clear",
];

/// Every identifier name that is mutated anywhere in the program — through a
/// reassignment, an in-place mutating method call, or a mutable borrow.
fn collect_mutated_names(program: &Program) -> HashSet<String> {
    let mut names = HashSet::new();
    for item in &program.items {
        match item {
            Item::Stmt(statement) => walk_stmt_assignments(statement, &mut names),
            Item::FnDecl { body, .. } => {
                for statement in body {
                    walk_stmt_assignments(statement, &mut names);
                }
            }
            _ => {}
        }
    }
    names
}

fn walk_stmt_assignments(statement: &Stmt, names: &mut HashSet<String>) {
    match statement.kind() {
        StmtKind::Assign { name, value, .. } => {
            names.insert(name.clone());
            walk_expr_assignments(value, names);
        }
        StmtKind::IndexAssign { name, index, value } => {
            names.insert(name.clone());
            walk_expr_assignments(index, names);
            walk_expr_assignments(value, names);
        }
        StmtKind::FieldAssign { object, value, .. } => {
            if let Some(name) = mutable_place_root(object) {
                names.insert(name.to_string());
            }
            walk_expr_assignments(object, names);
            walk_expr_assignments(value, names);
        }
        StmtKind::VarDecl {
            value: Some(value), ..
        } => walk_expr_assignments(value, names),
        StmtKind::ArrayDestructure { value, .. } | StmtKind::ObjectDestructure { value, .. } => {
            walk_expr_assignments(value, names)
        }
        StmtKind::Return(Some(value)) | StmtKind::Throw(value) | StmtKind::Expr(value) => {
            walk_expr_assignments(value, names)
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
            walk_expr_assignments(cond, names);
            walk_block_assignments(body, names);
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            walk_stmt_assignments(init, names);
            walk_expr_assignments(cond, names);
            walk_stmt_assignments(update, names);
            walk_block_assignments(body, names);
        }
        StmtKind::ForOf { iterable, body, .. } => {
            walk_expr_assignments(iterable, names);
            walk_block_assignments(body, names);
        }
        StmtKind::ForIn { object, body, .. } => {
            walk_expr_assignments(object, names);
            walk_block_assignments(body, names);
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            walk_block_assignments(try_body, names);
            walk_block_assignments(catch_body, names);
            if let Some(finally_body) = finally_body {
                walk_block_assignments(finally_body, names);
            }
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => {
            walk_expr_assignments(expr, names);
            for case in cases {
                walk_block_assignments(&case.body, names);
            }
            if let Some(default) = default {
                walk_block_assignments(default, names);
            }
        }
        StmtKind::Match {
            expr,
            arms,
            default,
        } => {
            walk_expr_assignments(expr, names);
            for arm in arms {
                walk_block_assignments(&arm.body, names);
            }
            if let Some(default) = default {
                walk_block_assignments(default, names);
            }
        }
        _ => {}
    }
}

fn mutable_place_root(expr: &Expr) -> Option<&str> {
    match expr.kind() {
        ExprKind::Ident(name) => Some(name),
        ExprKind::FieldAccess { object, .. } | ExprKind::IndexAccess { object, .. } => {
            mutable_place_root(object)
        }
        _ => None,
    }
}

fn walk_block_assignments(body: &[Stmt], names: &mut HashSet<String>) {
    for statement in body {
        walk_stmt_assignments(statement, names);
    }
}

fn walk_expr_assignments(expr: &Expr, names: &mut HashSet<String>) {
    match expr.kind() {
        ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner) => {
            if let ExprKind::Ident(name) = inner.as_ref().kind() {
                names.insert(name.clone());
            }
            walk_expr_assignments(inner, names);
        }
        ExprKind::BinOp { left, right, .. } => {
            walk_expr_assignments(left, names);
            walk_expr_assignments(right, names);
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Spread(inner)
        | ExprKind::ConstAssert(inner) => walk_expr_assignments(inner, names),
        ExprKind::FieldAccess { object, .. } => walk_expr_assignments(object, names),
        ExprKind::IndexAccess { object, index } => {
            walk_expr_assignments(object, names);
            walk_expr_assignments(index, names);
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            walk_expr_assignments(cond, names);
            walk_expr_assignments(then_expr, names);
            walk_expr_assignments(else_expr, names);
        }
        ExprKind::TypeAssert { value, .. } => walk_expr_assignments(value, names),
        ExprKind::ArrayLit(values) => values
            .iter()
            .for_each(|value| walk_expr_assignments(value, names)),
        ExprKind::ObjectLit(fields) => fields
            .iter()
            .for_each(|(_, value)| walk_expr_assignments(value, names)),
        ExprKind::ObjectUpdate { base, fields } => {
            walk_expr_assignments(base, names);
            fields
                .iter()
                .for_each(|(_, value)| walk_expr_assignments(value, names));
        }
        ExprKind::FnCall { args, .. } => args
            .iter()
            .for_each(|arg| walk_expr_assignments(arg, names)),
        ExprKind::MethodCall {
            object,
            method,
            args,
            ..
        }
        | ExprKind::OptionalMethodCall {
            object,
            method,
            args,
            ..
        } => {
            // `xs.push(…)` mutates `xs` in place.
            if let ExprKind::Ident(name) = object.as_ref().kind() {
                if MUTATING_METHODS.contains(&method.as_str()) {
                    names.insert(name.clone());
                }
            }
            walk_expr_assignments(object, names);
            args.iter()
                .for_each(|arg| walk_expr_assignments(arg, names));
        }
        // `&mut xs` hands out a mutable borrow, so `xs` must stay mutable.
        ExprKind::Borrow {
            mutable: true,
            name,
            ..
        } => {
            names.insert(name.clone());
        }
        ExprKind::ArrowFn { body, .. } => walk_block_assignments(body, names),
        // `if` is an expression in tyrus: assignments in its branches (a common
        // way to mutate a `let`) must be collected or `prefer-const` misfires.
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            walk_expr_assignments(cond, names);
            walk_block_assignments(then_block, names);
            if let Some(else_block) = else_block {
                walk_block_assignments(else_block, names);
            }
        }
        ExprKind::In { key, object } => {
            walk_expr_assignments(key, names);
            walk_expr_assignments(object, names);
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let tyrus_core::ast::TemplatePart::Expr(expr, _) = part {
                    walk_expr_assignments(expr, names);
                }
            }
        }
        _ => {}
    }
}

// ── Token-based rules ─────────────────────────────────────────────────────────

fn no_duplicate_imports(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut diagnostics = Vec::new();
    for (index, spanned) in ctx.tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::From) {
            continue;
        }
        let Some(source) = ctx.tokens.get(index + 1) else {
            continue;
        };
        let Token::StringLit(module) = &source.token else {
            continue;
        };
        if !seen.insert(module.clone()) {
            diagnostics.push(RuleDiagnostic {
                range: source.range.clone(),
                message: format!("module `{module}` is imported more than once"),
                help: Some(
                    "merge the imports from this module into a single statement".to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn no_force_unwrap(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let mut diagnostics = Vec::new();
    for (index, spanned) in ctx.tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::Bang) {
            continue;
        }
        // A postfix unwrap follows an expression: an identifier, a closing
        // parenthesis, or a closing bracket. A leading `!` is logical not.
        let is_postfix = index
            .checked_sub(1)
            .and_then(|prev| ctx.tokens.get(prev))
            .is_some_and(|prev| {
                matches!(
                    prev.token,
                    Token::Ident(_) | Token::RParen | Token::RBracket
                )
            });
        if is_postfix {
            diagnostics.push(RuleDiagnostic {
                range: spanned.range.clone(),
                message: "avoid force unwrap on an optional value".to_string(),
                help: Some(
                    "check for null before using the value, or provide a fallback with `??`"
                        .to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn no_unreachable_code(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if !matches!(
            spanned.token,
            Token::Return | Token::Throw | Token::Break | Token::Continue
        ) {
            continue;
        }
        // Advance to the end of the statement: a `;` at depth zero. A `}` at
        // depth zero closes the enclosing block, so nothing is unreachable.
        let mut depth = 0i32;
        let mut cursor = index + 1;
        let mut ended_with_semicolon = false;
        while let Some(token) = tokens.get(cursor) {
            match token.token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket => depth -= 1,
                Token::RBrace if depth == 0 => break,
                Token::RBrace => depth -= 1,
                Token::Semicolon if depth == 0 => {
                    ended_with_semicolon = true;
                    break;
                }
                _ => {}
            }
            cursor += 1;
        }
        if !ended_with_semicolon {
            continue;
        }
        // The token after the terminating `;` starts the next statement. If it
        // is not a block close or a new switch/match arm, it is unreachable.
        let Some(next) = tokens.get(cursor + 1) else {
            continue;
        };
        if matches!(next.token, Token::RBrace | Token::Case | Token::Default) {
            continue;
        }
        diagnostics.push(RuleDiagnostic {
            range: next.range.clone(),
            message: "this code is unreachable".to_string(),
            help: Some("remove it, or move it before the terminating statement".to_string()),
            note: None,
            fix: None,
        });
    }
    diagnostics
}

fn no_unsafe_finally(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::Finally) {
            continue;
        }
        let Some((open, close)) = brace_block_after(tokens, index) else {
            continue;
        };
        for token in &tokens[open + 1..close] {
            if matches!(
                token.token,
                Token::Return | Token::Throw | Token::Break | Token::Continue
            ) {
                diagnostics.push(RuleDiagnostic {
                    range: token.range.clone(),
                    message: "control flow inside `finally` can override the try/catch result"
                        .to_string(),
                    help: Some("move this out of the `finally` block".to_string()),
                    note: None,
                    fix: None,
                });
            }
        }
    }
    diagnostics
}

fn no_empty_catch(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::Catch) {
            continue;
        }
        let Some((open_index, close_index)) = brace_block_after(tokens, index) else {
            continue;
        };
        let open = tokens[open_index].range.end;
        let close = tokens[close_index].range.start;
        // A comment between the braces remains in the source even though the
        // lexer drops it, so an explained empty catch is allowed.
        if ctx
            .source
            .get(open..close)
            .is_some_and(|inner| inner.trim().is_empty())
        {
            diagnostics.push(RuleDiagnostic {
                range: spanned.range.clone(),
                message: "empty `catch` block".to_string(),
                help: Some(
                    "handle the error, or add a comment explaining why it is ignored".to_string(),
                ),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn no_empty_block(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::LBrace) {
            continue;
        }
        let Some(next) = tokens.get(index + 1) else {
            continue;
        };
        if !matches!(next.token, Token::RBrace) {
            continue;
        }
        // Only flag control-flow blocks. A `)` precedes the block of an
        // `if`/`for`/`while`/`switch`/`match`; `else` and `do` introduce one
        // directly. Object literals (`= {}`) and arrow bodies (`=> {}`) are left
        // alone, and an empty `catch` is the job of `no-empty-catch`.
        let previous = index.checked_sub(1).and_then(|prev| tokens.get(prev));
        let is_control_block = match previous.map(|token| &token.token) {
            Some(Token::RParen) => !is_catch_block(tokens, index),
            Some(Token::Else | Token::Do) => true,
            _ => false,
        };
        if !is_control_block {
            continue;
        }
        // A comment survives in the source even though the lexer drops it, so an
        // explained empty block is allowed.
        let inner = ctx
            .source
            .get(spanned.range.end..next.range.start)
            .unwrap_or("");
        if !inner.trim().is_empty() {
            continue;
        }
        diagnostics.push(RuleDiagnostic {
            range: spanned.range.start..next.range.end,
            message: "empty block".to_string(),
            help: Some(
                "remove it, or add a comment explaining why it is intentionally empty".to_string(),
            ),
            note: None,
            fix: None,
        });
    }
    diagnostics
}

/// Whether the block whose `{` is at `brace_index` (preceded by `)`) is the
/// body of a `catch` clause, by walking back over the `( … )` to the keyword.
fn is_catch_block(tokens: &[SpannedToken], brace_index: usize) -> bool {
    let mut cursor = match brace_index.checked_sub(1) {
        Some(cursor) => cursor,
        None => return false,
    };
    let mut depth = 0i32;
    loop {
        match tokens[cursor].token {
            Token::RParen => depth += 1,
            Token::LParen => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        cursor = match cursor.checked_sub(1) {
            Some(cursor) => cursor,
            None => return false,
        };
    }
    cursor
        .checked_sub(1)
        .is_some_and(|prev| matches!(tokens[prev].token, Token::Catch))
}

fn use_caught_error(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if !matches!(spanned.token, Token::Catch) {
            continue;
        }
        // catch (binding[: Type]) { … }
        if !matches!(tokens.get(index + 1).map(|t| &t.token), Some(Token::LParen)) {
            continue;
        }
        let Some(binding) = tokens.get(index + 2) else {
            continue;
        };
        let Token::Ident(name) = &binding.token else {
            continue;
        };
        if name.starts_with('_') {
            continue;
        }
        let Some((open, close)) = brace_block_after(tokens, index) else {
            continue;
        };
        let used = tokens[open + 1..close]
            .iter()
            .any(|token| matches!(&token.token, Token::Ident(other) if other == name));
        if !used {
            diagnostics.push(RuleDiagnostic {
                range: binding.range.clone(),
                message: format!("caught error `{name}` is never used"),
                help: Some(format!(
                    "use the error, or rename it to `_{name}` to mark it intentionally ignored"
                )),
                note: None,
                fix: None,
            });
        }
    }
    diagnostics
}

fn no_duplicate_case(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        match spanned.token {
            Token::Switch => {
                if let Some((open, close)) = brace_block_after(tokens, index) {
                    collect_duplicates(
                        ctx,
                        open,
                        close,
                        Token::Case,
                        Token::Colon,
                        &mut diagnostics,
                    );
                }
            }
            Token::Match => {
                if let Some((open, close)) = brace_block_after(tokens, index) {
                    collect_match_duplicates(ctx, open, close, &mut diagnostics);
                }
            }
            _ => {}
        }
    }
    diagnostics
}

/// Walk the immediate arms of a `match` block and compare each pattern before
/// its `=>`. Match arms have no leading marker keyword, so every token at block
/// depth one begins the next pattern after the preceding arm body closes.
fn collect_match_duplicates(
    ctx: &LintContext,
    open: usize,
    close: usize,
    diagnostics: &mut Vec<RuleDiagnostic>,
) {
    let tokens = ctx.tokens;
    let mut seen: HashSet<String> = HashSet::new();
    let mut index = open + 1;
    while index < close {
        let start = index;
        let mut cursor = start;
        let mut depth = 1i32;
        while cursor < close {
            match tokens[cursor].token {
                Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                Token::RBrace | Token::RParen | Token::RBracket => depth -= 1,
                Token::Arrow if depth == 1 => break,
                _ => {}
            }
            cursor += 1;
        }
        if cursor == close {
            break;
        }
        let span = tokens[start].range.start..tokens[cursor - 1].range.end;
        let key = normalize(ctx.source.get(span.clone()).unwrap_or(""));
        if !key.is_empty() && !seen.insert(key.clone()) {
            diagnostics.push(RuleDiagnostic {
                range: span,
                message: format!("duplicate case `{key}`"),
                help: Some("remove the duplicated case".to_string()),
                note: None,
                fix: None,
            });
        }
        index = cursor + 1;
        if matches!(
            tokens.get(index).map(|token| &token.token),
            Some(Token::LBrace)
        ) {
            let mut body_depth = 0i32;
            while index < close {
                match tokens[index].token {
                    Token::LBrace => body_depth += 1,
                    Token::RBrace => {
                        body_depth -= 1;
                        if body_depth == 0 {
                            index += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
        } else {
            while index < close && !matches!(tokens[index].token, Token::Semicolon) {
                index += 1;
            }
            index += usize::from(index < close);
        }
    }
}

/// Walk the immediate children of a `switch`/`match` block (`open`..`close`)
/// and flag any case whose normalized text repeats. `marker` opens a clause and
/// `terminator` ends its label. Nested blocks
/// are skipped via depth tracking, so an inner `switch` is handled by its own
/// outer-loop visit.
fn collect_duplicates(
    ctx: &LintContext,
    open: usize,
    close: usize,
    marker: Token,
    terminator: Token,
    diagnostics: &mut Vec<RuleDiagnostic>,
) {
    let tokens = ctx.tokens;
    let mut seen: HashSet<String> = HashSet::new();
    let mut depth = 1i32;
    let mut index = open + 1;
    while index < close {
        let token = &tokens[index].token;
        match token {
            Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
            Token::RBrace | Token::RParen | Token::RBracket => depth -= 1,
            _ if *token == marker && depth == 1 => {
                let start = index + 1;
                let mut cursor = start;
                let mut label_depth = depth;
                while cursor < close {
                    match tokens[cursor].token {
                        Token::LBrace | Token::LParen | Token::LBracket => label_depth += 1,
                        Token::RBrace | Token::RParen | Token::RBracket => label_depth -= 1,
                        ref current if *current == terminator && label_depth == 1 => break,
                        _ => {}
                    }
                    cursor += 1;
                }
                if cursor > start && cursor <= close {
                    let span = tokens[start].range.start..tokens[cursor - 1].range.end;
                    let key = normalize(ctx.source.get(span.clone()).unwrap_or(""));
                    if !key.is_empty() && !seen.insert(key.clone()) {
                        diagnostics.push(RuleDiagnostic {
                            range: span,
                            message: format!("duplicate case `{key}`"),
                            help: Some("remove the duplicated case".to_string()),
                            note: None,
                            fix: None,
                        });
                    }
                }
                index = cursor;
                continue;
            }
            _ => {}
        }
        index += 1;
    }
}

/// Collapse runs of whitespace so textually equivalent labels compare equal.
fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn prefer_nullish_coalescing(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    // Match `x !== null ? x : fallback` — the then-branch repeats the checked
    // value, which is exactly what `x ?? fallback` expresses.
    for index in 0..tokens.len() {
        let Token::Ident(checked) = &tokens[index].token else {
            continue;
        };
        let is_pattern = matches!(
            tokens.get(index + 1).map(|t| &t.token),
            Some(Token::NotEqEq)
        ) && matches!(tokens.get(index + 2).map(|t| &t.token), Some(Token::Null))
            && matches!(
                tokens.get(index + 3).map(|t| &t.token),
                Some(Token::Question)
            )
            && matches!(
                tokens.get(index + 4).map(|t| &t.token),
                Some(Token::Ident(then)) if then == checked
            );
        if !is_pattern {
            continue;
        }
        diagnostics.push(RuleDiagnostic {
            range: tokens[index].range.start..tokens[index + 4].range.end,
            message: "prefer `??` over a ternary that falls back on null".to_string(),
            help: Some(format!("rewrite as `{checked} ?? <fallback>`")),
            note: None,
            fix: None,
        });
    }
    diagnostics
}

fn no_unnecessary_allocation(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    let mut diagnostics = Vec::new();
    // `xs.slice(0)` copies the whole collection for no reason.
    for index in 0..tokens.len() {
        if !matches!(tokens[index].token, Token::Dot) {
            continue;
        }
        let is_full_slice =
            matches!(
                tokens.get(index + 1).map(|t| &t.token),
                Some(Token::Ident(method)) if method == "slice"
            ) && matches!(tokens.get(index + 2).map(|t| &t.token), Some(Token::LParen))
                && matches!(
                    tokens.get(index + 3).map(|t| &t.token),
                    Some(Token::IntLit(0))
                )
                && matches!(tokens.get(index + 4).map(|t| &t.token), Some(Token::RParen));
        if !is_full_slice {
            continue;
        }
        diagnostics.push(RuleDiagnostic {
            range: tokens[index + 1].range.start..tokens[index + 4].range.end,
            message: "unnecessary allocation: `.slice(0)` copies the whole value".to_string(),
            help: Some("drop the call, or borrow the value instead of copying it".to_string()),
            note: None,
            fix: None,
        });
    }
    diagnostics
}

fn no_unnecessary_await(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let mut awaits = Vec::new();
    for item in &ctx.program.items {
        let Item::FnDecl {
            is_async: true,
            body,
            ..
        } = item
        else {
            continue;
        };
        for statement in body {
            let StmtKind::Return(Some(value)) = statement.kind() else {
                continue;
            };
            let ExprKind::Await(dependency) = value.kind() else {
                continue;
            };
            let Some(token) = ctx.tokens.iter().find(|token| {
                matches!(token.token, Token::Await)
                    && token.range.start >= value.span.start
                    && token.range.end <= dependency.span.start
            }) else {
                continue;
            };
            awaits.push(token.range.clone());
        }
    }
    awaits
        .into_iter()
        .map(|range| RuleDiagnostic {
                range: range.clone(),
                message: "unnecessary `await` in an async return".to_string(),
                help: Some(
                    "return the native Promise directly; fulfillment, rejection, cancellation, and payload ownership are preserved"
                        .to_string(),
                ),
                note: None,
                fix: Some(LintFix {
                    message: "Remove the unnecessary `await`".to_string(),
                    range,
                    replacement: String::new(),
                }),
            })
        .collect()
}

fn no_string_concat_in_loop(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    let tokens = ctx.tokens;
    // Opening-brace indices that start a loop body.
    let mut loop_opens: HashSet<usize> = HashSet::new();
    for (index, spanned) in tokens.iter().enumerate() {
        if matches!(spanned.token, Token::For | Token::While | Token::Do) {
            if let Some((open, _)) = brace_block_after(tokens, index) {
                loop_opens.insert(open);
            }
        }
    }

    let mut diagnostics = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for (index, spanned) in tokens.iter().enumerate() {
        match spanned.token {
            Token::LBrace => stack.push(index),
            Token::RBrace => {
                stack.pop();
            }
            Token::PlusEq => {
                if !stack.iter().any(|open| loop_opens.contains(open)) {
                    continue;
                }
                let Some(target) = index.checked_sub(1).and_then(|prev| tokens.get(prev)) else {
                    continue;
                };
                let Token::Ident(name) = &target.token else {
                    continue;
                };
                if !is_string_binding(ctx, name) {
                    continue;
                }
                diagnostics.push(RuleDiagnostic {
                    range: target.range.start..spanned.range.end,
                    message: format!("string `{name}` is concatenated in a loop"),
                    help: Some(
                        "collect the parts in an array and `join` them after the loop".to_string(),
                    ),
                    note: None,
                    fix: None,
                });
            }
            _ => {}
        }
    }
    diagnostics
}

/// Whether `name` resolves to a binding whose inferred type is `string`.
fn is_string_binding(ctx: &LintContext, name: &str) -> bool {
    ctx.analysis.symbols.iter().any(|symbol| {
        symbol.name == name
            && matches!(symbol.kind, SymbolKind::Variable | SymbolKind::Parameter)
            && symbol.semantic_type.as_ref() == Some(&Type::Str)
    })
}

/// Locate the `{ … }` block that follows the token at `index` (skipping an
/// optional `( … )` such as a catch binding) and return the index of its
/// opening and closing braces.
fn brace_block_after(tokens: &[SpannedToken], index: usize) -> Option<(usize, usize)> {
    let mut cursor = index + 1;
    // Skip an optional parenthesised group (the catch binding).
    if matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::LParen)) {
        let mut depth = 0i32;
        while let Some(token) = tokens.get(cursor) {
            match token.token {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        cursor += 1;
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
    }
    if !matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::LBrace)) {
        return None;
    }
    let open = cursor;
    let mut depth = 0i32;
    while let Some(token) = tokens.get(cursor) {
        match token.token {
            Token::LBrace => depth += 1,
            Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return Some((open, cursor));
                }
            }
            _ => {}
        }
        cursor += 1;
    }
    None
}
