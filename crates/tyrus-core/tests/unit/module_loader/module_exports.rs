use super::*;

#[test]
fn os_recoverable_operations_return_result_instead_of_throws() {
    for name in [
        "openUrl",
        "trash",
        "revealInFolder",
        "preventSleep",
        "allowSleep",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:os", name)
            .expect("OS operation is exported");
        assert!(info.throws.is_empty(), "`{name}` must not declare throws");
        assert!(
            matches!(info.ty, Type::Function { ret, .. } if matches!(ret.as_ref(), Type::Result { success, error } if **success == Type::Void && **error == Type::Named("OsError".to_string()))),
            "`{name}` must return Result<void, OsError>"
        );
    }
}

#[test]
fn clipboard_read_returns_an_optional_value_or_a_structured_os_error() {
    let info = crate::module_loader::native_export_analysis_info("tyrus:os", "clipboardRead")
        .expect("clipboardRead is exported");
    assert!(info.throws.is_empty());
    assert!(matches!(
        info.ty,
        Type::Function { ret, .. }
            if matches!(ret.as_ref(), Type::Result { success, error }
                if **success == Type::Optional(Box::new(Type::Str))
                    && **error == Type::Named("OsError".to_string()))
    ));
}

#[test]
fn fs_stat_returns_metadata_or_a_structured_error() {
    let info = crate::module_loader::native_export_analysis_info("tyrus:fs", "stat")
        .expect("stat is exported");
    assert!(info.throws.is_empty());
    assert!(matches!(
        info.ty,
        Type::Function { ret, .. }
            if matches!(ret.as_ref(), Type::Result { success, error }
                if **success == Type::Named("FileStats".to_string())
                    && **error == Type::Named("FsError".to_string()))
    ));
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
fn web_module_exports_signals_and_router_primitives() {
    for name in [
        "signal",
        "computed",
        "effect",
        "onMount",
        "onCleanup",
        "mount",
        "unsafeRawHtml",
        "SafeHtml",
        "sanitizeHtml",
        "escapeHtmlToSafeHtml",
        "VNode",
        "Signal",
        "WebError",
        "Router",
        "Routes",
        "Route",
        "Link",
        "NavLink",
        "Outlet",
        "navigate",
        "params",
        "location",
        "useParams",
        "useLocation",
        "RouteProps",
        "LinkProps",
        "NavLinkProps",
        "loadWasm",
        "FormEvent",
        "EventTarget",
        "MouseEvent",
        "KeyboardEvent",
        "setInterval",
        "clearInterval",
        "setTimeout",
        "clearTimeout",
        "setTitle",
        "batch",
        "Show",
        "ShowProps",
        "getStorageItem",
        "setStorageItem",
        "removeStorageItem",
        "clearStorage",
        "For",
        "ForProps",
        "VirtualFor",
        "VirtualForProps",
        "Switch",
        "SwitchProps",
        "Match",
        "MatchProps",
        "ErrorBoundary",
        "ErrorBoundaryProps",
        "Suspense",
        "SuspenseProps",
        "Resource",
        "TaskHandle",
        "Task",
        "createTask",
        "resource",
        "transition",
        "startTransition",
        "renderToString",
        "Portal",
        "PortalProps",
        "untrack",
        "fetchJson",
        "postJson",
    ] {
        assert!(
            crate::module_loader::native_export_analysis_info("tyrus:web", name).is_some(),
            "expected `{name}` to be exported by tyrus:web"
        );
    }
}

#[test]
fn lucide_icon_module_exports_the_starter_icons_as_components() {
    for name in ["Minus", "Plus", "ScreenShare"] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:icons/lucide", name)
            .unwrap_or_else(|| panic!("expected `{name}` to be exported by tyrus:icons/lucide"));
        let Type::Function { params, ret } = info.ty else {
            panic!("`{name}` should have a callable component signature");
        };
        assert_eq!(ret.as_ref(), &Type::Named("VNode".to_string()));
        let [Type::Object(fields)] = params.as_slice() else {
            panic!("`{name}` should accept one icon props object");
        };
        for prop in [
            "size",
            "width",
            "height",
            "color",
            "strokeWidth",
            "class",
            "ariaLabel",
            "ariaHidden",
        ] {
            assert!(
                fields
                    .iter()
                    .any(|field| field.name == prop && field.optional),
                "`{name}` should expose optional `{prop}`"
            );
        }
        assert_eq!(
            fields.iter().find(|field| field.name == "size").unwrap().ty,
            Type::Union(vec![Type::I32, Type::Str])
        );
        assert_eq!(
            fields
                .iter()
                .find(|field| field.name == "strokeWidth")
                .unwrap()
                .ty,
            Type::F64
        );
    }
}

