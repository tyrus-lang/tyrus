use super::*;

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
pub fn signal_type() -> Type {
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

/// The `setSignalValue` function type: `<T>(setter: (T) -> void, value: T) -> void`.
pub fn set_signal_value_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
            Type::Generic("T".to_string()),
        ],
        ret: Box::new(Type::Void),
    }
}

/// The `computed` function type.
///
/// Signature: `computed<T>(fn: () -> T) -> T`
pub fn computed_type() -> Type {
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
pub fn effect_type() -> Type {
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
pub fn on_mount_type() -> Type {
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
pub fn on_cleanup_type() -> Type {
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
/// Signature: `mount(selector: string, root: VNode) -> (() -> void)`
pub fn mount_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Named("VNode".to_string())],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The opaque `SafeHtml` type returned only by trusted HTML constructors.
pub fn safe_html_type() -> Type {
    Type::Named("SafeHtml".to_string())
}

/// The `sanitizeHtml` function type: `(html: string) -> SafeHtml`.
pub fn sanitize_html_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(safe_html_type()),
    }
}

/// The `escapeHtmlToSafeHtml` function type: `(text: string) -> SafeHtml`.
pub fn escape_html_to_safe_html_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(safe_html_type()),
    }
}

/// The `unsafeRawHtml` function type: `(html: SafeHtml) -> VNode`.
pub fn unsafe_raw_html_type() -> Type {
    Type::Function {
        params: vec![safe_html_type()],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createElement` function type (internal, used by the compiler).
///
/// Signature: `createElement(tag: string, props: any, ...children: VNode[]) -> VNode`
pub fn create_element_type() -> Type {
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
pub fn create_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `createFragment` function type (internal, used by the compiler).
///
/// Signature: `createFragment(...children: VNode[]) -> VNode`
pub fn create_fragment_type() -> Type {
    Type::Function {
        params: vec![Type::Array(Box::new(Type::Named("VNode".to_string())))],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// A generic component function type: `(props: unknown) -> VNode`.
pub fn component_type() -> Type {
    Type::Function {
        params: vec![Type::Unknown],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `Router` component type: `(props: { base?: string }) -> VNode`.
pub fn router_type() -> Type {
    Type::Function {
        params: vec![Type::Object(vec![web_optional_field("base", Type::Str)])],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// An optional or parameterless component function type: `() -> VNode`.
pub fn optional_component_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `navigate` function type: `(to: string) -> void`.
pub fn navigate_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `params` (and alias `useParams`) function type: `() -> unknown`.
pub fn params_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(route_params_type()),
    }
}

/// Route parameters captured by the matched route, keyed by segment name: `Record<string, string>`.
pub fn route_params_type() -> Type {
    Type::Map(Box::new(Type::Str), Box::new(Type::Str))
}

/// The `location` (and alias `useLocation`) function type: `() -> LocationInfo`.
pub fn location_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("LocationInfo".to_string())),
    }
}

/// Fields for the `LocationInfo` interface: `{ pathname: string, search: () -> string, hash: () -> string }`.
pub fn location_info_fields() -> Vec<Field> {
    let accessor = || Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    };
    vec![
        web_field("pathname", Type::Str),
        web_field("search", accessor()),
        web_field("hash", accessor()),
    ]
}

/// The `loadWasm` function type.
///
/// Signature: `loadWasm<T>(url: string, imports?: unknown) -> Promise<Result<T, WebError>>`
pub fn load_wasm_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str, Type::Optional(Box::new(Type::Unknown))],
        ret: Box::new(promise_result_web_error_type(Type::Generic(
            "T".to_string(),
        ))),
    }
}

/// The `setInterval` and `setTimeout` function type: `(fn: () -> void, ms: i32) -> i32`.
pub fn timer_schedule_type() -> Type {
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
pub fn timer_clear_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `setTitle` function type: `(title: string) -> void`.
pub fn set_title_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// Fields for the `RouteProps` interface: `{ path: string, component?: unknown, element?: unknown, params?: Record<string, string> }`.
pub fn route_props_fields() -> Vec<Field> {
    vec![
        web_field("path", Type::Str),
        web_optional_field("component", Type::Unknown),
        web_optional_field("element", Type::Unknown),
        web_optional_field("params", route_params_type()),
    ]
}

/// Fields for the `LinkProps` interface, including attributes forwarded to the anchor.
pub fn link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("className", Type::Str),
        web_optional_field("id", Type::Str),
        web_optional_field("title", Type::Str),
        web_optional_field("target", Type::Str),
        web_optional_field("rel", Type::Str),
        web_optional_field("download", Type::Union(vec![Type::Str, Type::Bool])),
        web_optional_field("aria-label", Type::Str),
        web_optional_field("onClick", Type::Unknown),
        web_optional_field("prefetch", Type::Bool),
    ]
}

/// Fields for the `NavLinkProps` interface, including active state and forwarded anchor attributes.
pub fn nav_link_props_fields() -> Vec<Field> {
    vec![
        web_field("to", Type::Str),
        web_optional_field("class", Type::Str),
        web_optional_field("className", Type::Str),
        web_optional_field("activeClass", Type::Str),
        web_optional_field("exact", Type::Bool),
        web_optional_field("id", Type::Str),
        web_optional_field("title", Type::Str),
        web_optional_field("target", Type::Str),
        web_optional_field("rel", Type::Str),
        web_optional_field("download", Type::Union(vec![Type::Str, Type::Bool])),
        web_optional_field("aria-label", Type::Str),
        web_optional_field("aria-current", Type::Str),
        web_optional_field("onClick", Type::Unknown),
        web_optional_field("prefetch", Type::Bool),
    ]
}

/// Fields for the `ShowProps` interface: `{ when: boolean, fallback?: unknown }`.
pub fn show_props_fields() -> Vec<Field> {
    vec![
        web_field("when", Type::Bool),
        web_optional_field("fallback", Type::Unknown),
    ]
}

/// Fields for the `ForProps` interface: `{ each: unknown, fallback?: unknown, keyBy?: string }`.
pub fn for_props_fields() -> Vec<Field> {
    vec![
        web_field("each", Type::Unknown),
        web_optional_field("fallback", Type::Unknown),
        web_optional_field("keyBy", Type::Str),
    ]
}

/// Fields for the `VirtualForProps` interface: fixed-height, keyed list virtualization.
pub fn virtual_for_props_fields() -> Vec<Field> {
    vec![
        web_field("each", Type::Unknown),
        web_field("itemHeight", Type::I32),
        web_field("height", Type::I32),
        web_field("keyBy", Type::Str),
        web_optional_field("overscan", Type::I32),
        web_optional_field("fallback", Type::Unknown),
        web_optional_field("className", Type::Str),
        web_optional_field("aria-label", Type::Str),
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

/// The `createRoot` function type: `<T>(fn: (dispose: () => void, registerCleanup: (cleanup: () => void) => void) => T) -> T`.
pub fn create_root_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Function {
            params: vec![
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
                Type::Function {
                    params: vec![Type::Function {
                        params: Vec::new(),
                        ret: Box::new(Type::Void),
                    }],
                    ret: Box::new(Type::Void),
                },
            ],
            ret: Box::new(Type::Generic("T".to_string())),
        }],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

/// The `resource` function type: `<T>(fetcher: (signal: unknown) => Promise<T>, initial?: T) -> [Resource<T>, () => void]`.
pub fn resource_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Generic("T".to_string())],
                }),
            },
            Type::Optional(Box::new(Type::Generic("T".to_string()))),
        ],
        ret: Box::new(Type::Tuple(vec![
            Type::Apply {
                name: "__TyrusWebResource".to_string(),
                args: vec![Type::Generic("T".to_string())],
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `createTask` function type: `<T, E>(work: (signal: unknown) => Promise<Result<T, E>>, concurrency?: string) => TaskHandle<T, E>`.
pub fn create_task_type() -> Type {
    Type::GenericFunction {
        type_params: vec![
            TypeParam {
                name: "T".to_string(),
                constraint: None,
            },
            TypeParam {
                name: "E".to_string(),
                constraint: None,
            },
        ],
        params: vec![
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Result {
                        success: Box::new(Type::Generic("T".to_string())),
                        error: Box::new(Type::Generic("E".to_string())),
                    }],
                }),
            },
            Type::Optional(Box::new(Type::Str)),
        ],
        ret: Box::new(Type::Apply {
            name: "__TyrusWebTask".to_string(),
            args: vec![
                Type::Generic("T".to_string()),
                Type::Generic("E".to_string()),
            ],
        }),
    }
}

/// The `TaskHandle<T, E>` structural alias.
pub fn task_handle_alias_type() -> Type {
    Type::Apply {
        name: "__TyrusWebTask".to_string(),
        args: vec![
            Type::Generic("T".to_string()),
            Type::Generic("E".to_string()),
        ],
    }
}

/// The `<Task>` component signature, generic over the task's result and error.
pub fn task_component_type() -> Type {
    Type::GenericFunction {
        type_params: vec![
            TypeParam {
                name: "T".to_string(),
                constraint: None,
            },
            TypeParam {
                name: "E".to_string(),
                constraint: None,
            },
        ],
        params: vec![Type::Object(vec![
            Field {
                name: "task".to_string(),
                ty: Type::Apply {
                    name: "__TyrusWebTask".to_string(),
                    args: vec![
                        Type::Generic("T".to_string()),
                        Type::Generic("E".to_string()),
                    ],
                },
                readonly: true,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            },
            web_optional_field("autoRun", Type::Bool),
        ])],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

/// The `fetchJson` function type: `<T>(url: string, signal?: unknown) -> Promise<Result<T, WebError>>`.
pub fn fetch_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Str, Type::Optional(Box::new(Type::Unknown))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Generic("T".to_string())),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `postJson` function type: `<T>(url: string, body: unknown, signal?: unknown) -> Promise<Result<T, WebError>>`.
pub fn post_json_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Str,
            Type::Unknown,
            Type::Optional(Box::new(Type::Unknown)),
        ],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Generic("T".to_string())),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `batch` function type: `<T>(fn: () -> T) -> T`.
pub fn batch_type() -> Type {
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
pub fn untrack_type() -> Type {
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
pub fn get_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// The `setStorageItem` function type: `(key: string, value: string) -> void`.
pub fn set_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `removeStorageItem` function type: `(key: string) -> void`.
pub fn remove_storage_item_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `clearStorage` function type: `() -> void`.
pub fn clear_storage_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `clipboardWriteText` function type: `(text: string) -> Promise<Result<void, WebError>>`.
pub fn clipboard_write_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `clipboardReadText` function type: `() -> Promise<Result<string, WebError>>`.
pub fn clipboard_read_text_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The `requestAnimationFrame` function type: `(fn: () => void) -> i32`.
pub fn request_animation_frame_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `performanceNow` function type: `() -> f64`.
pub fn performance_now_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// The `scrollTo` and `scrollBy` function type: `(x: i32, y: i32) -> void`.
pub fn scroll_coord_type() -> Type {
    Type::Function {
        params: vec![Type::I32, Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `isOnline` function type: `() -> bool`.
pub fn is_online_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `vibrate` function type: `(durationMs: i32) -> bool`.
pub fn vibrate_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Bool),
    }
}

/// The `prefersColorScheme` function type: `() -> string`.
pub fn prefers_color_scheme_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `prefersReducedMotion` function type: `() -> bool`.
pub fn prefers_reduced_motion_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `setCssVariable` function type: `(name: string, value: string) -> void`.
pub fn set_css_variable_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `getCssVariable` function type: `(name: string) -> string`.
pub fn get_css_variable_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `requestFullscreen` and `exitFullscreen` function type: `() -> Promise<Result<void, WebError>>`.
pub fn async_fullscreen_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `isFullscreen` function type: `() -> bool`.
pub fn is_fullscreen_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `requestIdleCallback` function type: `(fn: () => void) -> i32`.
pub fn request_idle_callback_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `cancelIdleCallback` function type: `(id: i32) -> void`.
pub fn cancel_idle_callback_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `speak` function type: `(text: string) -> void`.
pub fn speak_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `cancelSpeech` function type: `() -> void`.
pub fn cancel_speech_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `share` function type: `(title: string, text: string, url: string) -> Promise<Result<void, WebError>>`.
pub fn share_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `canShare` function type: `() -> bool`.
pub fn can_share_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// Builds a `Promise<Result<T, WebError>>` type for recoverable browser operations.
pub fn promise_result_web_error_type(success: Type) -> Type {
    Type::Apply {
        name: "Promise".to_string(),
        args: vec![Type::Result {
            success: Box::new(success),
            error: Box::new(Type::Named("WebError".to_string())),
        }],
    }
}

/// The `requestNotificationPermission` function type: `() -> Promise<Result<string, WebError>>`.
pub fn request_notification_permission_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The `showNotification` function type: `(title: string, body: string) -> void`.
pub fn show_notification_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `setAppBadge` function type: `(count: i32) -> Promise<Result<void, WebError>>`.
pub fn set_app_badge_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `clearAppBadge` function type: `() -> Promise<Result<void, WebError>>`.
pub fn clear_app_badge_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `windowWidth`, `windowHeight`, `windowScrollX`, and `windowScrollY` function type: `() -> i32`.
pub fn window_dim_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// The `getCurrentPosition` function type: `() -> Promise<Result<GeoPosition, WebError>>`.
pub fn get_current_position_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Named(
            "GeoPosition".to_string(),
        ))),
    }
}

/// The `getBattery` function type: `() -> Promise<Result<BatteryInfo, WebError>>`.
pub fn get_battery_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Named(
            "BatteryInfo".to_string(),
        ))),
    }
}

/// The `requestWakeLock` function type: `() -> Promise<Result<bool, WebError>>`.
pub fn request_wake_lock_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `releaseWakeLock` function type: `() -> Promise<Result<void, WebError>>`.
pub fn release_wake_lock_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `broadcastPost` function type: `(channel: string, message: string) -> void`.
pub fn broadcast_post_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `broadcastSubscribe` function type: `(channel: string, handler: (message: string) => void) -> () => void`.
pub fn broadcast_subscribe_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `registerServiceWorker` function type: `(scriptUrl: string) -> Promise<Result<void, WebError>>`.
pub fn register_service_worker_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Void)),
    }
}

/// The `unregisterServiceWorker` function type: `() -> Promise<Result<bool, WebError>>`.
pub fn unregister_service_worker_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `announce` function type: `(message: string) -> void`.
pub fn announce_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `createIntersectionObserver` function type: `(targetSelector: string, callback: (isIntersecting: bool) => void) -> () => void`.
pub fn create_intersection_observer_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Bool],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `createResizeObserver` function type: `(targetSelector: string, callback: (width: i32, height: i32) => void) -> () => void`.
pub fn create_resize_observer_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::I32, Type::I32],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getScreenInfo` function type: `() -> ScreenInfo`.
pub fn get_screen_info_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("ScreenInfo".to_string())),
    }
}

