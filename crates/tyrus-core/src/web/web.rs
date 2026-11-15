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
pub const ON_MOUNT_TARGET: &str = "__tyrus_web_on_mount";
pub const ON_CLEANUP_TARGET: &str = "__tyrus_web_on_cleanup";
pub const MOUNT_TARGET: &str = "__tyrus_web_mount";
pub const RAW_HTML_TARGET: &str = "__tyrus_web_raw_html";
pub const CREATE_ELEMENT_TARGET: &str = "__tyrus_web_create_element";
pub const CREATE_TEXT_TARGET: &str = "__tyrus_web_create_text";
pub const CREATE_FRAGMENT_TARGET: &str = "__tyrus_web_create_fragment";
pub const LOAD_WASM_TARGET: &str = "__tyrus_web_load_wasm";
pub const SET_INTERVAL_TARGET: &str = "__tyrus_web_set_interval";
pub const CLEAR_INTERVAL_TARGET: &str = "__tyrus_web_clear_interval";
pub const SET_TIMEOUT_TARGET: &str = "__tyrus_web_set_timeout";
pub const CLEAR_TIMEOUT_TARGET: &str = "__tyrus_web_clear_timeout";
pub const SET_TITLE_TARGET: &str = "__tyrus_web_set_title";
pub const BATCH_TARGET: &str = "__tyrus_web_batch";
pub const GET_STORAGE_ITEM_TARGET: &str = "__tyrus_web_get_storage_item";
pub const SET_STORAGE_ITEM_TARGET: &str = "__tyrus_web_set_storage_item";
pub const REMOVE_STORAGE_ITEM_TARGET: &str = "__tyrus_web_remove_storage_item";
pub const CLEAR_STORAGE_TARGET: &str = "__tyrus_web_clear_storage";
pub const FETCH_JSON_TARGET: &str = "__tyrus_web_fetch_json";
pub const POST_JSON_TARGET: &str = "__tyrus_web_post_json";
pub const SUSPENSE_TARGET: &str = "__tyrus_web_Suspense";
pub const RESOURCE_TARGET: &str = "__tyrus_web_resource";
pub const TRANSITION_TARGET: &str = "__tyrus_web_transition";
pub const START_TRANSITION_TARGET: &str = "__tyrus_web_start_transition";
pub const RENDER_TO_STRING_TARGET: &str = "__tyrus_web_render_to_string";
pub const UNTRACK_TARGET: &str = "__tyrus_web_untrack";
pub const PORTAL_TARGET: &str = "__tyrus_web_Portal";
pub const DYNAMIC_TARGET: &str = "__tyrus_web_Dynamic";
pub const CREATE_ROOT_TARGET: &str = "__tyrus_web_create_root";
pub const GET_SESSION_ITEM_TARGET: &str = "__tyrus_web_get_session_item";
pub const SET_SESSION_ITEM_TARGET: &str = "__tyrus_web_set_session_item";
pub const REMOVE_SESSION_ITEM_TARGET: &str = "__tyrus_web_remove_session_item";
pub const CLEAR_SESSION_TARGET: &str = "__tyrus_web_clear_session";
pub const SET_META_TARGET: &str = "__tyrus_web_set_meta";
pub const GET_COOKIE_TARGET: &str = "__tyrus_web_get_cookie";
pub const SET_COOKIE_TARGET: &str = "__tyrus_web_set_cookie";
pub const REMOVE_COOKIE_TARGET: &str = "__tyrus_web_remove_cookie";
pub const CLIPBOARD_WRITE_TEXT_TARGET: &str = "__tyrus_web_clipboard_write_text";
pub const CLIPBOARD_READ_TEXT_TARGET: &str = "__tyrus_web_clipboard_read_text";
pub const REQUEST_ANIMATION_FRAME_TARGET: &str = "__tyrus_web_request_animation_frame";
pub const CANCEL_ANIMATION_FRAME_TARGET: &str = "__tyrus_web_cancel_animation_frame";
pub const PERFORMANCE_NOW_TARGET: &str = "__tyrus_web_performance_now";
pub const SCROLL_TO_TARGET: &str = "__tyrus_web_scroll_to";
pub const SCROLL_BY_TARGET: &str = "__tyrus_web_scroll_by";
pub const IS_ONLINE_TARGET: &str = "__tyrus_web_is_online";
pub const VIBRATE_TARGET: &str = "__tyrus_web_vibrate";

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