#[test]
fn lucide_icon_module_resolves_pascal_case_names_as_components() {
    for (name, target) in [
        (
            "SquareArrowLeftEnter",
            "__tyrus_module_lucide_square_arrow_left_enter",
        ),
        ("Heading1", "__tyrus_module_lucide_heading_1"),
        ("Heading2", "__tyrus_module_lucide_heading_2"),
        ("Heading3", "__tyrus_module_lucide_heading_3"),
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:icons/lucide", name)
            .expect("PascalCase Lucide icon names should resolve dynamically");
        assert_eq!(
            crate::module_loader::native_export_target("tyrus:icons/lucide", name).as_deref(),
            Some(target)
        );
        let Type::Function { ret, .. } = info.ty else {
            panic!("dynamic Lucide exports should be callable components");
        };
        assert_eq!(ret.as_ref(), &Type::Named("VNode".to_string()));
    }
    assert!(
        crate::module_loader::native_export_analysis_info("tyrus:icons/lucide", "minus").is_none(),
        "Lucide imports must use PascalCase names"
    );
    assert!(
        crate::module_loader::native_export_analysis_info("tyrus:icons/lucide", "Heading-1")
            .is_none(),
        "Lucide imports must use PascalCase names without separators"
    );
}

#[test]
fn safe_html_constructors_and_raw_html_require_the_opaque_type() {
    let safe_html = Type::Named("SafeHtml".to_string());
    for (name, expected_params, expected_ret) in [
        ("sanitizeHtml", vec![Type::Str], safe_html.clone()),
        ("escapeHtmlToSafeHtml", vec![Type::Str], safe_html.clone()),
        (
            "unsafeRawHtml",
            vec![safe_html.clone()],
            Type::Named("VNode".to_string()),
        ),
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", name)
            .expect("safe HTML export");
        let Type::Function { params, ret } = info.ty else {
            panic!("{name} must be a function");
        };
        assert_eq!(params, expected_params, "{name} parameters");
        assert_eq!(*ret, expected_ret, "{name} return type");
    }
}

#[test]
fn web_json_fetch_helpers_return_promise_result_with_web_error() {
    for name in [
        "fetchJson",
        "postJson",
        "putJson",
        "patchJson",
        "deleteJson",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", name)
            .expect("JSON fetch helper export");
        let Type::GenericFunction { ret, .. } = info.ty else {
            panic!("{name} must be generic");
        };
        let Type::Apply {
            name: promise,
            args,
        } = ret.as_ref()
        else {
            panic!("{name} must return Promise");
        };
        assert_eq!(promise, "Promise");
        assert!(matches!(
            args.as_slice(),
            [Type::Result { success: _, error }]
                if **error == Type::Named("WebError".to_string())
        ));
    }

    let fetch_text = crate::module_loader::native_export_analysis_info("tyrus:web", "fetchText")
        .expect("fetchText export");
    let Type::Function { ret, .. } = fetch_text.ty else {
        panic!("fetchText must be a function");
    };
    let Type::Apply { name, args } = ret.as_ref() else {
        panic!("fetchText must return Promise");
    };
    assert_eq!(name, "Promise");
    assert!(
        matches!(args.as_slice(), [Type::Result { success, error }] if **success == Type::Str && **error == Type::Named("WebError".to_string()))
    );
}

#[test]
fn web_clipboard_and_permission_helpers_return_structured_results() {
    for (name, success_type) in [
        ("clipboardWriteText", Type::Void),
        ("clipboardReadText", Type::Str),
        ("copyToClipboard", Type::Bool),
        ("readFromClipboard", Type::Str),
        ("copyElementText", Type::Bool),
        ("clipboardWriteBlob", Type::Bool),
        ("requestNotificationPermission", Type::Str),
        ("queryPermission", Type::Str),
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", name)
            .expect("clipboard helper export");
        assert!(
            info.throws.is_empty(),
            "{name} must return a fulfilled Result"
        );
        let Type::Function { ret, .. } = info.ty else {
            panic!("{name} must be a function");
        };
        let Type::Apply {
            name: promise,
            args,
        } = ret.as_ref()
        else {
            panic!("{name} must return Promise");
        };
        assert_eq!(promise, "Promise");
        assert!(matches!(
            args.as_slice(),
            [Type::Result { success, error }]
                if **success == success_type && **error == Type::Named("WebError".to_string())
        ));
    }
}

