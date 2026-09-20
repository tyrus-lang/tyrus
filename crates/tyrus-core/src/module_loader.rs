use crate::analysis::{
    analyze_with_context, render_diagnostic, AnalysisDiagnostic, AnalyzeContext, DiagnosticSeverity,
};
use crate::ast::*;
use crate::env::EnvSchema;
use crate::parser::{ParseError, Parser};
use crate::project::{resolve_import_path_in_project, ImportMap};
use crate::span::Span;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// A parse error rendered the way every other diagnostic is: code frame,
/// `^^^^` under the offending token, and `help:` when the parser had one.
///
/// The structured half of a `ParseError`, its code, its span and its help,
/// was being discarded here by formatting the error as a plain message. The
/// parser had all three: a reserved keyword stashes `E0003`, the range of the
/// name and a concrete rename suggestion. What reached the terminal was one
/// unanchored line, while a type error two lines below in the same file
/// reported `file:line:column` with a frame.
pub fn render_parse_error(path: &Path, source: &str, error: &ParseError) -> String {
    let Some(range) = error.span.clone() else {
        return format!("error[parse] in `{}`: {}", path.display(), error.message);
    };
    render_diagnostic(
        path,
        source,
        &AnalysisDiagnostic {
            code: error.code.unwrap_or("parse").to_string(),
            range,
            severity: DiagnosticSeverity::Error,
            message: error.message.clone(),
            related: Vec::new(),
            help: error.help.clone(),
        },
    )
}

fn fs_builtins() -> HashMap<String, ExportInfo> {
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

pub fn dir_entry_type_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            ("File".to_string(), Expr::synthetic(ExprKind::IntLit(0))),
            (
                "Directory".to_string(),
                Expr::synthetic(ExprKind::IntLit(1)),
            ),
            ("Symlink".to_string(), Expr::synthetic(ExprKind::IntLit(2))),
            ("Other".to_string(), Expr::synthetic(ExprKind::IntLit(3))),
        ],
        member_kinds: vec![EnumPayload::Unit; 4],
        is_algebraic: false,
    }
}

pub fn file_mode_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            ("Read".to_string(), Expr::synthetic(ExprKind::IntLit(0o400))),
            (
                "Write".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o200)),
            ),
            (
                "Execute".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o100)),
            ),
            (
                "OwnerRead".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o400)),
            ),
            (
                "OwnerWrite".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o200)),
            ),
            (
                "OwnerExecute".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o100)),
            ),
            (
                "GroupRead".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o040)),
            ),
            (
                "GroupWrite".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o020)),
            ),
            (
                "GroupExecute".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o010)),
            ),
            (
                "OtherRead".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o004)),
            ),
            (
                "OtherWrite".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o002)),
            ),
            (
                "OtherExecute".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o001)),
            ),
            (
                "AllRead".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o444)),
            ),
            (
                "AllWrite".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o222)),
            ),
            (
                "AllExecute".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o111)),
            ),
            (
                "FullOwner".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o700)),
            ),
            (
                "FullGroup".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o070)),
            ),
            (
                "FullOther".to_string(),
                Expr::synthetic(ExprKind::IntLit(0o007)),
            ),
            ("Full".to_string(), Expr::synthetic(ExprKind::IntLit(0o777))),
        ],
        member_kinds: vec![EnumPayload::Unit; 20],
        is_algebraic: false,
    }
}

fn http_builtins() -> HashMap<String, ExportInfo> {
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

fn stream_builtins() -> HashMap<String, ExportInfo> {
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

fn process_builtins() -> HashMap<String, ExportInfo> {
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

pub fn http_status_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            (
                "Continue".to_string(),
                Expr::synthetic(ExprKind::IntLit(100)),
            ),
            (
                "SwitchingProtocols".to_string(),
                Expr::synthetic(ExprKind::IntLit(101)),
            ),
            (
                "Processing".to_string(),
                Expr::synthetic(ExprKind::IntLit(102)),
            ),
            (
                "EarlyHints".to_string(),
                Expr::synthetic(ExprKind::IntLit(103)),
            ),
            ("Ok".to_string(), Expr::synthetic(ExprKind::IntLit(200))),
            (
                "Created".to_string(),
                Expr::synthetic(ExprKind::IntLit(201)),
            ),
            (
                "Accepted".to_string(),
                Expr::synthetic(ExprKind::IntLit(202)),
            ),
            (
                "NonAuthoritativeInformation".to_string(),
                Expr::synthetic(ExprKind::IntLit(203)),
            ),
            (
                "NoContent".to_string(),
                Expr::synthetic(ExprKind::IntLit(204)),
            ),
            (
                "ResetContent".to_string(),
                Expr::synthetic(ExprKind::IntLit(205)),
            ),
            (
                "PartialContent".to_string(),
                Expr::synthetic(ExprKind::IntLit(206)),
            ),
            (
                "MultiStatus".to_string(),
                Expr::synthetic(ExprKind::IntLit(207)),
            ),
            (
                "AlreadyReported".to_string(),
                Expr::synthetic(ExprKind::IntLit(208)),
            ),
            ("ImUsed".to_string(), Expr::synthetic(ExprKind::IntLit(226))),
            (
                "MultipleChoices".to_string(),
                Expr::synthetic(ExprKind::IntLit(300)),
            ),
            (
                "MovedPermanently".to_string(),
                Expr::synthetic(ExprKind::IntLit(301)),
            ),
            ("Found".to_string(), Expr::synthetic(ExprKind::IntLit(302))),
            (
                "SeeOther".to_string(),
                Expr::synthetic(ExprKind::IntLit(303)),
            ),
            (
                "NotModified".to_string(),
                Expr::synthetic(ExprKind::IntLit(304)),
            ),
            (
                "TemporaryRedirect".to_string(),
                Expr::synthetic(ExprKind::IntLit(307)),
            ),
            (
                "PermanentRedirect".to_string(),
                Expr::synthetic(ExprKind::IntLit(308)),
            ),
            (
                "BadRequest".to_string(),
                Expr::synthetic(ExprKind::IntLit(400)),
            ),
            (
                "Unauthorized".to_string(),
                Expr::synthetic(ExprKind::IntLit(401)),
            ),
            (
                "PaymentRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(402)),
            ),
            (
                "Forbidden".to_string(),
                Expr::synthetic(ExprKind::IntLit(403)),
            ),
            (
                "NotFound".to_string(),
                Expr::synthetic(ExprKind::IntLit(404)),
            ),
            (
                "MethodNotAllowed".to_string(),
                Expr::synthetic(ExprKind::IntLit(405)),
            ),
            (
                "NotAcceptable".to_string(),
                Expr::synthetic(ExprKind::IntLit(406)),
            ),
            (
                "ProxyAuthenticationRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(407)),
            ),
            (
                "RequestTimeout".to_string(),
                Expr::synthetic(ExprKind::IntLit(408)),
            ),
            (
                "Conflict".to_string(),
                Expr::synthetic(ExprKind::IntLit(409)),
            ),
            ("Gone".to_string(), Expr::synthetic(ExprKind::IntLit(410))),
            (
                "LengthRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(411)),
            ),
            (
                "PreconditionFailed".to_string(),
                Expr::synthetic(ExprKind::IntLit(412)),
            ),
            (
                "PayloadTooLarge".to_string(),
                Expr::synthetic(ExprKind::IntLit(413)),
            ),
            (
                "UriTooLong".to_string(),
                Expr::synthetic(ExprKind::IntLit(414)),
            ),
            (
                "UnsupportedMediaType".to_string(),
                Expr::synthetic(ExprKind::IntLit(415)),
            ),
            (
                "RangeNotSatisfiable".to_string(),
                Expr::synthetic(ExprKind::IntLit(416)),
            ),
            (
                "ExpectationFailed".to_string(),
                Expr::synthetic(ExprKind::IntLit(417)),
            ),
            (
                "ImATeapot".to_string(),
                Expr::synthetic(ExprKind::IntLit(418)),
            ),
            (
                "MisdirectedRequest".to_string(),
                Expr::synthetic(ExprKind::IntLit(421)),
            ),
            (
                "UnprocessableContent".to_string(),
                Expr::synthetic(ExprKind::IntLit(422)),
            ),
            ("Locked".to_string(), Expr::synthetic(ExprKind::IntLit(423))),
            (
                "FailedDependency".to_string(),
                Expr::synthetic(ExprKind::IntLit(424)),
            ),
            (
                "TooEarly".to_string(),
                Expr::synthetic(ExprKind::IntLit(425)),
            ),
            (
                "UpgradeRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(426)),
            ),
            (
                "PreconditionRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(428)),
            ),
            (
                "TooManyRequests".to_string(),
                Expr::synthetic(ExprKind::IntLit(429)),
            ),
            (
                "RequestHeaderFieldsTooLarge".to_string(),
                Expr::synthetic(ExprKind::IntLit(431)),
            ),
            (
                "UnavailableForLegalReasons".to_string(),
                Expr::synthetic(ExprKind::IntLit(451)),
            ),
            (
                "InternalServerError".to_string(),
                Expr::synthetic(ExprKind::IntLit(500)),
            ),
            (
                "NotImplemented".to_string(),
                Expr::synthetic(ExprKind::IntLit(501)),
            ),
            (
                "BadGateway".to_string(),
                Expr::synthetic(ExprKind::IntLit(502)),
            ),
            (
                "ServiceUnavailable".to_string(),
                Expr::synthetic(ExprKind::IntLit(503)),
            ),
            (
                "GatewayTimeout".to_string(),
                Expr::synthetic(ExprKind::IntLit(504)),
            ),
            (
                "HttpVersionNotSupported".to_string(),
                Expr::synthetic(ExprKind::IntLit(505)),
            ),
            (
                "VariantAlsoNegotiates".to_string(),
                Expr::synthetic(ExprKind::IntLit(506)),
            ),
            (
                "InsufficientStorage".to_string(),
                Expr::synthetic(ExprKind::IntLit(507)),
            ),
            (
                "LoopDetected".to_string(),
                Expr::synthetic(ExprKind::IntLit(508)),
            ),
            (
                "NotExtended".to_string(),
                Expr::synthetic(ExprKind::IntLit(510)),
            ),
            (
                "NetworkAuthenticationRequired".to_string(),
                Expr::synthetic(ExprKind::IntLit(511)),
            ),
        ],
        member_kinds: vec![EnumPayload::Unit; 61],
        is_algebraic: false,
    }
}