/// Fields for the `EventTarget` interface: `{ value: string, checked?: bool, name?: string }`.
pub fn event_target_fields() -> Vec<Field> {
    vec![
        web_field("value", Type::Str),
        web_optional_field("checked", Type::Bool),
        web_optional_field("name", Type::Str),
    ]
}

/// Fields for the `FormEvent` interface: `{ target: EventTarget, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn form_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `MouseEvent` interface: `{ target: EventTarget, clientX: i32, clientY: i32, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn mouse_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_field("clientX", Type::I32),
        web_field("clientY", Type::I32),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

/// Fields for the `KeyboardEvent` interface: `{ target: EventTarget, key: string, code: string, preventDefault?: () -> void, stopPropagation?: () -> void }`.
pub fn keyboard_event_fields() -> Vec<Field> {
    vec![
        web_field("target", Type::Named("EventTarget".to_string())),
        web_field("key", Type::Str),
        web_field("code", Type::Str),
        web_optional_field(
            "preventDefault",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
        web_optional_field(
            "stopPropagation",
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ),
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
            Type::Generic("T".to_string()),
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `computed` function type.
///
/// Signature: `computed<T>(fn: () -> T) -> T`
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
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `effect` function type.
///
/// Signature: `effect<T>(fn: () -> T) -> void`
fn effect_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `onMount` function type.
///
/// Signature: `onMount<T>(fn: () -> T) -> void`
fn on_mount_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `onCleanup` function type.
///
/// Signature: `onCleanup(fn: () -> void) -> void`
fn on_cleanup_type() -> Type {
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

/// A generic component function type: `(props: unknown) -> VNode`.
fn component_type() -> Type {
    Type::Function {
        params: vec![Type::Unknown],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// An optional or parameterless component function type: `() -> VNode`.
fn optional_component_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `navigate` function type: `(to: string) -> void`.
fn navigate_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `params` (and alias `useParams`) function type: `() -> unknown`.
fn params_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Unknown),
    }
}

/// The `location` (and alias `useLocation`) function type: `() -> unknown`.
fn location_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Unknown),
    }
}

/// The `loadWasm` function type.
///
/// Signature: `loadWasm<T>(url: string) -> Promise<T>`
fn load_wasm_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}

/// The `setInterval` and `setTimeout` function type: `(fn: () -> void, ms: i32) -> i32`.
fn timer_schedule_type() -> Type {
    Type::Function {
        params: vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
            Type::I32,
        ],
        ret: Box::new(Type::I32),
    }
}

/// The `clearInterval` and `clearTimeout` function type: `(id: i32) -> void`.
fn timer_clear_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `setTitle` function type: `(title: string) -> void`.
fn set_title_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Fields for the `RouteProps` interface: `{ path: string, component?: unknown, element?: unknown, params?: unknown }`.
pub fn route_props_fields() -> Vec<Field> {
    vec![
        web_field("path", Type::Str),
        web_optional_field("component", Type::Unknown),
        web_optional_field("element", Type::Unknown),
        web_optional_field("params", Type::Unknown),
    ]
}

/// Fields for the `LinkProps` interface: `{ to: string, class?: string, onClick?: unknown }`.
pub fn link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("onClick", Type::Unknown),
    ]
}

/// Fields for the `NavLinkProps` interface: `{ to: string, class?: string, activeClass?: string, onClick?: unknown }`.
pub fn nav_link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("activeClass", Type::Str),
        web_optional_field("onClick", Type::Unknown),
    ]
}

/// Fields for the `ShowProps` interface: `{ when: boolean, fallback?: unknown }`.
pub fn show_props_fields() -> Vec<Field> {
    vec![
        web_field("when", Type::Bool),
        web_optional_field("fallback", Type::Unknown),
    ]
}

/// Fields for the `ForProps` interface: `{ each: unknown, fallback?: unknown }`.
pub fn for_props_fields() -> Vec<Field> {
    vec![
        web_field("each", Type::Unknown),
        web_optional_field("fallback", Type::Unknown),
    ]
}

/// Fields for the `SwitchProps` interface: `{ fallback?: unknown }`.
pub fn switch_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `MatchProps` interface: `{ when: boolean }`.
pub fn match_props_fields() -> Vec<Field> {
    vec![web_field("when", Type::Bool)]
}