#[test]
fn web_image_transform_helpers_return_structured_results() {
    for name in ["resizeImage", "cropImage"] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", name)
            .expect("image transform export");
        assert!(
            info.throws.is_empty(),
            "{name} must return a fulfilled Result"
        );
        let Type::Function { ret, .. } = info.ty else {
            panic!("{name} must be a function");
        };
        let Type::Apply {
            name: promise,
            args,
        } = ret.as_ref()
        else {
            panic!("{name} must return Promise");
        };
        assert_eq!(promise, "Promise");
        assert!(matches!(
            args.as_slice(),
            [Type::Result { success, error }]
                if **success == Type::Str && **error == Type::Named("WebError".to_string())
        ));
    }
}

#[test]
fn web_canvas_recorder_action_returns_structured_result() {
    let info =
        crate::module_loader::native_export_analysis_info("tyrus:web", "createCanvasRecorder")
            .expect("canvas recorder export");
    let Type::Function { ret, .. } = info.ty else {
        panic!("createCanvasRecorder must be a function");
    };
    let Type::Function {
        ret: action_ret, ..
    } = ret.as_ref()
    else {
        panic!("createCanvasRecorder must return an action function");
    };
    let Type::Apply { name, args } = action_ret.as_ref() else {
        panic!("the canvas recorder action must return Promise");
    };
    assert_eq!(name, "Promise");
    assert!(matches!(
        args.as_slice(),
        [Type::Result { success, error }]
            if **success == Type::Str && **error == Type::Named("WebError".to_string())
    ));
}

#[test]
fn web_switch_and_match_props_interfaces() {
    let switch_props =
        crate::module_loader::native_export_analysis_info("tyrus:web", "SwitchProps")
            .expect("SwitchProps export");
    let switch_fields = switch_props
        .interface_fields
        .expect("SwitchProps interface fields");
    assert_eq!(switch_fields.len(), 1);
    assert_eq!(switch_fields[0].name, "fallback");
    assert!(switch_fields[0].optional);

    let match_props = crate::module_loader::native_export_analysis_info("tyrus:web", "MatchProps")
        .expect("MatchProps export");
    let match_fields = match_props
        .interface_fields
        .expect("MatchProps interface fields");
    assert_eq!(match_fields.len(), 1);
    assert_eq!(match_fields[0].name, "when");
    assert!(!match_fields[0].optional);
    assert_eq!(match_fields[0].ty, Type::Bool);
}

#[test]
fn web_error_boundary_and_props_interfaces() {
    let boundary_props =
        crate::module_loader::native_export_analysis_info("tyrus:web", "ErrorBoundaryProps")
            .expect("ErrorBoundaryProps export");
    let boundary_fields = boundary_props
        .interface_fields
        .expect("ErrorBoundaryProps interface fields");
    assert_eq!(boundary_fields.len(), 1);
    assert_eq!(boundary_fields[0].name, "fallback");
    assert!(boundary_fields[0].optional);
}

#[test]
fn web_suspense_and_props_interfaces() {
    let suspense_props =
        crate::module_loader::native_export_analysis_info("tyrus:web", "SuspenseProps")
            .expect("SuspenseProps export");
    let suspense_fields = suspense_props
        .interface_fields
        .expect("SuspenseProps interface fields");
    assert_eq!(suspense_fields.len(), 1);
    assert_eq!(suspense_fields[0].name, "fallback");
    assert!(suspense_fields[0].optional);
}

#[test]
fn web_transition_and_render_to_string_exports() {
    let trans = crate::module_loader::native_export_analysis_info("tyrus:web", "transition")
        .expect("transition export");
    let Type::Function { ret, .. } = trans.ty else {
        panic!("transition should be a function");
    };
    let Type::Tuple(items) = ret.as_ref() else {
        panic!("transition should return its pending accessor and dispatcher");
    };
    assert!(matches!(
        items.get(1),
        Some(Type::Function { params, ret })
            if matches!(params.first(), Some(Type::Function { ret, .. }) if **ret == Type::Unknown)
                && matches!(ret.as_ref(), Type::Apply { name, args } if name == "Promise" && args == &[Type::Void])
    ));

    let start_trans =
        crate::module_loader::native_export_analysis_info("tyrus:web", "startTransition")
            .expect("startTransition export");
    assert!(matches!(
        start_trans.ty,
        Type::Function { params, ret }
            if matches!(params.first(), Some(Type::Function { ret, .. }) if **ret == Type::Unknown)
                && matches!(ret.as_ref(), Type::Apply { name, args } if name == "Promise" && args == &[Type::Void])
    ));

    let render_str =
        crate::module_loader::native_export_analysis_info("tyrus:web", "renderToString")
            .expect("renderToString export");
    assert!(matches!(
        render_str.ty,
        Type::Function { ret, .. } if *ret == Type::Str
    ));
}

