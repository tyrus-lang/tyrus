//! Shared definitions for the `tyrus:os` builtins.

use crate::ast::*;
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub fn os_platform_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            ("Linux".to_string(), Expr::synthetic(ExprKind::IntLit(0))),
            ("MacOS".to_string(), Expr::synthetic(ExprKind::IntLit(1))),
            ("Windows".to_string(), Expr::synthetic(ExprKind::IntLit(2))),
            ("Other".to_string(), Expr::synthetic(ExprKind::IntLit(3))),
        ],
        member_kinds: vec![EnumPayload::Unit; 4],
        is_algebraic: false,
    }
}

pub fn os_arch_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            ("X86_64".to_string(), Expr::synthetic(ExprKind::IntLit(0))),
            ("Aarch64".to_string(), Expr::synthetic(ExprKind::IntLit(1))),
            ("X86".to_string(), Expr::synthetic(ExprKind::IntLit(2))),
            ("Arm".to_string(), Expr::synthetic(ExprKind::IntLit(3))),
            ("Other".to_string(), Expr::synthetic(ExprKind::IntLit(4))),
        ],
        member_kinds: vec![EnumPayload::Unit; 5],
        is_algebraic: false,
    }
}

pub fn notify_urgency_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            ("Low".to_string(), Expr::synthetic(ExprKind::IntLit(0))),
            ("Normal".to_string(), Expr::synthetic(ExprKind::IntLit(1))),
            ("Critical".to_string(), Expr::synthetic(ExprKind::IntLit(2))),
        ],
        member_kinds: vec![EnumPayload::Unit; 3],
        is_algebraic: false,
    }
}

/// Ordinals must stay in sync with the `match` in
/// `tyrus_os_has_capability` (`crates/tyrus-runtime/src/os/os.rs`).
pub fn system_capability_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: vec![
            (
                "Notification".to_string(),
                Expr::synthetic(ExprKind::IntLit(0)),
            ),
            (
                "Clipboard".to_string(),
                Expr::synthetic(ExprKind::IntLit(1)),
            ),
            ("Battery".to_string(), Expr::synthetic(ExprKind::IntLit(2))),
            ("DarkMode".to_string(), Expr::synthetic(ExprKind::IntLit(3))),
            (
                "ScreenLock".to_string(),
                Expr::synthetic(ExprKind::IntLit(4)),
            ),
            (
                "SessionLock".to_string(),
                Expr::synthetic(ExprKind::IntLit(5)),
            ),
            (
                "SleepPrevention".to_string(),
                Expr::synthetic(ExprKind::IntLit(6)),
            ),
            ("Fonts".to_string(), Expr::synthetic(ExprKind::IntLit(7))),
        ],
        member_kinds: vec![EnumPayload::Unit; 8],
        is_algebraic: false,
    }
}