fn utils_builtins() -> HashMap<String, ExportInfo> {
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

fn cli_builtins() -> HashMap<String, ExportInfo> {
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

fn math_builtins() -> HashMap<String, ExportInfo> {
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

pub fn math_constant_names() -> &'static [&'static str] {
    &[
        "PI", "E", "LN2", "LN10", "LOG2E", "LOG10E", "SQRT2", "EPSILON", "TAU", "PHI",
    ]
}

pub fn math_constant_value(name: &str) -> Option<f64> {
    use std::f64::consts;
    match name {
        "PI" => Some(consts::PI),
        "E" => Some(consts::E),
        "LN2" => Some(consts::LN_2),
        "LN10" => Some(consts::LN_10),
        "LOG2E" => Some(consts::LOG2_E),
        "LOG10E" => Some(consts::LOG10_E),
        "SQRT2" => Some(consts::SQRT_2),
        "EPSILON" => Some(f64::EPSILON),
        "TAU" => Some(consts::TAU),
        // The golden ratio, `(1 + sqrt(5)) / 2`. Written out rather than
        // computed because `std::f64::consts` has no `PHI` on stable, and
        // rather than folded from a `sqrt` call because a constant the compiler
        // hands to every program should not depend on the host's rounding of an
        // intermediate. The digits are exact to well past what an `f64` keeps,
        // so the literal rounds to the nearest representable value once, here.
        // The digits past what an `f64` keeps are deliberate, see the note
        // above, so the literal, not the host, decides the rounding.
        #[allow(clippy::excessive_precision)]
        "PHI" => Some(1.618_033_988_749_894_848_204_586_834_365_638_118),
        _ => None,
    }
}

/// Native modules a sandboxed build may not import.
///
/// These reach the operating system, files, sockets, processes, the terminal,
/// an HTTP listener, none of which exist inside the playground's WASM
/// instance. The runtime already answers "unavailable" for each of them, but
/// that answer arrives at *run* time, after the compiler has already parsed and
/// evaluated the program on the server. Refusing the import is the earlier and
/// stronger line.
///
/// It is also the only line that cannot be talked around. The playground used
/// to filter these with a regular expression over the request body, which a
/// comment defeats, `from /* x */ "tyrus:fs"` never matched, and compiled.
/// Deciding here means the check runs against resolved imports rather than
/// against text that merely looks like one.
///
/// `tyrus:math`, `tyrus:temporal` and `tyrus:utils` are absent on purpose: they
/// are pure computation and work in the sandbox exactly as they do natively.
/// Why a build refuses the capability modules, and what to tell the author.
///
/// The two reasons forbid the same modules for the same underlying fact, that
/// the target cannot provide operating system access, but they are different
/// situations and a single message would be wrong for one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModuleRestriction {
    /// Every module is available: an ordinary native build.
    #[default]
    None,
    /// `tyrus build --sandbox`: the playground compiles untrusted code.
    Sandbox,
    /// `tyrus build --compile-target wasm`: the WASM runtime has stubs for
    /// some of these and no symbol at all for others, so a program that got
    /// past this point would fail in `wasm-ld` with an undefined symbol
    /// instead of a diagnostic naming the module it cannot have.
    WasmTarget,
}

impl ModuleRestriction {
    fn forbids(self, source: &str) -> bool {
        self != Self::None && SANDBOX_FORBIDDEN_MODULES.contains(&source)
    }

    fn explain(self, source: &str) -> String {
        match self {
            Self::None => String::new(),
            Self::Sandbox => format!(
                "error: module `{source}` is not available in a sandboxed build; it needs \
                 operating system access that the playground does not have"
            ),
            Self::WasmTarget => format!(
                "error: module `{source}` is not available when compiling to WebAssembly; it \
                 needs operating system access that the WebAssembly target does not have\n\
                 help: build this program for the native target, or remove the import"
            ),
        }
    }
}

pub const SANDBOX_FORBIDDEN_MODULES: &[&str] = &[
    "tyrus:cli",
    "tyrus:crypto",
    "tyrus:encoding",
    "tyrus:fs",
    "tyrus:http",
    "tyrus:net",
    "tyrus:os",
    "tyrus:process",
    "tyrus:stream",
    "tyrus:task",
];

fn native_builtins(source: &str) -> Option<HashMap<String, ExportInfo>> {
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

/// Every native module `native_builtins` answers for.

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

/// Every name a native module exports, sorted.
///
/// Editor support keeps its own tables of these names, and a name missing from
/// one of them is invisible rather than wrong: no hover, no completion, no
/// import snippet, and nothing fails to build. Listing the exports is what lets
/// a test compare the two.
/// Every `tyrus:*` module a program can import.
///
/// Kept next to `native_builtins`, which must answer for each of these.
pub const NATIVE_MODULES: &[&str] = &[
    "tyrus:algorithm",
    "tyrus:cli",
    "tyrus:crypto",
    "tyrus:encoding",
    "tyrus:fs",
    "tyrus:http",
    "tyrus:math",
    "tyrus:memory",
    "tyrus:net",
    "tyrus:os",
    "tyrus:process",
    "tyrus:stream",
    "tyrus:task",
    "tyrus:temporal",
    "tyrus:utils",
];

/// The module that exports `name`, if a native one does.
///
/// A native type is only in scope when the file imports it by name, so a
/// program that writes `HttpError` without the import gets "cannot find type".
/// That message is true but unhelpful: the name exists, it is just not here
/// yet. This is what lets the diagnostic say which import would fix it.
fn task_handle_type_export(name: &str) -> (String, ExportInfo) {
    (
        name.to_string(),
        ExportInfo {
            target: name.to_string(),
            ty: Type::Named(name.to_string()),
            interface_fields: Some(Vec::new()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: Vec::new(),
        },
    )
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

pub fn load_program(entry: &Path, env_schema: Option<&EnvSchema>) -> Result<Program, String> {
    load_program_sandboxed(entry, env_schema, ModuleRestriction::None)
}

/// Load a program, optionally refusing the modules a sandbox cannot provide.
///
/// `sandbox` is what `tyrus build --sandbox` passes: the playground compiles
/// untrusted code on a shared server, so a program that reaches for the
/// filesystem or the network is rejected before the compiler does any work on
/// it, rather than after.
pub fn load_program_sandboxed(
    entry: &Path,
    env_schema: Option<&EnvSchema>,
    sandbox: ModuleRestriction,
) -> Result<Program, String> {
    let entry = entry
        .canonicalize()
        .map_err(|error| format!("error: could not resolve `{}`: {error}", entry.display()))?;
    ensure_tyrus_source(&entry)?;
    // Confine imports to the project: the nearest ancestor with `tyrus.json`,
    // else the entry's own directory. An import that resolves outside this root
    // (`../../etc/...`) is rejected, so a compiled file cannot read arbitrary
    // paths on the machine.
    let root = project_root(&entry);
    let imports = ImportMap::load(&root)?;
    let mut loader = ModuleLoader {
        env_schema,
        root,
        imports,
        sandbox,
        ..ModuleLoader::default()
    };
    loader.resolve_module(&entry, true)?;
    Ok(Program {
        imports: Vec::new(),
        exports: Vec::new(),
        items: loader.items,
    })
}

/// The project root that imports must stay within: the nearest ancestor of
/// `entry` containing `tyrus.json`, else the entry's directory.
fn project_root(entry: &Path) -> PathBuf {
    let mut dir = entry.parent();
    while let Some(current) = dir {
        if current.join("tyrus.json").is_file() {
            return current.to_path_buf();
        }
        dir = current.parent();
    }
    entry
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

#[derive(Default)]
struct ModuleLoader<'a> {
    cache: HashMap<PathBuf, HashMap<String, ExportInfo>>,
    /// Directory that every imported module must stay within (path traversal
    /// guard). Empty only in the `Default` used by tests that never import.
    root: PathBuf,
    /// Aliases declared by the project's `tyrus.json`, parsed once for the
    /// complete module graph so every import observes identical precedence.
    imports: ImportMap,
    visiting: Vec<PathBuf>,
    items: Vec<Item>,
    next_module_id: usize,

    /// Any module may read `process.env`, so the schema applies to all of them.
    env_schema: Option<&'a EnvSchema>,
    /// Reject imports of capability modules (see [`SANDBOX_FORBIDDEN_MODULES`]).
    sandbox: ModuleRestriction,
}

#[derive(Debug, Clone)]
pub(crate) struct ExportInfo {
    pub(crate) target: String,
    pub(crate) ty: Type,
    pub(crate) interface_fields: Option<Vec<Field>>,
    pub(crate) behavior_info: Option<BehaviorInterfaceInfo>,
    pub(crate) type_alias_ty: Option<Type>,
    pub(crate) enum_info: Option<ResolvedEnum>,
    pub(crate) throws: Vec<Type>,
}

/// Internal binding a namespace member resolves to. Never written by a user
/// and never lexed: it only ever exists in symbol tables and the AST. `$` is
/// the separator because an identifier cannot contain one, which keeps the
/// namespace and member unambiguous however many `_` either of them has.
pub fn namespace_member_binding(namespace: &str, member: &str) -> String {
    format!("__tyrus_ns${namespace}${member}")
}

/// Renders an internal namespace binding back as the `m.member` the author
/// wrote, so diagnostics never show the synthesized name.
pub fn namespace_member_display(binding: &str) -> Option<String> {
    let rest = binding.strip_prefix("__tyrus_ns$")?;
    let (namespace, member) = rest.split_once('$')?;
    Some(format!("{namespace}.{member}"))
}

/// Local bindings an import specifier introduces. A named or default import
/// binds exactly its local name; `import * as m` binds one flat name per
/// export of the source module, which is what member accesses were rewritten
/// to. `import_types` is the loader's record of those, so it is the authority
/// on which members exist.
pub fn specifier_bindings(
    specifier: &ImportSpecifier,
    import_types: &HashMap<String, Type>,
) -> Vec<String> {
    if specifier.kind != ImportKind::Namespace {
        return vec![specifier.local.clone()];
    }
    let prefix = namespace_member_binding(&specifier.local, "");
    let mut bindings = import_types
        .keys()
        .filter(|name| name.starts_with(&prefix))
        .cloned()
        .collect::<Vec<_>>();
    bindings.sort();
    bindings
}

/// Namespace locals declared by `import * as m` in this program.
pub(crate) fn namespace_locals(program: &Program) -> HashSet<String> {
    program
        .imports
        .iter()
        .flat_map(|import| &import.specifiers)
        .filter(|specifier| specifier.kind == ImportKind::Namespace)
        .map(|specifier| specifier.local.clone())
        .collect()
}

/// Rewrites `m.member` into the flat binding introduced for it, so a namespace
/// needs no type of its own: after this pass every use looks like an ordinary
/// named import. Runs on both paths that parse a module, the analyzer (for
/// checking) and the loader (for codegen), which parse the same source
/// independently and must agree on the rewritten shape.
pub(crate) fn desugar_namespace_imports(program: &mut Program) {
    let namespaces = namespace_locals(program);
    if namespaces.is_empty() {
        return;
    }
    let mut renamer = Renamer::new(HashMap::new());
    renamer.namespaces = namespaces;
    let items = std::mem::take(&mut program.items);
    program.items = items
        .into_iter()
        .map(|item| renamer.rename_item(item))
        .collect();
}

impl ModuleLoader<'_> {
    /// Refuse a capability module when this build is sandboxed.
    ///
    /// The message names the module and says where the limit comes from, so the
    /// author is not left guessing whether their code or the environment is at
    /// fault.
    fn reject_if_sandboxed(&self, source: &str) -> Result<(), String> {
        if self.sandbox.forbids(source) {
            return Err(self.sandbox.explain(source));
        }
        Ok(())
    }

    /// Refuse `tyrus:test` outside a test file.
    ///
    /// The module arms a runner that executes when the program exits, so a
    /// file that is not a test must not reach it: importing it anywhere else
    /// would put the runner in a production binary. The file name is the whole
    /// rule, which is why the diagnostic names the file and the rename.
    fn reject_test_framework_outside_test_file(
        importer: &Path,
        source: &str,
    ) -> Result<(), String> {
        if source != crate::test::MODULE || crate::test::is_test_file(importer) {
            return Ok(());
        }
        let name = importer
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("this file");
        let stem = importer
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("example");
        Err(format!(
            "error[E0434]: `{source}` can only be imported by a test file, and `{name}` is not one\n\
             help: rename it to `{stem}.test.tyr`, or move the import into a `*.test.tyr` file such as `__tests__/{stem}.test.tyr`"
        ))
    }

    /// Exports of the module a reexport clause points at, native or local.
    fn resolve_export_source(
        &mut self,
        importer: &Path,
        source: &str,
    ) -> Result<HashMap<String, ExportInfo>, String> {
        if source.starts_with("tyrus:") {
            self.reject_if_sandboxed(source)?;
            Self::reject_test_framework_outside_test_file(importer, source)?;
            return native_builtins(source)
                .ok_or_else(|| format!("error: unsupported native module `{source}`"));
        }
        let dependency =
            resolve_import_path_in_project(&self.root, &self.imports, importer, source)?;
        self.resolve_module(&dependency, false)
    }

    fn resolve_module(
        &mut self,
        path: &Path,
        is_entry: bool,
    ) -> Result<HashMap<String, ExportInfo>, String> {
        ensure_tyrus_source(path)?;
        // An import may not resolve outside the project root (path traversal).
        if !is_entry && !self.root.as_os_str().is_empty() && !path.starts_with(&self.root) {
            return Err(format!(
                "error: import `{}` resolves outside the project root `{}`",
                path.display(),
                self.root.display()
            ));
        }
        if let Some(exports) = self.cache.get(path) {
            return Ok(exports.clone());
        }
        if let Some(start) = self.visiting.iter().position(|candidate| candidate == path) {
            let mut cycle = self.visiting[start..]
                .iter()
                .map(|item| item.display().to_string())
                .collect::<Vec<_>>();
            cycle.push(path.display().to_string());
            return Err(format!(
                "error: circular module import: {}",
                cycle.join(" -> ")
            ));
        }

        self.visiting.push(path.to_path_buf());
        let source = fs::read_to_string(path)
            .map_err(|error| format!("error: could not read `{}`: {error}", path.display()))?;
        // An imported module is parsed from its own source, so its nodes carry
        // spans into that file rather than dummy ones.
        let mut program = Parser::from_source(&source)
            .map_err(|_| format!("error[lex] in `{}`: invalid token", path.display()))?
            .parse_program()
            .map_err(|error| render_parse_error(path, &source, &error))?;
        // Analysis reparses and desugars namespace imports independently. The
        // AST retained by the loader must receive the same normalization for
        // code generation: otherwise `fs.readFileStream()` remains a method
        // call on an unknown `fs` value even though semantic analysis accepted
        // and typed it as the native export.
        desugar_namespace_imports(&mut program);

        let module_id = self.next_module_id;
        self.next_module_id += 1;
        let mut symbols = HashMap::new();
        let mut import_types = HashMap::new();
        let mut import_interfaces = HashMap::new();
        let mut import_behaviors = HashMap::new();
        let mut import_type_aliases = HashMap::new();
        let mut import_enums = HashMap::new();
        let mut import_throws = HashMap::new();
        let mut reachable_interfaces = HashMap::new();
        let mut occupied = HashSet::new();

        for import in &program.imports {
            let is_native = import.source.starts_with("tyrus:");
            let imported_symbols = if is_native {
                self.reject_if_sandboxed(&import.source)?;
                Self::reject_test_framework_outside_test_file(path, &import.source)?;
                native_builtins(&import.source).ok_or_else(|| {
                    format!("error: unsupported native module `{}`", import.source)
                })?
            } else {
                let dependency = resolve_import_path_in_project(
                    &self.root,
                    &self.imports,
                    path,
                    &import.source,
                )?;
                self.resolve_module(&dependency, false)?
            };

            for specifier in &import.specifiers {
                if !occupied.insert(specifier.local.clone()) {
                    return Err(format!(
                        "error: duplicate imported name `{}` in `{}`",
                        specifier.local,
                        path.display()
                    ));
                }
                // `import * as m` binds every export at once under the flat
                // names the namespace desugaring rewrites member accesses to.
                if specifier.kind == ImportKind::Namespace {
                    for (name, target) in &imported_symbols {
                        let local = namespace_member_binding(&specifier.local, name);
                        symbols.insert(local.clone(), target.target.clone());
                        let ty = if target.enum_info.is_some() {
                            Type::Named(local.clone())
                        } else {
                            target.ty.clone()
                        };
                        import_types.insert(local.clone(), ty);
                        if let Some(fields) = &target.interface_fields {
                            import_interfaces.insert(local.clone(), fields.clone());
                            if is_native {
                                import_interfaces
                                    .entry(name.clone())
                                    .or_insert_with(|| fields.clone());
                                if local != name.as_str() {
                                    import_type_aliases
                                        .insert(local.clone(), Type::Named(name.clone()));
                                }
                            }
                        }
                        if let Some(behavior) = &target.behavior_info {
                            import_behaviors.insert(local.clone(), behavior.clone());
                        }
                        if let Some(alias_ty) = &target.type_alias_ty {
                            import_type_aliases.insert(local.clone(), alias_ty.clone());
                        }
                        if let Some(enum_info) = &target.enum_info {
                            import_enums.insert(local.clone(), enum_info.clone());
                        }
                        if !target.throws.is_empty() {
                            import_throws.insert(local.clone(), target.throws.clone());
                        }
                    }
                    continue;
                }
                let target = imported_symbols.get(&specifier.imported).ok_or_else(|| {
                    format!(
                        "error: module `{}` does not export `{}`",
                        import.source, specifier.imported
                    )
                })?;
                // A type-only import (`import { type X }`) is not available as a
                // runtime symbol, so it is excluded from the `symbols` map that
                // codegen uses to resolve bare identifiers at runtime. It still
                // participates in type resolution via `import_types` and the
                // interface/alias/enum/thrown-type maps below.
                if specifier.kind != ImportKind::Type {
                    symbols.insert(specifier.local.clone(), target.target.clone());
                }
                let ty = if target.enum_info.is_some() {
                    Type::Named(specifier.local.clone())
                } else {
                    target.ty.clone()
                };
                import_types.insert(specifier.local.clone(), ty);
                if let Some(fields) = &target.interface_fields {
                    import_interfaces.insert(specifier.local.clone(), fields.clone());
                    if is_native {
                        import_interfaces
                            .entry(specifier.imported.clone())
                            .or_insert_with(|| fields.clone());
                        if specifier.local != specifier.imported {
                            import_type_aliases.insert(
                                specifier.local.clone(),
                                Type::Named(specifier.imported.clone()),
                            );
                        }
                    }
                }
                if let Some(behavior) = &target.behavior_info {
                    import_behaviors.insert(specifier.local.clone(), behavior.clone());
                }
                if let Some(alias_ty) = &target.type_alias_ty {
                    import_type_aliases.insert(specifier.local.clone(), alias_ty.clone());
                }
                if let Some(enum_info) = &target.enum_info {
                    import_enums.insert(specifier.local.clone(), enum_info.clone());
                }
                if !target.throws.is_empty() {
                    import_throws.insert(specifier.local.clone(), target.throws.clone());
                }
            }
            // An interface imported from a module reaches that module's other
            // interfaces through its fields; reading those fields must not need
            // an import of every type along the way.
            if !is_native {
                let roots = import
                    .specifiers
                    .iter()
                    .flat_map(|specifier| {
                        if specifier.kind == ImportKind::Namespace {
                            imported_symbols.values().collect::<Vec<_>>()
                        } else {
                            imported_symbols
                                .get(&specifier.imported)
                                .into_iter()
                                .collect()
                        }
                    })
                    .filter_map(|target| target.interface_fields.clone())
                    .collect::<Vec<_>>();
                crate::analysis::collect_reachable_interfaces(
                    &roots,
                    &|name| {
                        imported_symbols
                            .get(name)
                            .and_then(|target| target.interface_fields.clone())
                    },
                    &mut reachable_interfaces,
                );
            }
        }

        let analysis = analyze_with_context(
            &source,
            AnalyzeContext {
                import_types: Some(&import_types),
                import_targets: Some(&symbols),
                // The rule belongs to a project's entry module, not to any file
                // that happens to be loaded first: a fragment compiled on its
                // own has no `main` to declare.
                entry_point: is_entry && crate::project::is_entry_module(path),
                import_interfaces: Some(&import_interfaces),
                import_behaviors: Some(&import_behaviors),
                import_type_aliases: Some(&import_type_aliases),
                import_enums: Some(&import_enums),
                import_throws: Some(&import_throws),
                reachable_interfaces: Some(&reachable_interfaces),
                env_schema: self.env_schema,
            },
        );
        let errors = analysis
            .diagnostics
            .iter()
            // Definite-assignment violations are a warning in the editor but a
            // hard error at build time, so promote that code here.
            .filter(|diagnostic| {
                diagnostic.severity == DiagnosticSeverity::Error
                    || diagnostic.code == crate::definite_assignment::USE_BEFORE_ASSIGN
            })
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            let rendered = errors
                .into_iter()
                .map(|diagnostic| render_diagnostic(path, &source, diagnostic))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(rendered);
        }

        // The analyzer keeps source AST and CTFE values separate for editor
        // provenance. Codegen receives the normalized projection, with every
        // successfully evaluated wrapper replaced by an ordinary literal.
        crate::ctfe::apply_evaluations(&mut program, &analysis.ctfe.evaluations);

        let mut local_declarations = Vec::new();
        for item in &program.items {
            let Some(name) = item_name(item) else {
                continue;
            };
            if !occupied.insert(name.to_string()) {
                return Err(format!(
                    "error: duplicate top-level name `{name}` in `{}`",
                    path.display()
                ));
            }
            let target = if is_entry {
                debug_assert_eq!(module_id, ENTRY_MODULE_ID);
                entry_symbol(name)
            } else {
                module_symbol(module_id, name)
            };
            local_declarations.push((name.to_string(), target.clone(), item));
            symbols.insert(name.to_string(), target);
        }

        // `export const n = 42;` carries `Type::Infer` on the declaration, so
        // the exported type has to come from the analysis that just ran;
        // otherwise importers see `<inferred>` and every use fails. Top-level
        // names are unique here, but an inner binding may shadow one, so the
        // widest scope wins.
        let mut inferred_types: HashMap<&str, &Type> = HashMap::new();
        let mut inferred_scopes: HashMap<&str, usize> = HashMap::new();
        for symbol in &analysis.symbols {
            let Some(ty) = &symbol.semantic_type else {
                continue;
            };
            if matches!(ty, Type::Infer) {
                continue;
            }
            let width = symbol.scope.end.saturating_sub(symbol.scope.start);
            if inferred_scopes
                .get(symbol.name.as_str())
                .is_none_or(|current| width > *current)
            {
                inferred_scopes.insert(symbol.name.as_str(), width);
                inferred_types.insert(symbol.name.as_str(), ty);
            }
        }

        let mut declarations = HashMap::new();
        for (name, target, item) in local_declarations {
            let Some(mut ty) = item_type(item) else {
                continue;
            };
            if matches!(ty, Type::Infer) {
                if let Some(inferred) = inferred_types.get(name.as_str()) {
                    ty = (*inferred).clone();
                }
            }
            let info = ExportInfo {
                target,
                ty,
                interface_fields: item_interface_fields(item),
                behavior_info: behavior_interface_info(item, &program.items),
                type_alias_ty: item_type_alias_ty(item),
                enum_info: item_enum_info(item),
                throws: item_throws(item),
            };
            declarations.insert(name, info);
        }

        let mut exports: HashMap<String, ExportInfo> = HashMap::new();
        let mut publish = |name: &str, info: ExportInfo| -> Result<(), String> {
            if exports.insert(name.to_string(), info).is_some() {
                return Err(format!(
                    "error: duplicate export `{name}` in `{}`",
                    path.display()
                ));
            }
            Ok(())
        };
        for export in &program.exports {
            match export {
                ExportDecl::Named {
                    exported, local, ..
                } => {
                    let target = declarations.get(local).ok_or_else(|| {
                        format!(
                            "error: cannot export undeclared name `{local}` from `{}`",
                            path.display()
                        )
                    })?;
                    publish(exported, target.clone())?;
                }
                // A reexport forwards the source module's symbol without
                // binding it here, so the dependency is resolved but nothing
                // enters this module's scope.
                ExportDecl::Re {
                    exported,
                    imported,
                    source,
                    ..
                } => {
                    let forwarded = self.resolve_export_source(path, source)?;
                    let target = forwarded.get(imported).ok_or_else(|| {
                        format!("error: module `{source}` does not export `{imported}`")
                    })?;
                    publish(exported, target.clone())?;
                }
                // `export *` forwards every named export of the source.
                // ECMAScript deliberately does not forward `default`, and a
                // collision is an error rather than a silent last-wins.
                ExportDecl::All { source, .. } => {
                    let forwarded = self.resolve_export_source(path, source)?;
                    let mut names = forwarded.keys().cloned().collect::<Vec<_>>();
                    names.sort();
                    for name in names {
                        if name == DEFAULT_EXPORT {
                            continue;
                        }
                        let info = forwarded[&name].clone();
                        publish(&name, info)?;
                    }
                }
            }
        }

        for (local, enum_info) in &import_enums {
            let target = symbols.get(local).cloned().unwrap_or_else(|| local.clone());
            if self
                .items
                .iter()
                .any(|item| matches!(item, Item::EnumDecl { name, .. } if name == &target))
                || program
                    .items
                    .iter()
                    .any(|item| matches!(item, Item::EnumDecl { name, .. } if name == &target))
            {
                continue;
            }
            self.items.push(Item::EnumDecl {
                span: Span::DUMMY,
                name: target,
                repr: enum_info.repr.clone(),
                members: enum_info
                    .members
                    .iter()
                    .map(|(name, value)| EnumMember {
                        name: name.clone(),
                        value: Some(value.clone()),
                        payload: EnumPayload::Unit,
                    })
                    .collect(),
            });
        }
        for (local, behavior) in &import_behaviors {
            let target = symbols.get(local).cloned().unwrap_or_else(|| local.clone());
            if self.items.iter().any(
                |item| matches!(item, Item::BehaviorInterfaceDecl { name, .. } if name == &target),
            ) {
                continue;
            }
            self.items.push(Item::BehaviorInterfaceDecl {
                name: target,
                type_params: Vec::new(),
                targets: behavior.targets.clone(),
                extends: behavior.extends.clone(),
                methods: behavior.methods.clone(),
                bindings: behavior.bindings.clone(),
                span: Span::DUMMY,
            });
        }
        let mut renamer = Renamer::new(symbols);
        renamer.namespaces = namespace_locals(&program);
        self.items.extend(
            program
                .items
                .into_iter()
                .map(|item| renamer.rename_item(item)),
        );
        self.visiting.pop();
        self.cache.insert(path.to_path_buf(), exports.clone());
        Ok(exports)
    }
}

fn ensure_tyrus_source(path: &Path) -> Result<(), String> {
    if path.extension().is_some_and(|extension| extension == "tyr") {
        return Ok(());
    }
    Err(format!(
        "error: unsupported source file `{}`; Tyrus source files must use the `.tyr` extension",
        path.display()
    ))
}

fn item_name(item: &Item) -> Option<&str> {
    match item {
        Item::FnDecl { name, .. }
        | Item::Stmt(Stmt {
            kind: StmtKind::VarDecl { name, .. },
            ..
        })
        | Item::TypeAlias { name, .. }
        // An enum has to be listed here like any other declaration. Without it
        // a local enum was never renamed per module, so two modules each
        // declaring `enum Status` merged into one name: the member lookup then
        // resolved against the wrong enum and code generation failed with
        // `cannot infer object type for field ...`, while `tyrus check` passed.
        | Item::EnumDecl { name, .. }
        | Item::InterfaceDecl { name, .. }
        | Item::BehaviorInterfaceDecl { name, .. } => Some(name),
        _ => None,
    }
}

fn item_type(item: &Item) -> Option<Type> {
    match item {
        Item::FnDecl {
            params, ret_type, ..
        } => Some(Type::Function {
            params: params.iter().map(|param| param.ty.clone()).collect(),
            ret: Box::new(ret_type.clone()),
        }),
        Item::Stmt(Stmt {
            kind: StmtKind::VarDecl { ty, .. },
            ..
        }) => Some(ty.clone()),
        Item::TypeAlias { ty, .. } => Some(ty.clone()),
        // An enum's own name is its type; members are read through `enum_info`.
        Item::EnumDecl { name, .. }
        | Item::InterfaceDecl { name, .. }
        | Item::BehaviorInterfaceDecl { name, .. } => Some(Type::Named(name.clone())),
        _ => None,
    }
}

fn item_interface_fields(item: &Item) -> Option<Vec<Field>> {
    match item {
        Item::InterfaceDecl { fields, .. } => Some(fields.clone()),
        Item::BehaviorInterfaceDecl { .. } => Some(Vec::new()),
        _ => None,
    }
}

/// Module id of the entry file. `resolve_module` numbers modules in the order
/// it visits them and the entry is always visited first, before any of its
/// imports, so its declarations are prefixed with a fixed, predictable id.
pub const ENTRY_MODULE_ID: usize = 0;

/// The emitted symbol for a top-level declaration of module `module_id`.
///
/// Every user declaration is prefixed. Two modules may declare the same name,
/// but more importantly an unprefixed name would be emitted into the object
/// file verbatim: a user function called `read`, `write` or `malloc` would then
/// take precedence over the libc symbol of that name for the whole process,
/// the tyrus runtime included, and silently hijack it.
pub(crate) fn module_symbol(module_id: usize, name: &str) -> String {
    format!("__tyrus_module_{module_id}_{name}")
}

/// The emitted symbol for a top-level declaration of the entry file.
///
/// `main` is the one name that must survive unmangled: it is the entry point
/// the linker looks for. Everything else is prefixed like any other module.
pub fn entry_symbol(name: &str) -> String {
    if name == "main" {
        name.to_string()
    } else {
        module_symbol(ENTRY_MODULE_ID, name)
    }
}

/// The user-visible name behind a global symbol, undoing the module-unique
/// prefix (`__tyrus_module_<id>_`) [`rename_global`] applies to every
/// top-level declaration.
///
/// Needed wherever a renamed symbol is also the name a user writes in source.
/// A behavior binding is the case that motivates it: `interface A at T { f; }`
/// stores one string that plays both roles, the symbol to call and the method
/// name in `value.f()`, and renaming makes them diverge. `main` is never
/// prefixed, so this is a no-op for it.
pub fn original_global_name(symbol: &str) -> &str {
    symbol
        .strip_prefix("__tyrus_module_")
        .and_then(|rest| rest.split_once('_'))
        .filter(|(module_id, _)| {
            !module_id.is_empty() && module_id.chars().all(|c| c.is_ascii_digit())
        })
        .map(|(_, name)| name)
        .unwrap_or(symbol)
}

pub fn behavior_interface_info(item: &Item, items: &[Item]) -> Option<BehaviorInterfaceInfo> {
    let Item::BehaviorInterfaceDecl {
        targets,
        extends,
        methods,
        bindings,
        ..
    } = item
    else {
        return None;
    };
    let binding_methods = bindings
        .iter()
        .filter_map(|binding| {
            let item = items.iter().find(|item| match item {
                Item::FnDecl { name, .. } => name == binding,
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl { name, .. },
                    ..
                }) => name == binding,
                _ => false,
            })?;
            match item {
                Item::FnDecl {
                    name,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    span,
                    ..
                } => Some(BehaviorMethod {
                    name: name.clone(),
                    type_params: type_params.clone(),
                    params: params.clone(),
                    ret_type: ret_type.clone(),
                    throws: throws.clone(),
                    body: Vec::new(),
                    span: *span,
                }),
                Item::Stmt(Stmt {
                    kind:
                        StmtKind::VarDecl {
                            value:
                                Some(Expr {
                                    kind:
                                        ExprKind::ArrowFn {
                                            params, ret_type, ..
                                        },
                                    ..
                                }),
                            ..
                        },
                    span,
                }) => Some(BehaviorMethod {
                    name: binding.clone(),
                    type_params: Vec::new(),
                    params: params.clone(),
                    ret_type: ret_type.clone(),
                    throws: Vec::new(),
                    body: Vec::new(),
                    span: *span,
                }),
                _ => None,
            }
        })
        .collect();
    Some(BehaviorInterfaceInfo {
        targets: targets.clone(),
        extends: extends.clone(),
        methods: methods.clone(),
        bindings: bindings.clone(),
        binding_methods,
    })
}

