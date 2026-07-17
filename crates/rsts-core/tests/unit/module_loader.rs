use super::*;
use crate::ast::ExprKind;
use crate::ast::StmtKind;

#[test]
fn resolves_local_and_native_named_imports() {
    let root = std::env::temp_dir().join(format!("rsts-modules-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("math.rsts"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { add as sum } from "./math";
            import { readFileSync } from "rsts:fs";
            const result: i32 = sum(20, 22);
            const text: string = readFileSync("message.txt", "utf8");
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    assert!(program.imports.is_empty());
    assert!(program.exports.is_empty());
    assert!(matches!(
        &program.items[0],
        Item::FnDecl { name, .. } if name.starts_with("__rsts_module_") && name.ends_with("_add")
    ));
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl { value, .. },
        ..
    }) = &program.items[1]
    else {
        panic!("expected imported function call");
    };
    assert!(matches!(
        value,
        Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }) if callee.starts_with("__rsts_module_") && callee.ends_with("_add")
    ));
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl { value, .. },
        ..
    }) = &program.items[2]
    else {
        panic!("expected native function call");
    };
    assert!(matches!(
        value,
        Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }) if callee == "__rsts_fs_readFileSync"
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn exposes_tasks_sleep_as_a_native_promise_function() {
    let (ty, fields, alias) = native_export_info("rsts:tasks", "sleep").unwrap();
    assert_eq!(ty, crate::tasks::sleep_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_cancel_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("rsts:tasks", "cancel").unwrap();
    assert_eq!(ty, crate::tasks::cancel_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_only_the_final_crypto_surface() {
    for export in [
        "timingSafeEqual",
        "encodeUtf8",
        "decodeUtf8",
        "digest",
        "hmac",
        "cipher",
        "rand",
        "argon2",
        "jwt",
    ] {
        assert!(
            native_export_info("rsts:crypto", export).is_some(),
            "missing crypto export `{export}`"
        );
    }
    assert!(native_export_info("rsts:crypto", "sha256").is_none());
    let (_, cipher_fields, _) = native_export_info("rsts:crypto", "cipher").unwrap();
    let cipher_fields = cipher_fields.unwrap();
    assert!(cipher_fields.iter().any(|field| field.name == "aes"));
    let aes = crate::crypto::cipher_aes_namespace_fields();
    for method in [
        "encrypt",
        "encryptWithAad",
        "decryptText",
        "decryptBytes",
        "decryptTextWithAad",
        "decryptBytesWithAad",
    ] {
        assert!(
            aes.iter().any(|field| field.name == method),
            "missing AES method `{method}`"
        );
    }
    let jwt = crate::crypto::jwt_namespace_fields();
    assert!(jwt.iter().any(|field| field.name == "decodeUnverified"));
    assert!(jwt.iter().any(|field| field.name == "fetchJwks"));
    assert!(jwt.iter().any(|field| field.name == "verifyWithJwks"));
    assert!(!jwt.iter().any(|field| field.name == "decode"));
    for method in ["sign", "verify", "verifyWithJwks"] {
        let field = jwt.iter().find(|field| field.name == method).unwrap();
        let Type::GenericFunction { params, .. } = &field.ty else {
            panic!("jwt.{method} must be a generic function");
        };
        assert_eq!(params.len(), 3);
        assert!(matches!(params[2], Type::Optional(_)));
    }
    let fetch_jwks = jwt.iter().find(|field| field.name == "fetchJwks").unwrap();
    let Type::Function { params, .. } = &fetch_jwks.ty else {
        panic!("jwt.fetchJwks must be a function");
    };
    assert_eq!(params.len(), 2);
    assert!(matches!(params[1], Type::Optional(_)));
    let argon2 = crate::crypto::argon2_namespace_fields();
    let hash = argon2.iter().find(|field| field.name == "hash").unwrap();
    let Type::Function { params, .. } = &hash.ty else {
        panic!("argon2.hash must be a function");
    };
    assert_eq!(
        &params[0],
        &Type::Union(vec![Type::Str, Type::Array(Box::new(Type::U8))])
    );
    assert_eq!(params.len(), 2);
    assert!(matches!(params[1], Type::Optional(_)));
    for removed in ["hashWithPepper", "verifyWithPepper"] {
        assert!(!argon2.iter().any(|field| field.name == removed));
    }
    let needs_rehash = argon2
        .iter()
        .find(|field| field.name == "needsRehash")
        .unwrap();
    let Type::Function { params, ret } = &needs_rehash.ty else {
        panic!("argon2.needsRehash must be a function");
    };
    assert_eq!(params, &[Type::Str]);
    assert_eq!(ret.as_ref(), &Type::Bool);
    let sign = jwt.iter().find(|field| field.name == "sign").unwrap();
    let Type::GenericFunction {
        type_params,
        params,
        ret,
    } = &sign.ty
    else {
        panic!("jwt.sign must be generic over its claims object");
    };
    assert_eq!(type_params.len(), 1);
    assert_eq!(params[0], Type::Generic("T".to_string()));
    assert_eq!(ret.as_ref(), &Type::Str);
    let verify = jwt.iter().find(|field| field.name == "verify").unwrap();
    assert!(matches!(
        &verify.ty,
        Type::GenericFunction { ret, .. } if ret.as_ref() == &Type::Generic("T".to_string())
    ));
}

#[test]
fn resolves_crypto_aliases_and_requires_catchable_failures_to_be_handled() {
    let root = std::env::temp_dir().join(format!("rsts-crypto-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { jwt as tokens } from "rsts:crypto";
            interface Claims { sub: string; }
            const key: string = "0123456789abcdef0123456789abcdef";
            const claims: Claims = { sub: "user-42" };
            const token: string = tokens.sign(claims, key);
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.rsts"), None).unwrap_err();
    assert!(
        error.contains("unhandled-throw"),
        "unexpected diagnostics: {error}"
    );
    fs::write(
        root.join("main.rsts"),
        r#"
            import { sha256 } from "rsts:crypto";
            console.log(sha256);
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.rsts"), None).unwrap_err();
    assert!(
        error.contains("sha256") && error.contains("export"),
        "unexpected diagnostics: {error}"
    );
    fs::write(
        root.join("main.rsts"),
        r#"
            import { jwt as tokens } from "rsts:crypto";
            interface Claims { sub: string; }
            const key: string = "0123456789abcdef0123456789abcdef";
            try {
                const claims: Claims = { sub: "user-42" };
                const token: string = tokens.sign(claims, key);
                console.log(token);
            } catch (error: Error) {
                console.error(error.message);
            }
        "#,
    )
    .unwrap();
    load_program(&root.join("main.rsts"), None).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn jwt_requires_typed_json_safe_claim_objects() {
    let root = std::env::temp_dir().join(format!("rsts-jwt-claims-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { jwt } from "rsts:crypto";
            const key: string = "0123456789abcdef0123456789abcdef";
            try {
                const token: string = jwt.sign("{}", key);
                console.log(token);
            } catch (error: Error) {
                console.error(error.message);
            }
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.rsts"), None).unwrap_err();
    assert!(
        error.contains("crypto-jwt-claims-not-object"),
        "unexpected diagnostics: {error}"
    );
    fs::write(
        root.join("main.rsts"),
        r#"
            import { jwt } from "rsts:crypto";
            interface Claims { tags: string[]; }
            const key: string = "0123456789abcdef0123456789abcdef";
            const claims: Claims = { tags: ["admin"] };
            try {
                const token: string = jwt.sign(claims, key);
                console.log(token);
            } catch (error: Error) {
                console.error(error.message);
            }
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.rsts"), None).unwrap_err();
    assert!(
        error.contains("crypto-jwt-claim-field-unsupported"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_native_http_router_import() {
    let root = std::env::temp_dir().join(format!("rsts-http-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { createRouter, HttpReply, HttpStatus } from "rsts:http";
            interface HealthRequest {}
            interface HealthResponse {
                status: string;
            }
            const handler = (request: HealthRequest, reply: HttpReply<HealthResponse>): void => {
                reply.status(HttpStatus.Ok).send({ status: "ok" });
            };
            const app: HttpRouter = createRouter();
            app.get("/health", { response: { 200: HealthResponse }, handler: handler });
            app.listen(3000);
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    assert!(program.items.iter().any(|item| matches!(
        item,
        Item::Stmt(Stmt { kind: StmtKind::VarDecl {
            value: Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }),
            ..
        }, .. }) if callee == "__rsts_http_createRouter"
    )));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_native_http_status_import() {
    let root = std::env::temp_dir().join(format!(
        "rsts-http-status-module-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { HttpStatus as Status } from "rsts:http";
            const code: Status = Status.Created;
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    assert!(program.items.iter().any(|item| matches!(
        item,
        Item::EnumDecl { name, .. } if name == "HttpStatus"
    )));
    let Item::Stmt(Stmt {
        kind:
            StmtKind::VarDecl {
                ty,
                value: Some(value),
                ..
            },
        ..
    }) = program
        .items
        .iter()
        .find(|item| {
            matches!(
                item,
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl { .. },
                    ..
                })
            )
        })
        .expect("expected status binding")
    else {
        panic!("expected status binding");
    };
    assert_eq!(ty, &Type::Named("HttpStatus".to_string()));
    assert!(matches!(
        value,
        Expr { kind: ExprKind::FieldAccess { object, field }, .. }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "HttpStatus")
                && field == "Created"
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn renames_imported_interface_declarations_with_their_references() {
    let root = std::env::temp_dir().join(format!(
        "rsts-module-interface-rename-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("model.rsts"),
        r#"
            export interface User {
                id: string;
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("repository.rsts"),
        r#"
            import { User } from "./model";
            export function findUser(): User {
                return { id: "user-1" };
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { findUser } from "./repository";
            import { User } from "./model";
            const user: User = findUser();
            console.log(user.id);
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    let renamed_user = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::InterfaceDecl { name, .. }
                if name.starts_with("__rsts_module_") && name.ends_with("_User") =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .expect("expected renamed imported interface");
    assert!(program.items.iter().any(|item| matches!(
        item,
        Item::FnDecl { ret_type, .. } if ret_type == &Type::Named(renamed_user.clone())
    )));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn renames_generic_call_types_inside_imported_module_expressions() {
    let root = std::env::temp_dir().join(format!(
        "rsts-module-generic-expression-rename-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("tokens.rsts"),
        r#"
            import { jwt } from "rsts:crypto";

            interface Claims {
                sub: string;
                exp: i64;
            }

            export function createToken(): string throws Error {
                return jwt.sign<Claims>(
                    { sub: "user-1", exp: 4102444800 },
                    "0123456789abcdef0123456789abcdef",
                );
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { createToken } from "./tokens";

            function main(): void {
                try {
                    const token: string = createToken();
                    console.log(token);
                } catch (error: Error) {
                    console.error(error.message);
                }
            }
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    let renamed_claims = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::InterfaceDecl { name, .. }
                if name.starts_with("__rsts_module_") && name.ends_with("_Claims") =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .expect("expected renamed imported claims interface");
    let type_args = program
        .items
        .iter()
        .find_map(|item| {
            let Item::FnDecl { name, body, .. } = item else {
                return None;
            };
            if !name.ends_with("_createToken") {
                return None;
            }
            body.iter().find_map(|statement| {
                let StmtKind::Return(Some(expression)) = statement.kind() else {
                    return None;
                };
                let ExprKind::MethodCall { type_args, .. } = expression.kind() else {
                    return None;
                };
                Some(type_args.clone())
            })
        })
        .expect("expected imported generic JWT method call");
    assert_eq!(type_args, vec![Type::Named(renamed_claims)]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_circular_imports() {
    let root = std::env::temp_dir().join(format!("rsts-module-cycle-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.rsts"),
        "import { b } from \"./b\"; export const a: i32 = b;",
    )
    .unwrap();
    fs::write(
        root.join("b.rsts"),
        "import { a } from \"./a\"; export const b: i32 = a;",
    )
    .unwrap();

    let error = load_program(&root.join("a.rsts"), None).unwrap_err();
    assert!(error.contains("circular module import"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_invalid_arguments_across_modules_with_source_location() {
    let root = std::env::temp_dir().join(format!("rsts-module-types-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("math.rsts"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.rsts"),
        "import { add } from \"./math\";\nadd(\"wrong\", 2);",
    )
    .unwrap();

    let error = load_program(&root.join("main.rsts"), None).unwrap_err();
    assert!(error.contains("error[E0308]"));
    assert!(error.contains("main.rsts:2:1"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_imported_throws_to_be_handled() {
    let root = std::env::temp_dir().join(format!("rsts-module-throws-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("validation.rsts"),
        "export const accept = (@min(18) age: i32): void => {};",
    )
    .unwrap();
    fs::write(root.join("main.rsts"), "import { accept } from \"./validation\";\nconst readAge = (): i32 => 16;\nconst main = (): void => { accept(readAge()); };").unwrap();
    let error = load_program(&root.join("main.rsts"), None)
        .expect_err("imported ValidationError must be handled");
    assert!(error.contains("unhandled-throw"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn import_escaping_the_project_root_is_rejected() {
    let base = std::env::temp_dir().join(format!("rsts-traversal-{}", std::process::id()));
    let proj = base.join("proj");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&proj).unwrap();
    // `proj` is the project root.
    fs::write(proj.join("rsts.json"), "{}").unwrap();
    // A module sitting OUTSIDE the project.
    fs::write(base.join("secret.rsts"), "export const secret: i32 = 1;").unwrap();
    // The entry tries to reach it with `../`.
    fs::write(
        proj.join("main.rsts"),
        "import { secret } from \"../secret\";\nconst x: i32 = secret;\n",
    )
    .unwrap();

    let error = load_program(&proj.join("main.rsts"), None)
        .expect_err("an import escaping the project root must be rejected");
    assert!(error.contains("outside the project root"), "got: {error}");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn renames_return_type_of_a_nested_arrow_in_an_imported_module() {
    // A nested arrow's return type used to be skipped by the module renamer, so
    // an interface returned by an arrow inside an exported function kept its
    // original name and later crashed codegen with "unknown interface".
    let root = std::env::temp_dir().join(format!(
        "rsts-module-nested-arrow-rename-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("model.rsts"),
        r#"
            export interface Account {
                id: i32;
            }
            export const run = (): void => {
                const make = (): Account => {
                    return { id: 1 };
                };
                console.log(make().id);
            };
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.rsts"),
        r#"
            import { run } from "./model";
            const main = (): void => {
                run();
            };
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.rsts"), None).unwrap();
    // The nested arrow lives in the body of the renamed `run` function; its
    // return type must be the renamed interface, never the bare `Account`.
    let mut nested_ret_types = Vec::new();
    for item in &program.items {
        if let Item::FnDecl { body, .. } = item {
            collect_nested_arrow_return_types(body, &mut nested_ret_types);
        }
    }
    assert!(
        !nested_ret_types.is_empty(),
        "expected to find a nested arrow with a return type"
    );
    assert!(
        nested_ret_types
            .iter()
            .all(|ty| !matches!(ty, Type::Named(name) if name == "Account")),
        "a nested arrow kept the unrenamed interface `Account`: {nested_ret_types:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

fn collect_nested_arrow_return_types(body: &[Stmt], out: &mut Vec<Type>) {
    for statement in body {
        if let Stmt {
            kind:
                StmtKind::VarDecl {
                    value:
                        Some(Expr {
                            kind: ExprKind::ArrowFn { ret_type, .. },
                            ..
                        }),
                    ..
                },
            ..
        } = statement
        {
            out.push(ret_type.clone());
        }
    }
}
