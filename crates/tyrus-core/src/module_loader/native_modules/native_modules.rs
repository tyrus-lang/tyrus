use super::*;

pub(crate) fn fs_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "readFile".to_string(),
            ExportInfo {
                target: "__tyrus_fs_readFile".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Str],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "readFileSync".to_string(),
            ExportInfo {
                target: "__tyrus_fs_readFileSync".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "readFileStream".to_string(),
            ExportInfo {
                target: "__tyrus_fs_readFileStream".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Apply {
                        name: "ReadableStream".to_string(),
                        args: vec![Type::Array(Box::new(Type::U8))],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "writeFile".to_string(),
            ExportInfo {
                target: "__tyrus_fs_writeFile".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Void],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "writeFileSync".to_string(),
            ExportInfo {
                target: "__tyrus_fs_writeFileSync".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "writeFileStream".to_string(),
            ExportInfo {
                target: "__tyrus_fs_writeFileStream".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Apply {
                        name: "WritableStream".to_string(),
                        args: vec![Type::Array(Box::new(Type::U8))],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "exists".to_string(),
            ExportInfo {
                target: "__tyrus_fs_exists".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Bool),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "appendFile".to_string(),
            ExportInfo {
                target: "__tyrus_fs_appendFile".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Void],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "FsError".to_string(),
            ExportInfo {
                target: "FsError".to_string(),
                ty: Type::Named("FsError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::fs_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "FileStats".to_string(),
            ExportInfo {
                target: "FileStats".to_string(),
                ty: Type::Named("FileStats".to_string()),
                interface_fields: Some(crate::builtin_interfaces::file_stats_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "DirEntry".to_string(),
            ExportInfo {
                target: "DirEntry".to_string(),
                ty: Type::Named("DirEntry".to_string()),
                interface_fields: Some(crate::builtin_interfaces::dir_entry_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "DirEntryType".to_string(),
            ExportInfo {
                target: "DirEntryType".to_string(),
                ty: Type::Named("DirEntryType".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(dir_entry_type_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "ReaddirOptions".to_string(),
            ExportInfo {
                target: "ReaddirOptions".to_string(),
                ty: Type::Named("ReaddirOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::readdir_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "RmOptions".to_string(),
            ExportInfo {
                target: "RmOptions".to_string(),
                ty: Type::Named("RmOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::rm_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "CpOptions".to_string(),
            ExportInfo {
                target: "CpOptions".to_string(),
                ty: Type::Named("CpOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::cp_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "readdir".to_string(),
            ExportInfo {
                target: "__tyrus_fs_readdir".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Named("ReaddirOptions".to_string()))),
                    ],
                    ret: Box::new(Type::Array(Box::new(Type::Named("DirEntry".to_string())))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "mkdir".to_string(),
            ExportInfo {
                target: "__tyrus_fs_mkdir".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "rm".to_string(),
            ExportInfo {
                target: "__tyrus_fs_rm".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Named("RmOptions".to_string()))),
                    ],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "cp".to_string(),
            ExportInfo {
                target: "__tyrus_fs_cp".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Str,
                        Type::Optional(Box::new(Type::Named("CpOptions".to_string()))),
                    ],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "mv".to_string(),
            ExportInfo {
                target: "__tyrus_fs_mv".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "removeAll".to_string(),
            ExportInfo {
                target: "__tyrus_fs_removeAll".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "stat".to_string(),
            ExportInfo {
                target: "__tyrus_fs_stat".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("FileStats".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "FileMode".to_string(),
            ExportInfo {
                target: "FileMode".to_string(),
                ty: Type::Named("FileMode".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(file_mode_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "metadata".to_string(),
            ExportInfo {
                target: "__tyrus_fs_metadata".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("Metadata".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "Metadata".to_string(),
            ExportInfo {
                target: "Metadata".to_string(),
                ty: Type::Named("Metadata".to_string()),
                interface_fields: Some(crate::builtin_interfaces::metadata_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "diskUsage".to_string(),
            ExportInfo {
                target: "__tyrus_fs_disk_usage".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("DiskUsage".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "DiskUsage".to_string(),
            ExportInfo {
                target: "DiskUsage".to_string(),
                ty: Type::Named("DiskUsage".to_string()),
                interface_fields: Some(crate::builtin_interfaces::disk_usage_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "mime".to_string(),
            ExportInfo {
                target: "__tyrus_fs_mime".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Optional(Box::new(Type::Str))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "chmod".to_string(),
            ExportInfo {
                target: "__tyrus_fs_chmod".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Named("FileMode".to_string())],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "chown".to_string(),
            ExportInfo {
                target: "__tyrus_fs_chown".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::U32, Type::U32],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "readlink".to_string(),
            ExportInfo {
                target: "__tyrus_fs_readlink".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "symlink".to_string(),
            ExportInfo {
                target: "__tyrus_fs_symlink".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "hardLink".to_string(),
            ExportInfo {
                target: "__tyrus_fs_hard_link".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "canonicalize".to_string(),
            ExportInfo {
                target: "__tyrus_fs_canonicalize".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "glob".to_string(),
            ExportInfo {
                target: "__tyrus_fs_glob".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Array(Box::new(Type::Str))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "search".to_string(),
            ExportInfo {
                target: "__tyrus_fs_search".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Optional(Box::new(Type::Named("SearchOptions".to_string()))),
                    ],
                    ret: Box::new(Type::Array(Box::new(Type::Str))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "SearchOptions".to_string(),
            ExportInfo {
                target: "SearchOptions".to_string(),
                ty: Type::Named("SearchOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::search_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "diff".to_string(),
            ExportInfo {
                target: "__tyrus_fs_diff".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Named("DiffResult".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "DiffResult".to_string(),
            ExportInfo {
                target: "DiffResult".to_string(),
                ty: Type::Named("DiffResult".to_string()),
                interface_fields: Some(crate::builtin_interfaces::diff_result_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "atomicWrite".to_string(),
            ExportInfo {
                target: "__tyrus_fs_atomic_write".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "tempDir".to_string(),
            ExportInfo {
                target: "__tyrus_fs_temp_dir".to_string(),
                ty: Type::Function {
                    params: vec![],
                    ret: Box::new(Type::Named("TempDir".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "TempDir".to_string(),
            ExportInfo {
                target: "TempDir".to_string(),
                ty: Type::Named("TempDir".to_string()),
                interface_fields: Some(crate::builtin_interfaces::temp_dir_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "tempFile".to_string(),
            ExportInfo {
                target: "__tyrus_fs_temp_file".to_string(),
                ty: Type::Function {
                    params: vec![],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "watch".to_string(),
            ExportInfo {
                target: "__tyrus_fs_watch".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("FSWatcher".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("FsError".to_string())],
            },
        ),
        (
            "FSWatcher".to_string(),
            ExportInfo {
                target: "FSWatcher".to_string(),
                ty: Type::Named("FSWatcher".to_string()),
                interface_fields: Some(crate::builtin_interfaces::fs_watcher_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "FSWatcherEvent".to_string(),
            ExportInfo {
                target: "FSWatcherEvent".to_string(),
                ty: Type::Named("FSWatcherEvent".to_string()),
                interface_fields: Some(crate::builtin_interfaces::fs_watcher_event_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}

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

pub(crate) fn math_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "PI".to_string(),
            ExportInfo {
                target: "__tyrus_math_PI".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "E".to_string(),
            ExportInfo {
                target: "__tyrus_math_E".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "LN2".to_string(),
            ExportInfo {
                target: "__tyrus_math_LN2".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "LN10".to_string(),
            ExportInfo {
                target: "__tyrus_math_LN10".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "LOG2E".to_string(),
            ExportInfo {
                target: "__tyrus_math_LOG2E".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "LOG10E".to_string(),
            ExportInfo {
                target: "__tyrus_math_LOG10E".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "SQRT2".to_string(),
            ExportInfo {
                target: "__tyrus_math_SQRT2".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "EPSILON".to_string(),
            ExportInfo {
                target: "__tyrus_math_EPSILON".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "PHI".to_string(),
            ExportInfo {
                target: "__tyrus_math_PHI".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "TAU".to_string(),
            ExportInfo {
                target: "__tyrus_math_TAU".to_string(),
                ty: Type::F64,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "abs".to_string(),
            ExportInfo {
                target: "tyrus_math_abs".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "sign".to_string(),
            ExportInfo {
                target: "tyrus_math_sign".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "sqrt".to_string(),
            ExportInfo {
                target: "tyrus_math_sqrt".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "cbrt".to_string(),
            ExportInfo {
                target: "tyrus_math_cbrt".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "floor".to_string(),
            ExportInfo {
                target: "tyrus_math_floor".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "ceil".to_string(),
            ExportInfo {
                target: "tyrus_math_ceil".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "trunc".to_string(),
            ExportInfo {
                target: "tyrus_math_trunc".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "round".to_string(),
            ExportInfo {
                target: "tyrus_math_round".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "sin".to_string(),
            ExportInfo {
                target: "tyrus_math_sin".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "cos".to_string(),
            ExportInfo {
                target: "tyrus_math_cos".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "tan".to_string(),
            ExportInfo {
                target: "tyrus_math_tan".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "asin".to_string(),
            ExportInfo {
                target: "tyrus_math_asin".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "acos".to_string(),
            ExportInfo {
                target: "tyrus_math_acos".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "atan".to_string(),
            ExportInfo {
                target: "tyrus_math_atan".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "atan2".to_string(),
            ExportInfo {
                target: "tyrus_math_atan2".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "sinh".to_string(),
            ExportInfo {
                target: "tyrus_math_sinh".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "cosh".to_string(),
            ExportInfo {
                target: "tyrus_math_cosh".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "tanh".to_string(),
            ExportInfo {
                target: "tyrus_math_tanh".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "exp".to_string(),
            ExportInfo {
                target: "tyrus_math_exp".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "log".to_string(),
            ExportInfo {
                target: "tyrus_math_log".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "log10".to_string(),
            ExportInfo {
                target: "tyrus_math_log10".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "log2".to_string(),
            ExportInfo {
                target: "tyrus_math_log2".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "pow".to_string(),
            ExportInfo {
                target: "tyrus_math_pow".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "max".to_string(),
            ExportInfo {
                target: "tyrus_math_max".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "min".to_string(),
            ExportInfo {
                target: "tyrus_math_min".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "imul".to_string(),
            ExportInfo {
                target: "tyrus_math_imul".to_string(),
                ty: Type::Function {
                    params: vec![Type::I32, Type::I32],
                    ret: Box::new(Type::I32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "clz32".to_string(),
            ExportInfo {
                target: "tyrus_math_clz32".to_string(),
                ty: Type::Function {
                    params: vec![Type::I32],
                    ret: Box::new(Type::I32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "approxEqual".to_string(),
            ExportInfo {
                target: "tyrus_math_approx_equal".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::Optional(Box::new(Type::F64))],
                    ret: Box::new(Type::Bool),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "clamp".to_string(),
            ExportInfo {
                target: "tyrus_math_clamp".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "clampMin".to_string(),
            ExportInfo {
                target: "tyrus_math_clamp_min".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "clampMax".to_string(),
            ExportInfo {
                target: "tyrus_math_clamp_max".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "lerp".to_string(),
            ExportInfo {
                target: "tyrus_math_lerp".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "inverseLerp".to_string(),
            ExportInfo {
                target: "tyrus_math_inverse_lerp".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "remap".to_string(),
            ExportInfo {
                target: "tyrus_math_remap".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::F64, Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "degToRad".to_string(),
            ExportInfo {
                target: "tyrus_math_deg_to_rad".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "radToDeg".to_string(),
            ExportInfo {
                target: "tyrus_math_rad_to_deg".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "gcd".to_string(),
            ExportInfo {
                target: "tyrus_math_gcd".to_string(),
                ty: Type::Function {
                    params: vec![Type::U32, Type::U32],
                    ret: Box::new(Type::U32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "lcm".to_string(),
            ExportInfo {
                target: "tyrus_math_lcm".to_string(),
                ty: Type::Function {
                    params: vec![Type::U32, Type::U32],
                    ret: Box::new(Type::U32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "randomRange".to_string(),
            ExportInfo {
                target: "tyrus_math_random_range".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "smoothstep".to_string(),
            ExportInfo {
                target: "tyrus_math_smoothstep".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "roundTo".to_string(),
            ExportInfo {
                target: "tyrus_math_round_to".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::I32],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "mean".to_string(),
            ExportInfo {
                target: "tyrus_math_mean".to_string(),
                ty: Type::Function {
                    params: vec![Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "median".to_string(),
            ExportInfo {
                target: "tyrus_math_median".to_string(),
                ty: Type::Function {
                    params: vec![Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "mode".to_string(),
            ExportInfo {
                target: "tyrus_math_mode".to_string(),
                ty: Type::Function {
                    params: vec![Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "variance".to_string(),
            ExportInfo {
                target: "tyrus_math_variance".to_string(),
                ty: Type::Function {
                    params: vec![Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "stdDev".to_string(),
            ExportInfo {
                target: "tyrus_math_std_dev".to_string(),
                ty: Type::Function {
                    params: vec![Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "percentile".to_string(),
            ExportInfo {
                target: "tyrus_math_percentile".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::Array(Box::new(Type::F64))],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "factorial".to_string(),
            ExportInfo {
                target: "tyrus_math_factorial".to_string(),
                ty: Type::Function {
                    params: vec![Type::U128],
                    ret: Box::new(Type::U128),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "permutation".to_string(),
            ExportInfo {
                target: "tyrus_math_permutation".to_string(),
                ty: Type::Function {
                    params: vec![Type::U128, Type::U128],
                    ret: Box::new(Type::U128),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "combination".to_string(),
            ExportInfo {
                target: "tyrus_math_combination".to_string(),
                ty: Type::Function {
                    params: vec![Type::U128, Type::U128],
                    ret: Box::new(Type::U128),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "isPrime".to_string(),
            ExportInfo {
                target: "tyrus_math_is_prime".to_string(),
                ty: Type::Function {
                    params: vec![Type::U64],
                    ret: Box::new(Type::Bool),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "nextPrime".to_string(),
            ExportInfo {
                target: "tyrus_math_next_prime".to_string(),
                ty: Type::Function {
                    params: vec![Type::U64],
                    ret: Box::new(Type::U64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "primeFactors".to_string(),
            ExportInfo {
                target: "tyrus_math_prime_factors".to_string(),
                ty: Type::Function {
                    params: vec![Type::U64],
                    ret: Box::new(Type::Array(Box::new(Type::U64))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "fibonacci".to_string(),
            ExportInfo {
                target: "tyrus_math_fibonacci".to_string(),
                ty: Type::Function {
                    params: vec![Type::U64],
                    ret: Box::new(Type::U64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "hypot".to_string(),
            ExportInfo {
                target: "tyrus_math_hypot".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "copysign".to_string(),
            ExportInfo {
                target: "tyrus_math_copysign".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "fmod".to_string(),
            ExportInfo {
                target: "tyrus_math_fmod".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "logBase".to_string(),
            ExportInfo {
                target: "tyrus_math_log_base".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "powi".to_string(),
            ExportInfo {
                target: "tyrus_math_powi".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::I32],
                    ret: Box::new(Type::F64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "toPolar".to_string(),
            ExportInfo {
                target: "tyrus_math_to_polar".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::Tuple(vec![Type::F64, Type::F64])),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "toCartesian".to_string(),
            ExportInfo {
                target: "tyrus_math_to_cartesian".to_string(),
                ty: Type::Function {
                    params: vec![Type::F64, Type::F64],
                    ret: Box::new(Type::Tuple(vec![Type::F64, Type::F64])),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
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
