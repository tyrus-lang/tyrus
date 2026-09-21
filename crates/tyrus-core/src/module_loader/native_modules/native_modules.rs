use super::*;

#[path = "builtin_tables/builtin_tables.rs"]
mod builtin_tables;

pub(crate) use builtin_tables::{fs_builtins, math_builtins};

pub(crate) fn http_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "createRouter".to_string(),
            ExportInfo {
                target: "__tyrus_http_createRouter".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("HttpRouter".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpStatus".to_string(),
            ExportInfo {
                target: "HttpStatus".to_string(),
                ty: Type::Named("HttpStatus".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(http_status_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "HttpReply".to_string(),
            ExportInfo {
                target: "HttpReply".to_string(),
                ty: Type::Named("HttpReply".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpRouter".to_string(),
            ExportInfo {
                target: "HttpRouter".to_string(),
                ty: Type::Named("HttpRouter".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpRequest".to_string(),
            ExportInfo {
                target: "HttpRequest".to_string(),
                ty: Type::Named("HttpRequest".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_request_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpAccessLog".to_string(),
            ExportInfo {
                target: "HttpAccessLog".to_string(),
                ty: Type::Named("HttpAccessLog".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_access_log_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpResponse".to_string(),
            ExportInfo {
                target: "HttpResponse".to_string(),
                ty: Type::Named("HttpResponse".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_response_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpCacheOptions".to_string(),
            ExportInfo {
                target: "HttpCacheOptions".to_string(),
                ty: Type::Named("HttpCacheOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_cache_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpReplyOptions".to_string(),
            ExportInfo {
                target: "HttpReplyOptions".to_string(),
                ty: Type::Named("HttpReplyOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_reply_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "WebSocket".to_string(),
            ExportInfo {
                target: "WebSocket".to_string(),
                ty: Type::Named("WebSocket".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "WebSocketMessage".to_string(),
            ExportInfo {
                target: "WebSocketMessage".to_string(),
                ty: Type::Named("WebSocketMessage".to_string()),
                interface_fields: Some(crate::builtin_interfaces::websocket_message_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "connectWebSocket".to_string(),
            ExportInfo {
                target: "__tyrus_http_connectWebSocket".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                    ],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("WebSocket".to_string())],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                // A connection that never opens rejects; one the server refuses
                // during the upgrade does too. Once open, a failed send or
                // receive rejects that operation, not this one.
                throws: vec![Type::Named("HttpError".to_string())],
            },
        ),
        (
            "HttpServer".to_string(),
            ExportInfo {
                target: "HttpServer".to_string(),
                ty: Type::Named("HttpServer".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpError".to_string(),
            ExportInfo {
                target: "HttpError".to_string(),
                ty: Type::Named("HttpError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "ServerOptions".to_string(),
            ExportInfo {
                target: "ServerOptions".to_string(),
                ty: Type::Named("ServerOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::server_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "RateLimit".to_string(),
            ExportInfo {
                target: "RateLimit".to_string(),
                ty: Type::Named("RateLimit".to_string()),
                interface_fields: Some(crate::builtin_interfaces::rate_limit_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "TextBody".to_string(),
            ExportInfo {
                target: "TextBody".to_string(),
                ty: Type::Named("TextBody".to_string()),
                interface_fields: Some(crate::builtin_interfaces::text_body_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "BytesBody".to_string(),
            ExportInfo {
                target: "BytesBody".to_string(),
                ty: Type::Named("BytesBody".to_string()),
                interface_fields: Some(crate::builtin_interfaces::bytes_body_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "StreamBody".to_string(),
            ExportInfo {
                target: "StreamBody".to_string(),
                ty: Type::Named("StreamBody".to_string()),
                interface_fields: Some(crate::builtin_interfaces::stream_body_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "fetch".to_string(),
            ExportInfo {
                target: "__tyrus_http_fetch".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Named("FetchOptions".to_string()))),
                    ],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("HttpClientResponse".to_string())],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                // A status is not a failure: `4xx` and `5xx` arrive as a
                // response. What rejects is the request never getting an
                // answer, which is what `HttpError` describes.
                throws: vec![Type::Named("HttpError".to_string())],
            },
        ),
        (
            "HttpClientResponse".to_string(),
            ExportInfo {
                target: "HttpClientResponse".to_string(),
                ty: Type::Named("HttpClientResponse".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpClientStreamResponse".to_string(),
            ExportInfo {
                target: "HttpClientStreamResponse".to_string(),
                ty: Type::Named("HttpClientStreamResponse".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "FetchOptions".to_string(),
            ExportInfo {
                target: "FetchOptions".to_string(),
                ty: Type::Named("FetchOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::fetch_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpHeader".to_string(),
            ExportInfo {
                target: "HttpHeader".to_string(),
                ty: Type::Named("HttpHeader".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_header_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "MultipartBody".to_string(),
            ExportInfo {
                target: "MultipartBody".to_string(),
                ty: Type::Named("MultipartBody".to_string()),
                interface_fields: Some(crate::builtin_interfaces::multipart_body_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "MultipartPart".to_string(),
            ExportInfo {
                target: "MultipartPart".to_string(),
                ty: Type::Named("MultipartPart".to_string()),
                interface_fields: Some(crate::builtin_interfaces::multipart_part_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "TlsOptions".to_string(),
            ExportInfo {
                target: "TlsOptions".to_string(),
                ty: Type::Named("TlsOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::tls_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "CorsOptions".to_string(),
            ExportInfo {
                target: "CorsOptions".to_string(),
                ty: Type::Named("CorsOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::cors_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "CsrfOptions".to_string(),
            ExportInfo {
                target: "CsrfOptions".to_string(),
                ty: Type::Named("CsrfOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::csrf_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "FetchPolicyOptions".to_string(),
            ExportInfo {
                target: "FetchPolicyOptions".to_string(),
                ty: Type::Named("FetchPolicyOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::fetch_policy_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "CookieOptions".to_string(),
            ExportInfo {
                target: "CookieOptions".to_string(),
                ty: Type::Named("CookieOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::cookie_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "HttpCookie".to_string(),
            ExportInfo {
                target: "HttpCookie".to_string(),
                ty: Type::Named("HttpCookie".to_string()),
                interface_fields: Some(crate::builtin_interfaces::http_cookie_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}

pub(crate) fn stream_builtins() -> HashMap<String, ExportInfo> {
    let mut exports = [
        "ReadableStream",
        "WritableStream",
        "DuplexStream",
        "TransformStream",
    ]
    .into_iter()
    .map(|name| {
        (
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                // Methods are added with the runtime-backed slice. Registering
                // the nominal exports first makes generic arity and explicit
                // import behavior available without pretending a method can
                // execute before its ownership contract exists in codegen.
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        )
    })
    .collect::<HashMap<_, _>>();
    exports.insert(
        "StreamError".to_string(),
        ExportInfo {
            target: "StreamError".to_string(),
            ty: Type::Named("StreamError".to_string()),
            interface_fields: Some(crate::builtin_interfaces::stream_error_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: Vec::new(),
        },
    );
    exports
}

pub(crate) fn process_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "exec".to_string(),
            ExportInfo {
                target: "__tyrus_process_exec".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                    ],
                    ret: Box::new(Type::Named("ChildProcess".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("ProcessError".to_string())],
            },
        ),
        (
            "ChildProcess".to_string(),
            ExportInfo {
                target: "ChildProcess".to_string(),
                ty: Type::Named("ChildProcess".to_string()),
                interface_fields: Some(crate::builtin_interfaces::child_process_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "ProcessError".to_string(),
            ExportInfo {
                target: "ProcessError".to_string(),
                ty: Type::Named("ProcessError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::process_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}

pub(crate) fn utils_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "styleText".to_string(),
            ExportInfo {
                // `styleText` is polymorphic (three syntaxes) and resolved by
                // shape in the type checker and codegen, so it carries a marker
                // type and has no ordinary function signature.
                target: "styleText".to_string(),
                ty: Type::Named(crate::style_text::STYLE_TEXT_MARKER.to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "figlet".to_string(),
            ExportInfo {
                // `figlet` validates its literal font at compile time, so it also
                // carries a marker type recognized by shape.
                target: "figlet".to_string(),
                ty: Type::Named(crate::figlet::FIGLET_MARKER.to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}

pub(crate) fn cli_builtins() -> HashMap<String, ExportInfo> {
    let mut builtins: HashMap<String, ExportInfo> = crate::cli::prompt_builtins()
        .iter()
        .map(|builtin| {
            (
                builtin.name.to_string(),
                ExportInfo {
                    target: builtin.target.to_string(),
                    ty: crate::cli::prompt_type(builtin),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            )
        })
        .collect();
    builtins.insert(
        "isTTY".to_string(),
        ExportInfo {
            target: crate::cli::IS_TTY_TARGET.to_string(),
            ty: crate::cli::is_tty_type(),
            interface_fields: None,
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: Vec::new(),
        },
    );
    builtins
}

pub(crate) fn native_builtins(source: &str) -> Option<HashMap<String, ExportInfo>> {
    match source {
        "tyrus:algorithm" => Some(crate::algorithm::algorithm_builtins()),
        "tyrus:fs" => Some(fs_builtins()),
        "tyrus:http" => Some(http_builtins()),
        "tyrus:stream" => Some(stream_builtins()),
        "tyrus:process" => Some(process_builtins()),
        "tyrus:utils" => Some(utils_builtins()),
        "tyrus:cli" => Some(cli_builtins()),
        "tyrus:test" => Some(crate::test::test_builtins()),
        "tyrus:task" => Some(HashMap::from([
            (
                "isCancelled".to_string(),
                ExportInfo {
                    target: crate::task::IS_CANCELLED_TARGET.to_string(),
                    ty: crate::task::is_cancelled_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "cancel".to_string(),
                ExportInfo {
                    target: crate::task::CANCEL_TARGET.to_string(),
                    ty: crate::task::cancel_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "sleep".to_string(),
                ExportInfo {
                    target: crate::task::SLEEP_TARGET.to_string(),
                    ty: crate::task::sleep_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "sleepAsync".to_string(),
                ExportInfo {
                    target: crate::task::SLEEP_ASYNC_TARGET.to_string(),
                    ty: crate::task::sleep_async_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "spawn".to_string(),
                ExportInfo {
                    target: crate::task::SPAWN_TARGET.to_string(),
                    ty: crate::task::spawn_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "channel".to_string(),
                ExportInfo {
                    target: crate::task::CHANNEL_TARGET.to_string(),
                    ty: crate::task::channel_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "Mutex".to_string(),
                ExportInfo {
                    target: crate::task::MUTEX_TARGET.to_string(),
                    ty: crate::task::mutex_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "RwLock".to_string(),
                ExportInfo {
                    target: crate::task::RWLOCK_TARGET.to_string(),
                    ty: crate::task::rwlock_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "Semaphore".to_string(),
                ExportInfo {
                    target: crate::task::SEMAPHORE_TARGET.to_string(),
                    ty: crate::task::semaphore_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "joinAll".to_string(),
                ExportInfo {
                    target: crate::task::JOIN_ALL_TARGET.to_string(),
                    ty: crate::task::join_all_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "race".to_string(),
                ExportInfo {
                    target: crate::task::RACE_TARGET.to_string(),
                    ty: crate::task::race_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            (
                "timeout".to_string(),
                ExportInfo {
                    target: crate::task::TIMEOUT_TARGET.to_string(),
                    ty: crate::task::timeout_type(),
                    interface_fields: None,
                    behavior_info: None,
                    type_alias_ty: None,
                    enum_info: None,
                    throws: Vec::new(),
                },
            ),
            // The handle types `spawn` and `channel` produce. Like every other
            // type a native module exports, naming one in an annotation needs
            // the import; a binding whose type is only inferred does not.
            task_handle_type_export("JoinHandle"),
            task_handle_type_export("Sender"),
            task_handle_type_export("Receiver"),
        ])),
        "tyrus:crypto" => Some(crate::crypto::crypto_builtins()),
        "tyrus:encoding" => Some(crate::encoding::encoding_builtins()),
        "tyrus:memory" => Some(crate::memory::memory_builtins()),
        "tyrus:math" => Some(math_builtins()),
        "tyrus:net" => Some(crate::net::net_builtins()),
        "tyrus:os" => Some(crate::os::os_builtins()),
        "tyrus:temporal" => Some(crate::temporal::temporal_builtins()),
        _ => None,
    }
}

/// The native module that exports `name` as an interface type, if any.
///
/// Such a type must be imported by name before an annotation can use it, so a
/// diagnostic about an unknown type uses this to name the import that fixes it.
/// Namespace objects such as `utf8` are exports too, but they are values, not
/// type names, and an annotation never spells them, so they are not matched.
pub fn native_interface_module(name: &str) -> Option<&'static str> {
    NATIVE_MODULES.iter().copied().find(|module| {
        native_builtins(module)
            .and_then(|builtins| builtins.get(name).map(|info| info.ty.clone()))
            .is_some_and(|ty| matches!(&ty, Type::Named(named) if named == name))
    })
}

pub fn native_export_info(
    source: &str,
    name: &str,
) -> Option<(Type, Option<Vec<Field>>, Option<Type>)> {
    native_builtins(source).and_then(|builtins| {
        builtins.get(name).map(|info| {
            (
                info.ty.clone(),
                info.interface_fields.clone(),
                info.type_alias_ty.clone(),
            )
        })
    })
}

/// Runtime target of an exported native symbol. Editor analysis uses this
/// alongside [`native_export_info`] so checks that depend on a builtin's
/// identity keep working when the import has a local alias.
pub fn native_export_target(source: &str, name: &str) -> Option<String> {
    native_builtins(source).and_then(|builtins| builtins.get(name).map(|info| info.target.clone()))
}

pub fn native_module_exporting(name: &str) -> Option<&'static str> {
    NATIVE_MODULES
        .iter()
        .copied()
        .find(|source| native_builtins(source).is_some_and(|builtins| builtins.contains_key(name)))
}

/// What a call to a native export answers with, looked up by the symbol the
/// module loader rewrote the call to.
///
/// Code generation needs the return type of a native call to type a binding
/// that was written without an annotation, and it used to answer from a list of
/// its own, one hand-written line per export. A list like that is only ever as
/// complete as the last person to remember it: every handle-returning export
/// missing from it made `const app = createRouter();` fail to infer, with an
/// error that named neither the binding nor the call. The types are declared
/// once, here, so this reads them rather than restating them.
pub fn native_target_return_type(target: &str) -> Option<Type> {
    for source in NATIVE_MODULES {
        let Some(builtins) = native_builtins(source) else {
            continue;
        };
        for info in builtins.values() {
            if info.target != target {
                continue;
            }
            if let Type::Function { ret, .. } = &info.ty {
                return Some((**ret).clone());
            }
        }
    }
    None
}

pub fn native_export_names(source: &str) -> Vec<String> {
    let mut names = native_builtins(source)
        .map(|builtins| builtins.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    names.sort();
    names
}

pub fn native_export_enum(source: &str, name: &str) -> Option<ResolvedEnum> {
    native_builtins(source).and_then(|builtins| {
        builtins
            .get(name)
            .and_then(|info| info.enum_info.as_ref().cloned())
    })
}

/// Behavior exported by a native module. Unlike `native_export_info`, this
/// preserves method bodies so the code generator can materialize an imported
/// `interface ... at ...` exactly as if it had been declared by the consumer.
pub fn native_export_behavior(source: &str, name: &str) -> Option<BehaviorInterfaceInfo> {
    native_builtins(source).and_then(|builtins| {
        builtins
            .get(name)
            .and_then(|info| info.behavior_info.as_ref().cloned())
    })
}