fn item_throws(item: &Item) -> Vec<Type> {
    let Item::FnDecl { params, throws, .. } = item else {
        return Vec::new();
    };
    let mut effects = throws.clone();
    if params.iter().any(|param| !param.decorators.is_empty())
        && !effects
            .iter()
            .any(|ty| ty == &Type::Named("ValidationError".to_string()))
    {
        effects.push(Type::Named("ValidationError".to_string()));
    }
    effects
}

fn item_type_alias_ty(item: &Item) -> Option<Type> {
    match item {
        Item::TypeAlias { ty, .. } => Some(ty.clone()),
        _ => None,
    }
}

fn item_enum_info(item: &Item) -> Option<ResolvedEnum> {
    match item {
        Item::EnumDecl { repr, members, .. } => Some(resolve_enum(repr, members).0),
        _ => None,
    }
}

struct Renamer {
    symbols: HashMap<String, String>,
    scopes: Vec<HashSet<String>>,
    /// Locals bound by `import * as m`. A member access on one of these is
    /// rewritten to the flat binding before the usual renaming applies.
    namespaces: HashSet<String>,
}

impl Renamer {
    fn new(symbols: HashMap<String, String>) -> Self {
        Self {
            symbols,
            scopes: Vec::new(),
            namespaces: HashSet::new(),
        }
    }

