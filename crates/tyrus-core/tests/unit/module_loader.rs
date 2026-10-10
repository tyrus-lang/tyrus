use super::*;
use crate::ast::ExprKind;
use crate::ast::StmtKind;
use crate::module_loader::render_parse_error;
use crate::parser::ParseError;
use crate::type_checker::{ImportedProgramSymbols, TypeChecker};
use std::path::Path;

fn stream_check_diagnostics(source: &str) -> Vec<crate::type_checker::CheckDiagnostic> {
    let tokens = crate::lexer::lex(source).unwrap();
    let program = crate::parser::Parser::new(tokens).parse_program().unwrap();
    let mut types = crate::collections::HashMap::default();
    let mut interfaces = crate::collections::HashMap::default();
    for name in [
        "ReadableStream",
        "WritableStream",
        "DuplexStream",
        "TransformStream",
        "StreamError",
    ] {
        if let Some((ty, fields, _)) = native_export_info("tyrus:stream", name) {
            types.insert(name.to_string(), ty);
            if let Some(fields) = fields {
                interfaces.insert(name.to_string(), fields);
            }
        }
    }
    let behaviors = crate::collections::HashMap::default();
    let type_aliases = crate::collections::HashMap::default();
    let enums = crate::collections::HashMap::default();
    let throws = crate::collections::HashMap::default();
    let db_models = crate::collections::HashMap::default();
    let reachable_interfaces = crate::collections::HashMap::default();
    TypeChecker::new()
        .analyze_program_with_imports(
            &program,
            ImportedProgramSymbols {
                types: &types,
                interfaces: &interfaces,
                behaviors: &behaviors,
                type_aliases: &type_aliases,
                enums: &enums,
                throws: &throws,
                db_models: &db_models,
                validators: &HashMap::default(),
                reachable_interfaces: &reachable_interfaces,
            },
        )
        .diagnostics
}

#[test]
fn the_protect_modifier_range_covers_only_the_modifier() {
    let source = concat!(
        "export const open = (): i32 => 1;\n",
        "export protect const verify = (): i32 => 2;\n",
        "export protect function helper(): void {}\n",
        "export protect interface Shape { id: i32; }\n",
        "const first: i32 = 3;\n",
        "export protect { first as alias };\n",
    );
    for name in ["verify", "helper", "Shape", "alias"] {
        let range = crate::module_loader::protect_modifier_range(source, name)
            .unwrap_or_else(|| panic!("`{name}` should resolve to a modifier range"));
        assert_eq!(
            &source[range.clone()],
            " protect",
            "the edit must remove the modifier and keep `export` for `{name}`"
        );
        assert!(
            source[..range.start].ends_with("export"),
            "the range must start right after `export` for `{name}`"
        );
    }
    assert!(
        crate::module_loader::protect_modifier_range(source, "open").is_none(),
        "a public export has no modifier to remove"
    );
}

#[test]
fn the_editor_index_helpers_agree_with_the_loader() {
    let root = protect_fixture("index-helpers");
    let source = std::fs::read_to_string(root.join("auth/token.tyr")).unwrap();
    assert_eq!(
        crate::module_loader::protected_export_names(&source),
        vec!["verify".to_string()],
        "only the protected name belongs in the filter, not the public one"
    );

    let declaring = root.join("auth/token.tyr");
    for (importer, allowed) in [
        (root.join("auth/login.tyr"), true),
        (root.join("auth/session/refresh.tyr"), true),
        (root.join("http/handler.tyr"), false),
        (root.join("main.tyr"), false),
    ] {
        std::fs::write(&importer, "const placeholder: i32 = 1;\n").unwrap();
        assert_eq!(
            crate::module_loader::protect_scope_allows(&importer, &declaring),
            allowed,
            "wrong scope answer for {}",
            importer.display()
        );
    }

    // The editor resolvers produce paths that still contain `..`, which is what
    // made the linter refuse a legitimate subfolder import before.
    let unnormalized = root.join("auth/session/../token.tyr");
    assert!(
        crate::module_loader::protect_scope_allows(&root.join("auth/login.tyr"), &unnormalized),
        "a `..` in the declaring path must not change the answer"
    );
    std::fs::remove_dir_all(root).unwrap();
}

