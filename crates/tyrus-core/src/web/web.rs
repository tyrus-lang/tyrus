use crate::ast::*;
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;
use crate::span::Span;

// Runtime function targets for the signal engine.
pub const SIGNAL_NEW_TARGET: &str = "__tyrus_web_signal_new";
pub const SIGNAL_GET_TARGET: &str = "__tyrus_web_signal_get";
pub const SIGNAL_SET_TARGET: &str = "__tyrus_web_signal_set";
pub const COMPUTED_TARGET: &str = "__tyrus_web_computed";
pub const EFFECT_TARGET: &str = "__tyrus_web_effect";
pub const MOUNT_TARGET: &str = "__tyrus_web_mount";
pub const RAW_HTML_TARGET: &str = "__tyrus_web_raw_html";
pub const CREATE_ELEMENT_TARGET: &str = "__tyrus_web_create_element";
pub const CREATE_TEXT_TARGET: &str = "__tyrus_web_create_text";
pub const CREATE_FRAGMENT_TARGET: &str = "__tyrus_web_create_fragment";

fn web_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn web_optional_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: true,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

/// Fields for the `WebError` interface: `{ code: string, message: string }`.
pub fn web_error_fields() -> Vec<Field> {
    vec![
        web_field("code", Type::Str),
        web_field("message", Type::Str),
    ]
}

/// Fields for the `VNode` interface (opaque virtual DOM node).
///
/// `VNode` is intentionally opaque to user code: the fields listed here
/// are internal handles consumed by `mount`, the reconciler and SSR.
/// User code never reads or writes them directly.
pub fn vnode_fields() -> Vec<Field> {
    vec![
        web_field("tag", Type::Str),
        web_optional_field(
            "children",
            Type::Array(Box::new(Type::Named("VNode".to_string()))),
        ),
    ]
}

/// The `signal` function type.
///
/// Signature: `signal<T>(initial: T) -> [T, (value: T) -> void]`
///
/// The compiler desugars the destructuring:
///   `const [count, setCount] = signal(0);`
/// so that `count` is typed `Signal<i32>` (direct reads auto-subscribe)
/// and `setCount` is typed `(i32) -> void`.
///
/// At the type-system level, `signal` returns a tuple `[Signal<T>, SetSignal<T>]`.
/// During code generation the compiler lowers reads of a `Signal<T>` binding
/// to `SIGNAL_GET_TARGET` calls and writes (including `count++`) to
/// `SIGNAL_SET_TARGET` calls.
fn signal_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Tuple(vec![
            Type::Apply {
                name: "Signal".to_string(),
                args: vec![Type::Generic("T".to_string())],
            },
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `computed` function type.
///
/// Signature: `computed<T>(fn: () -> T) -> Signal<T>`
fn computed_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Apply {
            name: "Signal".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}

/// The `effect` function type.
///
/// Signature: `effect(fn: () -> void) -> void`
fn effect_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `mount` function type.
///
/// Signature: `mount(selector: string, root: VNode) -> void`
fn mount_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Named("VNode".to_string())],
        ret: Box::new(Type::Void),
    }
}

/// The `rawHtml` function type.
///
/// Signature: `rawHtml(html: string) -> VNode`
///
/// Bypasses the auto-escaping that the compiler applies to `{expr}` in
/// HTML templates. The caller is responsible for ensuring the content is
/// safe; the name itself signals the danger.
fn raw_html_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createElement` function type (internal, used by the compiler).
///
/// Signature: `createElement(tag: string, props: any, ...children: VNode[]) -> VNode`
fn create_element_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Unknown,
            Type::Array(Box::new(Type::Named("VNode".to_string()))),
        ],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createText` function type (internal, used by the compiler).
///
/// Signature: `createText(value: string) -> VNode`
fn create_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createFragment` function type (internal, used by the compiler).
///
/// Signature: `createFragment(...children: VNode[]) -> VNode`
fn create_fragment_type() -> Type {
    Type::Function {
        params: vec![Type::Array(Box::new(Type::Named("VNode".to_string())))],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// Export table for the `tyrus:web` module.
///
/// Public API:
///   - `signal<T>(initial: T) -> [Signal<T>, (T) -> void]`
///   - `computed<T>(fn: () -> T) -> Signal<T>`
///   - `effect(fn: () -> void) -> void`
///   - `mount(selector: string, root: VNode) -> void`
///   - `rawHtml(html: string) -> VNode`
///   - `VNode` (interface)
///   - `WebError` (interface: `{ code: string, message: string }`)
///
/// Internal (emitted by the compiler, not imported by user code):
///   - `createElement`, `createText`, `createFragment`
pub(crate) fn web_builtins() -> HashMap<String, ExportInfo> {
    [
        (
            "signal".to_string(),
            ExportInfo {
                target: SIGNAL_NEW_TARGET.to_string(),
                ty: signal_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "computed".to_string(),
            ExportInfo {
                target: COMPUTED_TARGET.to_string(),
                ty: computed_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "effect".to_string(),
            ExportInfo {
                target: EFFECT_TARGET.to_string(),
                ty: effect_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "mount".to_string(),
            ExportInfo {
                target: MOUNT_TARGET.to_string(),
                ty: mount_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "rawHtml".to_string(),
            ExportInfo {
                target: RAW_HTML_TARGET.to_string(),
                ty: raw_html_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "VNode".to_string(),
            ExportInfo {
                target: "VNode".to_string(),
                ty: Type::Named("VNode".to_string()),
                interface_fields: Some(vnode_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Signal".to_string(),
            ExportInfo {
                target: "Signal".to_string(),
                ty: Type::Generic("T".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: Some(Type::Generic("T".to_string())),
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "WebError".to_string(),
            ExportInfo {
                target: "WebError".to_string(),
                ty: Type::Named("WebError".to_string()),
                interface_fields: Some(web_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        // Internal functions emitted by the compiler for HTML template
        // desugaring.  User code never imports these directly.
        (
            "createElement".to_string(),
            ExportInfo {
                target: CREATE_ELEMENT_TARGET.to_string(),
                ty: create_element_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createText".to_string(),
            ExportInfo {
                target: CREATE_TEXT_TARGET.to_string(),
                ty: create_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createFragment".to_string(),
            ExportInfo {
                target: CREATE_FRAGMENT_TARGET.to_string(),
                ty: create_fragment_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
    ]
    .into_iter()
    .collect()
}
