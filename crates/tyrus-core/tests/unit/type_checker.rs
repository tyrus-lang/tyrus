use super::*;
use crate::parser::Parser;
use crate::span::Span;

fn diagnostics(source: &str) -> Vec<CheckDiagnostic> {
    let tokens = crate::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    TypeChecker::new().check_program(&program)
}

/// Diagnostics with real spans.
///
/// The span-less `diagnostics` above is enough for almost everything here, but
/// not for anything the checker records *by span*, exhaustive `match`
/// statements, for one. Every statement would share the dummy span, and the
/// recording is skipped for those on purpose, so the span-less harness reports
/// a false `E0310` for a `match` that covers every variant.
fn spanned_diagnostics(source: &str) -> Vec<CheckDiagnostic> {
    let spanned = crate::lexer::lex_spanned(source).unwrap();
    let tokens = spanned.iter().map(|(token, _)| token.clone()).collect();
    let ranges = spanned.iter().map(|(_, range)| range.clone()).collect();
    let program = Parser::new_with_ranges(tokens, ranges)
        .parse_program()
        .unwrap();
    TypeChecker::new().check_program(&program)
}

fn assert_error(source: &str, code: &str) {
    let diagnostics = diagnostics(source);
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code == code),
        "expected {code}, got {diagnostics:#?}"
    );
}