/// The `getNetworkInfo` function type: `() -> NetworkInfo`.
pub fn get_network_info_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Named("NetworkInfo".to_string())),
    }
}

/// The `getUserAgent` and `getLanguage` function type: `() -> string`.
pub fn browser_str_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `isDocumentVisible` and `isDocumentFocused` function type: `() -> bool`.
pub fn browser_bool_getter_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Bool),
    }
}

/// The `historyBack`, `historyForward`, `reloadPage`, and `printPage` function type: `() -> void`.
pub fn void_no_arg_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `historyGo` function type: `(delta: i32) -> void`.
pub fn history_go_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `focus` and `blur` function type: `(selector: string) -> void`.
pub fn element_selector_action_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `downloadFile` function type: `(filename: string, content: string, mimeType: string) -> void`.
pub fn download_file_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `beep` function type: `(freq: f64, durationMs: f64) -> void`.
pub fn beep_type() -> Type {
    Type::Function {
        params: vec![Type::F64, Type::F64],
        ret: Box::new(Type::Void),
    }
}

/// The `onShortcut` function type: `(keyCombo: string, handler: () => void) -> () => void`.
pub fn on_shortcut_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `idbSet` function type: `(key: string, value: string) -> Promise<Result<bool, WebError>>`.
pub fn idb_set_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `idbGet` function type: `(key: string) -> Promise<Result<string, WebError>>`.
pub fn idb_get_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The `idbDelete` function type: `(key: string) -> Promise<Result<bool, WebError>>`.
pub fn idb_delete_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `idbClear` function type: `() -> Promise<Result<bool, WebError>>`.
pub fn idb_clear_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `watchPosition` function type: `(callback: (pos: GeoPosition) => void) -> i32`.
pub fn watch_position_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::Named("GeoPosition".to_string())],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::I32),
    }
}