pub(crate) fn os_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "EOL".to_string(),
            ExportInfo {
                // A native constant: `ty` is a plain value type (not
                // `Type::Function`), so it type-checks as a read-only import
                // binding rather than a call. Codegen recognizes `target` in
                // the identifier fallback and emits the value directly, see
                // the "native constants" match in
                // `crates/tyrus-codegen/src/expressions/expressions.rs`.
                target: "__tyrus_os_EOL".to_string(),
                ty: Type::Str,
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "platform".to_string(),
            ExportInfo {
                target: "__tyrus_os_platform".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("OsPlatform".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "OsPlatform".to_string(),
            ExportInfo {
                target: "OsPlatform".to_string(),
                ty: Type::Named("OsPlatform".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(os_platform_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "arch".to_string(),
            ExportInfo {
                target: "__tyrus_os_arch".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("OsArch".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "OsArch".to_string(),
            ExportInfo {
                target: "OsArch".to_string(),
                ty: Type::Named("OsArch".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(os_arch_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "hostname".to_string(),
            ExportInfo {
                target: "__tyrus_os_hostname".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "release".to_string(),
            ExportInfo {
                target: "__tyrus_os_release".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "systemName".to_string(),
            ExportInfo {
                target: "__tyrus_os_systemName".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "locale".to_string(),
            ExportInfo {
                target: "__tyrus_os_locale".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "language".to_string(),
            ExportInfo {
                target: "__tyrus_os_language".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "userInfo".to_string(),
            ExportInfo {
                target: "__tyrus_os_userInfo".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("UserInfo".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "whoami".to_string(),
            ExportInfo {
                target: "__tyrus_os_whoami".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "userName".to_string(),
            ExportInfo {
                target: "__tyrus_os_userName".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "homeDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_homeDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "cacheDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_cacheDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "configDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_configDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "dataDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_dataDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "tempDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_tempDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "desktopDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_desktopDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "documentsDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_documentsDir".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "appDataDir".to_string(),
            ExportInfo {
                target: "__tyrus_os_appDataDir".to_string(),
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
            "cpus".to_string(),
            ExportInfo {
                target: "__tyrus_os_cpus".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Array(Box::new(Type::Named("CpuInfo".to_string())))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "totalMem".to_string(),
            ExportInfo {
                target: "__tyrus_os_totalMem".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "freeMem".to_string(),
            ExportInfo {
                target: "__tyrus_os_freeMem".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "uptime".to_string(),
            ExportInfo {
                target: "__tyrus_os_uptime".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "loadAvg".to_string(),
            ExportInfo {
                target: "__tyrus_os_loadAvg".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Array(Box::new(Type::F64))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "battery".to_string(),
            ExportInfo {
                target: "__tyrus_os_battery".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Optional(Box::new(Type::Named(
                        "BatteryInfo".to_string(),
                    )))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "cpuTemp".to_string(),
            ExportInfo {
                target: "__tyrus_os_cpuTemp".to_string(),
                // `unit` is optional (omitted = "celsius"); the type checker
                // special-cases this native's arity in `mandatory_count`
                // since native imports carry no `fn_param_metadata`.
                ty: Type::Function {
                    params: vec![Type::Union(vec![
                        Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                            "celsius".to_string(),
                        )))),
                        Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                            "fahrenheit".to_string(),
                        )))),
                    ])],
                    ret: Box::new(Type::Optional(Box::new(Type::F32))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "networkInterfaces".to_string(),
            ExportInfo {
                target: "__tyrus_os_networkInterfaces".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Array(Box::new(Type::Named(
                        "NetworkInterface".to_string(),
                    )))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "UserInfo".to_string(),
            ExportInfo {
                target: "UserInfo".to_string(),
                ty: Type::Named("UserInfo".to_string()),
                interface_fields: Some(crate::builtin_interfaces::user_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "CpuInfo".to_string(),
            ExportInfo {
                target: "CpuInfo".to_string(),
                ty: Type::Named("CpuInfo".to_string()),
                interface_fields: Some(crate::builtin_interfaces::cpu_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "BatteryInfo".to_string(),
            ExportInfo {
                target: "BatteryInfo".to_string(),
                ty: Type::Named("BatteryInfo".to_string()),
                interface_fields: Some(crate::builtin_interfaces::battery_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "NetworkInterface".to_string(),
            ExportInfo {
                target: "NetworkInterface".to_string(),
                ty: Type::Named("NetworkInterface".to_string()),
                interface_fields: Some(crate::builtin_interfaces::network_interface_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "OsError".to_string(),
            ExportInfo {
                target: "OsError".to_string(),
                ty: Type::Named("OsError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::os_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "NotifyOptions".to_string(),
            ExportInfo {
                target: "NotifyOptions".to_string(),
                ty: Type::Named("NotifyOptions".to_string()),
                interface_fields: Some(crate::builtin_interfaces::notify_options_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "NotifyUrgency".to_string(),
            ExportInfo {
                target: "NotifyUrgency".to_string(),
                ty: Type::Named("NotifyUrgency".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(notify_urgency_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "notify".to_string(),
            ExportInfo {
                target: "__tyrus_os_notify".to_string(),
                // `options` is optional (omitted = every field defaults);
                // the type checker special-cases this native's arity in
                // `mandatory_count`, the same mechanism `cpuTemp` uses.
                ty: Type::Function {
                    params: vec![
                        Type::Str,
                        Type::Str,
                        Type::Named("NotifyOptions".to_string()),
                    ],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "requestAttention".to_string(),
            ExportInfo {
                target: "__tyrus_os_requestAttention".to_string(),
                ty: Type::Function {
                    params: vec![Type::Bool],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "revealInFolder".to_string(),
            ExportInfo {
                target: "__tyrus_os_revealInFolder".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "openUrl".to_string(),
            ExportInfo {
                target: "__tyrus_os_openUrl".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("OsError".to_string())],
            },
        ),
        (
            "trash".to_string(),
            ExportInfo {
                target: "__tyrus_os_trash".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("OsError".to_string())],
            },
        ),
        (
            "clipboardWrite".to_string(),
            ExportInfo {
                target: "__tyrus_os_clipboardWrite".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "clipboardRead".to_string(),
            ExportInfo {
                target: "__tyrus_os_clipboardRead".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "isDarkMode".to_string(),
            ExportInfo {
                target: "__tyrus_os_isDarkMode".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "terminalSize".to_string(),
            ExportInfo {
                target: "__tyrus_os_terminalSize".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Optional(Box::new(Type::Tuple(vec![
                        Type::U16,
                        Type::U16,
                    ])))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "isScreenLocked".to_string(),
            ExportInfo {
                target: "__tyrus_os_isScreenLocked".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "isSessionLocked".to_string(),
            ExportInfo {
                target: "__tyrus_os_isSessionLocked".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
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
            "preventSleep".to_string(),
            ExportInfo {
                target: "__tyrus_os_preventSleep".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("OsError".to_string())],
            },
        ),
        (
            "allowSleep".to_string(),
            ExportInfo {
                target: "__tyrus_os_allowSleep".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("OsError".to_string())],
            },
        ),
        (
            "FontInfo".to_string(),
            ExportInfo {
                target: "FontInfo".to_string(),
                ty: Type::Named("FontInfo".to_string()),
                interface_fields: Some(crate::builtin_interfaces::font_info_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "systemFonts".to_string(),
            ExportInfo {
                target: "__tyrus_os_systemFonts".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Array(Box::new(Type::Named("FontInfo".to_string())))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "Color".to_string(),
            ExportInfo {
                target: "Color".to_string(),
                ty: Type::Named("Color".to_string()),
                interface_fields: Some(crate::builtin_interfaces::color_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "accessibleColorContrast".to_string(),
            ExportInfo {
                target: "__tyrus_os_accessibleColorContrast".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("Color".to_string()),
                        Type::Named("Color".to_string()),
                    ],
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
            "SystemCapability".to_string(),
            ExportInfo {
                target: "SystemCapability".to_string(),
                ty: Type::Named("SystemCapability".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(system_capability_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "hasCapability".to_string(),
            ExportInfo {
                target: "__tyrus_os_hasCapability".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("SystemCapability".to_string())],
                    ret: Box::new(Type::Bool),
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