fn protect_fixture(label: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("tyrus-protect-{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("auth/session")).unwrap();
    fs::create_dir_all(root.join("http")).unwrap();
    fs::write(
        root.join("auth/token.tyr"),
        concat!(
            "export protect const verify = (id: i32): i32 => id + 1;\n",
            "export const open = (id: i32): i32 => id + 2;\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("auth/session/keys.tyr"),
        "export protect const secret = (): i32 => 7;\n",
    )
    .unwrap();
    root
}

#[test]
fn a_protect_export_is_visible_in_its_folder_and_below() {
    let root = protect_fixture("below");
    fs::write(
        root.join("auth/login.tyr"),
        concat!(
            "import { verify } from \"./token\";\n",
            "export const login = (id: i32): i32 => verify(id);\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("auth/session/refresh.tyr"),
        concat!(
            "import { verify } from \"../token\";\n",
            "export const refresh = (id: i32): i32 => verify(id);\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { login } from \"./auth/login\";\n",
            "import { refresh } from \"./auth/session/refresh\";\n",
            "const total: i32 = login(1) + refresh(2);\n",
        ),
    )
    .unwrap();
    load_program(&root.join("main.tyr"), None).expect("the folder and its subfolders may import");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_protect_export_is_refused_from_a_sibling_folder() {
    let root = protect_fixture("sibling");
    fs::write(
        root.join("http/handler.tyr"),
        concat!(
            "import { verify } from \"../auth/token\";\n",
            "export const handle = (id: i32): i32 => verify(id);\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { handle } from \"./http/handler\";\n",
            "const total: i32 = handle(1);\n",
        ),
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("error[E3308]"), "got: {error}");
    assert!(
        error.contains("`verify`"),
        "the name must be cited: {error}"
    );
    assert!(
        error.contains("http/handler.tyr"),
        "the importing file must be cited: {error}"
    );
    assert!(
        error.contains("note:") && error.contains("subfolders"),
        "the note must explain the rule: {error}"
    );
    assert!(
        error.contains("help:") && error.contains("drop `protect`"),
        "the help must be concrete: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_protect_export_is_refused_from_the_parent_folder() {
    let root = protect_fixture("parent");
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { verify } from \"./auth/token\";\n",
            "const total: i32 = verify(1);\n",
        ),
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("error[E3308]"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_deeper_protect_is_not_visible_in_the_parent_folder() {
    let root = protect_fixture("deeper");
    fs::write(
        root.join("auth/login.tyr"),
        concat!(
            "import { secret } from \"./session/keys\";\n",
            "export const login = (): i32 => secret();\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { login } from \"./auth/login\";\n",
            "const total: i32 = login();\n",
        ),
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("error[E3308]"), "got: {error}");
    assert!(error.contains("`secret`"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_named_re_export_keeps_the_protected_scope() {
    let root = protect_fixture("re-export-named");
    fs::write(
        root.join("auth/index.tyr"),
        "export { verify } from \"./token\";\n",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { verify } from \"./auth/index\";\n",
            "const total: i32 = verify(1);\n",
        ),
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("error[E3308]"),
        "a re-export must not widen the scope: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_star_re_export_keeps_the_protected_scope() {
    let root = protect_fixture("re-export-star");
    fs::write(root.join("auth/index.tyr"), "export * from \"./token\";\n").unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { open, verify } from \"./auth/index\";\n",
            "const total: i32 = open(1) + verify(2);\n",
        ),
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("error[E3308]") && error.contains("`verify`"),
        "`export *` must not widen the scope: {error}"
    );

    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { open } from \"./auth/index\";\n",
            "const total: i32 = open(1);\n",
        ),
    )
    .unwrap();
    load_program(&root.join("main.tyr"), None)
        .expect("the public name forwarded by the same `export *` stays importable");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_re_export_inside_the_folder_still_resolves() {
    let root = protect_fixture("re-export-inside");
    fs::write(root.join("auth/index.tyr"), "export * from \"./token\";\n").unwrap();
    fs::write(
        root.join("auth/login.tyr"),
        concat!(
            "import { verify } from \"./index\";\n",
            "export const login = (id: i32): i32 => verify(id);\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import { login } from \"./auth/login\";\n",
            "const total: i32 = login(1);\n",
        ),
    )
    .unwrap();
    load_program(&root.join("main.tyr"), None)
        .expect("a sibling inside the folder may go through the barrel");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_namespace_import_omits_protected_symbols() {
    let root = protect_fixture("namespace");
    fs::write(
        root.join("main.tyr"),
        concat!(
            "import * as auth from \"./auth/token\";\n",
            "const total: i32 = auth.open(1);\n",
        ),
    )
    .unwrap();
    load_program(&root.join("main.tyr"), None)
        .expect("the public name stays reachable through the namespace");

    fs::write(
        root.join("main.tyr"),
        concat!(
            "import * as auth from \"./auth/token\";\n",
            "const total: i32 = auth.verify(1);\n",
        ),
    )
    .unwrap();
    assert!(
        load_program(&root.join("main.tyr"), None).is_err(),
        "a namespace import must not smuggle a protected symbol out of its folder"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_local_and_native_named_imports() {
    let root = std::env::temp_dir().join(format!("tyrus-modules-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { add as sum } from "./math";
            import { FsError, readFileSync } from "tyrus:fs";
            const result: i32 = sum(20, 22);
            try {
                const text: string = readFileSync("message.txt");
            } catch (e: FsError) {}
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(program.imports.is_empty());
    assert!(program.exports.is_empty());
    assert!(matches!(
        &program.items[0],
        Item::FnDecl { name, .. } if name.starts_with("__tyrus_module_") && name.ends_with("_add")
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
        Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }) if callee.starts_with("__tyrus_module_") && callee.ends_with("_add")
    ));
    let Item::Stmt(Stmt {
        kind: StmtKind::TryCatch { try_body, .. },
        ..
    }) = &program.items[2]
    else {
        panic!("expected try-catch block for native function call");
    };
    let Stmt {
        kind: StmtKind::VarDecl { value, .. },
        ..
    } = &try_body[0]
    else {
        panic!("expected native function call inside try block");
    };
    assert!(matches!(
        value,
        Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }) if callee == "__tyrus_fs_readFileSync"
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn inferred_orm_onfail_exposes_db_error_fields_without_db_error_import() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-db-onfail-fields-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("user.tyr"),
        "@model(\"users\") export interface User { name: string; }",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { User } from "./user";
            const main = async (): Promise<void> => {
                const data = await User.insertMany([{ name: "Ada Lovelace" }]) onfail {
                    printError(`${data.code}: ${data.message}`);
                    return;
                };
            };
        "#,
    )
    .unwrap();

    let program = crate::module_loader::load_program_for_db_migrations(&root.join("main.tyr"));

    assert!(
        program.is_ok(),
        "inferred DbError fields should resolve for imported ORM Models: {program:#?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_directory_import_aliases_from_the_project_manifest() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-module-import-aliases-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/utils")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        r##"{
            "imports": {
                "#config": "./src/config",
                "#utils": "./src/utils"
            }
        }"##,
    )
    .unwrap();
    fs::create_dir_all(root.join("src/config")).unwrap();
    fs::write(
        root.join("src/config/index.tyr"),
        "export const port: i32 = 3000;",
    )
    .unwrap();
    fs::write(
        root.join("src/utils/math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        "import { port } from \"#config\"; import { add } from \"#utils/math\"; const total: i32 = add(port, 12);",
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(program.items.len() >= 3);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn import_aliases_report_missing_modules_exports_and_cycles() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-module-import-alias-errors-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/module")).unwrap();
    fs::create_dir_all(root.join("src/first")).unwrap();
    fs::create_dir_all(root.join("src/second")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        r##"{
            "imports": {
                "#missing": "./src/missing",
                "#module": "./src/module",
                "#first": "./src/first",
                "#second": "./src/second"
            }
        }"##,
    )
    .unwrap();

    let entry = root.join("main.tyr");
    fs::write(&entry, "import { value } from \"#missing\";").unwrap();
    let error = load_program(&entry, None).expect_err("the missing alias target must fail");
    assert!(error.contains("#missing"), "got: {error}");

    fs::write(
        root.join("src/module/index.tyr"),
        "export const other: i32 = 1;",
    )
    .unwrap();
    fs::write(&entry, "import { value } from \"#module\";").unwrap();
    let error = load_program(&entry, None).expect_err("a missing export must fail");
    assert!(error.contains("does not export `value`"), "got: {error}");

    fs::write(
        root.join("src/first/index.tyr"),
        "import { second } from \"#second\"; export const first: i32 = second;",
    )
    .unwrap();
    fs::write(
        root.join("src/second/index.tyr"),
        "import { first } from \"#first\"; export const second: i32 = first;",
    )
    .unwrap();
    fs::write(&entry, "import { first } from \"#first\";").unwrap();
    let error = load_program(&entry, None).expect_err("an alias cycle must fail");
    assert!(error.contains("circular module import"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn projects_comptime_results_before_codegen_receives_the_program() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-comptime-projection-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        "comptime function double(value: i32): i32 { return value * 2; } const answer: i32 = comptime(double(21));",
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl {
            value: Some(value), ..
        },
        ..
    }) = &program.items[1]
    else {
        panic!("expected projected comptime binding");
    };
    assert!(matches!(value.kind(), ExprKind::IntLit(42)));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn projects_structured_comptime_results_before_codegen_receives_the_program() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-structured-comptime-projection-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        "enum Mode { Fast = 1 } interface Config { name: string; values: i32[]; mode: Mode; } comptime function build(): Config { return { name: `ready`, values: [20, 22], mode: Mode.Fast }; } const config: Config = comptime(build());",
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl {
            value: Some(value), ..
        },
        ..
    }) = &program.items[3]
    else {
        panic!("expected projected structured comptime binding");
    };
    let ExprKind::ObjectLit(fields) = value.kind() else {
        panic!("expected projected object literal");
    };
    assert!(fields.iter().any(|(name, value)| {
        name == "mode"
            && matches!(
                value.kind(),
                ExprKind::FieldAccess { object, field }
                    if field == "Fast" && matches!(object.kind(), ExprKind::Ident(name) if name == "__tyrus_module_0_Mode")
            )
    }));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_the_removed_source_extension() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-removed-extension-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let removed_extension = ["rs", "ts"].concat();
    let entry = root.join(format!("main.{removed_extension}"));
    fs::write(&entry, "const answer: i32 = 42;").unwrap();

    let error = load_program(&entry, None).expect_err("the removed extension must be rejected");
    assert!(
        error.contains("must use the `.tyr` extension"),
        "got: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_the_removed_native_module_prefix() {
    let removed_prefix = ["rs", "ts:crypto"].concat();
    assert!(native_export_info(&removed_prefix, "digest").is_none());
}

#[test]
fn exposes_task_sleep_as_a_synchronous_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "sleep").unwrap();
    assert_eq!(ty, crate::task::sleep_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
    let (ty, fields, alias) = native_export_info("tyrus:net", "reverseLookup").unwrap();
    assert!(matches!(ty, Type::Function { .. }));
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_task_sleep_async_as_a_native_promise_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "sleepAsync").unwrap();
    assert_eq!(ty, crate::task::sleep_async_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn does_not_resolve_the_removed_plural_task_module() {
    let removed_module = ["tyrus", ":", "tasks"].concat();
    assert!(native_export_info(&removed_module, "sleep").is_none());
}

#[test]
fn exposes_tyrus_net_address_and_error_types() {
    for export in [
        "NetError",
        "IpAddress",
        "SocketAddress",
        "TcpStream",
        "TcpListener",
        "UdpSocket",
        "UdpPacket",
    ] {
        let (ty, fields, alias) = native_export_info("tyrus:net", export)
            .unwrap_or_else(|| panic!("missing tyrus:net export `{export}`"));
        assert_eq!(ty, Type::Named(export.to_string()));
        assert!(fields.is_some(), "missing fields for `{export}`");
        assert!(alias.is_none());
    }
    let (ty, fields, alias) = native_export_info("tyrus:net", "parseIpAddress").unwrap();
    assert!(matches!(ty, Type::Function { .. }));
    assert!(fields.is_none());
    assert!(alias.is_none());
    let (ty, fields, alias) = native_export_info("tyrus:net", "parseSocketAddress").unwrap();
    assert!(matches!(ty, Type::Function { .. }));
    assert!(fields.is_none());
    assert!(alias.is_none());
    let (ty, fields, alias) = native_export_info("tyrus:net", "resolve").unwrap();
    assert!(matches!(ty, Type::Function { .. }));
    assert!(fields.is_none());
    assert!(alias.is_none());
    let (ty, fields, alias) = native_export_info("tyrus:net", "tcpListen").unwrap();
    assert!(matches!(ty, Type::Function { .. }));
    assert!(fields.is_none());
    assert!(alias.is_none());
    for export in ["udpBind", "ping", "traceroute", "supportsIcmp"] {
        let (ty, fields, alias) = native_export_info("tyrus:net", export)
            .unwrap_or_else(|| panic!("missing tyrus:net export `{export}`"));
        assert!(matches!(ty, Type::Function { .. }));
        assert!(fields.is_none());
        assert!(alias.is_none());
    }
}

#[test]
fn exposes_tasks_cancel_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "cancel").unwrap();
    assert_eq!(ty, crate::task::cancel_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_spawn_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "spawn").unwrap();
    assert_eq!(ty, crate::task::spawn_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_join_all_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "joinAll").unwrap();
    assert_eq!(ty, crate::task::join_all_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_race_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "race").unwrap();
    assert_eq!(ty, crate::task::race_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_timeout_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "timeout").unwrap();
    assert_eq!(ty, crate::task::timeout_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_channel_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "channel").unwrap();
    assert_eq!(ty, crate::task::channel_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_mutex_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "Mutex").unwrap();
    assert_eq!(ty, crate::task::mutex_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_rwlock_as_a_generic_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "RwLock").unwrap();
    assert_eq!(ty, crate::task::rwlock_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_tasks_semaphore_as_a_native_function() {
    let (ty, fields, alias) = native_export_info("tyrus:task", "Semaphore").unwrap();
    assert_eq!(ty, crate::task::semaphore_type());
    assert!(fields.is_none());
    assert!(alias.is_none());
}

#[test]
fn exposes_only_the_final_crypto_surface() {
    for export in [
        "timingSafeEqual",
        "digest",
        "hmac",
        "cipher",
        "rand",
        "argon2",
        "jwt",
    ] {
        assert!(
            native_export_info("tyrus:crypto", export).is_some(),
            "missing crypto export `{export}`"
        );
    }
    assert!(native_export_info("tyrus:crypto", "sha256").is_none());
    let (_, cipher_fields, _) = native_export_info("tyrus:crypto", "cipher").unwrap();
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
    let root =
        std::env::temp_dir().join(format!("tyrus-crypto-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { jwt as tokens } from "tyrus:crypto";
            interface Claims { sub: string; }
            const key: string = "0123456789abcdef0123456789abcdef";
            const claims: Claims = { sub: "user-42" };
            const token: string = tokens.sign(claims, key);
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("E3011"), "unexpected diagnostics: {error}");
    fs::write(
        root.join("main.tyr"),
        r#"
            import { sha256 } from "tyrus:crypto";
            console.log(sha256);
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("sha256") && error.contains("export"),
        "unexpected diagnostics: {error}"
    );
    fs::write(
        root.join("main.tyr"),
        r#"
            import { jwt as tokens } from "tyrus:crypto";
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
    load_program(&root.join("main.tyr"), None).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn jwt_requires_typed_json_safe_claim_objects() {
    let root = std::env::temp_dir().join(format!("tyrus-jwt-claims-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { jwt } from "tyrus:crypto";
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
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("E3279"), "unexpected diagnostics: {error}");
    fs::write(
        root.join("main.tyr"),
        r#"
            import { jwt } from "tyrus:crypto";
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
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("E3280"), "unexpected diagnostics: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_native_http_router_import() {
    let root = std::env::temp_dir().join(format!("tyrus-http-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpError, HttpReply, HttpRouter, HttpStatus } from "tyrus:http";
            interface HealthRequest {}
            interface HealthResponse {
                status: string;
            }
            const handler = (request: HealthRequest, reply: HttpReply<HealthResponse>): void => {
                reply.status(HttpStatus.Ok).send({ status: "ok" });
            };
            const app: HttpRouter = createRouter();
            app.get("/health", { response: { 200: HealthResponse }, handler: handler });
            try {
                app.listen(3000);
            } catch (error: HttpError) {
                console.error(error.code);
            }
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(program.items.iter().any(|item| matches!(
        item,
        Item::Stmt(Stmt { kind: StmtKind::VarDecl {
            value: Some(Expr { kind: ExprKind::FnCall { callee, .. }, .. }),
            ..
        }, .. }) if callee == "__tyrus_http_createRouter"
    )));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn infers_http_error_fields_inside_listen_onfail_without_import() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-onfail-error-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpRouter } from "tyrus:http";
            const app: HttpRouter = createRouter();
            const run = (): void => {
                const server = app.listen(3000) onfail {
                    printError(server.code);
                    printError(server.message);
                    return;
                };
            };
        "#,
    )
    .unwrap();

    load_program(&root.join("main.tyr"), None)
        .expect("inferred HttpError fields should be available inside onfail");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn imported_http_handler_rejects_error_body_without_required_code() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-error-handler-context-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/controllers")).unwrap();
    fs::create_dir_all(root.join("src/routes")).unwrap();
    fs::write(
        root.join("src/schemas.tyr"),
        "export interface UserParams { id: string; }\nexport interface ApiError { code: string; message: string; }\n",
    )
    .unwrap();
    fs::write(
        root.join("src/controllers/user.tyr"),
        r#"
            import { HttpStatus } from "tyrus:http";
            export const getUser = async (req, res) => {
                res.status(HttpStatus.InternalServerError).send({ message: "Could not load user" });
            };
        "#,
    )
    .unwrap();
    fs::write(
        root.join("src/routes/user.tyr"),
        r#"
            import { HttpRouter } from "tyrus:http";
            import { ApiError, UserParams } from "../schemas";
            import { getUser } from "../controllers/user";
            export const userRoutes = (router: HttpRouter): void => {
                router.get("/users/:id", {
                    params: UserParams,
                    response: { 500: ApiError },
                    handler: getUser,
                });
            };
        "#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tyr"),
        r#"
            import { createRouter, HttpRouter } from "tyrus:http";
            import { userRoutes } from "./routes/user";
            const app: HttpRouter = createRouter();
            userRoutes(app);
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("src/main.tyr"), None).unwrap_err();
    assert!(error.contains("E3105"), "unexpected diagnostics: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_public_stream_capability_imports() {
    let root =
        std::env::temp_dir().join(format!("tyrus-stream-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { DuplexStream, ReadableStream, StreamError, TransformStream, WritableStream } from "tyrus:stream";
            type Input = ReadableStream<u8[]>;
            type Output = WritableStream<u8[]>;
            type Socket = DuplexStream<u8[], u8[]>;
            type Compression = TransformStream<u8[], u8[]>;
            function inspect(input: ReadableStream<u8[]>, output: WritableStream<u8[]>): void {
                const read: Promise<u8[]?> = input.read();
                const write: Promise<void> = output.write([1, 2, 3]);
                const pipe: Promise<void> = input.pipeTo(output);
                const closeInput: Promise<void> = input.close();
                const closeOutput: Promise<void> = output.close();
            }
            function inspectSocket(socket: DuplexStream<u8[], u8[]>): void {
                const closeReadable: Promise<void> = socket.readable.close();
                const closeWritable: Promise<void> = socket.writable.close();
                const closeSocket: Promise<void> = socket.close();
            }
            function inspectTransform(transform: TransformStream<string, u8[]>): void {
                const write: Promise<void> = transform.writable.write("payload");
                const read: Promise<u8[]?> = transform.readable.read();
                const close: Promise<void> = transform.close();
            }
            function report(error: StreamError): void {
                console.error(error.code, error.message);
            }
        "#,
    )
    .unwrap();

    let source = fs::read_to_string(root.join("main.tyr")).unwrap();
    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let aliases = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::TypeAlias { name, ty, .. } => Some((name.as_str(), ty)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(aliases.len(), 4);
    assert!(
        aliases
            .iter()
            .all(|(_, ty)| matches!(ty, Type::Apply { .. }))
    );
    let errors = stream_check_diagnostics(&source)
        .into_iter()
        .filter(|diagnostic| diagnostic.severity == crate::type_checker::CheckSeverity::Error)
        .collect::<Vec<_>>();
    assert!(
        errors.is_empty(),
        "stream imports should type check: {errors:#?}"
    );

    fs::write(
        root.join("main.tyr"),
        r#"
            import { ReadableStream, WritableStream } from "tyrus:stream";
            async function misuse(source: ReadableStream<u8[]>, destination: WritableStream<u8[]>): Promise<void> {
                await source.write([1]);
                await destination.read();
                await destination.write("not bytes");
                await source.pipeTo(source);
            }
        "#,
    )
    .unwrap();
    let invalid_errors = load_program(&root.join("main.tyr"), None)
        .expect_err("invalid stream methods and payloads must be rejected");
    assert!(
        invalid_errors.contains("error[E0599]"),
        "stream capabilities must reject unavailable methods: {invalid_errors}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_invalid_stream_generic_arity_after_native_import_resolution() {
    let root = std::env::temp_dir().join(format!("tyrus-stream-arity-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"import { ReadableStream } from "tyrus:stream"; type Invalid = ReadableStream<u8[], string>;"#,
    )
    .unwrap();

    let arity_error = load_program(&root.join("main.tyr"), None)
        .expect_err("the native stream alias must reject the wrong generic arity");
    assert!(arity_error.contains("error[E3200]"), "got {arity_error}");

    fs::write(
        root.join("main.tyr"),
        "function consume(source: ReadableStream<u8[]>): void {}",
    )
    .unwrap();
    let import_error = load_program(&root.join("main.tyr"), None)
        .expect_err("stream types must be imported explicitly");
    assert!(import_error.contains("error[E0412]"), "got {import_error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_public_process_imports_and_child_streams() {
    let root =
        std::env::temp_dir().join(format!("tyrus-process-module-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { ChildProcess, exec, ProcessError } from "tyrus:process";
            import { ReadableStream, WritableStream } from "tyrus:stream";
            async function run(): Promise<i32> throws ProcessError {
                const child: ChildProcess = exec("tool", ["--version"]);
                const stdin: WritableStream<u8[]> = child.stdin;
                const stdout: ReadableStream<u8[]> = child.stdout;
                const stderr: ReadableStream<u8[]> = child.stderr;
                await stdin.close();
                return await child.wait();
            }
        "#,
    )
    .unwrap();
    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(!program.items.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_native_http_router_import_for_type_annotations() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-router-import-required-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter } from "tyrus:http";
            const app: HttpRouter = createRouter();
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("cannot find type `HttpRouter` in this scope"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_native_http_reply_import_for_type_annotations() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-reply-import-required-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpRouter, HttpStatus } from "tyrus:http";
            interface HealthResponse { status: string; }
            const handler = (request: {}, reply: HttpReply<HealthResponse>): void => {
                reply.status(HttpStatus.Ok).send({ status: "ok" });
            };
            const app: HttpRouter = createRouter();
            app.get("/health", { response: { 200: HealthResponse }, handler });
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("cannot find type `HttpReply` in this scope"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_native_http_contract_type_imports() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-contract-imports-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { CookieOptions, CorsOptions, CsrfOptions, createRouter, HttpRequest, HttpResponse, HttpRouter, HttpStatus } from "tyrus:http";
            const cors: CorsOptions = { origin: ["https://example.com"], methods: ["GET", "OPTIONS", "QUERY"], allowedHeaders: ["X-Api-Key"], exposedHeaders: [], credentials: false, maxAge: 0 };
            const cookie: CookieOptions = { path: "/", secure: true, httpOnly: true, sameSite: "lax" };
            const csrf: CsrfOptions = { cookie: "__Host-csrf", header: "x-csrf-token" };
            function guard(request: HttpRequest): HttpResponse | true {
                if (request.headers.includes("authorization")) { return true; }
                return { statusCode: HttpStatus.Unauthorized, body: "Authorization required", cookies: "" };
            }
            const app: HttpRouter = createRouter();
            app.cors(cors);
            app.csrf(csrf);
        "#,
    )
    .unwrap();

    load_program(&root.join("main.tyr"), None).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_http_option_literal_unions_reject_invalid_values() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-option-literals-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    fs::write(
        root.join("main.tyr"),
        r#"
            import { CorsOptions } from "tyrus:http";
            const cors: CorsOptions = { origin: [], methods: ["get"], allowedHeaders: [], exposedHeaders: [], credentials: false, maxAge: 0 };
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("E0308"), "unexpected diagnostics: {error}");

    fs::write(
        root.join("main.tyr"),
        r#"
            import { CookieOptions } from "tyrus:http";
            const cookie: CookieOptions = { sameSite: "Lax" };
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("E0308"), "unexpected diagnostics: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_native_cors_options_import() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-cors-import-required-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpRouter } from "tyrus:http";
            const app: HttpRouter = createRouter();
            app.cors({ origin: [], methods: [], allowedHeaders: [], exposedHeaders: [], credentials: false, maxAge: 0 });
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("cannot find type `CorsOptions` in this scope"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_native_csrf_options_import() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-csrf-import-required-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpRouter } from "tyrus:http";
            const app: HttpRouter = createRouter();
            app.csrf({ cookie: "__Host-csrf", header: "x-csrf-token" });
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("cannot find type `CsrfOptions` in this scope"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_native_raw_http_type_imports() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-raw-type-imports-required-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { createRouter, HttpRouter } from "tyrus:http";
            function guard(request: HttpRequest): HttpResponse | true {
                return true;
            }
            const app: HttpRouter = createRouter();
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("cannot find type `HttpRequest` in this scope"),
        "unexpected diagnostics: {error}"
    );
    assert!(
        error.contains("cannot find type `HttpResponse` in this scope"),
        "unexpected diagnostics: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_native_http_status_import() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-http-status-module-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { HttpStatus as Status } from "tyrus:http";
            const code: Status = Status.Created;
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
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
        "tyrus-module-interface-rename-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("model.tyr"),
        r#"
            export interface User {
                id: string;
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("repository.tyr"),
        r#"
            import { User } from "./model";
            export function findUser(): User {
                return { id: "user-1" };
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { findUser } from "./repository";
            import { User } from "./model";
            const user: User = findUser();
            console.log(user.id);
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let renamed_user = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::InterfaceDecl { name, .. }
                if name.starts_with("__tyrus_module_") && name.ends_with("_User") =>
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
        "tyrus-module-generic-expression-rename-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("tokens.tyr"),
        r#"
            import { jwt } from "tyrus:crypto";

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
        root.join("main.tyr"),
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

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let renamed_claims = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::InterfaceDecl { name, .. }
                if name.starts_with("__tyrus_module_") && name.ends_with("_Claims") =>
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
    let root = std::env::temp_dir().join(format!("tyrus-module-cycle-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.tyr"),
        "import { b } from \"./b\"; export const a: i32 = b;",
    )
    .unwrap();
    fs::write(
        root.join("b.tyr"),
        "import { a } from \"./a\"; export const b: i32 = a;",
    )
    .unwrap();

    let error = load_program(&root.join("a.tyr"), None).unwrap_err();
    assert!(error.contains("circular module import"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_invalid_arguments_across_modules_with_source_location() {
    let root = std::env::temp_dir().join(format!("tyrus-module-types-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        "import { add } from \"./math\";\nadd(\"wrong\", 2);",
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("error[E0308]"));
    assert!(error.contains("main.tyr:2:1"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn requires_imported_throws_to_be_handled() {
    let root =
        std::env::temp_dir().join(format!("tyrus-module-throws-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("validation.tyr"),
        "export const accept = (@min(18) age: i32): void => {};",
    )
    .unwrap();
    fs::write(root.join("main.tyr"), "import { accept } from \"./validation\";\nconst readAge = (): i32 => 16;\nconst main = (): void => { accept(readAge()); };").unwrap();
    let error = load_program(&root.join("main.tyr"), None)
        .expect_err("imported ValidationError must be handled");
    assert!(error.contains("E3011"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn import_escaping_the_project_root_is_rejected() {
    let base = std::env::temp_dir().join(format!("tyrus-traversal-{}", std::process::id()));
    let proj = base.join("proj");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&proj).unwrap();
    fs::write(proj.join("tyrus.json"), "{}").unwrap();
    fs::write(base.join("secret.tyr"), "export const secret: i32 = 1;").unwrap();
    fs::write(
        proj.join("main.tyr"),
        "import { secret } from \"../secret\";\nconst x: i32 = secret;\n",
    )
    .unwrap();

    let error = load_program(&proj.join("main.tyr"), None)
        .expect_err("an import escaping the project root must be rejected");
    assert!(error.contains("outside the project root"), "got: {error}");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn renames_return_type_of_a_nested_arrow_in_an_imported_module() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-module-nested-arrow-rename-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("model.tyr"),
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
        root.join("main.tyr"),
        r#"
            import { run } from "./model";
            const main = (): void => {
                run();
            };
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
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
    assert!(native_export_info("tyrus:encoding", "utf8").is_some());
    assert!(native_export_info("tyrus:encoding", "utf16").is_some());
    assert!(native_export_info("tyrus:encoding", "hex").is_some());
    let (_, fields, _) = native_export_info("tyrus:encoding", "hex").unwrap();
    let names: Vec<String> = fields
        .unwrap()
        .into_iter()
        .map(|field| field.name)
        .collect();
    assert_eq!(names, vec!["encode", "decode"]);
}

#[test]
fn encoding_base_namespaces_are_exported() {
    for namespace in ["base64", "base64Url", "base32"] {
        let (_, fields, _) = native_export_info("tyrus:encoding", namespace).unwrap();
        let names: Vec<String> = fields
            .unwrap()
            .into_iter()
            .map(|field| field.name)
            .collect();
        assert_eq!(names, vec!["encode", "decode"], "namespace `{namespace}`");
        let encode = native_export_info("tyrus:encoding", namespace)
            .unwrap()
            .1
            .unwrap()
            .into_iter()
            .find(|field| field.name == "encode")
            .unwrap();
        assert!(
            matches!(encode.ty, Type::Function { params, .. } if params == vec![Type::Array(Box::new(Type::U8))]),
            "`{namespace}.encode` must take a byte array"
        );
        let decode = native_export_info("tyrus:encoding", namespace)
            .unwrap()
            .1
            .unwrap()
            .into_iter()
            .find(|field| field.name == "decode")
            .unwrap();
        assert!(
            matches!(decode.ty, Type::Function { params, .. } if params == vec![Type::Str]),
            "`{namespace}.decode` must take a string"
        );
    }
    let (_, fields, _) = native_export_info("tyrus:encoding", "radix").unwrap();
    let names: Vec<String> = fields
        .unwrap()
        .into_iter()
        .map(|field| field.name)
        .collect();
    assert_eq!(names, vec!["format", "parseI64", "parseU64"]);
    let format = native_export_info("tyrus:encoding", "radix")
        .unwrap()
        .1
        .unwrap()
        .into_iter()
        .find(|field| field.name == "format")
        .unwrap();
    assert!(
        matches!(format.ty, Type::Function { params, .. } if params == vec![Type::I64, crate::encoding::radix_base_type()]),
        "`radix.format` must take (i64, 2 | 8 | 10 | 16)"
    );
}

fn module_test_root(label: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tyrus-modules-{label}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn resolves_a_default_import_against_an_export_default() {
    let root = module_test_root("default");
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;\nexport default add;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import sum from "./math";
            const result: i32 = sum(20, 22);
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl { value, .. },
        ..
    }) = &program.items[1]
    else {
        panic!("expected the default import to be called");
    };
    assert!(matches!(
        value.as_ref().map(|value| value.kind()),
        Some(ExprKind::FnCall { callee, .. })
            if callee.starts_with("__tyrus_module_") && callee.ends_with("_add")
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_namespace_import_binds_every_export_as_a_flat_member() {
    let root = module_test_root("namespace");
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import * as math from "./math";
            const result: i32 = math.add(20, 22);
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let Item::Stmt(Stmt {
        kind: StmtKind::VarDecl { value, .. },
        ..
    }) = &program.items[1]
    else {
        panic!("expected the namespace member call to survive loading");
    };
    assert!(matches!(
        value.as_ref().map(|value| value.kind()),
        Some(ExprKind::FnCall { callee, .. })
            if callee.starts_with("__tyrus_module_") && callee.ends_with("_add")
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_namespace_member_that_is_not_exported_names_the_module_and_the_member() {
    let root = module_test_root("namespace-missing");
    fs::write(
        root.join("math.tyr"),
        "export const add = (a: i32): i32 => a;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import * as math from "./math";
            const result: i32 = math.missing(1);
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(
        error.contains("module namespace `math` has no export `missing`"),
        "diagnostic must name the module and the member, got: {error}"
    );
    assert!(
        !error.contains("__tyrus_ns"),
        "internal name leaked: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn exports_a_binding_through_a_separate_clause_with_an_alias() {
    let root = module_test_root("export-clause");
    fs::write(
        root.join("math.tyr"),
        "const add = (left: i32, right: i32): i32 => left + right;\nexport { add as plus };",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { plus } from "./math";
            const result: i32 = plus(20, 22);
        "#,
    )
    .unwrap();

    assert!(load_program(&root.join("main.tyr"), None).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_reexport_forwards_a_symbol_without_binding_it_locally() {
    let root = module_test_root("reexport");
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;",
    )
    .unwrap();
    fs::write(
        root.join("lib.tyr"),
        r#"export { add as plus } from "./math";"#,
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { plus } from "./lib";
            const result: i32 = plus(20, 22);
        "#,
    )
    .unwrap();

    assert!(load_program(&root.join("main.tyr"), None).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn export_star_forwards_named_exports_but_never_the_default() {
    let root = module_test_root("export-star");
    fs::write(
        root.join("math.tyr"),
        "export const add = (left: i32, right: i32): i32 => left + right;\nexport default add;",
    )
    .unwrap();
    fs::write(root.join("lib.tyr"), r#"export * from "./math";"#).unwrap();
    fs::write(
        root.join("named.tyr"),
        r#"
            import { add } from "./lib";
            const result: i32 = add(20, 22);
        "#,
    )
    .unwrap();
    fs::write(
        root.join("defaulted.tyr"),
        r#"
            import sum from "./lib";
            const result: i32 = sum(20, 22);
        "#,
    )
    .unwrap();

    assert!(load_program(&root.join("named.tyr"), None).is_ok());
    let error = load_program(&root.join("defaulted.tyr"), None).unwrap_err();
    assert!(
        error.contains("does not export `default`"),
        "`export *` must not forward the default, got: {error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn two_exports_publishing_the_same_name_are_rejected() {
    let root = module_test_root("duplicate-export");
    fs::write(
        root.join("math.tyr"),
        "export const add = (a: i32): i32 => a;\nconst other = (a: i32): i32 => a;\nexport { other as add };",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { add } from "./math";
            const result: i32 = add(1);
        "#,
    )
    .unwrap();

    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("duplicate export `add`"), "got: {error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_exported_binding_without_an_annotation_keeps_its_inferred_type() {
    let root = module_test_root("inferred-export");
    fs::write(root.join("config.tyr"), "export const answer = 42;").unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { answer } from "./config";
            console.log(answer);
        "#,
    )
    .unwrap();

    assert!(load_program(&root.join("main.tyr"), None).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn imports_and_renames_behavior_interfaces_with_their_targets() {
    let root = module_test_root("behavior-interface");
    fs::write(
        root.join("model.tyr"),
        r#"
            export interface User { age: u32; }
            export interface UserMethods at User {
                isAdult(user: User): boolean { return user.age >= 18; }
            }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { User, UserMethods } from "./model";
            const accept = (rules: UserMethods): void => {};
            const main = (): void => {
                const user: User = { age: 21 };
                console.log(user.isAdult());
            };
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let behavior = program.items.iter().find_map(|item| match item {
        Item::BehaviorInterfaceDecl {
            name,
            targets,
            methods,
            ..
        } => Some((name.clone(), targets.clone(), methods.clone())),
        _ => None,
    });
    let Some((name, targets, methods)) = behavior else {
        panic!("expected imported behavior interface in merged program");
    };
    assert!(name.starts_with("__tyrus_module_"));
    assert!(
        matches!(targets.first(), Some(Type::Named(target)) if target.starts_with("__tyrus_module_"))
    );
    assert_eq!(methods[0].name, "isAdult");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn imports_behavior_interfaces_with_shorthand_bindings() {
    let root = module_test_root("behavior-shorthand-import");
    fs::write(
        root.join("model.tyr"),
        r#"
            export interface User { age: u32; }
            export const ageText = (user: User): string => user.age.toString();
            export interface UserMethods at User { ageText; }
        "#,
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { User, UserMethods } from "./model";
            const accept = (rules: UserMethods): void => {};
            const main = (): void => {
                const user: User = { age: 21 };
                console.log(user.ageText());
            };
        "#,
    )
    .unwrap();

    assert!(load_program(&root.join("main.tyr"), None).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn two_modules_may_each_declare_an_enum_with_the_same_name() {
    let root = module_test_root("enum-collision");
    fs::write(
        root.join("a.tyr"),
        "enum Status { Success, Error }\nexport const fromA = (): i32 => Status.Success as i32;",
    )
    .unwrap();
    fs::write(
        root.join("b.tyr"),
        "enum Status { NotFound = 404 }\nexport const fromB = (): i32 => Status.NotFound as i32;",
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { fromA } from "./a";
            import { fromB } from "./b";
            const first: i32 = fromA();
            const second: i32 = fromB();
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let enums = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::EnumDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(enums.len(), 2, "each module keeps its own enum: {enums:?}");
    assert!(
        enums.iter().all(|name| name.starts_with("__tyrus_module_")),
        "both enums must be renamed per module: {enums:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn exposes_math_constants() {
    let names = crate::module_loader::math_constant_names();
    assert!(!names.is_empty());
    for constant in names {
        let (ty, _, _) = native_export_info("tyrus:math", constant)
            .unwrap_or_else(|| panic!("math constant `{constant}` is named but not exported"));
        assert_eq!(ty, Type::F64, "math constant `{constant}` must be f64");
        assert!(
            crate::module_loader::math_constant_value(constant).is_some(),
            "math constant `{constant}` is exported but has no value"
        );
    }
    assert!(native_export_info("tyrus:math", "UNKNOWN").is_none());
    assert!(crate::module_loader::math_constant_value("UNKNOWN").is_none());
}

#[test]
fn the_golden_ratio_satisfies_its_own_definition() {
    let phi = crate::module_loader::math_constant_value("PHI").expect("PHI");
    assert_eq!(phi * phi - phi, 1.0);
    assert_eq!(phi, f64::midpoint(1.0, 5.0_f64.sqrt()));
}

#[test]
#[allow(clippy::too_many_lines)]
fn exposes_math_functions() {
    let functions = [
        (
            "abs",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "sign",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "sqrt",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "cbrt",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "floor",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "ceil",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "trunc",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "round",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "sin",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "cos",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "tan",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "asin",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "acos",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "atan",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "atan2",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "sinh",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "cosh",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "tanh",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "exp",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "log",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "log10",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "log2",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "pow",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "max",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "min",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "imul",
            Type::Function {
                params: vec![Type::I32, Type::I32],
                ret: Box::new(Type::I32),
            },
        ),
        (
            "clz32",
            Type::Function {
                params: vec![Type::I32],
                ret: Box::new(Type::I32),
            },
        ),
        (
            "approxEqual",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::F64))],
                ret: Box::new(Type::Bool),
            },
        ),
        (
            "clamp",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "clampMin",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "clampMax",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "lerp",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "inverseLerp",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "remap",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::F64, Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "degToRad",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "radToDeg",
            Type::Function {
                params: vec![Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "gcd",
            Type::Function {
                params: vec![Type::U32, Type::U32],
                ret: Box::new(Type::U32),
            },
        ),
        (
            "lcm",
            Type::Function {
                params: vec![Type::U32, Type::U32],
                ret: Box::new(Type::U32),
            },
        ),
        (
            "randomRange",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "smoothstep",
            Type::Function {
                params: vec![Type::F64, Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "roundTo",
            Type::Function {
                params: vec![Type::F64, Type::I32],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "mean",
            Type::Function {
                params: vec![Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "median",
            Type::Function {
                params: vec![Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "mode",
            Type::Function {
                params: vec![Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "variance",
            Type::Function {
                params: vec![Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "stdDev",
            Type::Function {
                params: vec![Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "percentile",
            Type::Function {
                params: vec![Type::F64, Type::Array(Box::new(Type::F64))],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "factorial",
            Type::Function {
                params: vec![Type::U128],
                ret: Box::new(Type::U128),
            },
        ),
        (
            "permutation",
            Type::Function {
                params: vec![Type::U128, Type::U128],
                ret: Box::new(Type::U128),
            },
        ),
        (
            "combination",
            Type::Function {
                params: vec![Type::U128, Type::U128],
                ret: Box::new(Type::U128),
            },
        ),
        (
            "isPrime",
            Type::Function {
                params: vec![Type::U64],
                ret: Box::new(Type::Bool),
            },
        ),
        (
            "nextPrime",
            Type::Function {
                params: vec![Type::U64],
                ret: Box::new(Type::U64),
            },
        ),
        (
            "primeFactors",
            Type::Function {
                params: vec![Type::U64],
                ret: Box::new(Type::Array(Box::new(Type::U64))),
            },
        ),
        (
            "fibonacci",
            Type::Function {
                params: vec![Type::U64],
                ret: Box::new(Type::U64),
            },
        ),
        (
            "hypot",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "copysign",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "fmod",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "logBase",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "powi",
            Type::Function {
                params: vec![Type::F64, Type::I32],
                ret: Box::new(Type::F64),
            },
        ),
        (
            "toPolar",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::Tuple(vec![Type::F64, Type::F64])),
            },
        ),
        (
            "toCartesian",
            Type::Function {
                params: vec![Type::F64, Type::F64],
                ret: Box::new(Type::Tuple(vec![Type::F64, Type::F64])),
            },
        ),
    ];
    for (name, expected_ty) in functions {
        let (ty, _, _) = native_export_info("tyrus:math", name).unwrap();
        assert_eq!(ty, expected_ty, "math function `{name}` type mismatch");
    }
}

#[test]
fn resolves_math_named_imports() {
    let root = std::env::temp_dir().join(format!("tyrus-math-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { PI, TAU } from "tyrus:math";
            const circle: f64 = PI * 2.0;
            const fullCircle: f64 = TAU;
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(program.imports.is_empty());
    assert!(program.exports.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn resolves_math_namespace_imports() {
    let root = std::env::temp_dir().join(format!("tyrus-math-ns-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import * as math from "tyrus:math";
            const circle: f64 = math.PI * 2.0;
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    assert!(program.imports.is_empty());
    assert!(program.exports.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn original_global_name_undoes_only_a_real_module_prefix() {
    use crate::module_loader::original_global_name;

    assert_eq!(
        original_global_name("__tyrus_module_1_ownerText"),
        "ownerText"
    );
    assert_eq!(original_global_name("__tyrus_module_42_a_b"), "a_b");
    assert_eq!(original_global_name("main"), "main");
    assert_eq!(
        original_global_name("__tyrus_module_x_ownerText"),
        "__tyrus_module_x_ownerText"
    );
    assert_eq!(original_global_name("__tyrus_module_"), "__tyrus_module_");
}

#[test]
fn a_parse_error_with_a_span_is_rendered_as_a_code_frame() {
    let source = "const render = (out: string): string => out;\n";
    let error = Parser::from_source(source)
        .expect("lexes")
        .parse_program()
        .expect_err("`out` is reserved and must not parse");
    let rendered = render_parse_error(Path::new("main.tyr"), source, &error);

    assert!(
        rendered.starts_with("error[E0003]:"),
        "the parser's own code must survive rendering, got: {rendered}"
    );
    assert!(
        rendered.contains("main.tyr:1:17"),
        "the frame must point at `out`, got: {rendered}"
    );
    assert!(
        rendered.contains("^^^"),
        "the caret must underline the offending name, got: {rendered}"
    );
    assert!(
        rendered.contains("help: rename `out`"),
        "the help must survive and name the identifier, got: {rendered}"
    );
}

#[test]
fn a_parse_error_without_a_span_keeps_the_plain_message() {
    let error = ParseError::new("Unexpected token in expression: Some(Semicolon)");
    let rendered = render_parse_error(Path::new("main.tyr"), "const x: i32 = ;\n", &error);
    assert_eq!(
        rendered,
        "error[parse] in `main.tyr`: Unexpected token in expression: Some(Semicolon)"
    );
}

#[test]
fn entry_declarations_are_mangled_except_main() {
    let root = std::env::temp_dir().join(format!("tyrus-entry-mangling-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            const read = (): i32 => 42;
            const main = (): void => {
                console.log(read());
            };
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let names = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::FnDecl { name, .. } => Some(name.as_str()),
            Item::Stmt(Stmt {
                kind: StmtKind::VarDecl { name, .. },
                ..
            }) => Some(name.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["__tyrus_module_0_read", "main"]);
    assert_eq!(entry_symbol("read"), "__tyrus_module_0_read");
    assert_eq!(entry_symbol("main"), "main");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn switch_case_labels_are_renamed_like_any_other_expression() {
    let root = std::env::temp_dir().join(format!("tyrus-switch-rename-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            const label = (): string => "first";
            const main = (): void => {
                switch ("first") {
                    case label(): {
                        console.log("matched");
                        break;
                    }
                    default: {
                        break;
                    }
                }
            };
        "#,
    )
    .unwrap();

    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let body = match program.items.last() {
        Some(Item::FnDecl { body, .. }) => body.clone(),
        Some(Item::Stmt(Stmt {
            kind: StmtKind::VarDecl {
                value: Some(main), ..
            },
            ..
        })) => match main.kind() {
            ExprKind::ArrowFn { body, .. } => body.clone(),
            other => panic!("expected `main` to be an arrow function, got {other:?}"),
        },
        other => panic!("expected `main` to be the last item, got {other:?}"),
    };
    let Some(Stmt {
        kind: StmtKind::Switch { cases, .. },
        ..
    }) = body.first()
    else {
        panic!("expected a `switch` statement in `main`");
    };
    assert!(matches!(
        cases[0].value.kind(),
        ExprKind::FnCall { callee, .. } if callee == "__tyrus_module_0_label"
    ));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_native_export_answers_with_the_return_type_it_declares() {
    use crate::ast::Type;
    use crate::module_loader::native_target_return_type;

    assert_eq!(
        native_target_return_type("__tyrus_http_createRouter"),
        Some(Type::Named("HttpRouter".to_string())),
    );
    assert_eq!(
        native_target_return_type("__tyrus_http_fetch"),
        Some(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("HttpClientResponse".to_string())],
        }),
    );
    assert_eq!(native_target_return_type("__tyrus_not_an_export"), None);
}

#[test]
fn an_aliased_native_import_may_leave_out_its_trailing_optional_arguments() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-aliased-optional-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { DirEntry, FsError, readdir as list } from "tyrus:fs";
            try {
                const entries: DirEntry[] = list(".");
                console.log(entries.length);
            } catch (error: FsError) {
                console.error(error.code);
            }
        "#,
    )
    .unwrap();
    let result = load_program(&root.join("main.tyr"), None);
    fs::remove_dir_all(&root).unwrap();
    result.expect("an alias accepts the call its export accepts");
}

#[test]
fn resolves_exported_custom_validator_through_import_alias() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-validator-module-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("validators.tyr"),
        r#"type Validator = { isValid: true } | { isValid: false; message: string }; export validator function noSpaces(value: string): Validator { if (value.includes(" ")) { return { isValid: false, message: "Value cannot contain spaces" }; } return { isValid: true }; }"#,
    )
    .unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"import { noSpaces as usernameRule } from "./validators"; interface Account { @usernameRule username: string; }"#,
    )
    .unwrap();
    let program = load_program(&root.join("main.tyr"), None).unwrap();
    let validator_name = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl {
                name,
                is_validator: true,
                ..
            } => Some(name.clone()),
            _ => None,
        })
        .expect("expected the imported validator declaration");
    let field = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::InterfaceDecl { name, fields, .. }
                if crate::module_loader::original_global_name(name) == "Account" =>
            {
                fields.first()
            }
            _ => None,
        })
        .expect("expected the imported validator target field");
    assert_eq!(field.decorators[0].name, validator_name);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn db_error_is_an_import_only_native_interface() {
    let (ty, fields, alias) = native_export_info("tyrus:db", "DbError").unwrap();
    assert_eq!(ty, Type::Named("DbError".to_string()));
    let fields = fields.unwrap();
    assert_eq!(
        fields
            .iter()
            .map(|field| (field.name.as_str(), field.ty.clone(), field.readonly))
            .collect::<Vec<_>>(),
        vec![("code", Type::Str, true), ("message", Type::Str, true),]
    );
    assert_eq!(fields, crate::builtin_interfaces::db_error_fields());
    assert_eq!(
        crate::builtin_interfaces::builtin_interfaces().get("DbError"),
        Some(&fields)
    );
    assert!(alias.is_none());
    assert!(native_export_info("tyrus:db", "queryOne").is_none());

    let root = std::env::temp_dir().join(format!("tyrus-db-error-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("main.tyr"),
        r#"
            import { DbError as DatabaseError } from "tyrus:db";
            function errorCode(error: DatabaseError): string {
                return error.code;
            }
        "#,
    )
    .unwrap();
    load_program(&root.join("main.tyr"), None).unwrap();

    fs::write(
        root.join("main.tyr"),
        r#"
            function errorCode(error: DbError): string {
                return error.code;
            }
        "#,
    )
    .unwrap();
    let error = load_program(&root.join("main.tyr"), None).unwrap_err();
    assert!(error.contains("DbError"), "unexpected diagnostics: {error}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn db_transaction_exports_are_explicit_and_query_accepts_a_transaction_context() {
    let (transaction_type, _, transaction_alias) =
        native_export_info("tyrus:db", "DbTransaction").unwrap();
    assert_eq!(transaction_type, Type::Named("DbTransaction".to_string()));
    assert_eq!(transaction_alias, Some(Type::U64));
    for name in [
        "beginTransaction",
        "commitTransaction",
        "rollbackTransaction",
    ] {
        assert!(
            native_export_info("tyrus:db", name).is_some(),
            "missing {name}"
        );
    }

    let (query_type, _, _) = native_export_info("tyrus:db", "query").unwrap();
    let Type::GenericFunction { params, .. } = query_type else {
        panic!("db.query must remain generic");
    };
    let Some(Type::Optional(options)) = params.get(2) else {
        panic!("db.query must accept optional transaction options");
    };
    let Type::Object(fields) = options.as_ref() else {
        panic!("db.query transaction options must be an object");
    };
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "transaction");
    assert_eq!(fields[0].ty, Type::U64);
}