    /// The namespace a bare identifier names, if it is one and is not shadowed
    /// by a local binding of the same name.
    fn namespace_of(&self, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(name)
                if self.namespaces.contains(name)
                    && !self.scopes.iter().any(|scope| scope.contains(name)) =>
            {
                Some(name.clone())
            }
            _ => None,
        }
    }

    fn collapse_namespace_access(&mut self, expr: &mut Expr) {
        match &mut expr.kind {
            ExprKind::FieldAccess { object, field } => {
                if let Some(namespace) = self.namespace_of(object) {
                    expr.kind = ExprKind::Ident(namespace_member_binding(&namespace, field));
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                type_args,
                args,
                ..
            } => {
                if let Some(namespace) = self.namespace_of(object) {
                    let callee = namespace_member_binding(&namespace, method);
                    expr.kind = ExprKind::FnCall {
                        callee,
                        type_args: std::mem::take(type_args),
                        args: std::mem::take(args),
                    };
                }
            }
            _ => {}
        }
    }

    fn rename_item(&mut self, item: Item) -> Item {
        match item {
            Item::InterfaceDecl {
                name,
                mut type_params,
                mut extends,
                mut fields,
                from_type_alias,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                for ty in &mut extends {
                    self.rename_type(ty);
                }
                for field in &mut fields {
                    self.rename_type(&mut field.ty);
                }
                Item::InterfaceDecl {
                    name: self.rename_global(&name),
                    type_params,
                    extends,
                    fields,
                    from_type_alias,
                    span,
                }
            }
            Item::BehaviorInterfaceDecl {
                name,
                mut type_params,
                mut targets,
                mut extends,
                mut methods,
                mut bindings,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                for target in &mut targets {
                    self.rename_type(target);
                }
                for supertype in &mut extends {
                    self.rename_type(supertype);
                }
                for method in &mut methods {
                    self.rename_type_param_constraints(&mut method.type_params);
                    for param in &mut method.params {
                        self.rename_type(&mut param.ty);
                    }
                    self.rename_type(&mut method.ret_type);
                    for ty in &mut method.throws {
                        self.rename_type(ty);
                    }
                    self.push_scope();
                    for param in &method.params {
                        for binding in param.pattern.binding_names() {
                            self.declare_local(binding);
                        }
                    }
                    self.rename_stmts(&mut method.body);
                    self.pop_scope();
                }
                for binding in &mut bindings {
                    *binding = self.rename_global(binding);
                }
                Item::BehaviorInterfaceDecl {
                    name: self.rename_global(&name),
                    type_params,
                    targets,
                    extends,
                    methods,
                    bindings,
                    span,
                }
            }
            Item::TypeAlias {
                name,
                mut type_params,
                mut ty,
                mut merged_fields,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                self.rename_type(&mut ty);
                for field in &mut merged_fields {
                    self.rename_type(&mut field.ty);
                }
                Item::TypeAlias {
                    name: self.rename_global(&name),
                    type_params,
                    ty,
                    merged_fields,
                    span,
                }
            }
            Item::EnumDecl {
                name,
                mut repr,
                members,
                span,
            } => {
                self.rename_type(&mut repr);
                Item::EnumDecl {
                    name: self.rename_global(&name),
                    repr,
                    members,
                    span,
                }
            }
            Item::FnDecl {
                name,
                is_async,
                is_comptime,
                mut type_params,
                mut params,
                mut ret_type,
                mut throws,
                mut body,
                span,
            } => {
                let renamed = self.rename_global(&name);
                self.rename_type_param_constraints(&mut type_params);
                for param in &mut params {
                    self.rename_type(&mut param.ty);
                }
                self.rename_type(&mut ret_type);
                for ty in &mut throws {
                    self.rename_type(ty);
                }
                self.push_scope();
                for param in &params {
                    for name in param.pattern.binding_names() {
                        self.declare_local(name);
                    }
                }
                self.rename_stmts(&mut body);
                self.pop_scope();
                Item::FnDecl {
                    name: renamed,
                    is_async,
                    is_comptime,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    span,
                }
            }
            // Renaming a module's globals rewrites what the declaration says, not
            // where it was written, so the original span carries over to the new
            // node instead of being dropped.
            Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        mutable,
                        name,
                        mut ty,
                        mut value,
                        onfail,
                    },
                span,
            }) => {
                self.rename_type(&mut ty);
                if let Some(value) = &mut value {
                    self.rename_expr(value);
                }
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl {
                        mutable,
                        name: self.rename_global(&name),
                        ty,
                        value,
                        onfail,
                    },
                    span,
                })
            }
            Item::Stmt(mut stmt) => {
                self.rename_stmt(&mut stmt);
                Item::Stmt(stmt)
            }
        }
    }

    fn rename_stmts(&mut self, statements: &mut [Stmt]) {
        for statement in statements {
            self.rename_stmt(statement);
        }
    }

    fn rename_stmt(&mut self, statement: &mut Stmt) {
        // Rewriting in place keeps the node's span: only the kind changes.
        match &mut statement.kind {
            StmtKind::VarDecl {
                name, ty, value, ..
            } => {
                self.rename_type(ty);
                if let Some(value) = value {
                    self.rename_expr(value);
                }
                self.declare_local(name);
            }
            StmtKind::Assign { name, value, .. } => {
                *name = self.rename_reference(name);
                self.rename_expr(value);
            }
            StmtKind::IndexAssign { name, index, value } => {
                *name = self.rename_reference(name);
                self.rename_expr(index);
                self.rename_expr(value);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.rename_expr(object);
                self.rename_expr(value);
            }
            StmtKind::Return(Some(expr)) | StmtKind::Expr(expr) => self.rename_expr(expr),
            StmtKind::Return(None) => {}
            StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.rename_expr(value);
                }
            }
            StmtKind::Continue => {}
            StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                self.rename_expr(value);
                for binding in bindings {
                    self.declare_local(&binding.name);
                }
            }
            StmtKind::While { cond, body } => {
                self.rename_expr(cond);
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::DoWhile { body, cond } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
                self.rename_expr(cond);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.rename_stmt(init);
                self.rename_expr(cond);
                self.rename_stmt(update);
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
                self.pop_scope();
            }
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => {
                self.rename_expr(iterable);
                self.push_scope();
                self.declare_local(name);
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::ForIn { name, object, body } => {
                self.rename_expr(object);
                self.push_scope();
                self.declare_local(name);
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.rename_expr(expr);
                for case in cases {
                    // A case label is an ordinary expression, not a pattern:
                    // `case await next():` may call a renamed global just like
                    // the case body does.
                    self.rename_expr(&mut case.value);
                    for stmt in &mut case.body {
                        self.rename_stmt(stmt);
                    }
                }
                if let Some(default_body) = default {
                    self.rename_stmts(default_body);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.rename_expr(expr);
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        self.rename_expr(guard);
                    }
                    self.rename_stmts(&mut arm.body);
                }
                if let Some(default_body) = default {
                    self.rename_stmts(default_body);
                }
            }
            StmtKind::Throw(expr) => {
                self.rename_expr(expr);
            }
            StmtKind::TryCatch {
                try_body,
                catch_type,
                catch_body,
                finally_body,
                ..
            } => {
                // The handler's type is an annotation like any other. Leaving it
                // out kept the declared name while the declaration itself was
                // renamed, so codegen could not find a program's own error
                // interface: a panic in a synchronous `catch`, and a refused
                // binding in an `async` one.
                self.rename_type(catch_type);
                self.rename_stmts(try_body);
                self.rename_stmts(catch_body);
                if let Some(stmts) = finally_body {
                    self.rename_stmts(stmts);
                }
            }
            StmtKind::Defer { body, .. } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
        }
    }

    fn rename_expr(&mut self, expr: &mut Expr) {
        // A member access on an `import * as m` binding collapses to the flat
        // binding first, so the renaming below sees an ordinary identifier.
        // Done before the match because it replaces the node's whole kind.
        if !self.namespaces.is_empty() {
            self.collapse_namespace_access(expr);
        }
        // Rewriting in place keeps the node's span: only the kind changes.
        match &mut expr.kind {
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.rename_expr(value);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.rename_expr(base);
                for (_, value) in fields {
                    self.rename_expr(value);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.rename_expr(value);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.rename_expr(value);
                self.rename_expr(count);
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                self.rename_expr(object)
            }
            ExprKind::IndexAccess { object, index } => {
                self.rename_expr(object);
                self.rename_expr(index);
            }
            ExprKind::Ident(name) => *name = self.rename_reference(name),
            ExprKind::Borrow { name, .. } => *name = self.rename_reference(name),
            ExprKind::CallValue {
                callee,
                type_args,
                args,
            } => {
                self.rename_expr(callee);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::FnCall {
                callee,
                type_args,
                args,
            } => {
                *callee = self.rename_reference(callee);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::BinOp { left, right, .. } => {
                self.rename_expr(left);
                self.rename_expr(right);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.rename_expr(term);
                }
            }
            ExprKind::Pipeline { left, right } => {
                self.rename_expr(left);
                self.rename_expr(right);
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Try(inner)
            | ExprKind::Spread(inner) => self.rename_expr(inner),
            ExprKind::TypeAssert { value, ty } => {
                self.rename_expr(value);
                self.rename_type(ty);
            }
            ExprKind::Is { expr, ty } => {
                self.rename_expr(expr);
                self.rename_type(ty);
            }
            ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => self.rename_expr(inner),
            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => self.rename_expr(inner),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.rename_expr(cond);
                self.rename_expr(then_expr);
                self.rename_expr(else_expr);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.rename_expr(expr);
                    }
                }
            }
            ExprKind::MethodCall {
                object,
                type_args,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                type_args,
                args,
                ..
            } => {
                self.rename_expr(object);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::NewSet { ty, initial } => {
                if let Some(ty) = ty {
                    self.rename_type(ty);
                }
                if let Some(initial) = initial {
                    self.rename_expr(initial);
                }
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => {
                if let Some(key) = key {
                    self.rename_type(key);
                }
                if let Some(value) = value {
                    self.rename_type(value);
                }
                if let Some(initial) = initial {
                    self.rename_expr(initial);
                }
            }
            ExprKind::ArrowFn {
                type_params,
                params,
                ret_type,
                throws,
                body,
                ..
            } => {
                self.rename_type_param_constraints(type_params);
                self.push_scope();
                for param in params {
                    self.rename_type(&mut param.ty);
                    for name in param.pattern.binding_names() {
                        self.declare_local(name);
                    }
                }
                self.rename_type(ret_type);
                for ty in throws {
                    self.rename_type(ty);
                }
                self.rename_stmts(body);
                self.pop_scope();
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.rename_expr(cond);
                self.push_scope();
                self.rename_stmts(then_block);
                self.pop_scope();
                if let Some(block) = else_block {
                    self.push_scope();
                    self.rename_stmts(block);
                    self.pop_scope();
                }
            }
            ExprKind::Loop { body } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
            ExprKind::In { key, object } => {
                self.rename_expr(key);
                self.rename_expr(object);
            }
            ExprKind::Range { start, end, .. } => {
                self.rename_expr(start);
                self.rename_expr(end);
            }
            ExprKind::Await(inner) => {
                self.rename_expr(inner);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}
        }
    }

    fn rename_type(&mut self, ty: &mut Type) {
        match ty {
            Type::Named(name) => {
                // `Semaphore` has no type parameter, so it is `Type::Named`
                // rather than `Type::Apply`, but it is still both the
                // ambient type name and its own importable constructor
                // function, exactly like `Mutex`/`RwLock` above, so it needs
                // the same rename exemption.
                if name == "Semaphore" {
                    return;
                }
                let renamed = self.rename_global(name);
                if !crate::algorithm::is_algorithm_type_name(name)
                    || renamed.starts_with("__tyrus_module_")
                {
                    *name = renamed;
                }
            }
            Type::Array(inner)
            | Type::Readonly(inner)
            | Type::Ref(inner)
            | Type::MutRef(inner)
            | Type::Optional(inner)
            | Type::KeyOf(inner)
            | Type::Set(inner)
            | Type::BinaryHeap(inner)
            | Type::BinomialHeap(inner)
            | Type::UnionFind(inner)
            | Type::Counter(inner)
            | Type::Deque(inner)
            | Type::LinkedList(inner)
            | Type::DoubleLinkedList(inner)
            | Type::AvlTree(inner)
            | Type::RedBlackTree(inner)
            | Type::SplayTree(inner)
            | Type::Treap(inner)
            | Type::SortedSet(inner)
            | Type::SkipList(inner)
            | Type::Range(inner) => self.rename_type(inner),
            Type::Throws { function, effects } => {
                self.rename_type(function);
                for effect in effects {
                    self.rename_type(effect);
                }
            }
            Type::Result { success, error } => {
                self.rename_type(success);
                self.rename_type(error);
            }
            Type::SortedMap(key, value) => {
                self.rename_type(key);
                self.rename_type(value);
            }
            Type::Graph(node, weight) => {
                self.rename_type(node);
                self.rename_type(weight);
            }
            Type::Tuple(elements) | Type::Union(elements) => {
                for element in elements {
                    self.rename_type(element);
                }
            }
            Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => {
                for param in params {
                    self.rename_type(param);
                }
                self.rename_type(ret);
            }
            Type::Object(fields) => {
                for field in fields {
                    self.rename_type(&mut field.ty);
                }
            }
            Type::Apply { name, args } => {
                // `Mutex`/`MutexGuard`/`RwLock`/`RwReadGuard`/`RwWriteGuard`
                // are the ambient native types whose own name doubles as an
                // imported *value* (`Mutex`/`RwLock`'s own constructor call):
                // `symbols` maps that import to its native target
                // (`__tyrus_task_mutex_new`/`__tyrus_task_rwlock_new`), but
                // a `Type::Apply` here is the *type* position, which must
                // keep reading these names literally, renaming it here is
                // what corrupted every `Mutex<T>`/`MutexGuard<T>` annotation
                // into `Type::Unknown` once codegen's own type resolution no
                // longer recognized the substituted name. `Sender`/
                // `Receiver`/`Promise`/`JoinHandle` never hit this because
                // none of them are ever imported by name (only the functions
                // that produce them, `channel`/`spawn`, are), so `symbols`
                // never has an entry keyed by their own name to begin with.
                if !matches!(
                    name.as_str(),
                    "Mutex" | "MutexGuard" | "RwLock" | "RwReadGuard" | "RwWriteGuard"
                ) {
                    let renamed = self.rename_global(name);
                    if !crate::algorithm::is_algorithm_type_name(name)
                        || renamed.starts_with("__tyrus_module_")
                    {
                        *name = renamed;
                    }
                }
                for arg in args {
                    self.rename_type(arg);
                }
            }
            Type::Conditional {
                check,
                bound,
                then,
                otherwise,
            } => {
                self.rename_type(check);
                self.rename_type(bound);
                self.rename_type(then);
                self.rename_type(otherwise);
            }
            Type::Map(key, value) => {
                self.rename_type(key);
                self.rename_type(value);
            }
            Type::TypeQuery(expr) | Type::Lit(expr) => self.rename_expr(expr),
            Type::Infer
            | Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
            | Type::F32
            | Type::F64
            | Type::F128
            | Type::Decimal
            | Type::Char
            | Type::Bool
            | Type::Regex
            | Type::Str
            | Type::Void
            | Type::Generic(_)
            | Type::Unknown
            | Type::Never
            | Type::InferVar(_)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SegmentTreeLazy
            | Type::SparseTable
            | Type::BitSet
            | Type::Trie
            | Type::BloomFilter
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid => {}
        }
    }

    fn rename_type_param_constraints(&mut self, type_params: &mut [TypeParam]) {
        for type_param in type_params {
            if let Some(constraint) = &mut type_param.constraint {
                self.rename_type(constraint);
            }
        }
    }

    fn rename_global(&self, name: &str) -> String {
        self.symbols
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }

    fn rename_reference(&self, name: &str) -> String {
        if self.scopes.iter().rev().any(|scope| scope.contains(name)) {
            name.to_string()
        } else {
            self.rename_global(name)
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashSet::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_local(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string());
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/module_loader.rs"]
mod tests;