/// The `clearWatch` function type: `(id: i32) -> void`.
pub fn clear_watch_type() -> Type {
    Type::Function {
        params: vec![Type::I32],
        ret: Box::new(Type::Void),
    }
}

/// The `createWebSocket` function type: `(url: string, onMessage: (msg: string) => void) -> (data: string) => void`.
pub fn create_websocket_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `createEventSource` function type: `(url: string, onMessage: (msg: string) => void) -> () => void`.
pub fn create_event_source_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `createWorker` function type: `(scriptUrl: string, onMessage: (msg: string) => void) -> (msg: string) => void`.
pub fn create_worker_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `createMutationObserver` function type: `(selector: string, callback: () => void) -> () => void`.
pub fn create_mutation_observer_type() -> Type {
    Type::Function {
        params: vec![
            Type::Str,
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Void),
            },
        ],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getUserMedia` function type: `(video: bool, audio: bool) -> Promise<Result<boolean, WebError>>`.
pub fn get_user_media_type() -> Type {
    Type::Function {
        params: vec![Type::Bool, Type::Bool],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `getDisplayMedia` function type: `() -> Promise<Result<boolean, WebError>>`.
pub fn get_display_media_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `cachePut` function type: `(cacheName: string, url: string, content: string) -> Promise<Result<bool, WebError>>`.
pub fn cache_put_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `cacheMatch` function type: `(cacheName: string, url: string) -> Promise<Result<string, WebError>>`.
pub fn cache_match_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The `cacheDelete` function type: `(cacheName: string, url: string) -> Promise<Result<bool, WebError>>`.
pub fn cache_delete_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}

/// The `createContext` function type: `<T>(defaultValue: T) -> [() => T, (value: T) => void]`.
pub fn create_context_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::Generic("T".to_string())),
            },
            Type::Function {
                params: vec![Type::Generic("T".to_string())],
                ret: Box::new(Type::Void),
            },
        ])),
    }
}

/// The `createStore` function type: `<T>(initial: T) -> [T, (value: T) => void]`.
pub fn create_store_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: Some(Type::Union(vec![
                Type::Object(Vec::new()),
                Type::Array(Box::new(Type::Unknown)),
            ])),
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

/// The `windowSize` and `windowScroll` function type: `() -> [() => i32, () => i32]`.
pub fn window_pair_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Tuple(vec![
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::I32),
            },
            Type::Function {
                params: Vec::new(),
                ret: Box::new(Type::I32),
            },
        ])),
    }
}

/// The `inViewport` function type: `(selector: string) -> () => bool`.
pub fn in_viewport_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Bool),
        }),
    }
}

/// The `scrollIntoView` function type: `(selector: string, smooth?: bool) -> void`.
pub fn scroll_into_view_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Bool))],
        ret: Box::new(Type::Void),
    }
}

/// The `cryptoRandomUUID` function type: `() -> string`.
pub fn crypto_random_uuid_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `queryPermission` function type: `(name: string) -> Promise<Result<string, WebError>>`.
pub fn query_permission_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(promise_result_web_error_type(Type::Str)),
    }
}

/// The `deviceOrientation` function type: `(callback: (alpha: f64, beta: f64, gamma: f64) => void) -> () => void`.
pub fn device_orientation_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `deviceMotion` function type: `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) -> () => void`.
pub fn device_motion_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::F64, Type::F64, Type::F64],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSearchParam` function type: `(name: string) -> string?`.
pub fn get_search_param_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Optional(Box::new(Type::Str))),
    }
}