#[test]
fn web_portal_and_untrack_exports() {
    let portal_props =
        crate::module_loader::native_export_analysis_info("tyrus:web", "PortalProps")
            .expect("PortalProps export");
    let portal_fields = portal_props
        .interface_fields
        .expect("PortalProps interface fields");
    assert_eq!(portal_fields.len(), 1);
    assert_eq!(portal_fields[0].name, "mount");
    assert!(portal_fields[0].optional);

    let untrack_info = crate::module_loader::native_export_analysis_info("tyrus:web", "untrack")
        .expect("untrack export");
    assert!(matches!(untrack_info.ty, Type::GenericFunction { .. }));
}

#[test]
fn web_dynamic_and_create_root_exports() {
    let dynamic_props =
        crate::module_loader::native_export_analysis_info("tyrus:web", "DynamicProps")
            .expect("DynamicProps export");
    let dynamic_fields = dynamic_props
        .interface_fields
        .expect("DynamicProps interface fields");
    assert_eq!(dynamic_fields.len(), 1);
    assert_eq!(dynamic_fields[0].name, "component");
    assert!(!dynamic_fields[0].optional);

    let dynamic_comp = crate::module_loader::native_export_analysis_info("tyrus:web", "Dynamic")
        .expect("Dynamic export");
    assert!(matches!(dynamic_comp.ty, Type::Function { .. }));

    let create_root_info =
        crate::module_loader::native_export_analysis_info("tyrus:web", "createRoot")
            .expect("createRoot export");
    match create_root_info.ty {
        Type::GenericFunction { params, .. } => {
            assert_eq!(params.len(), 1);
            assert!(matches!(&params[0], Type::Function { params, .. } if params.len() == 2));
        }
        other => panic!("createRoot must remain generic, got {other:?}"),
    }
}

#[test]
fn web_router_accepts_an_optional_base_path() {
    let router = crate::module_loader::native_export_analysis_info("tyrus:web", "Router")
        .expect("Router export");
    match router.ty {
        Type::Function { params, .. } => match &params[0] {
            Type::Object(fields) => {
                assert_eq!(fields.len(), 1);
                assert_eq!(fields[0].name, "base");
                assert!(fields[0].optional);
                assert_eq!(fields[0].ty, Type::Str);
            }
            other => panic!("Router props must be an inline object, got {other:?}"),
        },
        other => panic!("Router must be a function component, got {other:?}"),
    }
}

#[test]
fn web_storage_cookies_and_meta_exports() {
    for op in [
        "getSessionItem",
        "setSessionItem",
        "removeSessionItem",
        "clearSession",
        "setMeta",
        "getCookie",
        "setCookie",
        "removeCookie",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", op)
            .unwrap_or_else(|| panic!("{op} must be exported"));
        assert!(matches!(info.ty, Type::Function { .. }));
    }
}