/// Fields for the `ErrorBoundaryProps` interface: `{ fallback?: unknown }`.
pub fn error_boundary_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `SuspenseProps` interface: `{ fallback?: unknown }`.
pub fn suspense_props_fields() -> Vec<Field> {
    vec![web_optional_field("fallback", Type::Unknown)]
}

/// Fields for the `PortalProps` interface: `{ mount?: unknown }`.
pub fn portal_props_fields() -> Vec<Field> {
    vec![web_optional_field("mount", Type::Unknown)]
}

/// Fields for the `DynamicProps` interface: `{ component: unknown }`.
pub fn dynamic_props_fields() -> Vec<Field> {
    vec![web_field("component", Type::Unknown)]
}

/// The `createRoot` function type: `<T>(fn: (dispose: () => void) => T) -> T`.
fn create_root_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: vec![Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            }],
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `resource` function type: `<T>(fetcher: () => Promise<T>) -> [T, () => void]`.
fn resource_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Generic("T".to_string())],
            }),
        }],
        ret: Box::new(Type::Tuple(vec![
            Type::Generic("T".to_string()),
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `fetchJson` function type: `<T>(url: string) -> Promise<T>`.
fn fetch_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}

/// The `postJson` function type: `<T>(url: string, body: unknown) -> Promise<T>`.
fn post_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str, Type::Unknown],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Generic("T".to_string())],
        }),
    }
}

/// The `batch` function type: `<T>(fn: () -> T) -> T`.
fn batch_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `untrack` function type: `<T>(fn: () -> T) -> T`.
fn untrack_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `getStorageItem` function type: `(key: string) -> string?`.
fn get_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// The `setStorageItem` function type: `(key: string, value: string) -> void`.
fn set_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `removeStorageItem` function type: `(key: string) -> void`.
fn remove_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `clearStorage` function type: `() -> void`.
fn clear_storage_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `clipboardWriteText` function type: `(text: string) -> Promise<void>`.
fn clipboard_write_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Void],
        }),
    }
}

/// The `clipboardReadText` function type: `() -> Promise<string>`.
fn clipboard_read_text_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Str],
        }),
    }
}

/// The `requestAnimationFrame` function type: `(fn: () => void) -> i32`.
fn request_animation_frame_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `performanceNow` function type: `() -> f64`.
fn performance_now_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// The `scrollTo` and `scrollBy` function type: `(x: i32, y: i32) -> void`.
fn scroll_coord_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `isOnline` function type: `() -> bool`.
fn is_online_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `vibrate` function type: `(durationMs: i32) -> bool`.
fn vibrate_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Bool),
    }
}

/// The `transition` function type: `() -> [() => bool, (fn: () => void) => void]`.
fn transition_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Bool),
            },
            Type::Function {
                params: vec![Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                }],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `startTransition` function type: `(fn: () => void) => void`.
fn start_transition_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Void),
    }
}