/// The `setSearchParam` function type: `(name: string, value: string) -> void`.
pub fn set_search_param_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `getHash` function type: `() -> string`.
pub fn get_hash_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `setHash` function type: `(hash: string) -> void`.
pub fn set_hash_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `measureText` function type: `(text: string, font: string) -> f64`.
pub fn measure_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::F64),
    }
}

/// The `fetchText` function type: `(url: string, signal?: unknown) -> Promise<Result<string, WebError>>`.
pub fn fetch_text_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Unknown))],
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Str),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `base64Encode`, `base64Decode`, `encodeUri`, and `decodeUri` function type: `(s: string) -> string`.
pub fn string_transform_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Str),
    }
}

/// The `createBlobUrl` and `canvasToDataUrl` function type: `(first: string, mimeType?: string) -> string`.
pub fn str_opt_str_to_str_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Optional(Box::new(Type::Str))],
        ret: Box::new(Type::Str),
    }
}

/// The `revokeBlobUrl` and `resetForm` function type: `(str: string) -> void`.
pub fn str_to_void_type() -> Type {
    Type::Function {
        params: vec![Type::Str],
        ret: Box::new(Type::Void),
    }
}

/// The `onVisibilityChange` and `onOnlineChange` function type: `(callback: (status: bool) => void) -> () => void`.
pub fn on_bool_change_type() -> Type {
    Type::Function {
        params: vec![Type::Function {
            params: vec![Type::Bool],
            ret: Box::new(Type::Void),
        }],
        ret: Box::new(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Void),
        }),
    }
}