#[test]
fn accepts_well_typed_program() {
    let source = r#"
        const add = (left: i32, right: i32): i32 => left + right;
        const result: i32 = add(20, 22);
        console.log(result);
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn credentialed_wildcard_cors_anchors_the_wildcard_with_actionable_help() {
    let source = "interface CorsOptions { origin: string[]; methods: string[]; allowedHeaders: string[]; exposedHeaders: string[]; credentials: boolean; maxAge: i32; }\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.cors({ origin: [\"*\"], methods: [\"GET\"], allowedHeaders: [], exposedHeaders: [], credentials: true, maxAge: 0 });";
    let diagnostic = spanned_diagnostics(source)
        .into_iter()
        .find(|diagnostic| diagnostic.code == "E2742")
        .expect("expected credentialed wildcard CORS diagnostic");
    let wildcard = source.rfind("\"*\"").expect("wildcard origin is present");
    assert_eq!(diagnostic.span, Some(Span::new(wildcard, wildcard + 3)));
    assert_eq!(
        diagnostic.help,
        vec![
            "a browser refuses this pair, so every credentialed request would fail; list the exact origins instead, or set `credentials: false`"
        ]
    );

    // The named form is the one a program usually writes, and the check has to
    // reach it too: it used to be anchored to the `cors(...)` call site alone.
    let named = "interface CorsOptions { origin: string[]; methods: string[]; allowedHeaders: string[]; exposedHeaders: string[]; credentials: boolean; maxAge: i32; }\nconst cors: CorsOptions = { origin: [\"*\"], methods: [\"GET\"], allowedHeaders: [], exposedHeaders: [], credentials: true, maxAge: 0 };";
    let diagnostic = spanned_diagnostics(named)
        .into_iter()
        .find(|diagnostic| diagnostic.code == "E2742")
        .expect("a named `CorsOptions` value is checked too");
    let wildcard = named.rfind("\"*\"").expect("wildcard origin is present");
    assert_eq!(diagnostic.span, Some(Span::new(wildcard, wildcard + 3)));
}

#[test]
fn onfail_binds_result_error_only_inside_its_handler() {
    let source = r#"
        interface User { name: string; }
        interface LoadError { message: string; }

        const loadUser = (): Result<User, LoadError> => {
            const user: User = { name: "Ada" };
            return Ok(user);
        };

        const render = (): Result<void, LoadError> => {
            const result = loadUser() onfail {
                console.error(result.message);
            };
            console.log(result.name);
            return Ok();
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn onfail_requires_a_result_initializer() {
    assert_error(
        "const render = (): void => { const result = 1 onfail console.error(result); };",
        "E0277",
    );
}

#[test]
fn onfail_non_result_diagnostic_points_to_the_handler_keyword() {
    let source = "const render = (): void => { const result = 1 onfail console.error(result); };";
    let diagnostic = spanned_diagnostics(source)
        .into_iter()
        .find(|diagnostic| diagnostic.code == "E0277")
        .expect("expected onfail diagnostic");
    let start = source.find("onfail").expect("expected onfail keyword");
    let end = start
        + source[start..]
            .find(';')
            .expect("expected statement terminator");
    assert_eq!(diagnostic.span, Some(Span::new(start, end)));
}

#[test]
fn types_special_floating_point_literals_and_is_nan() {
    let source = "const a: f32 = Infinity; const b: f64 = -Infinity; const c: f128 = NaN; const invalid: boolean = isNaN(c); const equal: boolean = NaN === NaN; const unequal: boolean = NaN !== NaN;";
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
    assert_error("const invalid = isNaN(42);", "E0277");
    assert_error("const invalid = isNaN();", "E0061");
}

#[test]
fn validates_defer_control_flow_and_errdefer_return_context() {
    assert_error("const run = (): void => { errdefer cleanup(); };", "E0D01");
    assert_error("const run = (): void => { defer { return; } };", "E0D02");
    assert_error("const run = (): void => { defer { break; } };", "E0D03");
    assert_error("const run = (): void => { defer { continue; } };", "E0D04");
    assert_error(
        "const run = (): Result<i32, string> => { defer cleanup()?; return Ok(0); };",
        "E0D06",
    );
    assert_error("const run = (): void => { defer { throw 1; } };", "E0D08");
    assert_error(
        "const run = async (): Promise<void> => { defer cleanup(); };",
        "E0D09",
    );
}

#[test]
fn defer_diagnostics_anchor_the_keyword_or_control_token() {
    let source = "const run = (): void => { errdefer cleanup(); defer { return; } };";
    let diagnostics = spanned_diagnostics(source);
    let errdefer = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0D01")
        .expect("expected errdefer diagnostic");
    assert_eq!(
        &source[errdefer.span.expect("missing errdefer span").to_range()],
        "errdefer"
    );
    let return_ = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0D02")
        .expect("expected return diagnostic");
    assert_eq!(
        &source[return_.span.expect("missing return span").to_range()],
        "return;"
    );
}

#[test]
fn scope_exit_reasons_select_errdefer_only_for_error_paths() {
    use crate::ast::ScopeExitReason;

    for reason in [
        ScopeExitReason::Normal,
        ScopeExitReason::Return,
        ScopeExitReason::Break,
        ScopeExitReason::Continue,
    ] {
        assert!(!reason.runs_errdefer(), "{reason:?} must not run errdefer");
    }
    assert!(ScopeExitReason::ErrorReturn.runs_errdefer());
    assert!(ScopeExitReason::TryPropagation.runs_errdefer());
}

#[test]
fn accepts_drop_for_native_collections() {
    let source = r#"
        import { drop } from "tyrus:memory";
        const main = (): void => {
            let entries = Map<string, i32>();
            drop(entries);
        };
    "#;
    let collection_diagnostics = diagnostics(source);
    assert!(
        collection_diagnostics.is_empty(),
        "unexpected diagnostics: {collection_diagnostics:#?}"
    );
}

#[test]
fn types_algebraic_float_methods_only_for_matching_binary_floats() {
    let source = r#"
        const add = (left: f64, right: f64): f64 => left.algebraicAdd(right);
        const remainder = (left: f32, right: f32): f32 => left.algebraicRem(right);
        console.log(add(1.0, 2.0), remainder(5.5, 2.0));
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
    assert_error(
        "const value: i32 = 1; const result = value.algebraicAdd(2);",
        "E0599",
    );
    assert_error(
        "const value: f64 = 1.0; const result = value.algebraicMul(2);",
        "E0308",
    );
    assert_error(
        "const value: f64 = 1.0; const result = value.algebraicDiv();",
        "E0061",
    );
}

#[test]
fn accepts_partition_by_boolean_and_string_object_fields() {
    let source = r#"
        interface Ticket { title: string; completed: boolean; category: string; }
        const tickets: Ticket[] = [
            { title: "Plan", completed: true, category: "work" },
            { title: "Read", completed: false, category: "learning" }
        ];
        const [completed, pending] = tickets.partition("completed");
        const [focused, deferred] = tickets.partition("category", "work", "learning");
        console.log(completed[0].title, pending[0].title, focused.length, deferred.length);
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_partition_property_that_is_not_a_field() {
    assert_error(
        r#"
            interface Ticket { completed: boolean; }
            const tickets: Ticket[] = [{ completed: true }];
            const result = tickets.partition("archived");
        "#,
        "E0609",
    );
}

#[test]
fn rejects_partition_boolean_form_for_non_boolean_field() {
    assert_error(
        r#"
            interface Ticket { category: string; }
            const tickets: Ticket[] = [{ category: "work" }];
            const result = tickets.partition("category");
        "#,
        "E0277",
    );
}

#[test]
fn infers_generic_arguments_nested_inside_promise() {
    let source = r#"
        function cancel<T>(promise: Promise<T>, reason: string): boolean {
            console.log(reason);
            return true;
        }
        const operation: Promise<void> = Promise.resolve();
        const cancelled: boolean = cancel(operation, "Cancelled by caller");
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn requires_decorated_call_to_be_caught_or_propagated() {
    let source = r#"
        const acceptAge = (@min(18) age: i32): void => {};
        const run = (age: i32): void => { acceptAge(age); };
    "#;
    assert_error(source, "E3011");
}

#[test]
fn accepts_validation_error_propagation_and_catch() {
    let source = r#"
        const acceptAge = (@min(18) age: i32): void => {};
        const register = (age: i32): void throws ValidationError => { acceptAge(age); };
        const main = (): void => {
            try { register(21); } catch (error: ValidationError) { console.log(error.issues.length); }
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_throws_on_main() {
    assert_error(
        "const main = (): void throws ValidationError => {};",
        "E3012",
    );
}

#[test]
fn requires_dynamic_decorated_objects_to_handle_validation_error() {
    let source = r#"
        interface Input { @min(18) age: i32; }
        const readAge = (): i32 => 16;
        const main = (): void => { const input: Input = { age: readAge() }; console.log(input.age); };
    "#;
    assert_error(source, "E3011");
}

#[test]
fn accepts_caught_dynamic_decorated_object_validation() {
    let source = r#"
        interface Input { @min(18) age: i32; }
        const readAge = (): i32 => 16;
        const main = (): void => {
            try { const input: Input = { age: readAge() }; console.log(input.age); }
            catch (error: ValidationError) { console.log(error.issues.length); }
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_caught_dynamic_decorated_object_update_validation() {
    let source = r#"
        interface Input { @minLength(3) name: string; @email() email: string; }
        const readName = (): string => "a";
        const readEmail = (): string => "invalid";
        const main = (): void => {
            const valid: Input = { name: "Ada", email: "ada@example.com" };
            try {
                const updated: Input = { ...valid, name: readName(), email: readEmail() };
                console.log(updated.name);
            } catch (error: ValidationError) { console.log(error.issues.length); }
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_variable_type_mismatch() {
    assert_error("const age: i32 = \"twenty\";", "E0308");
}

#[test]
fn infers_primitive_initializer_types() {
    // Inferred bindings type-check and are usable at their inferred type.
    let source = r#"
        const count = 42;
        const ratio = 3.14;
        const label = "tyrus";
        const active = true;
        const usedCount: i32 = count;
        const usedRatio: f64 = ratio;
        const usedLabel: string = label;
        const usedActive: boolean = active;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_regular_expression_literals() {
    assert_eq!(
        diagnostics("const slugPattern: Regex = /^[a-z0-9-]+$/i;"),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn rejects_unsupported_regular_expression_flags_during_type_check() {
    let diagnostics = diagnostics("const slugPattern: Regex = /^[a-z0-9-]+$/g;");
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E0309"
                && diagnostic
                    .message
                    .contains("`Regex` flag `g` is not supported")
        }),
        "expected unsupported Regex flag diagnostic, got {diagnostics:#?}"
    );
}

#[test]
fn infers_integer_literal_widening_to_i64() {
    // A literal outside the i32 range infers i64.
    assert_eq!(
        diagnostics("const big = 5000000000; const same: i64 = big;"),
        Vec::<CheckDiagnostic>::new()
    );
    // ...and an i64-inferred binding is not assignable to i32.
    assert_error("const big = 5000000000; const small: i32 = big;", "E0308");
    // An in-range literal stays i32.
    assert_eq!(
        diagnostics("const small = 42; const ok: i32 = small;"),
        Vec::<CheckDiagnostic>::new()
    );
    // A literal outside the i64 range infers i128 instead of falling back to i32.
    assert_eq!(
        diagnostics("const huge = 3_000_000_000_000_000_000_000; const same: i128 = huge;"),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error(
        "const huge = 3_000_000_000_000_000_000_000; const small: i64 = huge;",
        "E0308",
    );
}

#[test]
fn infers_integer_literal_boundary_types() {
    assert_eq!(
        diagnostics(
            r#"
            const minI32 = -2_147_483_648;
            const maxI32 = 2_147_483_647;
            const sameMinI32: i32 = minI32;
            const sameMaxI32: i32 = maxI32;

            const minI64 = -9_223_372_036_854_775_808;
            const maxI64 = 9_223_372_036_854_775_807;
            const sameMinI64: i64 = minI64;
            const sameMaxI64: i64 = maxI64;

            const minI128 = -170_141_183_460_469_231_731_687_303_715_884_105_728;
            const maxI128 = 170_141_183_460_469_231_731_687_303_715_884_105_727;
            const sameMinI128: i128 = minI128;
            const sameMaxI128: i128 = maxI128;

            const firstU128: u128 = 170_141_183_460_469_231_731_687_303_715_884_105_728;
            const maxU128: u128 = 340_282_366_920_938_463_463_374_607_431_768_211_455;
            const sameFirstU128: u128 = firstU128;
            const sameMaxU128: u128 = maxU128;
            "#
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error(
        "const tooLargeForI128: i128 = 170_141_183_460_469_231_731_687_303_715_884_105_728;",
        "E0308",
    );
    assert_error(
        "const needsAnnotation = 170_141_183_460_469_231_731_687_303_715_884_105_728;",
        "E0310",
    );
}

#[test]
fn rejects_negative_literals_for_unsigned_types() {
    assert_error("const value: u32 = -1;", "E0308");
    assert_error("const value: u64 = -1;", "E0308");
    assert_error("const value: u128 = -1;", "E0308");
    assert_error(
        "const value: u128 = -170_141_183_460_469_231_731_687_303_715_884_105_728;",
        "E0308",
    );
}

#[test]
fn rejects_uninferable_initializer() {
    assert_error("const empty = [];", "E0310");
}

#[test]
fn rejects_anonymous_object_binding_without_annotation() {
    let diagnostics = diagnostics(r#"const user = { name: "Ada", active: true };"#);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E0310"
                && diagnostic
                    .message
                    .contains("requires an explicit interface annotation")
                && diagnostic.subject.as_deref() == Some("user")
        }),
        "expected anonymous object inference error at binding name, got {diagnostics:#?}"
    );
}

#[test]
fn an_object_literal_names_the_interface_it_builds() {
    // Interfaces are nominal, so the annotation is written rather than guessed
    // from the literal's shape. Picking the interface by shape made a file's
    // meaning depend on every interface in the program.
    assert_eq!(
        diagnostics(
            r#"
            interface User {
                name: string;
                active: boolean;
            }

            const user: User = { name: "Ada", active: true };
            const same: User = user;
            "#
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn an_unannotated_object_literal_is_rejected_with_the_interface_to_use() {
    // The help names the interface, which is what the Quick Fix inserts.
    let diagnostics = diagnostics(
        r#"
            interface User {
                name: string;
                active: boolean;
            }

            const user = { name: "Ada", active: true };
            "#,
    );
    let annotation = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0310")
        .expect("expected the missing annotation to be reported");
    assert_eq!(annotation.subject.as_deref(), Some("user"));
    assert_eq!(annotation.help, vec!["annotate it as `: User`".to_string()]);
}

#[test]
fn an_ambiguous_object_literal_offers_every_matching_interface() {
    // Two interfaces of the same shape are both valid answers, so the checker
    // lists them and leaves the choice to the author.
    let diagnostics = diagnostics(
        r#"
            interface Point { x: i32; y: i32 }
            interface Coord { x: i32; y: i32 }

            const p = { x: 1, y: 2 };
            "#,
    );
    let annotation = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0310")
        .expect("expected the missing annotation to be reported");
    assert_eq!(
        annotation.help,
        vec![
            "annotate it as `: Coord`".to_string(),
            "annotate it as `: Point`".to_string(),
        ]
    );
}

#[test]
fn rejects_invalid_binary_operands() {
    assert_error("const result: boolean = 10 + false;", "E0369");
}

#[test]
fn validates_validator_decorators() {
    assert_eq!(
        diagnostics(
            r#"
            interface UserInput {
                @minLength(3)
                @regex(/^[a-z]+$/)
                name: string;
            }
            const divide = (a: f64, @notEqual(0) b: f64): f64 => a / b;
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error(
        "interface UserInput { @doesNotExist() name: string; }",
        "E3160",
    );
    assert_error("interface UserInput { @min(3) name: string; }", "E3161");
    assert_error(
        "interface UserInput { @minLength(\"3\") name: string; }",
        "E3162",
    );
    assert_error(
        "interface UserInput { @regex(\"^[a-z]+$\") name: string; }",
        "E3162",
    );
    assert_error(
        "interface UserInput { @regex(/(?=admin).*/) name: string; }",
        "E3162",
    );
}

#[test]
fn resolves_membership_validator_constants_and_enum_members() {
    assert_eq!(
        diagnostics(
            r#"
            enum Role: string {
                Admin = "admin",
                User = "user",
            }

            const allowedRoles: Role[] = [Role.Admin, Role.User];

            interface AccessInput {
                @in(allowedRoles)
                role: Role;
            }

            const input: AccessInput = { role: Role.Admin };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn rejects_runtime_and_heterogeneous_membership_validator_values() {
    assert_error(
        r#"
        let allowedRoles: string[] = ["admin", "user"];
        const authorize = (@in(allowedRoles) role: string): void => {};
        "#,
        "E3162",
    );
    assert_error(
        r#"
        const authorize = (@in(["admin", true]) role: string): void => {};
        "#,
        "E3162",
    );
    assert_error(
        r#"
        interface Account { id: string; }
        const authorize = (@in(["admin"]) account: Account): void => {};
        "#,
        "E3162",
    );
}

#[test]
fn validates_decorated_call_arguments_when_literal() {
    assert_error(
        r#"
        const divideWithMessage = (a: i32, @notEqual(0, "division by zero is not allowed") b: i32): i32 => {
            return a / b;
        };
        console.log(divideWithMessage(12, 0));
        "#,
        "E3165",
    );
    assert_error(
        r#"
            const divideWithMessage = (a: i32, @notEqual(0, "division by zero is not allowed") b: i32): i32 => {
                return a / b;
            };
            const divisor: i32 = 0;
            console.log(divideWithMessage(12, divisor));
            "#,
        "E3011",
    );
}

#[test]
fn validates_optional_validator() {
    // `@optional` is valid on a nullable `T?` target and never aborts.
    assert_eq!(
        diagnostics("interface Session { @optional() token: string?; }"),
        Vec::<CheckDiagnostic>::new()
    );
    // It is rejected on a non-nullable target, like `@notNull`.
    assert_error("interface Bad { @optional() name: string; }", "E3161");
}

#[test]
fn validates_port_validator() {
    // `@port` accepts only registered ports 1024..=49151. Privileged (< 1024)
    // and ephemeral (> 49151) ports fail statically.
    for port in ["80", "1023", "49152", "70000"] {
        assert_error(
            &format!("interface Env {{ @port() PORT: i32; }} const e: Env = {{ PORT: {port} }};"),
            "E3165",
        );
    }
    // Values inside the range (including the boundaries) pass.
    for port in ["1024", "8080", "49151"] {
        assert_eq!(
            diagnostics(&format!(
                "interface Env {{ @port() PORT: i32; }} const e: Env = {{ PORT: {port} }};"
            )),
            Vec::<CheckDiagnostic>::new(),
            "expected `{port}` to be a valid port"
        );
    }
    // `@port` requires a numeric target.
    assert_error("interface Env { @port() PORT: string; }", "E3161");
}

#[test]
fn a_numeric_validator_is_checked_in_the_arithmetic_of_its_target() {
    // The compile-time check used to reduce every value to `f64`, whose 53-bit
    // mantissa cannot hold these. It answered about the rounded number, accepted
    // the literal, and the program then aborted on the check emitted for it.
    // `9007199254740992` is smaller than the minimum, so it must be rejected.
    assert_error(
        "interface B { @min(9007199254740993) value: i64; } const b: B = { value: 9007199254740992 };",
        "E3165",
    );
    // `9007199254740993` is odd, so it is not a multiple of two.
    assert_error(
        "interface E { @multipleOf(2) value: i64; } const e: E = { value: 9007199254740993 };",
        "E3165",
    );
    // Still exact one below the limit, where `f64` and `i64` agree.
    assert_eq!(
        diagnostics(
            "interface B { @min(9007199254740993) value: i64; } const b: B = { value: 9007199254740993 };"
        ),
        Vec::<CheckDiagnostic>::new(),
    );
}

#[test]
fn an_integral_float_literal_satisfies_the_integer_validator() {
    // `3.0` is a whole number, and the emitted check agrees: `frem(x, 1.0) == 0`.
    // The compile-time check used to read the literal as an integer, find a
    // `FloatLit`, and reject a value the runtime accepts.
    assert_eq!(
        diagnostics("interface M { @integer() value: f64; } const m: M = { value: 3.0 };"),
        Vec::<CheckDiagnostic>::new(),
    );
    assert_error(
        "interface M { @integer() value: f64; } const m: M = { value: 3.5 };",
        "E3165",
    );
}

#[test]
fn a_whole_number_validator_rejects_a_float_target() {
    // A port is not `8080.5` and a status code is not `200.5`. These used to be
    // allowed on a float, where codegen had no arm for them and emitted no check
    // at all, so `99999.0` passed `@port()` in silence.
    for source in [
        "interface C { @port() value: f64; }",
        "interface C { @powerOfTwo() value: f64; }",
        "interface C { @statusCode() value: f64; }",
    ] {
        assert_error(source, "E3161");
    }
    // The same validators on an integer target stay valid.
    assert_eq!(
        diagnostics("interface C { @port() value: i32; }"),
        Vec::<CheckDiagnostic>::new(),
    );
}

#[test]
fn a_negative_literal_is_proven_at_compile_time_like_any_other() {
    // `-1` is a negation wrapped around a literal. The literal check reads
    // through it and proved the value valid, but the effect check did not
    // recognize it as a literal and still demanded a `try`/`catch` around a
    // value that can never fail.
    assert_eq!(
        diagnostics("interface T { @negative() value: i32; } const t: T = { value: -1 };"),
        Vec::<CheckDiagnostic>::new(),
    );
    // And it is still checked: a negative literal that breaks the rule fails.
    assert_error(
        "interface T { @positive() value: i32; } const t: T = { value: -1 };",
        "E3165",
    );
}

#[test]
fn unique_rejects_an_element_that_is_not_compared_by_value() {
    // `@unique` fell back to a byte compare for an element it could not take
    // apart. An array element is a `{ data, len, cap }` triple, so that compare
    // read the pointers and `[[1, 2], [1, 2]]` passed as unique.
    assert_error("interface G { @unique() rows: i32[][]; }", "E3161");
    // An interface whose fields are all comparable by value is still fine, and
    // so are the scalar element types.
    assert_eq!(
        diagnostics("interface G { @unique() names: string[]; }"),
        Vec::<CheckDiagnostic>::new(),
    );
}

#[test]
fn flags_repeated_bound_validators_as_redundant() {
    // Two `@min` on the same field: the looser one is redundant.
    assert_error("interface F { @min(1) @min(5) pageSize: i32; }", "E3164");
    // Same for an upper bound on string length.
    assert_error(
        "interface F { @maxLength(80) @maxLength(120) name: string; }",
        "E3164",
    );
    // A single bound is fine.
    assert_eq!(
        diagnostics("interface F { @min(5) pageSize: i32; }"),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn validates_validator_redundancy_and_contradictions() {
    assert_error(
        "interface UserInput { @email() @email(\"invalid e-mail\") email: string; }",
        "E3164",
    );
    assert_error(
        "interface UserInput { @min(10) @max(5) limit: i32; }",
        "E3163",
    );
    assert_error(
        "interface UserInput { @minLength(10) @maxLength(5) name: string; }",
        "E3163",
    );
    assert_error(
        "interface UserInput { @equal(1) @notEqual(1) value: i32; }",
        "E3163",
    );
}

#[test]
fn validates_decorated_object_literal_values_when_literal() {
    assert_eq!(
        diagnostics(
            r#"
            interface ProductFilter {
                @min(5)
                limit: i32;

                @minLength(3)
                query: string;
            }

            const filter: ProductFilter = {
                limit: 5,
                query: "notebook",
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    let default_message_diagnostics = diagnostics(
        r#"
        interface ProductFilter {
            @min(5)
            limit: i32;
        }

        const filter: ProductFilter = {
            limit: 3,
        };
        "#,
    );
    assert!(
        default_message_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3165"
                && diagnostic.message.contains("@min(5)")
                && diagnostic
                    .message
                    .contains("value must be greater than or equal to 5")),
        "expected validator label in default message, got {default_message_diagnostics:#?}"
    );
    let custom_message_diagnostics = diagnostics(
        r#"
        interface ProductFilter {
            @min(5, "limit must be at least 5")
            limit: i32;
        }

        const filter: ProductFilter = {
            limit: 3,
        };
        "#,
    );
    assert!(
        custom_message_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3165"
                && diagnostic.message.contains("@min(5")
                && diagnostic.message.contains("limit must be at least 5")),
        "expected custom validator message, got {custom_message_diagnostics:#?}"
    );
    let unicode_message_diagnostics = diagnostics(
        r#"
        interface ProductFilter {
            @min(5, "Valor m\u{ed}nimo permitido \u{e9} 5")
            limit: i32;
        }

        const filter: ProductFilter = {
            limit: 3,
        };
        "#,
    );
    assert!(
        unicode_message_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3165"
                && diagnostic.message.contains("Valor mínimo permitido é 5")
                && !diagnostic.message.contains("\\u{")),
        "expected decoded unicode validator message, got {unicode_message_diagnostics:#?}"
    );
}

#[test]
fn validates_decorated_inferred_object_literal_values() {
    let diagnostics = diagnostics(
        r#"
        interface ProductFilter {
            @min(5, "limit must be at least 5")
            limit: i32;
        }

        const filter: ProductFilter = {
            limit: 3,
        };
        "#,
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3165"
                && diagnostic.message.contains("limit must be at least 5")),
        "expected validator error for inferred interface object, got {diagnostics:#?}"
    );
}

#[test]
fn validates_format_decorators_on_string_literals() {
    assert_eq!(
        diagnostics(
            r#"
            interface BrazilianDocuments {
                @email()
                email: string;

                @cpf()
                cpf: string;

                @cnpj()
                cnpj: string;
            }

            const documents: BrazilianDocuments = {
                email: "ada@example.com",
                cpf: "123.456.789-09",
                cnpj: "AB.CDE.F12/3456-80",
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    for source in [
        r#"
        interface Input { @email() email: string; }
        const input: Input = { email: "ada.example.com" };
        "#,
        r#"
        interface Input { @cpf() cpf: string; }
        const input: Input = { cpf: "123.456.789-00" };
        "#,
        r#"
        interface Input { @cnpj() cnpj: string; }
        const input: Input = { cnpj: "AB.CDE.F12/3456-AA" };
        "#,
        r#"
        interface Input { @cnpj() cnpj: string; }
        const input: Input = { cnpj: "AB.CDE.F12/3456-81" };
        "#,
    ] {
        assert_error(source, "E3165");
    }
}

#[test]
fn validates_extended_format_decorators_on_string_literals() {
    assert_eq!(
        diagnostics(
            r#"
            interface Formats {
                @url()
                website: string;

                @uuid(7)
                id: string;

                @ip()
                ip: string;

                @ipv4()
                ipv4: string;

                @ipv6()
                ipv6: string;

                @e164()
                phone: string;

                @regex(/^[a-z0-9-]+$/i)
                slug: string;
            }

            const formats: Formats = {
                website: "https://example.com/docs",
                id: "01890f3d-7d2b-7cc8-98f1-97a7c8f1a111",
                ip: "::1",
                ipv4: "127.0.0.1",
                ipv6: "::1",
                phone: "+15551234567",
                slug: "Release-2026",
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    for source in [
        r#"interface Input { @url() value: string; } const input: Input = { value: "mailto:ada@example.com" };"#,
        r#"interface Input { @uuid(4) value: string; } const input: Input = { value: "01890f3d-7d2b-7cc8-98f1-97a7c8f1a111" };"#,
        r#"interface Input { @ip() value: string; } const input: Input = { value: "not-an-ip" };"#,
        r#"interface Input { @ipv4() value: string; } const input: Input = { value: "::1" };"#,
        r#"interface Input { @ipv6() value: string; } const input: Input = { value: "127.0.0.1" };"#,
        r#"interface Input { @e164() value: string; } const input: Input = { value: "15551234567" };"#,
        r#"interface Input { @regex(/^[a-z]+$/) value: string; } const input: Input = { value: "abc123" };"#,
    ] {
        assert_error(source, "E3165");
    }
}

#[test]
fn validates_safe_integer_literals_with_tyrus_native_semantics() {
    assert_eq!(
        diagnostics(
            r#"
            interface NativeIntegers {
                @safeInteger()
                id: i128;
            }

            const value: NativeIntegers = {
                id: 170141183460469231731687303715884105727,
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_eq!(
        diagnostics(
            r#"
            interface FloatInteger {
                @safeInteger()
                value: f64;
            }

            const value: FloatInteger = {
                value: 42.0,
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error(
        r#"
        interface FloatInteger {
            @safeInteger()
            value: f64;
        }

        const value: FloatInteger = {
            value: 42.5,
        };
        "#,
        "E3165",
    );
}

#[test]
fn reuses_validator_facts_for_impossible_conditions() {
    let diagnostics = diagnostics(
        r#"
        const check = (@notEqual(0) value: i32): void => {
            if (value === 0) {
                console.log(value);
            }
            if (value !== 0) {
                console.log(value);
            }
        };
        "#,
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3166" && diagnostic.message.contains("value === 0")
        }),
        "expected impossible condition warning, got {diagnostics:#?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3167" && diagnostic.message.contains("value !== 0")
        }),
        "expected redundant condition warning, got {diagnostics:#?}"
    );
}

#[test]
fn reuses_validator_bounds_and_length_facts_for_conditions() {
    let diagnostics = diagnostics(
        r#"
        const check = (@min(1) @max(10) count: i32, @length(3) code: string): void => {
            if (count < 1) {
                console.log(count);
            }
            if (count <= 10) {
                console.log(count);
            }
            if (code.length !== 3) {
                console.log(code);
            }
        };
        "#,
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3166" && diagnostic.message.contains("count < 1")
        }),
        "expected impossible numeric bound warning, got {diagnostics:#?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3167" && diagnostic.message.contains("count <= 10")
        }),
        "expected redundant numeric bound warning, got {diagnostics:#?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3166" && diagnostic.message.contains("code.length !== 3")
        }),
        "expected impossible length warning, got {diagnostics:#?}"
    );
}

#[test]
fn narrows_not_null_decorated_optional_parameters() {
    assert_eq!(
        diagnostics(
            r#"
            const useName = (@notNull() name: string?): void => {
                const concrete: string = name;
                console.log(concrete);
            };
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn validates_format_decorators_on_literal_call_arguments() {
    assert_eq!(
        diagnostics(
            r#"
            const submit = (@email() email: string, @cpf() cpf: string, @cnpj() cnpj: string): void => {};
            submit("ada@example.com", "123.456.789-09", "AB.CDE.F12/3456-80");
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error(
        r#"
        const submit = (@email() email: string): void => {};
        submit("ada.example.com");
        "#,
        "E3165",
    );
    assert_error(
        r#"
        const submit = (@cpf() cpf: string): void => {};
        submit("111.111.111-11");
        "#,
        "E3165",
    );
    assert_error(
        r#"
        const submit = (@cnpj() cnpj: string): void => {};
        submit("AB.CDE.F12/3456-81");
        "#,
        "E3165",
    );
}

#[test]
fn skips_static_validator_diagnostics_for_dynamic_values() {
    let diagnostics = diagnostics(
        r#"
            interface ProductFilter {
                @min(5)
                limit: i32;

                @minItems(2)
                tags: string[];
            }

            const limit: i32 = 3;
            const tags: string[] = ["a"];
            const filter: ProductFilter = {
                limit: limit,
                tags: tags,
            };
            "#,
    );
    assert!(diagnostics
        .iter()
        .all(|diagnostic| diagnostic.code != "E3165"));
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "E3011"));
}

#[test]
fn validates_decorated_inline_object_literal_values() {
    assert_error(
        r#"
        type ProductFilter = {
            @notEmpty()
            query: string;
        };

        const filter: ProductFilter = {
            query: "",
        };
        "#,
        "E3165",
    );
}

#[test]
fn validates_decorated_object_literal_arguments_when_literal() {
    assert_error(
        r#"
        interface ProductFilter {
            @maxItems(2)
            tags: string[];
        }

        const search = (filter: ProductFilter): void => {};
        search({
            tags: ["a", "b", "c"],
        });
        "#,
        "E3165",
    );
}

#[test]
fn rejects_wrong_call_arity_and_argument_type() {
    let source = r#"
        const add = (a: i32, b: i32): i32 => a + b;
        add("10");
    "#;
    assert_error(source, "E0061");
    assert_error(source, "E0308");
}

#[test]
fn rejects_wrong_return_type() {
    assert_error("const greet = (): i32 => { return \"hello\"; };", "E0308");
}

#[test]
fn rejects_missing_return_path() {
    assert_error("const value = (): i32 => { const x: i32 = 1; };", "E0310");
}

#[test]
fn accepts_async_function_returning_promise_payload() {
    let source = r#"
        async function load(): Promise<i32> {
            return 42;
        }

        const useLoad = async (value: Promise<i32>): Promise<i32> => {
            return await value;
        };

        const inferred = async () => 42;
        const inferredVoid = async (): Promise<void> => {};

        async function direct(value: Promise<i32>): Promise<i32> {
            return value;
        }

        const inferredDirect = async (value: Promise<i32>) => value;
        const adopted: Promise<i32> = inferredDirect(direct(Promise.resolve(42)));
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_owned_string_arrays_and_nested_objects_as_async_payloads() {
    let source = r#"
        interface Metadata { label: string; aliases: string[]; }
        interface Result { status: i32; metadata: Metadata; }

        async function labels(): Promise<string[]> {
            return ["ready", "done"];
        }

        async function result(): Promise<Result> {
            return {
                status: 200,
                metadata: { label: "ready", aliases: ["ok"] },
            };
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn reports_async_closure_captures_before_codegen() {
    let source = r#"
        function setup(): void {
            const values: Set<i32> = Set<i32>();
            const calculate = async (): Promise<i32> => values.size;
            console.log(values.size);
        }
    "#;
    let diagnostics = diagnostics(source);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3085")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    assert!(diagnostic.message.contains("`values`"));
    assert_eq!(diagnostic.subject.as_deref(), Some("values"));
}

#[test]
fn accepts_mutable_owned_async_string_locals() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let message: string = "before".toUpperCase();
            await load();
            message = "static";
            message = "after".toUpperCase();
            await load();
            console.log(message);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_async_string_assignment_from_owned_function_return() {
    let source = r#"
        function message(): string { return "static"; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let value: string = "before";
            await load();
            value = message();
            console.log(value);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_owned_const_string_async_locals() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const message: string = "before".toUpperCase();
            await load();
            console.log(message);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_const_string_async_locals_from_owned_function_return() {
    let source = r#"
        function message(): string { return "static"; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const value: string = message();
            await load();
            console.log(value);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_const_array_literals_across_async_suspensions() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const numbers: i32[] = [20, 22];
            const labels: string[] = ["twenty", "two"];
            await load();
            console.log(numbers[0] + numbers[1]);
            console.log(labels[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_owned_dynamic_array_async_locals() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const labels: string[] = "twenty,two".split(",");
            const source: i32[] = [20, 22];
            const reversed: i32[] = source.toReversed();
            await load();
            console.log(labels[0]);
            console.log(reversed[0] + reversed[1]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_owned_copy_array_async_locals() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let values: i32[] = [20, 22];
            await load();
            values = values.toReversed();
            await load();
            console.log(values[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_copy_array_assignment_from_owned_function_return() {
    let source = r#"
        function values(): i32[] { return [20, 22]; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let current: i32[] = [20, 22];
            await load();
            current = values();
            console.log(current[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_string_array_async_locals_with_tracked_ownership() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let labels: string[] = ["static", "array"];
            await load();
            labels = "owned,array".split(",");
            await load();
            labels = ["final", "static"];
            console.log(labels[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_string_array_assignment_from_owned_function_return() {
    let source = r#"
        function labels(): string[] { return ["dynamic"]; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let current: string[] = ["static"];
            await load();
            current = labels();
            console.log(current[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_owned_string_array_mutations_across_async_suspension() {
    let indexed = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let labels: string[] = ["static"];
            await load();
            labels[0] = "changed";
            console.log(labels[0]);
        }
    "#;
    assert_eq!(diagnostics(indexed), Vec::<CheckDiagnostic>::new());

    let pushed = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let labels: string[] = ["static"];
            await load();
            labels.push("changed");
            labels.unshift("first");
            labels.reverse();
            const last: string? = labels.pop();
            const first: string? = labels.shift();
            console.log(last ?? "missing");
            console.log(first ?? "missing");
        }
    "#;
    assert_eq!(diagnostics(pushed), Vec::<CheckDiagnostic>::new());

    let in_place = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let labels: string[] = ["static", "array", "values"];
            await load();
            labels.fill("changed");
            labels.copyWithin(1, 0, 1);
            labels.sort();
            const removed: string[] = labels.splice(0, 1, "replacement");
            console.log(removed[0]);
            console.log(labels[0]);
        }
    "#;
    assert_eq!(diagnostics(in_place), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_static_object_literals_across_async_suspensions() {
    let source = r#"
        interface Snapshot {
            count: i32;
            label: string;
            tags: string[];
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const snapshot: Snapshot = {
                count: 42,
                label: "ready",
                tags: ["async", "frame"],
            };
            await load();
            console.log(snapshot.count);
            console.log(snapshot.label);
            console.log(snapshot.tags[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_mutable_copy_object_locals_across_async_suspensions() {
    let source = r#"
        interface Cursor {
            row: i32;
            column: i32;
            visible: boolean;
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let cursor: Cursor = { row: 1, column: 2, visible: true };
            await load();
            cursor.row = 3;
            cursor = { row: 4, column: 5, visible: false };
            await load();
            console.log(cursor.row);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_whole_reassignment_of_mutable_owned_objects_across_async_suspensions() {
    let source = r#"
        interface Snapshot {
            count: i32;
            label: string;
            tags: string[];
            note?: string;
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let snapshot: Snapshot = { count: 1, label: "first", tags: ["static"] };
            await load();
            snapshot.count = 2;
            snapshot = {
                count: 3,
                label: "second".toUpperCase(),
                tags: "owned,array".split(","),
                note: "present".toUpperCase(),
            };
            await load();
            console.log(snapshot.label);
            console.log(snapshot.tags[0]);
            console.log(snapshot.note ?? "missing");
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_direct_owned_field_replacement_on_async_objects() {
    let source = r#"
        interface Snapshot { label: string; tags: string[]; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const seed: Snapshot = { label: "first", tags: ["static"] };
            let snapshot: Snapshot = seed;
            await load();
            snapshot.label = snapshot.label.toUpperCase();
            snapshot.tags = "changed,value".split(",");
            snapshot.tags.push("tail");
            console.log(snapshot.tags[0]);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursive_owned_object_locals_across_async_suspensions() {
    let dynamic = r#"
        interface Snapshot { label: string; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const snapshot: Snapshot = { label: "ready".toUpperCase() };
            await load();
            console.log(snapshot.label);
        }
    "#;
    assert_eq!(diagnostics(dynamic), Vec::<CheckDiagnostic>::new());

    let optional = r#"
        interface Snapshot { count?: i32; }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const snapshot: Snapshot = {};
            await load();
            console.log(snapshot.count ?? 0);
        }
    "#;
    assert_eq!(diagnostics(optional), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_copy_awaits_nested_in_async_expressions() {
    let source = r#"
        async function value(): Promise<i32> { return 20; }
        function add(left: i32, right: i32): i32 { return left + right; }
        async function total(): Promise<i32> {
            const doubled: i32 = (await value()) * 2;
            console.log(add(doubled, await value()));
            return add(await value(), 2);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_a_suspending_if_nested_in_a_while_with_break_and_continue() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function main(): Promise<void> {
            let index: i32 = 0;
            let total: i32 = 0;
            while (index < 6) {
                index += 1;
                if (index % 2 === 0) {
                    await pause();
                    if (index === 2) { continue; }
                }
                total += index;
                if (index === 5) { break; }
            }
            console.log(total);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_suspending_if_branches_in_every_supported_loop() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function main(values: i32[]): Promise<void> {
            let index: i32 = 0;
            do { if (index === 0) { await pause(); } index += 1; } while (index < 1);
            for (let current: i32 = 0; current < 1; current += 1) { if (current === 0) { await pause(); } }
            for (const value of values) { if (value > 0) { await pause(); } }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursively_nested_async_control_flow() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function nestedIf(flag: boolean): Promise<void> {
            if (flag) { if (flag) { await pause(); } }
        }
        async function nestedLoops(): Promise<void> {
            let outer: i32 = 0;
            while (outer < 1) { let inner: i32 = 0; while (inner < 1) { await pause(); inner += 1; } outer += 1; }
        }
        async function bothBranchesInLoop(flag: boolean): Promise<void> {
            while (flag) { if (flag) { await pause(); break; } else { await pause(); break; } }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_abrupt_completions_through_suspending_finally() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function returnsThroughFinally(): Promise<i32> {
            try { return 7; } catch (error: Error) { return 0; } finally { await pause(); }
        }
        async function transfersThroughFinally(): Promise<i32> {
            let total: i32 = 0;
            for (let index: i32 = 0; index < 4; index += 1) {
                try {
                    if (index === 1) { continue; }
                    if (index === 3) { break; }
                    total += index;
                } catch (error: Error) {} finally { await pause(); }
            }
            return total;
        }
        async function throwsThroughFinally(): Promise<void> throws Error {
            try { throw { message: "boom", code: "ERR_BOOM" }; } catch (error: Error) { throw error; } finally { await pause(); }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursive_async_try_with_synchronous_handlers() {
    let source = r#"
        async function step(): Promise<void> {}
        async function run(flag: boolean): Promise<i32> {
            let result: i32 = 0;
            while (flag) {
                try {
                    if (flag) { await step(); return 7; }
                } catch (error: Error) { result = -1; }
                finally { result += 1; }
            }
            return result;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursive_async_try_with_a_suspending_catch() {
    let source = r#"
        async function step(shouldFail: boolean): Promise<void> throws Error {
            if (shouldFail) { const failure: Error = { message: "boom", code: "ERR_BOOM" }; throw failure; }
        }
        async function pause(): Promise<void> {}
        async function run(): Promise<i32> {
            let result: i32 = 0;
            while (result < 1) {
                try {
                    await step(true);
                } catch (error: Error) {
                    await pause();
                    await pause();
                    result += 1;
                } finally {
                    console.log("cleanup");
                }
            }
            return result;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursive_async_try_with_a_suspending_finally() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function run(): Promise<i32> {
            let result: i32 = 0;
            while (result < 2) {
                try {
                    await pause();
                    if (result === 0) { continue; }
                    return result;
                } catch (error: Error) {
                    await pause();
                } finally {
                    await pause();
                    await pause();
                    result += 1;
                }
            }
            return result;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_switches_inside_recursive_async_control_flow() {
    let source = r#"
        async function step(shouldFail: boolean): Promise<void> throws Error {
            if (shouldFail) { const failure: Error = { message: "boom", code: "ERR_BOOM" }; throw failure; }
        }
        async function run(shouldFail: boolean): Promise<i32> {
            let result: i32 = 0;
            while (result < 2) {
                result += 1;
                try {
                    switch (result) {
                        case 1: { await step(shouldFail); }
                        default: { await step(false); }
                    }
                } catch (error: Error) { console.log(error.message); }
                finally { console.log("cleanup"); }
            }
            return result;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_a_direct_await_inside_an_if_branch() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function run(enabled: boolean): Promise<void> {
            if (enabled) {
                console.log("before");
                await pause();
                console.log("after");
            } else {
                console.log("disabled");
            }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_a_direct_await_inside_a_while_body() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function run(): Promise<void> {
            let count: i32 = 0;
            while (count < 3) {
                await pause();
                count += 1;
            }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_a_direct_await_inside_a_copy_array_for_of_body() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function run(): Promise<void> {
            const values: i32[] = [1, 2, 3];
            for (const value of values) {
                await pause();
                console.log(value);
            }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_recursive_owned_async_parameter_frames() {
    let source = r#"
        async function optional(value?: i32): Promise<void> {}
        async function rest(...values: i32[]): Promise<void> {}
        async function destructured([value]: i32[]): Promise<void> {}
        async function stringArray(values: string[]): Promise<void> {}
        async function stringRest(...values: string[]): Promise<void> {}
        async function stringPattern([value]: string[]): Promise<void> {}
        async function nativeSize(value: usize): Promise<usize> { return value; }
        interface Point { x: i32; y: i32; }
        async function object({ x, y }: Point): Promise<void> {}
        interface User { name: string; }
        async function owned(value: User): Promise<void> {}
        async function ownedPattern({ name }: User): Promise<void> {}
        interface OwnedList { values: string[]; }
        async function ownedList(value: OwnedList): Promise<void> {}
        interface OwnedGroup { users: User[]; }
        async function ownedGroup(value: OwnedGroup): Promise<void> {}
        async function optionalOwned(value?: User): Promise<void> {}
    "#;
    let diagnostics = diagnostics(source);
    assert!(
        !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3086"),
        "{diagnostics:#?}"
    );
    assert!(!diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "E3087"));
}

#[test]
fn accepts_non_async_promise_delegation_and_rejects_a_non_promise_value() {
    assert_eq!(
        diagnostics(
            r#"
                function forward(value: Promise<i32>): Promise<i32> {
                    return value;
                }
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
    assert_error("function invalid(): Promise<i32> { return 1; }", "E0308");
}

#[test]
fn narrows_optional_and_union_payloads_before_the_owned_local_codegen_boundary() {
    let source = r#"
        async function inspectOptional(value: Promise<i32?>): Promise<void> {
            const result = await value;
            if (result) {
                console.log(result + 1);
            }
        }

        async function inspectUnion(value: Promise<boolean | i32>): Promise<void> {
            const result = await value;
            if (typeof result === "boolean") {
                console.log(result);
            } else {
                console.log(result + 1);
            }
        }
    "#;
    let diagnostics = diagnostics(source);
    assert_eq!(diagnostics, Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_promise_with_wrong_arity() {
    assert_error("const value: Promise<i32, string> = 1;", "E3048");
}

#[test]
fn rejects_user_declared_promise_type_name() {
    assert_error("type Promise<T> = T;", "E3049");
    assert_error("interface Promise<T> { value: T; }", "E3049");
    assert_error("const Promise = 1;", "E3049");
}

#[test]
fn reserves_native_async_error_type_names() {
    assert_error("interface Error { message: string; }", "E3009");
    assert_error("type AggregateError = string;", "E3009");
}

#[test]
fn rejects_imported_promise_alias() {
    assert_error(
        "import { LocalPromise as Promise } from \"./promise\";\n",
        "E3049",
    );
}

#[test]
fn rejects_user_declared_join_handle_type_name() {
    assert_error("type JoinHandle<T> = T;", "E3042");
    assert_error("interface JoinHandle<T> { value: T; }", "E3042");
    assert_error("const JoinHandle = 1;", "E3042");
    assert_error(
        "import { LocalJoinHandle as JoinHandle } from \"./tasks\";\n",
        "E3042",
    );
}

// `spawn`, `JoinHandle<T>` payload inference, and `.join()` dispatch are
// covered end to end in `tests/async_runtime.rs`: `TypeChecker::check_program`
// in isolation (the `diagnostics` helper above) never resolves native module
// imports like `tyrus:task`, that wiring lives in `analysis.rs`'s
// project-level pass, so a unit test here cannot exercise `import { spawn }
// from "tyrus:task"` meaningfully.

#[test]
fn accepts_panic_as_a_bare_statement_with_a_string_message() {
    assert_eq!(
        diagnostics(
            r#"
                function validate(age: i32): void {
                    if (age < 0) {
                        panic("age cannot be negative");
                    }
                    console.log(age);
                }
            "#,
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn rejects_panic_with_the_wrong_arity_or_message_type() {
    assert_error(
        r#"
            function main(): void {
                panic();
            }
        "#,
        "E0061",
    );
    assert_error(
        r#"
            function main(): void {
                panic(42);
            }
        "#,
        "E0308",
    );
}

#[test]
fn rejects_panic_used_outside_statement_position() {
    assert_error(
        r#"
            function main(): void {
                const x: i32 = panic("boom");
                console.log(x);
            }
        "#,
        "E0425",
    );
}

#[test]
fn rejects_panic_redeclaration_as_an_ambient_builtin() {
    // `panic` is reserved at the parser level (`AMBIENT_BUILTINS`), the same
    // way `console`/`print`/`assert` are, so the rejection is a `ParseError`
    // rather than a `CheckDiagnostic` collected by `diagnostics()` above.
    for source in ["function panic(): void {}", "const panic = 1;"] {
        let tokens = crate::lexer::lex(source).unwrap();
        let error = Parser::new(tokens)
            .parse_program()
            .expect_err(&format!("expected a parse error for `{source}`"));
        assert_eq!(error.code, Some("E0003"));
    }
}

#[test]
fn rejects_async_function_without_promise_return() {
    assert_error("async function load(): i32 { return 42; }", "E3003");
}

#[test]
fn rejects_await_outside_async_function() {
    assert_error(
        "const load = (value: Promise<i32>): i32 => await value;",
        "E3000",
    );
}

#[test]
fn rejects_await_in_a_synchronous_function_nested_in_an_async_function() {
    assert_error(
        "async function outer(): Promise<void> { function inner(value: Promise<i32>): i32 { return await value; } }",
        "E3000",
    );
}

#[test]
fn rejects_await_on_non_promise_value() {
    assert_error(
        "async function load(value: i32): Promise<i32> { return await value; }",
        "E3001",
    );
}

#[test]
fn rejects_external_thenables_with_a_dedicated_diagnostic() {
    assert_error(
        "interface Thenable { then: (value: i32) => void; } async function load(value: Thenable): Promise<void> { await value; }",
        "E3008",
    );
}

#[test]
fn types_native_promise_static_and_instance_methods() {
    let source = r#"
        async function ready(): Promise<i32> { return 21; }
        function testCapability(): void {
            const capability = Promise.withResolvers<i32>();
            capability.resolve(42);
            capability.reject({ message: "expected", code: "ERR_EXPECTED" });
        }
        async function main(): Promise<void> {
            const direct = Promise.resolve(21);
            const empty = Promise.resolve().then((): void => {});
            const doubled = direct.then((value: i32): i32 => value * 2);
            const recovered = doubled.catch((error: Error): i32 => 0);
            const finalized = recovered.finally((): void => {});
            const combined = Promise.all([ready(), ready()]);
            const settled = Promise.allSettled([ready(), ready()]);
            const fastest = Promise.race([ready(), ready()]);
            const first = Promise.any([ready(), ready()]);
            const explicitlyRejected = Promise.reject<i32>({ message: "expected", code: "ERR_EXPECTED" });
            await finalized;
            await combined;
            await settled;
            await fastest;
            await first;
            await explicitlyRejected;
            await empty;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn reports_async_specific_return_diagnostics() {
    assert_error(
        "async function load(): Promise<i32> { return \"wrong\"; }",
        "E3296",
    );
    assert_error(
        "async function load(flag: boolean): Promise<i32> { if (flag) { return 42; } }",
        "E3004",
    );
}

#[test]
fn keeps_sync_return_diagnostics_inside_async_functions() {
    assert_error(
        "async function load(): Promise<void> { const nested = (): i32 => { return \"wrong\"; }; }",
        "E0308",
    );
}

#[test]
fn rejects_a_discarded_async_function_promise() {
    assert_error(
        "async function load(): Promise<void> {} async function main(): Promise<void> { load(); }",
        "E3005",
    );
    assert_eq!(
        diagnostics(
            "async function load(): Promise<void> {} async function main(): Promise<void> { await load(); }"
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn accepts_async_try_with_rejection_propagation() {
    assert_eq!(
        diagnostics(
            "async function load(): Promise<void> { try { return; } catch (error: Error) { console.log(error.message); } }"
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn promise_reject_requires_a_native_error_reason() {
    assert_error("const rejected = Promise.reject(42);", "E0308");
    assert_eq!(
        diagnostics(
            "const failure: Error = { message: \"boom\", code: \"ERR_BOOM\" }; const rejected = Promise.reject(failure);"
        ),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn rejects_undeclared_identifier() {
    assert_error("missing();", "E0425");
}

#[test]
fn rejects_duplicate_declaration_in_scope() {
    assert_error(
        "const main = (): void => { const x: i32 = 1; const x: i32 = 2; };",
        "E0428",
    );
}

#[test]
fn accepts_for_of_over_array() {
    let source = r#"
        const main = (): void => {
            const values: i32[] = [1, 2, 3];
            let total: i32 = 0;
            for (const value of values) {
                total += value;
            }
            console.log(total);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_for_of_over_non_array() {
    let source = r#"
        const main = (): void => {
            const value: i32 = 1;
            for (const item of value) {
                console.log(item);
            }
        };
    "#;
    assert_error(source, "E0308");
}

#[test]
fn accepts_full_numeric_type_set_constants_and_explicit_conversions() {
    let source = r#"
        const signed: i128 = i128.MAX;
        const tiny: i8 = i8.MIN;
        const small: i16 = i16.MAX;
        const byte: u8 = u8.MAX;
        const word: u16 = u16.MAX;
        // `isize`/`usize` are as wide as a pointer on the target machine, so they
        // expose no `MIN`/`MAX` (see `pointer_sized_types_have_no_min_or_max`).
        const pointerSigned: isize = -1;
        const unsigned: u128 = u128.MAX;
        const pointerUnsigned: usize = 0;
        const unsignedMin: u64 = u64.MIN;
        const floatMax: f128 = f128.MAX;
        const decimalMin: decimal = decimal.MIN;
        const decimalMax: decimal = decimal.MAX;
        const promoted: f128 = unsigned as f128;
        const narrowed: u32 = promoted as u32;
        const signedAgain: i64 = narrowed as i64;
        let names: string[] = ["Ada", "Grace"];
        const count: usize = names.length;
        const capacity: usize = names.capacity;
        const textLength: usize = "tyrus".length;
        const pushed: usize = names.push("Linus");
        names.forEach((value: string, index: usize): void => {});
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_parse_decimal_as_an_optional_decimal() {
    assert_eq!(
        diagnostics("const value: decimal? = parseDecimal(\"19.3\");"),
        Vec::<CheckDiagnostic>::new()
    );
}

#[test]
fn rejects_implicit_decimal_mixing_with_integers_and_floats() {
    assert_error("const value: decimal = 1d + 2;", "E0369");
    assert_error("const value: decimal = 1d + 2.0;", "E0369");
    assert_error("const equal: boolean = 1d === 1;", "E0308");
    assert_error("const ordered: boolean = 1d < 1.0;", "E0369");
}

#[test]
fn rejects_integer_literal_that_does_not_fit_its_annotation() {
    assert_error("const byte: u8 = 300;", "E0706");
    assert_error("const small: i16 = 40000;", "E0706");
    assert_error("const tiny: i8 = -129;", "E0706");
    // The check is not about the new widths only: it closes the same hole on
    // every integer type, where the value used to wrap silently.
    assert_error("const wide: i32 = 3000000000;", "E0706");
}

#[test]
fn rejects_constant_integer_expression_that_overflows_its_annotation() {
    assert_error("const numberOverflow: i32 = i32.MAX + 1;", "E0706");
}

#[test]
fn accepts_integer_literals_at_the_bounds_of_the_narrow_types() {
    let source = r#"
        const tiny: i8 = -128;
        const tinyMax: i8 = 127;
        const small: i16 = -32768;
        const byte: u8 = 255;
        const word: u16 = 65535;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_out_of_range_literal_in_argument_and_object_field() {
    assert_error(
        "const take = (byte: u8): void => {};\nconst main = (): void => { take(300); };",
        "E0706",
    );
    assert_error(
        "interface Pixel { red: u8; }\nconst p: Pixel = { red: 300 };",
        "E0706",
    );
}

#[test]
fn accepts_a_char_written_as_a_one_character_literal() {
    let source = r#"
        const letter: char = 'A';
        const quoted: char = "B";
        const emoji: char = '😀';
        const code: u32 = letter as u32;
        const back: char = code as char;
        const maybe: char? = code as char?;
        const text: string = letter as string;
        const upper: char = letter.toUpperCase();
        const digit: boolean = letter.isDigit();
        const letters: char[] = "hello".chars();
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_a_char_literal_that_is_not_one_character() {
    assert_error("const letter: char = 'ab';", "E0708");
    assert_error("const letter: char = '';", "E0708");
}

#[test]
fn rejects_unrelated_conversions_involving_char() {
    // A `string` is not a character, and a float is not a code point.
    assert_error(
        "const text: string = \"ab\";\nconst letter: char = text as char;",
        "E0605",
    );
    assert_error(
        "const ratio: f64 = 1.5;\nconst letter: char = ratio as char;",
        "E0605",
    );
}

#[test]
fn rejects_min_and_max_on_pointer_sized_types() {
    assert_error("const limit: usize = usize.MAX;", "E0707");
    assert_error("const low: isize = isize.MIN;", "E0707");
}

#[test]
fn accepts_optional_object_properties_and_immutable_updates() {
    let source = r#"
        interface User {
            name: string;
            age: i32;
            nickname?: string;
        }

        const user: User = { name: "Ada", age: 36 };
        const renamed: User = { ...user, name: "Grace" };
        const withNickname: User = { ...renamed, nickname: "Amazing Grace" };
        const nickname: string? = withNickname.nickname;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_const_assertions_with_literal_and_readonly_types() {
    let source = r#"
        interface Config {
            readonly mode: "dev";
            readonly ports: readonly i32[];
        }

        const status: "ready" = "ready" as const;
        const config: Config = { mode: "dev", ports: [3000, 3001] } as const;
        const mode: "dev" = config.mode;
        const first: i32 = config.ports[0];
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_mutation_of_const_asserted_array() {
    let source = r#"
        let ports: readonly i32[] = [3000, 3001] as const;
        ports.push(3002);
    "#;
    assert_error(source, "E2540");
}

#[test]
fn rejects_assigning_a_readonly_array_to_a_mutable_array() {
    // A readonly array must not be laundered into a mutable binding that could
    // then mutate it.
    let source = r#"
        const readonlyPorts: readonly i32[] = [3000, 3001];
        let ports: i32[] = readonlyPorts;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn rejects_assigning_a_const_asserted_array_to_a_mutable_array() {
    let source = r#"
        const ports: i32[] = [3000, 3001] as const;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn accepts_a_const_asserted_array_without_an_annotation() {
    // Without an annotation the declared type is the one `as const` produces, so
    // the check is `readonly [3000, 3001]` against itself. It used to fail with a
    // mismatch that printed the same type on both sides, because assignability
    // peeled `readonly` off the target but not off the value.
    let source = r#"
        const ports = [3000, 3001] as const;
        const first: i32 = ports[0];
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_assigning_an_inferred_const_asserted_array_to_a_mutable_array() {
    let source = r#"
        const ports = [3000, 3001] as const;
        let mutablePorts: i32[] = ports;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn rejects_writing_through_an_inferred_const_asserted_array() {
    let source = r#"
        const ports = [3000, 3001] as const;
        ports[0] = 3002;
    "#;
    assert_error(source, "E2540");
}

#[test]
fn accepts_assigning_a_readonly_array_to_a_readonly_array() {
    let source = r#"
        const readonlyPorts: readonly i32[] = [3000, 3001];
        const alias: readonly i32[] = readonlyPorts;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_a_const_asserted_object_assigned_to_a_mutable_interface() {
    // Readonly object properties stay assignable to a mutable interface, matching
    // TypeScript; only readonly arrays/tuples are held back.
    let source = r#"
        interface Config {
            mode: string;
            port: i32;
        }

        const config: Config = { mode: "dev", port: 3000 } as const;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn reads_fields_through_a_deeply_readonly_value() {
    let source = r#"
        interface Address {
            city: string;
        }

        interface User {
            name: string;
            tags: string[];
            address: Address;
        }

        function getUser(): User {
            return { name: "Ada", tags: ["a"], address: { city: "Rio" } };
        }

        const user: readonly User = getUser();
        const name: string = user.name;
        const city: string = user.address.city;
        const present: boolean = user.tags.includes("a");
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_mutating_method_on_a_readonly_array_field() {
    let source = r#"
        interface User {
            tags: string[];
        }

        function getUser(): User {
            return { tags: ["a"] };
        }

        const user: readonly User = getUser();
        user.tags.push("b");
    "#;
    assert_error(source, "E2540");
}

#[test]
fn rejects_mutating_method_through_a_readonly_array_index() {
    let source = r#"
        interface User {
            tags: string[];
        }

        function getUsers(): User[] {
            return [{ tags: ["a"] }];
        }

        const users: readonly User[] = getUsers();
        users[0].tags.push("b");
    "#;
    assert_error(source, "E2540");
}

#[test]
fn classifies_a_uniform_tuple_as_a_contiguous_run() {
    let sequence = tuple_sequence(&[Type::I32, Type::I32]);
    assert!(sequence.is_uniform());
    assert_eq!(sequence.element(), Some(&Type::I32));
}

#[test]
fn classifies_literal_positions_by_their_stored_type() {
    // `1` and `2` are both `i32` in memory, so the tuple is still a contiguous
    // run even though the two literal types differ.
    let one = Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(1))));
    let two = Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(2))));
    let sequence = tuple_sequence(&[one, two]);
    assert!(sequence.is_uniform());
    assert_eq!(sequence.element(), Some(&Type::I32));
}

#[test]
fn classifies_a_mixed_tuple_as_a_union_of_its_positions() {
    let sequence = tuple_sequence(&[Type::I32, Type::Str]);
    assert!(!sequence.is_uniform());
    assert_eq!(
        sequence.element(),
        Some(&Type::Union(vec![Type::I32, Type::Str]))
    );
}

#[test]
fn classifies_positions_of_different_widths_as_mixed() {
    // Same family, different layout: `i32` and `i64` are not a contiguous run.
    let sequence = tuple_sequence(&[Type::I32, Type::I64]);
    assert!(!sequence.is_uniform());
}

#[test]
fn classifies_an_empty_tuple_as_having_no_element() {
    let sequence = tuple_sequence(&[]);
    assert_eq!(sequence, TupleSequence::Empty);
    assert_eq!(sequence.element(), None);
}

#[test]
fn exposes_the_array_read_surface_on_a_tuple() {
    let source = r#"
        const point: [i32, i32, i32] = [10, 20, 30];
        const has: boolean = point.includes(20);
        const at: i64 = point.indexOf(30);
        const size: usize = point.length;
        const doubled: i32[] = point.map((value: i32): i32 => value * 2);
        const big: boolean = point.some((value: i32): boolean => value > 25);
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn fills_an_array_from_a_tuple() {
    let source = r#"
        const point: [i32, i32] = [1, 2];
        const mutable: i32[] = point;
        const frozen: readonly i32[] = point;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn fills_a_readonly_array_from_a_readonly_tuple() {
    let source = r#"
        const point: readonly [i32, i32] = [1, 2];
        const frozen: readonly i32[] = point;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_filling_a_mutable_array_from_a_readonly_tuple() {
    // Rule 5 holds for tuples too: a readonly value must not reach a binding
    // that could mutate it.
    let source = r#"
        const point: readonly [i32, i32] = [1, 2];
        let mutable: i32[] = point;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn rejects_filling_an_array_from_a_tuple_whose_positions_do_not_fit() {
    let source = r#"
        const pair: [i32, string] = [1, "a"];
        const numbers: i32[] = pair;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn transforming_methods_on_a_tuple_return_an_array() {
    // The result may have a different length than the receiver, so the fixed
    // length is not carried over: these produce a normal, growable array.
    let source = r#"
        const point: [i32, i32, i32] = [10, 20, 30];
        const part: i32[] = point.slice(1);
        const more: i32[] = point.concat([40]);
        const patched: i32[] = point.with(0, 99);
        const flipped: i32[] = point.toReversed();
        const ordered: i32[] = point.toSorted();
        const doubled: i32[] = point.map((value: i32): i32 => value * 2);
        const large: i32[] = point.filter((value: i32): boolean => value > 15);
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn a_transforming_method_on_a_tuple_does_not_produce_a_tuple() {
    // `slice` returns an array, so it cannot be bound back to a tuple type.
    let source = r#"
        const point: [i32, i32, i32] = [10, 20, 30];
        const same: [i32, i32, i32] = point.slice(0);
    "#;
    assert_error(source, "E0308");
}

#[test]
fn exposes_the_array_surface_on_a_string_tuple() {
    let source = r#"
        const names: [string, string] = ["Ada", "Grace"];
        const joined: string = names.join(", ");
        const has: boolean = names.includes("Ada");
        const upper: string[] = names.map((name: string): string => name.toUpperCase());
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_a_mutating_method_on_a_tuple() {
    let source = r#"
        let point: [i32, i32] = [1, 2];
        point.push(3);
    "#;
    assert_error(source, "E2543");
}

#[test]
fn rejects_sort_on_a_tuple_through_the_functional_path() {
    // `sort` mutates in place but is dispatched as a functional method, so it
    // needs the fixed-length rule too.
    let source = r#"
        let point: [i32, i32] = [1, 2];
        point.sort();
    "#;
    assert_error(source, "E2543");
}

#[test]
fn rejects_sort_on_a_readonly_array_bound_mutably() {
    // The functional path used to skip the readonly gate entirely, so a readonly
    // array could be sorted in place through a `let` binding.
    let source = r#"
        let ports: readonly i32[] = [3, 1, 2];
        ports.sort();
    "#;
    assert_error(source, "E2540");
}

#[test]
fn offers_no_sequence_surface_on_a_mixed_tuple() {
    // The array surface needs one element type and a contiguous run; a mixed
    // tuple has neither, so the method does not exist on it.
    let source = r#"
        const pair: [i32, string] = [1, "a"];
        const has: boolean = pair.includes(1);
    "#;
    assert_error(source, "E0599");
}

#[test]
fn iterates_a_tuple_with_for_of() {
    let source = r#"
        const point: [i32, i32, i32] = [10, 20, 30];
        for (const value of point) {
            const current: i32 = value;
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_iterating_a_mixed_tuple() {
    // A mixed tuple has no single element to bind and no contiguous run to walk,
    // so it is rejected in the checker rather than reaching codegen.
    let source = r#"
        const pair: [i32, string] = [1, "a"];
        for (const value of pair) {
            console.log(value);
        }
    "#;
    assert_error(source, "E0277");
}

#[test]
fn keeps_readonly_transitive_when_iterating_a_readonly_tuple() {
    let source = r#"
        interface User {
            tags: string[];
        }

        function build(): [User, User] {
            return [{ tags: ["a"] }, { tags: ["b"] }];
        }

        const users: readonly [User, User] = build();
        for (const user of users) {
            user.tags.push("c");
        }
    "#;
    assert_error(source, "E2540");
}

#[test]
fn rejects_mutating_method_on_a_readonly_for_of_element() {
    let source = r#"
        interface User {
            tags: string[];
        }

        function getUsers(): User[] {
            return [{ tags: ["a"] }];
        }

        const users: readonly User[] = getUsers();
        for (const user of users) {
            user.tags.push("b");
        }
    "#;
    assert_error(source, "E2540");
}

#[test]
fn reads_fields_of_a_readonly_for_of_element() {
    let source = r#"
        interface User {
            name: string;
            tags: string[];
        }

        function getUsers(): User[] {
            return [{ name: "Ada", tags: ["a"] }];
        }

        const users: readonly User[] = getUsers();
        for (const user of users) {
            const name: string = user.name;
            const present: boolean = user.tags.includes("a");
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_field_assignment_on_a_mutable_object() {
    let source = r#"
        interface Point {
            x: i64;
            y: i64;
        }

        let p: Point = { x: 1, y: 2 };
        p.x = 10;
        p.y += 5;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_assignment_to_a_readonly_property() {
    let source = r#"
        interface User {
            readonly id: i64;
            name: string;
        }

        let user: User = { id: 1, name: "Ada" };
        user.id = 2;
    "#;
    assert_error(source, "E2542");
}

#[test]
fn rejects_field_assignment_through_a_deeply_readonly_value() {
    let source = r#"
        interface User {
            id: i64;
        }

        function build(): User {
            return { id: 1 };
        }

        let user: readonly User = build();
        user.id = 2;
    "#;
    assert_error(source, "E2541");
}

#[test]
fn rejects_field_assignment_through_a_const_binding() {
    let source = r#"
        interface User {
            id: i64;
        }

        const user: User = { id: 1 };
        user.id = 2;
    "#;
    assert_error(source, "E0384");
}

#[test]
fn rejects_field_assignment_with_a_mismatched_value() {
    let source = r#"
        interface User {
            id: i64;
        }

        let user: User = { id: 1 };
        user.id = "two";
    "#;
    assert_error(source, "E0308");
}

#[test]
fn rejects_const_assertion_on_non_literal_expression() {
    let source = r#"
        const value: i32 = 42;
        const frozen: i32 = value as const;
    "#;
    assert_error(source, "E1355");
}

#[test]
fn rejects_borrow_expression_assigned_to_owned_type() {
    let source = r#"
        const name: string = "TitenQ";
        const borrowed: string = &name;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn accepts_explicit_reference_bindings() {
    let source = r#"
        let count: i32 = 1;
        const borrowed: &i32 = &count;
        const mutableBorrowed: &mut i32 = &mut count;
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_excess_object_properties() {
    let source = r#"
        interface User {
            name: string;
        }

        const user: User = { name: "Ada", age: 36 };
    "#;
    assert_error(source, "E2353");
}

#[test]
fn rejects_missing_required_object_property_with_specific_diagnostic() {
    let source = r#"
        interface User {
            name: string;
            age: i32;
        }

        const user: User = { name: "Ada" };
    "#;
    let diagnostics = diagnostics(source);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E2741"
                && diagnostic.message
                    == "property `age` is missing in object literal for type `User`"
                && diagnostic.subject.as_deref() == Some("user")
        }),
        "expected missing-property diagnostic on `user`, got {diagnostics:#?}"
    );
}

#[test]
fn rejects_unknown_object_update_property() {
    let source = r#"
        interface User {
            name: string;
        }

        const user: User = { name: "Ada" };
        const renamed: User = { ...user, nickname: "Ada" };
    "#;
    assert_error(source, "E0609");
}

#[test]
fn accepts_typed_array_match_bindings_before_codegen() {
    let source = r#"
        const values: i32[] = [1, 2];
        match (values) {
            ([first, ...rest]) => {
                const second: i32 = rest[0];
                console.log(first + second);
            }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_array_match_patterns_for_non_array_subjects() {
    let source = r#"
        const value: i32 = 1;
        match (value) {
            [item] => { console.log(item); }
        }
    "#;
    assert_error(source, "E0529");
}

#[test]
fn array_match_subject_diagnostic_anchors_the_entire_pattern() {
    let source = "const value: i32 = 1; match (value) { [] => { return; } }";
    let diagnostics = spanned_diagnostics(source);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0529")
        .expect("expected array match subject diagnostic");
    assert_eq!(
        &source[diagnostic
            .span
            .expect("missing array pattern span")
            .to_range()],
        "[]"
    );
}

#[test]
fn rejects_incompatible_array_match_literal() {
    let source = r#"
        const values: i32[] = [1, 2];
        match (values) {
            ["one"] => { return; }
        }
    "#;
    let diagnostics = spanned_diagnostics(source);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0308")
        .expect("expected incompatible array element diagnostic");
    assert_eq!(
        &source[diagnostic
            .span
            .expect("missing literal diagnostic span")
            .to_range()],
        "\"one\""
    );
}

#[test]
fn rejects_nested_array_match_patterns_until_they_have_safe_codegen() {
    let source =
        "const values: i32[][] = [[1]]; match (values) { [[value]] => { console.log(value); } }";
    let diagnostics = spanned_diagnostics(source);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0658")
        .expect("expected nested array pattern diagnostic");
    assert_eq!(
        &source[diagnostic
            .span
            .expect("missing nested pattern span")
            .to_range()],
        "[value]"
    );
}

#[test]
fn accepts_exhaustive_match_over_discriminated_union() {
    let source = r#"
        type Result =
            | { tag: "success"; data: string }
            | { tag: "error"; message: string };

        const result: Result = { tag: "success", data: "ok" };
        match (result) {
            ({ tag: "success", data }) => {
                console.log(data);
            }
            ({ tag: "error", message }) => {
                console.log(message);
            }
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_non_exhaustive_match_over_discriminated_union() {
    let source = r#"
        type Result =
            | { tag: "success"; data: string }
            | { tag: "error"; message: string };

        const result: Result = { tag: "success", data: "ok" };
        match (result) {
            ({ tag: "success", data }) => {
                console.log(data);
            }
        }
    "#;
    assert_error(source, "E0004");
}

#[test]
fn warns_on_unreachable_match_arm() {
    let source = r#"
        type Status = "ready" | "failed";
        const status: Status = "ready";

        match (status) {
            _ => {
                console.log("any");
            }
            ("ready") => {
                console.log("ready");
            }
        }
    "#;
    assert_error(source, "W0002");
}

#[test]
fn guarded_match_arm_does_not_make_match_exhaustive() {
    let source = r#"
        type Result =
            | { tag: "success"; data: string }
            | { tag: "error"; message: string };

        const result: Result = { tag: "success", data: "ok" };
        match (result) {
            ({ tag: "success", data }) if (data === "ok") => {
                console.log(data);
            }
            ({ tag: "error", message }) => {
                console.log(message);
            }
        }
    "#;
    assert_error(source, "E0004");
}

#[test]
fn throw_type_checked_against_catch_clause() {
    let source = r#"
        const main = (): void => {
            try {
                throw "error message";
            } catch (e: string) {
                console.log(e);
            }
        };
    "#;
    let d = diagnostics(source);
    assert!(d.is_empty(), "expected no type errors: {d:#?}");
}

#[test]
fn throw_type_mismatch_is_an_error() {
    let source = r#"
        const main = (): void => {
            try {
                throw 42;
            } catch (e: string) {
                console.log(e);
            }
        };
    "#;
    assert_error(source, "E0308");
}

#[test]
fn catch_binding_is_in_scope() {
    let source = r#"
        const main = (): void => {
            try {
                throw "oops";
            } catch (err: string) {
                console.log(err);
            }
        };
    "#;
    let d = diagnostics(source);
    assert!(d.is_empty(), "catch binding should be in scope: {d:#?}");
}

#[test]
fn try_catch_finally_no_errors() {
    let source = r#"
        const main = (): void => {
            try {
                throw "problem";
            } catch (e: string) {
                console.log(e);
            } finally {
                console.log("done");
            }
        };
    "#;
    let d = diagnostics(source);
    assert!(
        d.is_empty(),
        "try/catch/finally should type-check cleanly: {d:#?}"
    );
}

#[test]
fn print_and_print_raw_accept_any_printable_argument_count() {
    let source = r#"
        const main = (): void => {
            print();
            print("Ano:", 2026, true);
            printRaw("sem quebra de linha");
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn print_rejects_a_non_printable_argument() {
    let source = r#"
        const add = (left: i32, right: i32): i32 => left + right;
        const main = (): void => { print(add); };
    "#;
    assert_error(source, "E0277");
}

#[test]
fn print_raw_rejects_a_non_printable_argument() {
    let source = r#"
        const add = (left: i32, right: i32): i32 => left + right;
        const main = (): void => { printRaw(add); };
    "#;
    assert_error(source, "E0277");
}

#[test]
fn print_cr_accepts_any_printable_argument_count() {
    let source = r#"
        const main = (): void => {
            printCR();
            printCR("Loading", 42, true);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn print_cr_rejects_a_non_printable_argument() {
    let source = r#"
        const add = (left: i32, right: i32): i32 => left + right;
        const main = (): void => { printCR(add); };
    "#;
    assert_error(source, "E0277");
}

#[test]
fn loop_expression_with_break_value_typechecks() {
    let source = r#"
        const search = (limit: i32): i32 => {
            let index: i32 = 0;
            const found: i32 = loop {
                index += 1;
                if (index === limit) { break index; }
                continue;
            };
            return found;
        };
        const main = (): void => {
            console.log(search(3));
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn loop_statement_form_has_void_type() {
    let source = r#"
        const main = (): void => {
            let counter: i32 = 0;
            loop {
                counter += 1;
                if (counter > 3) { break; }
            }
            console.log(counter);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn loop_without_break_value_cannot_be_used_as_a_value() {
    let source = r#"
        const main = (): void => {
            const result: i32 = loop { break; };
        };
    "#;
    assert_error(source, "E0308");
}

#[test]
fn break_with_a_value_is_rejected_outside_a_loop_expression() {
    for source in [
        "const f = (): i32 => { let i: i32 = 0; while (i < 3) { i += 1; break 1; } return i; };",
        "const f = (): i32 => { for (let i: i32 = 0; i < 3; i++) { break 1; } return 0; };",
        "const f = (): i32 => { switch (1) { case 1: break 2; default: break; } return 0; };",
    ] {
        assert_error(source, "E0571");
    }
}

#[test]
fn loop_break_values_must_agree_on_type() {
    let source = r#"
        const main = (): void => {
            const result = loop {
                if (true) { break 42; }
                break "text";
            };
            console.log(result);
        };
    "#;
    assert_error(source, "E0308");
}

#[test]
fn print_console_and_assert_cannot_be_redeclared() {
    // `console`, `print`, `printRaw`, `printCR`, `assert`, `assertEqual` and
    // `assertThrows` are ambient builtins, not language keywords -- but a
    // declaration reusing one of these names must still be rejected (E0003),
    // exactly like a real reserved keyword, so the same call always means the
    // same thing everywhere.
    for source in [
        "function print(label: string): void { console.log(label); }",
        "const printRaw = 1;",
        "function main(): void { let console: i32 = 5; }",
        "function assert(x: boolean): void {}",
        "const assertEqual = 1;",
        "function main(): void { const f = print => print + 1; }",
    ] {
        let tokens = crate::lexer::lex(source).unwrap();
        let error = Parser::new(tokens)
            .parse_program()
            .expect_err(&format!("expected a parse error for: {source}"));
        assert_eq!(error.code, Some("E0003"), "source: {source}");
    }
}

fn assert_no_diagnostic(source: &str, code: &str) {
    let diagnostics = diagnostics(source);
    assert!(
        !diagnostics.iter().any(|diagnostic| diagnostic.code == code),
        "expected no {code}, got {diagnostics:#?}"
    );
}

#[test]
fn warns_about_a_loop_in_an_async_function_that_never_yields() {
    let source = r#"
        async function main(): Promise<void> {
            let total: i32 = 0;
            while (true) {
                total += 1;
            }
        }
    "#;
    let diagnostics = diagnostics(source);
    let warning = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3032")
        .unwrap_or_else(|| panic!("expected E3032, got {diagnostics:#?}"));
    assert_eq!(warning.severity, CheckSeverity::Warning);
    assert!(
        warning.help.iter().any(|help| help.contains("`await`")),
        "expected a help line naming the fix, got {:#?}",
        warning.help
    );
}

#[test]
fn accepts_a_loop_that_awaits_inside_its_body() {
    let source = r#"
        async function tick(): Promise<void> {}

        async function main(): Promise<void> {
            while (true) {
                await tick();
            }
        }
    "#;
    assert_no_diagnostic(source, "E3032");
}

#[test]
fn accepts_a_loop_that_can_break_out_of_itself() {
    let source = r#"
        async function main(): Promise<void> {
            let total: i32 = 0;
            while (true) {
                total += 1;
                if (total > 3) { break; }
            }
        }
    "#;
    assert_no_diagnostic(source, "E3032");
}

#[test]
fn accepts_a_do_while_that_returns_from_its_body() {
    let source = r#"
        async function main(): Promise<void> {
            let total: i32 = 0;
            do {
                total += 1;
                if (total > 3) { return; }
            } while (true);
        }
    "#;
    assert_no_diagnostic(source, "E3032");
}

/// The lint is about starving the executor, which a synchronous function
/// cannot do: it never shared a worker thread with anything.
#[test]
fn leaves_a_never_ending_loop_in_a_synchronous_function_alone() {
    let source = r#"
        function main(): void {
            let total: i32 = 0;
            while (true) {
                total += 1;
            }
        }
    "#;
    assert_no_diagnostic(source, "E3032");
}

/// A loop with a real condition usually ends, and a lint that fires on
/// ordinary counting loops is one people turn off.
#[test]
fn leaves_a_loop_with_a_real_condition_alone() {
    let source = r#"
        async function main(): Promise<void> {
            let total: i32 = 0;
            while (total < 10) {
                total += 1;
            }
        }
    "#;
    assert_no_diagnostic(source, "E3032");
}

/// A closure that escapes gets a copy of what it captured, so a write inside it
/// is discarded. The diagnostic has to land on that write, not on the closure,
/// and not on some later mention of the same name.
#[test]
fn e0436_anchors_on_the_discarded_write() {
    let source = r#"function make(): () => i32 {
    let counter = 0;
    const f = (): i32 => {
        counter = counter + 1;
        return counter;
    };
    return f;
}
"#;
    // `from_source` rather than the shared `diagnostics` helper: only that path
    // keeps byte offsets, and this test is about the range the editor receives.
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0436")
        .unwrap_or_else(|| panic!("expected E0436, got {diagnostics:#?}"));
    let span = diagnostic
        .span
        .expect("E0436 must publish a span for the LSP");
    assert_eq!(
        &source[span.start..span.end],
        "counter = counter + 1;",
        "the caret belongs on the write, not on a later `counter`"
    );
    assert_eq!(diagnostic.subject.as_deref(), Some("counter"));
    assert_eq!(diagnostic.help.len(), 2);
    assert!(diagnostic.help[1].contains("Mutex"));
}

/// A closure that never leaves its function points at the real slot, so the
/// same write is meaningful and must not be reported.
#[test]
fn e0436_leaves_a_confined_closure_alone() {
    let source = r#"
        function main(): void {
            let counter = 0;
            const bump = (): i32 => {
                counter = counter + 1;
                return counter;
            };
            console.log(bump());
        }
    "#;
    let diagnostics = diagnostics(source);
    assert!(
        !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0436"),
        "confined closure reported: {diagnostics:#?}"
    );
}

/// Reading a capture from an escaping closure is well defined, it is the value
/// at the moment the closure was built, so only writes are reported.
#[test]
fn e0436_does_not_fire_on_a_read_only_capture() {
    let source = r#"
        function make(): () => i32 {
            let n = 5;
            const f = (): i32 => n;
            return f;
        }
    "#;
    let diagnostics = diagnostics(source);
    assert!(
        !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0436"),
        "read-only capture reported: {diagnostics:#?}"
    );
}

/// A name the closure declares for itself is not a capture, and writing it is
/// purely local.
#[test]
fn e0436_ignores_a_local_of_the_closure() {
    let source = r#"
        function make(): () => i32 {
            const f = (): i32 => {
                let local = 0;
                local = local + 1;
                return local;
            };
            return f;
        }
    "#;
    let diagnostics = diagnostics(source);
    assert!(
        !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0436"),
        "closure local reported: {diagnostics:#?}"
    );
}

#[test]
fn infers_a_for_counter_from_the_loop_bound() {
    let source = r#"
        const nums = [10, 20, 30];
        const text = "tyrus";
        const limit: usize = 2;
        for (let i = 0; i < nums.length; i++) {
            print(nums[i]);
        }
        for (let i = 0; i < text.length; i++) {
            print(i);
        }
        for (let i = 0; i < nums.length - 1; i++) {
            print(nums[i]);
        }
        for (let i = 0; i < limit; i++) {
            print(i);
        }
        for (let i = 0; nums.length > i; i++) {
            print(i);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn keeps_inferring_i32_for_a_counter_with_a_signed_bound() {
    // The counter is not always an index. One bounded by an `i32` keeps the
    // type it has always had, so a negative intermediate value and a call
    // expecting `i32` both stay valid.
    let source = r#"
        const takes = (n: i32): void => { print(n); };
        const limit: i32 = 3;
        for (let i = 0; i < 3; i++) {
            const below: i32 = i - 5;
            takes(i);
            print(below);
        }
        for (let i = 0; i < limit; i++) {
            takes(i);
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn leaves_an_annotated_for_counter_alone() {
    // An explicit annotation still wins over the bound, so `i` is the `i32`
    // it was declared as and the comparison against `usize` is still an error.
    assert_error(
        r#"
        const nums = [10, 20, 30];
        for (let i: i32 = 0; i < nums.length; i++) {
            print(i);
        }
        "#,
        "E0369",
    );
}

#[test]
fn does_not_infer_a_for_counter_from_an_unrecognised_bound() {
    // Nothing is guessed from a bound whose type is not readable from the
    // symbol table: the counter stays `i32` and the mismatch is still reported.
    assert_error(
        r#"
        const size = (): usize => { return 3; };
        const nums = [10, 20, 30];
        for (let i = 0; i < size(); i++) {
            print(nums[i]);
        }
        "#,
        "E0369",
    );
}

/// `Readonly<T>` refuses a mutation two levels down, not just at the surface.
///
/// It used to set only each field's flag, so this exact program compiled and
/// mutated a value the type promised was frozen, with no diagnostic at all.
/// The plan for the utility type says in three places that it is recursive, and
/// warns that TypeScript's is shallow; the implementation was TypeScript's.
#[test]
fn rejects_nested_mutation_through_the_readonly_utility_type() {
    let source = r#"
        interface Inner {
            port: i32;
        }

        interface Cfg {
            inner: Inner;
        }

        type Frozen = Readonly<Cfg>;

        let config: Frozen = { inner: { port: 1 } };
        config.inner.port = 2;
    "#;
    assert_error(source, "E2541");
}

/// The surface level keeps its own diagnostic: assigning directly to a field of
/// a `Readonly<T>` is a readonly *property*, which is a different rule from
/// reaching through a readonly *value*, and the two codes must not collapse.
#[test]
fn rejects_surface_mutation_through_the_readonly_utility_type() {
    let source = r#"
        interface Cfg {
            host: string;
        }

        type Frozen = Readonly<Cfg>;

        let config: Frozen = { host: "localhost" };
        config.host = "127.0.0.1";
    "#;
    assert_error(source, "E2542");
}

/// An array field of a `Readonly<T>` becomes a readonly array, so the mutating
/// methods are refused as well. Without the recursive wrap this pushed happily
/// into a value the type had frozen.
#[test]
fn rejects_mutating_an_array_field_of_the_readonly_utility_type() {
    let source = r#"
        interface Cfg {
            tags: string[];
        }

        type Frozen = Readonly<Cfg>;

        let config: Frozen = { tags: ["a"] };
        config.tags.push("b");
    "#;
    assert_error(source, "E2540");
}

#[test]
fn accepts_reading_through_a_readonly_const_binding() {
    let source = r#"
        readonly const DAYS: i32[] = [1, 2, 3];
        const first: i32 = DAYS[0];
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_a_mutating_method_on_a_readonly_const_binding() {
    let source = r#"
        readonly const DAYS: i32[] = [1, 2, 3];
        DAYS.push(4);
    "#;
    assert_error(source, "E2540");
}

#[test]
fn rejects_assigning_a_readonly_const_binding_to_a_mutable_array() {
    let source = r#"
        readonly const DAYS: i32[] = [1, 2, 3];
        let days: i32[] = DAYS;
    "#;
    assert_error(source, "E0308");
}

#[test]
fn rejects_nested_mutation_through_a_readonly_const_binding() {
    // The point of the keyword: `const` alone stops rebinding and the surface
    // write, but the depth comes from the `readonly` type it declares.
    let source = r#"
        interface Inner { port: i32; }
        interface Cfg { inner: Inner; }

        readonly const CONFIG: Cfg = { inner: { port: 1 } };
        CONFIG.inner.port = 2;
    "#;
    assert_error(source, "E2541");
}

/// A literal union used to be a type you could hold but not use. Each of these
/// was a separate refusal; they are one test because they are one story, and
/// because a regression in any of them puts the type back where it was.
#[test]
fn a_literal_union_accepts_the_operations_its_variants_do() {
    for source in [
        // Comparing the union with one of its own literals.
        r#"
type Status = "active" | "inactive";
function ask(status: Status): boolean {
    return status === "active";
}
"#,
        // An exhaustive `match` needs no `_` to satisfy the return analysis.
        r#"
type Status = "active" | "inactive";
function code(status: Status): i32 {
    match (status) {
        "active" => {
            return 1;
        }
        "inactive" => {
            return 2;
        }
    }
}
"#,
        // A ternary over two variants is the union, not `string`.
        r#"
type Status = "active" | "inactive";
function choose(flag: boolean): Status {
    const chosen: Status = flag ? "active" : "inactive";
    return chosen;
}
"#,
        // An array literal of variants is an array of the union.
        r#"
type Status = "active" | "inactive";
function table(): Status[] {
    const rows: Status[] = ["active", "inactive"];
    return rows;
}
"#,
        // Every variant is a `string`, so the union has what a `string` has.
        r#"
type Status = "active" | "inactive";
function width(status: Status): usize {
    return status.length;
}
"#,
    ] {
        assert_eq!(
            spanned_diagnostics(source),
            Vec::<CheckDiagnostic>::new(),
            "expected no diagnostics for:{source}"
        );
    }
}

/// The permissiveness is bounded: a literal that is not a variant is still
/// rejected, and a `match` that misses one still is too.
#[test]
fn a_literal_union_still_rejects_what_is_not_a_variant() {
    assert_error(
        r#"
type Status = "active" | "inactive";
function choose(flag: boolean): Status {
    const chosen: Status = flag ? "active" : "bogus";
    return chosen;
}
"#,
        "E0308",
    );
    assert_error(
        r#"
type Status = "active" | "inactive";
function table(): Status[] {
    const rows: Status[] = ["active", "bogus"];
    return rows;
}
"#,
        "E0308",
    );
    assert_error(
        r#"
type Status = "active" | "inactive" | "pending";
function code(status: Status): i32 {
    match (status) {
        "active" => {
            return 1;
        }
        "inactive" => {
            return 2;
        }
    }
}
"#,
        "E0004",
    );
}

/// A literal key on a struct names a field; a dynamic key on one still cannot,
/// because a struct has no run-time lookup to fall back on.
#[test]
fn a_literal_key_on_a_struct_is_a_field_access() {
    assert_eq!(
        diagnostics(
            r#"
interface Person { name: string; age: i32; }
function greet(person: Person): string {
    return person["name"];
}
"#
        ),
        Vec::<CheckDiagnostic>::new()
    );
    // A key the compiler cannot read is not a field name.
    assert_error(
        r#"
interface Person { name: string; }
function greet(person: Person, key: string): string {
    return person[key];
}
"#,
        "E0608",
    );
    // A literal that names nothing is reported by name.
    assert_error(
        r#"
interface Person { name: string; }
function greet(person: Person): string {
    return person["nope"];
}
"#,
        "E0609",
    );
    // Writing through a `const` binding stays refused, literal key or not.
    assert_error(
        r#"
interface Person { age: i32; }
function birthday(): void {
    const person: Person = { age: 1 };
    person["age"] = 2;
}
"#,
        "E0384",
    );
}

// Array repeat: [value; count]

#[test]
fn accepts_array_repeat_with_literal_count() {
    let source = r#"
        const main = (): void => {
            const zeros: i32[] = [0; 5];
            console.log(zeros.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_array_repeat_with_expression_value() {
    let source = r#"
        const main = (): void => {
            const xs: i32[] = [1 + 2; 3];
            console.log(xs[0]);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_array_repeat_with_negative_literal_count() {
    assert_error(
        r#"
            const main = (): void => {
                const xs: i32[] = [0; -1];
            };
        "#,
        "E0308",
    );
}

#[test]
fn rejects_array_repeat_with_zero_or_excessive_count() {
    for count in ["0", "65537"] {
        assert_error(
            &format!("const main = (): void => {{ const xs: i32[] = [0; {count}]; }};"),
            "E0308",
        );
    }
}

#[test]
fn accepts_array_repeat_with_constant_count_expression() {
    let source = r#"
        const main = (): void => {
            const xs: i32[] = [0; 1 + 2];
            console.log(xs.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_array_repeat_with_non_integer_count() {
    assert_error(
        r#"
            const main = (): void => {
                const xs: i32[] = [0; 3.14];
            };
        "#,
        "E0308",
    );
}

#[test]
fn rejects_array_repeat_with_variable_count() {
    assert_error(
        r#"
            const main = (): void => {
                const n: i32 = 5;
                const xs: i32[] = [0; n];
            };
        "#,
        "E0308",
    );
}

#[test]
fn rejects_array_repeat_with_string_value_and_int_array_type() {
    assert_error(
        r#"
            const main = (): void => {
                const xs: i32[] = ["hello"; 3];
            };
        "#,
        "E0308",
    );
}

// Array repeat + comptime integration

#[test]
fn accepts_comptime_array_repeat_with_literal() {
    let source = r#"
        const TABLE = comptime([0; 10]);
        const main = (): void => {
            console.log(TABLE.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_comptime_array_repeat_with_expression() {
    let source = r#"
        const TABLE = comptime([1 + 2; 5]);
        const main = (): void => {
            console.log(TABLE[0]);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_comptime_array_repeat_nested() {
    let source = r#"
        const MATRIX: i32[][] = comptime([[0; 3]; 3]);
        const main = (): void => {
            console.log(MATRIX.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

// Array.withCapacity integration

#[test]
fn accepts_array_with_capacity_with_annotation() {
    let source = r#"
        const main = (): void => {
            const xs: i32[] = Array.withCapacity(10);
            console.log(xs.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn accepts_array_with_capacity_with_string_element() {
    let source = r#"
        const main = (): void => {
            const xs: string[] = Array.withCapacity(5);
            console.log(xs.length);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_array_with_capacity_with_non_usize_arg() {
    assert_error(
        r#"
            const main = (): void => {
                const xs: i32[] = Array.withCapacity("ten");
            };
        "#,
        "E0308",
    );
}

#[test]
fn rejects_array_with_capacity_with_wrong_arg_count() {
    assert_error(
        r#"
            const main = (): void => {
                const xs: i32[] = Array.withCapacity();
            };
        "#,
        "E0061",
    );
}

#[test]
fn rejects_a_constant_index_after_an_unconditional_array_reassignment() {
    let source = r#"
        const main = (): void => {
            const index = 1;
            let array = [1, 2, 3, 4, 5];
            if (index === 1) {
                array = [];
            }
            console.log(array[2]);
        };
    "#;
    let diagnostic = diagnostics(source)
        .into_iter()
        .find(|diagnostic| diagnostic.code == "E0606")
        .expect("the definitely empty array must reject index 2");
    assert_eq!(
        diagnostic.message,
        "array index 2 is out of bounds: the array is empty (length 0)"
    );
}

#[test]
fn does_not_use_a_shadowed_constant_to_prove_an_array_reassignment() {
    let source = r#"
        const index = 1;
        const read = (index: i32): i32 => {
            let array = [1, 2, 3];
            if (index === 1) {
                array = [];
            }
            return array[2];
        };
    "#;
    assert!(
        !diagnostics(source)
            .iter()
            .any(|diagnostic| diagnostic.code == "E0606"),
        "a parameter may differ from the outer constant"
    );
}

/// `exec(command, args?)` is documented with an optional argument list, and
/// the loader declares it as `Type::Optional`, but native arity comes from the
/// `native_optional_trailing_param_count` table, where `exec` was missing.
#[test]
fn exec_accepts_a_call_without_its_optional_argument_list() {
    let source = r#"
        const main = (): void => {
            const child: ChildProcess = __tyrus_process_exec("cat");
            console.log(child.pid);
        };
    "#;
    let arity: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0061")
        .collect();
    assert!(arity.is_empty(), "unexpected arity diagnostic: {arity:#?}");
}

/// A synchronous error carries its type and an inner `catch` that does not
/// name it passes it on, so an outer `catch` that names the effect handles a
/// call the inner one does not.
#[test]
fn an_outer_catch_that_names_the_effect_handles_a_synchronous_call() {
    let source = r#"
        interface ReadError { code: string; message: string; }
        interface WriteError { code: string; message: string; }

        function read(): i32 throws ReadError {
            return 1;
        }

        function write(): i32 throws WriteError {
            return 2;
        }

        const main = (): void => {
            try {
                try {
                    console.log(read());
                    console.log(write());
                } catch (error: ReadError) {
                    console.log(error.code);
                }
            } catch (error: WriteError) {
                console.log(error.code);
            }
        };
    "#;
    let unhandled: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E3011")
        .collect();
    assert!(
        unhandled.is_empty(),
        "the outer catch handles it: {unhandled:#?}"
    );
}

/// A rejected `await` is still bound by the innermost `catch`: the asynchronous
/// lowering does not pass a rejection on, and the help says so.
#[test]
fn an_awaited_rejection_reaches_the_outer_catch_that_names_it() {
    let source = r#"
        interface ReadError { code: string; message: string; }
        interface WriteError { code: string; message: string; }

        async function read(): Promise<i32> throws ReadError {
            return 1;
        }

        async function write(): Promise<i32> throws WriteError {
            return 2;
        }

        async function main(): Promise<void> {
            try {
                try {
                    console.log(await read());
                    console.log(await write());
                } catch (error: ReadError) {
                    console.log(error.code);
                }
            } catch (error: WriteError) {
                console.log(error.code);
            }
        }
    "#;
    // The inner `catch` does not name `WriteError`, so the rejection goes on
    // to the outer `try`, whose `catch` does.
    let unhandled: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E3011")
        .collect();
    assert!(unhandled.is_empty(), "unexpected E3011: {unhandled:#?}");
}

/// A closure body runs whenever the closure is called, possibly after the
/// `try` around its declaration has finished, so that `catch` does not cover
/// what the body throws.
#[test]
fn a_try_around_a_closure_declaration_does_not_handle_the_closure_body() {
    let source = r#"
        function risky(): i32 throws string {
            throw "boom";
        }

        const main = (): void => {
            try {
                const run = (): void => {
                    console.log(risky());
                };
                console.log("declared");
            } catch (error: string) {
                console.log(error);
            }
        };
    "#;
    assert_error(source, "E3011");
}

/// Both interfaces declare `code` and `message` with the same types, so a
/// union of them has those fields in common.
#[test]
fn a_union_of_interfaces_exposes_the_fields_they_share() {
    let source = r#"
        interface ReadError { code: string; message: string; }
        interface WriteError { code: string; message: string; }

        function describe(error: ReadError | WriteError): string {
            return error.code + error.message;
        }

        const main = (): void => {
            console.log("ok");
        };
    "#;
    let missing: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0609")
        .collect();
    assert!(missing.is_empty(), "unexpected E0609: {missing:#?}");
}

/// A thrown value carries its type, so an outer `catch` that accepts it handles
/// a `throw` the innermost `catch` does not.
#[test]
fn a_throw_an_outer_catch_accepts_is_handled_by_it() {
    let source = r#"
        interface ReadError { code: string; message: string; }
        interface WriteError { code: string; message: string; }

        const main = (): void => {
            try {
                try {
                    const failure: WriteError = { code: "ERR_WRITE", message: "cannot write" };
                    throw failure;
                } catch (error: ReadError) {
                    console.log(error.code);
                }
            } catch (error: WriteError) {
                console.log(error.code);
            }
        };
    "#;
    let mismatches: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| matches!(diagnostic.code, "E0308" | "E3011"))
        .collect();
    assert!(
        mismatches.is_empty(),
        "the outer catch accepts it: {mismatches:#?}"
    );
}

/// With no `catch` that accepts the value and no `throws` declaring it, the
/// `throw` is still compared with the innermost `catch`.
#[test]
fn a_throw_no_catch_accepts_is_refused() {
    let source = r#"
        interface ReadError { code: string; message: string; }
        interface WriteError { code: string; message: string; }

        const main = (): void => {
            try {
                const failure: WriteError = { code: "ERR_WRITE", message: "cannot write" };
                throw failure;
            } catch (error: ReadError) {
                console.log(error.code);
            }
        };
    "#;
    let mismatches: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0308")
        .collect();
    assert!(!mismatches.is_empty(), "expected the throw to be refused");
}

const WEBSOCKET_PRELUDE: &str = "interface WebSocket {}\ninterface WebSocketMessage { binary: boolean; text: string; bytes: u8[]; }\ninterface HttpError { code: string; message: string; }\n";

#[test]
fn a_websocket_route_handler_must_take_the_socket_and_return_a_void_promise() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}function wrong(value: i32): void {{}}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", {{ handler: wrong }});"
    );
    assert_error(&source, "E0308");
}

#[test]
fn a_websocket_route_without_a_handler_is_refused() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}const app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", {{ origins: [\"https://example.com\"] }});"
    );
    assert_error(&source, "E2741");
}

#[test]
fn a_websocket_route_option_it_does_not_know_is_refused() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}async function chat(socket: WebSocket): Promise<void> {{}}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", {{ handler: chat, body: 1 }});"
    );
    assert_error(&source, "E0609");
}

#[test]
fn a_websocket_route_is_refused_without_the_socket_type_in_scope() {
    let source = "async function chat(socket: i32): Promise<void> {}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", { handler: chat });";
    assert_error(source, "E0412");
}

#[test]
fn a_websocket_receive_that_can_fail_must_be_handled() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}async function chat(socket: WebSocket): Promise<void> {{\n    const message: WebSocketMessage? = await socket.receive();\n}}"
    );
    assert_error(&source, "E3011");
}

#[test]
fn a_websocket_method_that_does_not_exist_is_refused() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}async function chat(socket: WebSocket): Promise<void> {{\n    socket.broadcast(\"hello\");\n}}"
    );
    assert_error(&source, "E0599");
}

#[test]
fn a_well_formed_websocket_route_and_handler_are_accepted() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}async function chat(socket: WebSocket): Promise<void> throws HttpError {{\n    const message: WebSocketMessage? = await socket.receive();\n    const closeCode: i32? = socket.closeCode();\n    await socket.sendText(socket.protocol());\n    await socket.close();\n}}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", {{ handler: chat, origins: [\"https://example.com\"], subprotocols: [\"chat\"], maxMessageBytes: 65536 }});"
    );
    let found = diagnostics(&source);
    assert!(
        // `HttpRouter` itself is not declared by this harness, which the other
        // router tests here tolerate as well; everything about the socket must
        // be accepted.
        found.iter().all(|diagnostic| {
            (diagnostic.code == "E0412" && diagnostic.message.contains("HttpRouter"))
                || !matches!(
                    diagnostic.code.as_ref(),
                    "E0308" | "E0412" | "E0599" | "E0609" | "E2741" | "E3011"
                )
        }),
        "unexpected diagnostics: {found:#?}"
    );
}

#[test]
fn a_websocket_route_config_accepts_only_a_rate_limit() {
    let source = format!(
        "{WEBSOCKET_PRELUDE}async function chat(socket: WebSocket): Promise<void> {{}}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.ws(\"/chat\", {{ handler: chat, config: {{ bodyLimit: \"1mb\" }} }});"
    );
    let found = diagnostics(&source);
    assert!(
        found.iter().any(
            |diagnostic| diagnostic.code == "E0609" && diagnostic.message.contains("bodyLimit")
        ),
        "expected the unknown option to be refused: {found:#?}"
    );
}

#[test]
fn docs_options_are_checked_and_an_unknown_one_is_refused() {
    let accepted = "const app: HttpRouter = __tyrus_http_createRouter();\napp.docs({ path: \"/reference\", title: \"Users API\", version: \"2.0.0\", description: \"Users\" });\napp.docs();";
    let found = diagnostics(accepted);
    assert!(
        found
            .iter()
            .all(|diagnostic| !matches!(diagnostic.code.as_ref(), "E0308" | "E0609" | "E0061")),
        "unexpected diagnostics: {found:#?}"
    );
    assert_error(
        "const app: HttpRouter = __tyrus_http_createRouter();\napp.docs({ roles: [] });",
        "E0609",
    );
    assert_error(
        "const app: HttpRouter = __tyrus_http_createRouter();\napp.docs({ title: 1 });",
        "E0308",
    );
}

#[test]
fn docs_auth_is_a_literal_naming_its_schemes() {
    let accepted = "const app: HttpRouter = __tyrus_http_createRouter();\napp.docs({ auth: { bearer: true, bearerFormat: \"JWT\", apiKey: { name: \"x-api-key\", in: \"header\" }, oauth2: { authorizationUrl: \"https://auth.example.com/authorize\", tokenUrl: \"https://auth.example.com/token\", scopes: [\"read\"] } }, css: \".topbar { display: none; }\" });";
    let found = diagnostics(accepted);
    assert!(
        found
            .iter()
            .all(|diagnostic| !matches!(diagnostic.code.as_ref(), "E0308" | "E0609" | "E2741")),
        "unexpected diagnostics: {found:#?}"
    );
    let router = "const app: HttpRouter = __tyrus_http_createRouter();\n";
    assert_error(
        &format!("{router}app.docs({{ auth: {{ bearer: true, basic: true }} }});"),
        "E0609",
    );
    assert_error(
        &format!(
            "{router}app.docs({{ auth: {{ bearerFormat: \"JWT\", apiKey: {{ name: \"k\", in: \"header\" }} }} }});"
        ),
        "E0308",
    );
    assert_error(
        &format!("{router}app.docs({{ auth: {{ apiKey: {{ name: \"k\", in: \"body\" }} }} }});"),
        "E0308",
    );
    assert_error(
        &format!(
            "{router}app.docs({{ auth: {{ oauth2: {{ authorizationUrl: \"https://a\" }} }} }});"
        ),
        "E2741",
    );
    assert_error(&format!("{router}app.docs({{ auth: {{}} }});"), "E0308");
    assert_error(&format!("{router}app.docs({{ css: 1 }});"), "E0308");
}

#[test]
fn a_catch_without_an_annotation_handles_an_error_and_reads_its_code() {
    let source = r#"
        function risky(): void throws Error {
            const failure: Error = { message: "boom", code: "ERR_BOOM" };
            throw failure;
        }
        function run(): string {
            try {
                risky();
            } catch (error) {
                return error.code + ": " + error.message;
            }
            return "";
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn a_catch_without_an_annotation_does_not_handle_a_thrown_string() {
    // `catch (error)` binds `Error`; a `string` needs `catch (error: string)`.
    let source = r#"
        function risky(): void throws string {
            throw "boom";
        }
        function run(): void {
            try {
                risky();
            } catch (error) {
                console.log(error.message);
            }
        }
    "#;
    assert_error(source, "E3011");
}

#[test]
fn an_async_return_literal_missing_a_field_names_the_field() {
    // The same `E2741` a synchronous `return` reports, instead of a bare
    // mismatch that does not say which field is absent.
    assert_error(
        "async function reason(): Promise<Error> { return { message: \"async failure\" }; }",
        "E2741",
    );
}

#[test]
fn a_catch_without_an_annotation_handles_a_native_module_error() {
    // A native module error is an `Error`, so `catch (error)` handles the
    // effect and reads its `code`.
    let source = r#"
        interface FsError { code: string; message: string; }
        function readFileSync(path: string): string throws FsError {
            return path;
        }
        function run(): string {
            try {
                return readFileSync("config.json");
            } catch (error) {
                return error.code;
            }
        }
    "#;
    let unhandled: Vec<_> = diagnostics(source)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E3011")
        .collect();
    assert!(unhandled.is_empty(), "{unhandled:#?}");
}

#[test]
fn an_interface_that_extends_error_is_handled_by_a_catch_without_an_annotation() {
    let source = r#"
        interface WriteError extends Error { path: string; }
        function write(): void throws WriteError {
            const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
            throw failure;
        }
        function run(): string {
            try {
                write();
            } catch (error) {
                return error.code;
            }
            return "";
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn is_narrows_a_caught_error_to_its_subtype() {
    let source = r#"
        interface WriteError extends Error { path: string; }
        function write(): void throws WriteError {
            const failure: WriteError = { message: "disk is full", code: "ERR_WRITE", path: "a.txt" };
            throw failure;
        }
        function run(): string {
            try {
                write();
            } catch (error) {
                if (error is WriteError) {
                    return error.path;
                }
                return error.code;
            }
            return "";
        }
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn is_refuses_a_type_an_error_can_never_be() {
    let source = r#"
        interface Point { x: i32; y: i32; }
        function run(): boolean {
            try {
                return false;
            } catch (error) {
                return error is Point;
            }
        }
    "#;
    assert_error(source, "E0308");
}

#[test]
fn is_on_an_error_that_did_not_come_from_a_catch_is_refused() {
    let source = r#"
        interface WriteError extends Error { path: string; }
        function describe(error: Error): boolean {
            return error is WriteError;
        }
    "#;
    assert_error(source, "E3297");
}

#[test]
fn a_throwing_function_is_refused_where_the_function_type_does_not_declare_it() {
    let source = r#"
        function failText(): void throws string {
            throw "boom";
        }
        const run = (action: () => void): void => {
            action();
        };
        const main = (): void => {
            run(failText);
        };
    "#;
    assert_error(source, "E3298");
}

#[test]
fn a_function_type_that_declares_throws_requires_handling_its_call() {
    let handled = r#"
        function failText(): void throws string {
            throw "boom";
        }
        const run = (action: () => void throws string): void => {
            try {
                action();
            } catch (error: string) {
                console.log(error);
            }
        };
        const main = (): void => {
            run(failText);
        };
    "#;
    assert_eq!(diagnostics(handled), Vec::<CheckDiagnostic>::new());
    let unhandled = r#"
        const run = (action: () => void throws string): void => {
            action();
        };
    "#;
    assert_error(unhandled, "E3011");
}