/// The `renderToString` function type: `(vnode: VNode) -> string`.
fn render_to_string_type() -> Type {
    Type::Function {
        params: vec![Type::Named("VNode".to_string())],
        ret: Box::new(Type::Str),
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
            "onMount".to_string(),
            ExportInfo {
                target: ON_MOUNT_TARGET.to_string(),
                ty: on_mount_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "onCleanup".to_string(),
            ExportInfo {
                target: ON_CLEANUP_TARGET.to_string(),
                ty: on_cleanup_type(),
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
        // SPA Declarative Router exports
        (
            "Router".to_string(),
            ExportInfo {
                target: "Router".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Routes".to_string(),
            ExportInfo {
                target: "Routes".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Route".to_string(),
            ExportInfo {
                target: "Route".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Link".to_string(),
            ExportInfo {
                target: "Link".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "NavLink".to_string(),
            ExportInfo {
                target: "NavLink".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Outlet".to_string(),
            ExportInfo {
                target: "Outlet".to_string(),
                ty: optional_component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "navigate".to_string(),
            ExportInfo {
                target: "navigate".to_string(),
                ty: navigate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "params".to_string(),
            ExportInfo {
                target: "params".to_string(),
                ty: params_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "location".to_string(),
            ExportInfo {
                target: "location".to_string(),
                ty: location_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "useParams".to_string(),
            ExportInfo {
                target: "useParams".to_string(),
                ty: params_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "useLocation".to_string(),
            ExportInfo {
                target: "useLocation".to_string(),
                ty: location_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "RouteProps".to_string(),
            ExportInfo {
                target: "RouteProps".to_string(),
                ty: Type::Named("RouteProps".to_string()),
                interface_fields: Some(route_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "LinkProps".to_string(),
            ExportInfo {
                target: "LinkProps".to_string(),
                ty: Type::Named("LinkProps".to_string()),
                interface_fields: Some(link_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "NavLinkProps".to_string(),
            ExportInfo {
                target: "NavLinkProps".to_string(),
                ty: Type::Named("NavLinkProps".to_string()),
                interface_fields: Some(nav_link_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "loadWasm".to_string(),
            ExportInfo {
                target: LOAD_WASM_TARGET.to_string(),
                ty: load_wasm_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "FormEvent".to_string(),
            ExportInfo {
                target: "FormEvent".to_string(),
                ty: Type::Named("FormEvent".to_string()),
                interface_fields: Some(form_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "EventTarget".to_string(),
            ExportInfo {
                target: "EventTarget".to_string(),
                ty: Type::Named("EventTarget".to_string()),
                interface_fields: Some(event_target_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "MouseEvent".to_string(),
            ExportInfo {
                target: "MouseEvent".to_string(),
                ty: Type::Named("MouseEvent".to_string()),
                interface_fields: Some(mouse_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "KeyboardEvent".to_string(),
            ExportInfo {
                target: "KeyboardEvent".to_string(),
                ty: Type::Named("KeyboardEvent".to_string()),
                interface_fields: Some(keyboard_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setInterval".to_string(),
            ExportInfo {
                target: SET_INTERVAL_TARGET.to_string(),
                ty: timer_schedule_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearInterval".to_string(),
            ExportInfo {
                target: CLEAR_INTERVAL_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setTimeout".to_string(),
            ExportInfo {
                target: SET_TIMEOUT_TARGET.to_string(),
                ty: timer_schedule_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearTimeout".to_string(),
            ExportInfo {
                target: CLEAR_TIMEOUT_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setTitle".to_string(),
            ExportInfo {
                target: SET_TITLE_TARGET.to_string(),
                ty: set_title_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "batch".to_string(),
            ExportInfo {
                target: BATCH_TARGET.to_string(),
                ty: batch_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Show".to_string(),
            ExportInfo {
                target: "Show".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ShowProps".to_string(),
            ExportInfo {
                target: "ShowProps".to_string(),
                ty: Type::Named("ShowProps".to_string()),
                interface_fields: Some(show_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getStorageItem".to_string(),
            ExportInfo {
                target: GET_STORAGE_ITEM_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setStorageItem".to_string(),
            ExportInfo {
                target: SET_STORAGE_ITEM_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeStorageItem".to_string(),
            ExportInfo {
                target: REMOVE_STORAGE_ITEM_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearStorage".to_string(),
            ExportInfo {
                target: CLEAR_STORAGE_TARGET.to_string(),
                ty: clear_storage_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getSessionItem".to_string(),
            ExportInfo {
                target: GET_SESSION_ITEM_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setSessionItem".to_string(),
            ExportInfo {
                target: SET_SESSION_ITEM_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeSessionItem".to_string(),
            ExportInfo {
                target: REMOVE_SESSION_ITEM_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clearSession".to_string(),
            ExportInfo {
                target: CLEAR_SESSION_TARGET.to_string(),
                ty: clear_storage_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setMeta".to_string(),
            ExportInfo {
                target: SET_META_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "getCookie".to_string(),
            ExportInfo {
                target: GET_COOKIE_TARGET.to_string(),
                ty: get_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "setCookie".to_string(),
            ExportInfo {
                target: SET_COOKIE_TARGET.to_string(),
                ty: set_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "removeCookie".to_string(),
            ExportInfo {
                target: REMOVE_COOKIE_TARGET.to_string(),
                ty: remove_storage_item_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clipboardWriteText".to_string(),
            ExportInfo {
                target: CLIPBOARD_WRITE_TEXT_TARGET.to_string(),
                ty: clipboard_write_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "clipboardReadText".to_string(),
            ExportInfo {
                target: CLIPBOARD_READ_TEXT_TARGET.to_string(),
                ty: clipboard_read_text_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "requestAnimationFrame".to_string(),
            ExportInfo {
                target: REQUEST_ANIMATION_FRAME_TARGET.to_string(),
                ty: request_animation_frame_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "cancelAnimationFrame".to_string(),
            ExportInfo {
                target: CANCEL_ANIMATION_FRAME_TARGET.to_string(),
                ty: timer_clear_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "performanceNow".to_string(),
            ExportInfo {
                target: PERFORMANCE_NOW_TARGET.to_string(),
                ty: performance_now_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollTo".to_string(),
            ExportInfo {
                target: SCROLL_TO_TARGET.to_string(),
                ty: scroll_coord_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "scrollBy".to_string(),
            ExportInfo {
                target: SCROLL_BY_TARGET.to_string(),
                ty: scroll_coord_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "isOnline".to_string(),
            ExportInfo {
                target: IS_ONLINE_TARGET.to_string(),
                ty: is_online_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "vibrate".to_string(),
            ExportInfo {
                target: VIBRATE_TARGET.to_string(),
                ty: vibrate_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "For".to_string(),
            ExportInfo {
                target: "For".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ForProps".to_string(),
            ExportInfo {
                target: "ForProps".to_string(),
                ty: Type::Named("ForProps".to_string()),
                interface_fields: Some(for_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "fetchJson".to_string(),
            ExportInfo {
                target: FETCH_JSON_TARGET.to_string(),
                ty: fetch_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "postJson".to_string(),
            ExportInfo {
                target: POST_JSON_TARGET.to_string(),
                ty: post_json_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Switch".to_string(),
            ExportInfo {
                target: "Switch".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "SwitchProps".to_string(),
            ExportInfo {
                target: "SwitchProps".to_string(),
                ty: Type::Named("SwitchProps".to_string()),
                interface_fields: Some(switch_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Match".to_string(),
            ExportInfo {
                target: "Match".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "MatchProps".to_string(),
            ExportInfo {
                target: "MatchProps".to_string(),
                ty: Type::Named("MatchProps".to_string()),
                interface_fields: Some(match_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ErrorBoundary".to_string(),
            ExportInfo {
                target: "ErrorBoundary".to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "ErrorBoundaryProps".to_string(),
            ExportInfo {
                target: "ErrorBoundaryProps".to_string(),
                ty: Type::Named("ErrorBoundaryProps".to_string()),
                interface_fields: Some(error_boundary_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Suspense".to_string(),
            ExportInfo {
                target: SUSPENSE_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "SuspenseProps".to_string(),
            ExportInfo {
                target: "SuspenseProps".to_string(),
                ty: Type::Named("SuspenseProps".to_string()),
                interface_fields: Some(suspense_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Resource".to_string(),
            ExportInfo {
                target: "Resource".to_string(),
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
            "resource".to_string(),
            ExportInfo {
                target: RESOURCE_TARGET.to_string(),
                ty: resource_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "transition".to_string(),
            ExportInfo {
                target: TRANSITION_TARGET.to_string(),
                ty: transition_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "startTransition".to_string(),
            ExportInfo {
                target: START_TRANSITION_TARGET.to_string(),
                ty: start_transition_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "renderToString".to_string(),
            ExportInfo {
                target: RENDER_TO_STRING_TARGET.to_string(),
                ty: render_to_string_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Portal".to_string(),
            ExportInfo {
                target: PORTAL_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "PortalProps".to_string(),
            ExportInfo {
                target: "PortalProps".to_string(),
                ty: Type::Named("PortalProps".to_string()),
                interface_fields: Some(portal_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "untrack".to_string(),
            ExportInfo {
                target: UNTRACK_TARGET.to_string(),
                ty: untrack_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "Dynamic".to_string(),
            ExportInfo {
                target: DYNAMIC_TARGET.to_string(),
                ty: component_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "DynamicProps".to_string(),
            ExportInfo {
                target: "DynamicProps".to_string(),
                ty: Type::Named("DynamicProps".to_string()),
                interface_fields: Some(dynamic_props_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
                db_model: None,
            },
        ),
        (
            "createRoot".to_string(),
            ExportInfo {
                target: CREATE_ROOT_TARGET.to_string(),
                ty: create_root_type(),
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