#[test]
fn web_browser_utilities_exports() {
    for op in [
        "clipboardWriteText",
        "clipboardReadText",
        "requestAnimationFrame",
        "cancelAnimationFrame",
        "performanceNow",
        "scrollTo",
        "scrollBy",
        "isOnline",
        "vibrate",
        "prefersColorScheme",
        "prefersReducedMotion",
        "setCssVariable",
        "getCssVariable",
        "requestFullscreen",
        "exitFullscreen",
        "isFullscreen",
        "requestIdleCallback",
        "cancelIdleCallback",
        "speak",
        "cancelSpeech",
        "share",
        "canShare",
        "requestNotificationPermission",
        "showNotification",
        "setAppBadge",
        "clearAppBadge",
        "windowWidth",
        "windowHeight",
        "windowScrollX",
        "windowScrollY",
        "getCurrentPosition",
        "getBattery",
        "requestWakeLock",
        "releaseWakeLock",
        "broadcastPost",
        "broadcastSubscribe",
        "registerServiceWorker",
        "unregisterServiceWorker",
        "announce",
        "createIntersectionObserver",
        "createResizeObserver",
        "getScreenInfo",
        "getNetworkInfo",
        "getUserAgent",
        "getLanguage",
        "isDocumentVisible",
        "isDocumentFocused",
        "historyBack",
        "historyForward",
        "historyGo",
        "reloadPage",
        "focus",
        "blur",
        "downloadFile",
        "printPage",
        "beep",
        "onShortcut",
        "idbSet",
        "idbGet",
        "idbDelete",
        "idbClear",
        "watchPosition",
        "clearWatch",
        "createWebSocket",
        "createEventSource",
        "createWorker",
        "createMutationObserver",
        "getUserMedia",
        "getDisplayMedia",
        "cachePut",
        "cacheMatch",
        "cacheDelete",
        "windowSize",
        "windowScroll",
        "inViewport",
        "scrollIntoView",
        "cryptoRandomUUID",
        "queryPermission",
        "deviceOrientation",
        "deviceMotion",
        "getSearchParam",
        "setSearchParam",
        "getHash",
        "setHash",
        "measureText",
        "fetchText",
        "base64Encode",
        "base64Decode",
        "encodeUri",
        "decodeUri",
        "createBlobUrl",
        "revokeBlobUrl",
        "onVisibilityChange",
        "onOnlineChange",
        "canvasToDataUrl",
        "getSelectionText",
        "clearSelection",
        "resetForm",
        "getHardwareConcurrency",
        "getDeviceMemory",
        "supportsCss",
        "getStorageEstimate",
        "isStoragePersisted",
        "requestStoragePersistence",
        "getElementRect",
        "animateElement",
        "getSpeechVoices",
        "getScreenOrientation",
        "lockScreenOrientation",
        "unlockScreenOrientation",
        "copyToClipboard",
        "readFromClipboard",
        "addClass",
        "removeClass",
        "toggleClass",
        "hasClass",
        "getElementText",
        "setElementText",
        "getElementValue",
        "setElementValue",
        "getElementAttribute",
        "setElementAttribute",
        "removeElementAttribute",
        "hasElementAttribute",
        "getFormData",
        "serializeForm",
        "playTone",
        "performanceMark",
        "performanceMeasure",
        "clearPerformanceMarks",
        "clearPerformanceMeasures",
        "calculateVirtualWindow",
        "buildUrl",
        "matchRoute",
        "setElementStyle",
        "getElementStyle",
        "insertHtml",
        "removeElement",
        "cryptoDigest",
        "cryptoRandomBytes",
        "formatNumber",
        "formatDateTime",
        "formatRelativeTime",
        "getDevicePixelRatio",
        "isTouchDevice",
        "idbGetAllKeys",
        "idbCount",
        "compressString",
        "decompressString",
        "requestPointerLock",
        "exitPointerLock",
        "isPointerLocked",
        "getGamepadCount",
        "scrollToElement",
        "encodeUriComponent",
        "decodeUriComponent",
        "getReferrer",
        "sleep",
        "playAudio",
        "scrollToTop",
        "scrollToBottom",
        "setDocumentFavicon",
        "getConnectionEffectiveType",
        "getConnectionSaveData",
        "isWebGlSupported",
        "isWebGpuSupported",
        "isWasmSupported",
        "isServiceWorkerSupported",
        "isWebAudioSupported",
        "isIndexedDbSupported",
        "isLocalStorageSupported",
        "isSessionStorageSupported",
        "isNotificationsSupported",
        "isGeolocationSupported",
        "onClickOutside",
        "onHover",
        "createInfiniteScroll",
        "escapeHtml",
        "unescapeHtml",
        "stripHtml",
        "truncate",
        "slugify",
        "hexToRgb",
        "rgbToHex",
        "isDarkColor",
        "adjustBrightness",
        "downloadBlob",
        "setElementStyles",
        "getElementScroll",
        "setElementScroll",
        "isPictureInPictureSupported",
        "isPictureInPictureActive",
        "copyElementText",
        "stopAllAudio",
        "createSpring",
        "createTween",
        "createDraggable",
        "createSwipe",
        "createFocusTrap",
        "createFloating",
        "lockScroll",
        "unlockScroll",
        "measureElement",
        "getAudioFrequencyData",
        "getNetworkType",
        "createHistoryState",
        "createPinchZoom",
        "createHotkeys",
        "createFps",
        "createIdleTimer",
        "createLongPress",
        "createPageLeave",
        "createSound",
        "isPrerender",
        "getPreferredLanguages",
        "createTilt",
        "createRipple",
        "createAudioOscillator",
        "prefetchOnHover",
        "createInteractionTelemetry",
        "createCanvasRecorder",
        "createAdaptiveRate",
        "isLowPowerMode",
        "cryptoHmacSha256",
        "secureErase",
        "computeMetrics",
        "createSyncedStore",
        "serializeSignalSnapshot",
        "restoreSignalSnapshot",
        "createScrollProgress",
        "createMachine",
        "createForm",
        "createFieldValidator",
        "createSortableList",
        "createKeyframeAnimation",
        "createPanZoom",
        "createPeerConnection",
        "getDeviceHeading",
        "calculateGeoDistance",
        "createFileDropZone",
        "clipboardWriteBlob",
        "takePhoto",
        "getAudioInputVolume",
        "isFoldableDevice",
        "isHdrSupported",
        "getDisplayRefreshRate",
        "resizeImage",
        "cropImage",
        "getVisualViewportHeight",
        "isVirtualKeyboardOpen",
        "observeElementSize",
        "observeElementVisibility",
        "getMemoryUsageInfo",
        "showModalDialog",
        "closeModalDialog",
        "isModalDialogOpen",
        "createVirtualList",
        "createLazyImage",
        "createSkeleton",
        "runWorkerTask",
        "createWorkerPool",
        "createSpeechRecognizer",
        "speakText",
        "createSpatialAudio",
        "createBarcodeScanner",
        "extractDominantColor",
        "createGamepad",
        "vibrateDevicePattern",
        "createWheelZoom",
        "createBroadcastChannel",
        "createSharedWorker",
        "getBatteryStatus",
        "getEffectiveBandwidth",
        "getRoundTripTime",
        "createA11yAnnouncer",
        "trapFocusWithin",
        "createClickRipple",
        "supportsCssSelector",
        "getScrollbarWidth",
        "scrollIntoViewSmooth",
        "createScrollSpy",
        "createVirtualScrollWindow",
        "createMediaQueryList",
        "createEyeDropperPicker",
        "isEyeDropperAvailable",
        "createAudioVisualizer",
        "captureElementScreenshot",
        "keepScreenAwake",
        "isScreenWakeLockSupported",
        "sendBeaconData",
        "createSystemNotification",
        "createWebShareTarget",
        "isWebShareSupported",
        "setDocumentCssVariable",
        "createDebounceDispatcher",
        "createThrottleDispatcher",
        "createWebSocketClient",
        "isTouchScreenDevice",
        "createIndexedDbClient",
        "createPointerLock",
        "isPointerLockActive",
        "createIdleCallback",
        "createNetworkBandwidthSampler",
        "createUrlSearchParams",
        "createScrollToOffset",
        "createHighlightSearch",
        "createIntersectionObserverRatio",
        "createClipboardListener",
        "createFileDropReader",
        "createBeforeUnloadPrompt",
        "isOnlineConnection",
        "createFontLoader",
        "isFontAvailable",
        "createCookieStore",
        "createDomMutationWatcher",
        "getDeviceCpuCores",
        "createWorkerTaskQueue",
        "createPageVisibilityTracker",
        "createScreenOrientationLock",
        "unlockScreenOrientationLock",
        "createCssClassToggle",
        "createHoverCard",
        "createLongPressListener",
        "createClickAwayListener",
        "createSessionStorageStore",
        "createLocalStorageStore",
        "createFpsMeter",
        "createFocusTrapContainer",
        "createSmoothScrollTop",
        "createSmoothScrollBottom",
        "createDynamicFavicon",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", op)
            .unwrap_or_else(|| panic!("{op} must be exported"));
        assert!(matches!(info.ty, Type::Function { .. }));
    }

    for op in [
        "createContext",
        "createStore",
        "createSignal",
        "createMemo",
        "createEffect",
        "putJson",
        "patchJson",
        "deleteJson",
        "watch",
        "createPrevious",
        "createSignalHistory",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", op)
            .unwrap_or_else(|| panic!("{op} must be exported"));
        assert!(matches!(info.ty, Type::GenericFunction { .. }));
    }

    for interface_name in [
        "GeoPosition",
        "BatteryInfo",
        "ScreenInfo",
        "NetworkInfo",
        "DragEvent",
        "TouchEvent",
        "FocusEvent",
        "StorageEstimate",
        "DomRect",
        "VirtualWindow",
    ] {
        let info = crate::module_loader::native_export_analysis_info("tyrus:web", interface_name)
            .unwrap_or_else(|| panic!("{interface_name} must be exported"));
        assert!(info.interface_fields.is_some());
    }
}