/// The `getSelectionText` function type: `() -> string`.
pub fn get_selection_text_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Str),
    }
}

/// The `clearSelection` function type: `() -> void`.
pub fn clear_selection_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Void),
    }
}

/// The `getHardwareConcurrency` function type: `() -> i32`.
pub fn get_hardware_concurrency_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::I32),
    }
}

/// The `getDeviceMemory` function type: `() -> f64`.
pub fn get_device_memory_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::F64),
    }
}

/// The `supportsCss` function type: `(property: string, value: string) -> bool`.
pub fn supports_css_type() -> Type {
    Type::Function {
        params: vec![Type::Str, Type::Str],
        ret: Box::new(Type::Bool),
    }
}

/// The `getStorageEstimate` function type: `() -> Promise<Result<StorageEstimate, WebError>>`.
pub fn get_storage_estimate_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Result {
                success: Box::new(Type::Named("StorageEstimate".to_string())),
                error: Box::new(Type::Named("WebError".to_string())),
            }],
        }),
    }
}

/// The `isStoragePersisted` and `requestStoragePersistence` function type: `() -> Promise<Result<bool, WebError>>`.
pub fn async_bool_type() -> Type {
    Type::Function {
        params: Vec::new(),
        ret: Box::new(promise_result_web_error_type(Type::Bool)),
    }
}
