use super::*;

#[allow(clippy::too_many_lines)]
pub(crate) fn fs_builtins() -> HashMap<String, ExportInfo> {
    [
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
    ]
    .into_iter()
    .collect()
}

#[allow(clippy::too_many_lines)]
pub(crate) fn math_builtins() -> HashMap<String, ExportInfo> {
    [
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
    ]
    .into_iter()
    .collect()
}
