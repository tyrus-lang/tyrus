use super::*;
use tyrus_core::ast::ExprKind;

pub(crate) fn native_import_type(module: &str, name: &str) -> Option<Type> {
    if module == "tyrus:archive"
        || module == "tyrus:compress"
        || module == "tyrus:crypto"
        || module == "tyrus:encoding"
        || module == "tyrus:math"
        || module == "tyrus:net"
        || module == "tyrus:process"
        || module == "tyrus:temporal"
        || module == "tyrus:test"
    {
        return tyrus_core::module_loader::native_export_info(module, name).map(|(ty, _, _)| ty);
    }
    match (module, name) {
        ("tyrus:fs", "readFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:fs", "writeFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:http", "createRouter") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        ("tyrus:http", "HttpStatus") => Some(Type::Named("HttpStatus".to_string())),
        ("tyrus:http", "HttpReply") => Some(Type::Named("HttpReply".to_string())),
        ("tyrus:http", "HttpRouter") => Some(Type::Named("HttpRouter".to_string())),
        ("tyrus:http", "HttpRequest") => Some(Type::Named("HttpRequest".to_string())),
        ("tyrus:http", "HttpResponse") => Some(Type::Named("HttpResponse".to_string())),
        ("tyrus:http", "HttpCacheOptions") => Some(Type::Named("HttpCacheOptions".to_string())),
        ("tyrus:http", "HttpReplyOptions") => Some(Type::Named("HttpReplyOptions".to_string())),
        ("tyrus:http", "HttpError") => Some(Type::Named("HttpError".to_string())),
        ("tyrus:http", "HttpServer") => Some(Type::Named("HttpServer".to_string())),
        ("tyrus:http", "WebSocket") => Some(Type::Named("WebSocket".to_string())),
        ("tyrus:http", "WebSocketMessage") => Some(Type::Named("WebSocketMessage".to_string())),
        ("tyrus:http", "ServerOptions") => Some(Type::Named("ServerOptions".to_string())),
        ("tyrus:http", "RateLimit") => Some(Type::Named("RateLimit".to_string())),
        ("tyrus:http", "TlsOptions") => Some(Type::Named("TlsOptions".to_string())),
        ("tyrus:http", "TextBody") => Some(Type::Named("TextBody".to_string())),
        ("tyrus:http", "BytesBody") => Some(Type::Named("BytesBody".to_string())),
        ("tyrus:http", "StreamBody") => Some(Type::Named("StreamBody".to_string())),
        ("tyrus:http", "MultipartBody") => Some(Type::Named("MultipartBody".to_string())),
        ("tyrus:http", "MultipartPart") => Some(Type::Named("MultipartPart".to_string())),
        ("tyrus:http", "HttpClientResponse") => Some(Type::Named("HttpClientResponse".to_string())),
        ("tyrus:http", "HttpClientStreamResponse") => {
            Some(Type::Named("HttpClientStreamResponse".to_string()))
        }
        ("tyrus:http", "FetchOptions") => Some(Type::Named("FetchOptions".to_string())),
        ("tyrus:http", "HttpHeader") => Some(Type::Named("HttpHeader".to_string())),
        ("tyrus:http", "CorsOptions") => Some(Type::Named("CorsOptions".to_string())),
        ("tyrus:http", "CsrfOptions") => Some(Type::Named("CsrfOptions".to_string())),
        ("tyrus:http", "HttpAccessLog") => Some(Type::Named("HttpAccessLog".to_string())),
        ("tyrus:http", "FetchPolicyOptions") => Some(Type::Named("FetchPolicyOptions".to_string())),
        ("tyrus:http", "CookieOptions") => Some(Type::Named("CookieOptions".to_string())),
        ("tyrus:http", "HttpCookie") => Some(Type::Named("HttpCookie".to_string())),
        ("tyrus:utils", "styleText") => Some(Type::Named(
            tyrus_core::style_text::STYLE_TEXT_MARKER.to_string(),
        )),
        ("tyrus:utils", "figlet") => {
            Some(Type::Named(tyrus_core::figlet::FIGLET_MARKER.to_string()))
        }
        ("tyrus:cli", "isTTY") => Some(tyrus_core::cli::is_tty_type()),
        ("tyrus:cli", name) => tyrus_core::cli::prompt_builtins()
            .iter()
            .find(|builtin| builtin.name == name)
            .map(tyrus_core::cli::prompt_type),
        ("tyrus:task", "cancel") => Some(tyrus_core::task::cancel_type()),
        ("tyrus:task", "sleep") => Some(tyrus_core::task::sleep_type()),
        ("tyrus:task", "sleepAsync") => Some(tyrus_core::task::sleep_async_type()),
        ("tyrus:task", "spawn") => Some(tyrus_core::task::spawn_type()),
        ("tyrus:os", "EOL") => Some(Type::Str),
        ("tyrus:os", "platform") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("OsPlatform".to_string())),
        }),
        ("tyrus:os", "OsPlatform") => Some(Type::Named("OsPlatform".to_string())),
        ("tyrus:os", "arch") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("OsArch".to_string())),
        }),
        ("tyrus:os", "OsArch") => Some(Type::Named("OsArch".to_string())),
        (
            "tyrus:os",
            "hostname" | "release" | "systemName" | "locale" | "language" | "userName" | "homeDir"
            | "cacheDir" | "configDir" | "dataDir" | "tempDir",
        ) => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Str),
        }),
        ("tyrus:os", "whoami") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Str))),
        }),
        ("tyrus:os", "desktopDir" | "documentsDir") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Str))),
        }),
        ("tyrus:os", "appDataDir") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:os", "userInfo") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("UserInfo".to_string())),
        }),
        ("tyrus:os", "cpus") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Array(Box::new(Type::Named("CpuInfo".to_string())))),
        }),
        ("tyrus:os", "networkInterfaces") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Array(Box::new(Type::Named(
                "NetworkInterface".to_string(),
            )))),
        }),
        ("tyrus:os", "totalMem" | "freeMem" | "uptime") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::U64),
        }),
        ("tyrus:os", "loadAvg") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Array(Box::new(Type::F64))),
        }),
        ("tyrus:os", "battery") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Named(
                "BatteryInfo".to_string(),
            )))),
        }),
        ("tyrus:os", "cpuTemp") => Some(Type::Function {
            params: vec![Type::Union(vec![
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "celsius".to_string(),
                )))),
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "fahrenheit".to_string(),
                )))),
            ])],
            ret: Box::new(Type::Optional(Box::new(Type::F32))),
        }),
        ("tyrus:os", "notify") => Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Str,
                Type::Named("NotifyOptions".to_string()),
            ],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:os", "NotifyUrgency") => Some(Type::Named("NotifyUrgency".to_string())),
        ("tyrus:os", "requestAttention") => Some(Type::Function {
            params: vec![Type::Bool],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:os", "revealInFolder") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:os", "openUrl" | "trash") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Result {
                success: Box::new(Type::Void),
                error: Box::new(Type::Named("OsError".to_string())),
            }),
        }),
        ("tyrus:os", "clipboardWrite") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:os", "clipboardRead") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Str))),
        }),
        ("tyrus:os", "isDarkMode" | "isScreenLocked" | "isSessionLocked") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:os", "terminalSize") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Optional(Box::new(Type::Tuple(vec![
                Type::U16,
                Type::U16,
            ])))),
        }),
        ("tyrus:os", "preventSleep" | "allowSleep") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Result {
                success: Box::new(Type::Void),
                error: Box::new(Type::Named("OsError".to_string())),
            }),
        }),
        ("tyrus:os", "FontInfo") => Some(Type::Named("FontInfo".to_string())),
        ("tyrus:os", "systemFonts") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Array(Box::new(Type::Named("FontInfo".to_string())))),
        }),
        ("tyrus:os", "Color") => Some(Type::Named("Color".to_string())),
        ("tyrus:os", "accessibleColorContrast") => Some(Type::Function {
            params: vec![
                Type::Named("Color".to_string()),
                Type::Named("Color".to_string()),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:os", "SystemCapability") => Some(Type::Named("SystemCapability".to_string())),
        ("tyrus:os", "hasCapability") => Some(Type::Function {
            params: vec![Type::Named("SystemCapability".to_string())],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:temporal", "TimeZone") => Some(Type::Named("TimeZone".to_string())),
        ("tyrus:temporal", "TemporalError") => Some(Type::Named("TemporalError".to_string())),
        ("tyrus:temporal", "Instant") => Some(Type::Named("Instant".to_string())),
        ("tyrus:temporal", "ZonedDateTime") => Some(Type::Named("ZonedDateTime".to_string())),
        ("tyrus:temporal", "PlainDate") => Some(Type::Named("PlainDate".to_string())),
        ("tyrus:temporal", "PlainTime") => Some(Type::Named("PlainTime".to_string())),
        ("tyrus:temporal", "Duration") => Some(Type::Named("Duration".to_string())),
        ("tyrus:temporal", "PlainDateTime") => Some(Type::Named("PlainDateTime".to_string())),
        ("tyrus:temporal", "PlainYearMonth") => Some(Type::Named("PlainYearMonth".to_string())),
        ("tyrus:temporal", "PlainMonthDay") => Some(Type::Named("PlainMonthDay".to_string())),
        ("tyrus:temporal", "timeZone") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("TimeZone".to_string())),
        }),
        ("tyrus:temporal", "instantNow") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("Instant".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("ZonedDateTime".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeToInstant") => Some(Type::Function {
            params: vec![Type::Named("ZonedDateTime".to_string())],
            ret: Box::new(Type::Named("Instant".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeToString") => Some(Type::Function {
            params: vec![Type::Named("ZonedDateTime".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "instantToZonedDateTime") => Some(Type::Function {
            params: vec![
                Type::Named("Instant".to_string()),
                Type::Named("TimeZone".to_string()),
            ],
            ret: Box::new(Type::Named("ZonedDateTime".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeEquals") => Some(Type::Function {
            params: vec![
                Type::Named("ZonedDateTime".to_string()),
                Type::Named("ZonedDateTime".to_string()),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:temporal", "zonedDateTimeAddDuration") => Some(Type::Function {
            params: vec![
                Type::Named("ZonedDateTime".to_string()),
                Type::Named("Duration".to_string()),
            ],
            ret: Box::new(Type::Named("ZonedDateTime".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeUntil") => Some(Type::Function {
            params: vec![
                Type::Named("ZonedDateTime".to_string()),
                Type::Named("ZonedDateTime".to_string()),
            ],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "zonedDateTimeFormat") => Some(Type::Function {
            params: vec![Type::Named("ZonedDateTime".to_string()), Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "instantFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("Instant".to_string())),
        }),
        ("tyrus:temporal", "instantFromEpochMilliseconds") => Some(Type::Function {
            params: vec![Type::I64],
            ret: Box::new(Type::Named("Instant".to_string())),
        }),
        ("tyrus:temporal", "instantToEpochMilliseconds") => Some(Type::Function {
            params: vec![Type::Named("Instant".to_string())],
            ret: Box::new(Type::I64),
        }),
        ("tyrus:temporal", "instantToString") => Some(Type::Function {
            params: vec![Type::Named("Instant".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "instantAddDuration" | "instantSubtractDuration") => {
            Some(Type::Function {
                params: vec![
                    Type::Named("Instant".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                ret: Box::new(Type::Named("Instant".to_string())),
            })
        }
        ("tyrus:temporal", "plainDateFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateFromFields") => Some(Type::Function {
            params: vec![Type::Named("PlainDate".to_string())],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateWith") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("PlainDate".to_string()),
            ],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateSubtractDuration") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("Duration".to_string()),
            ],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateUntil" | "plainDateSince") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("PlainDate".to_string()),
            ],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "plainDateToString") => Some(Type::Function {
            params: vec![Type::Named("PlainDate".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "plainDateEquals") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("PlainDate".to_string()),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:temporal", "plainDateAddDays") => Some(Type::Function {
            params: vec![Type::Named("PlainDate".to_string()), Type::I64],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateDayOfWeek" | "plainDateDayOfYear") => Some(Type::Function {
            params: vec![Type::Named("PlainDate".to_string())],
            ret: Box::new(Type::U32),
        }),
        ("tyrus:temporal", "plainDateAddMonths" | "plainDateAddYears") => Some(Type::Function {
            params: vec![Type::Named("PlainDate".to_string()), Type::I64],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainDateDaysUntil") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("PlainDate".to_string()),
            ],
            ret: Box::new(Type::I64),
        }),
        ("tyrus:temporal", "plainTimeFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainTimeFromFields") => Some(Type::Function {
            params: vec![Type::Named("PlainTime".to_string())],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainTimeSubtractDuration") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("Duration".to_string()),
            ],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainTimeUntil" | "plainTimeSince") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("PlainTime".to_string()),
            ],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "plainTimeToString") => Some(Type::Function {
            params: vec![Type::Named("PlainTime".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "plainTimeEquals") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("PlainTime".to_string()),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:temporal", "plainTimeAddSeconds") => Some(Type::Function {
            params: vec![Type::Named("PlainTime".to_string()), Type::I64],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainTimeSecondsUntil") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("PlainTime".to_string()),
            ],
            ret: Box::new(Type::I64),
        }),
        ("tyrus:temporal", "plainTimeAddNanoseconds") => Some(Type::Function {
            params: vec![Type::Named("PlainTime".to_string()), Type::I64],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainTimeNanosecondsUntil") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("PlainTime".to_string()),
            ],
            ret: Box::new(Type::I64),
        }),
        ("tyrus:temporal", "durationFromFields") => Some(Type::Function {
            params: vec![Type::Named("Duration".to_string())],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "durationTotal") => Some(Type::Function {
            params: vec![Type::Named("Duration".to_string()), Type::Str],
            ret: Box::new(Type::I64),
        }),
        ("tyrus:temporal", "durationRound") => Some(Type::Function {
            params: vec![
                Type::Named("Duration".to_string()),
                Type::Str,
                Type::I64,
                Type::Str,
                Type::Named("PlainDate".to_string()),
            ],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "plainDateAddDuration") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDate".to_string()),
                Type::Named("Duration".to_string()),
            ],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        ("tyrus:temporal", "plainTimeAddDuration") => Some(Type::Function {
            params: vec![
                Type::Named("PlainTime".to_string()),
                Type::Named("Duration".to_string()),
            ],
            ret: Box::new(Type::Named("PlainTime".to_string())),
        }),
        ("tyrus:temporal", "plainDateTimeFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("PlainDateTime".to_string())),
        }),
        ("tyrus:temporal", "plainDateTimeFromFields") => Some(Type::Function {
            params: vec![Type::Named("PlainDateTime".to_string())],
            ret: Box::new(Type::Named("PlainDateTime".to_string())),
        }),
        ("tyrus:temporal", "plainDateTimeToString") => Some(Type::Function {
            params: vec![Type::Named("PlainDateTime".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "plainDateTimeEquals") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDateTime".to_string()),
                Type::Named("PlainDateTime".to_string()),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("tyrus:temporal", "plainDateTimeWith") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDateTime".to_string()),
                Type::Named("PlainDateTime".to_string()),
            ],
            ret: Box::new(Type::Named("PlainDateTime".to_string())),
        }),
        ("tyrus:temporal", "plainDateTimeAddDuration" | "plainDateTimeSubtractDuration") => {
            Some(Type::Function {
                params: vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                ret: Box::new(Type::Named("PlainDateTime".to_string())),
            })
        }
        ("tyrus:temporal", "plainDateTimeUntil" | "plainDateTimeSince") => Some(Type::Function {
            params: vec![
                Type::Named("PlainDateTime".to_string()),
                Type::Named("PlainDateTime".to_string()),
            ],
            ret: Box::new(Type::Named("Duration".to_string())),
        }),
        ("tyrus:temporal", "plainDateUntilWithOptions" | "plainDateSinceWithOptions") => {
            Some(Type::Function {
                params: vec![
                    Type::Named("PlainDate".to_string()),
                    Type::Named("PlainDate".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                ret: Box::new(Type::Named("Duration".to_string())),
            })
        }
        ("tyrus:temporal", "plainTimeUntilWithOptions" | "plainTimeSinceWithOptions") => {
            Some(Type::Function {
                params: vec![
                    Type::Named("PlainTime".to_string()),
                    Type::Named("PlainTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                ret: Box::new(Type::Named("Duration".to_string())),
            })
        }
        ("tyrus:temporal", "plainDateTimeUntilWithOptions" | "plainDateTimeSinceWithOptions") => {
            Some(Type::Function {
                params: vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                ret: Box::new(Type::Named("Duration".to_string())),
            })
        }
        ("tyrus:temporal", "plainYearMonthFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("PlainYearMonth".to_string())),
        }),
        ("tyrus:temporal", "plainYearMonthFromFields") => Some(Type::Function {
            params: vec![Type::Named("PlainYearMonth".to_string())],
            ret: Box::new(Type::Named("PlainYearMonth".to_string())),
        }),
        ("tyrus:temporal", "plainYearMonthToString") => Some(Type::Function {
            params: vec![Type::Named("PlainYearMonth".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "plainYearMonthAdd") => Some(Type::Function {
            params: vec![Type::Named("PlainYearMonth".to_string()), Type::I64],
            ret: Box::new(Type::Named("PlainYearMonth".to_string())),
        }),
        ("tyrus:temporal", "plainMonthDayFrom") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("PlainMonthDay".to_string())),
        }),
        ("tyrus:temporal", "plainMonthDayFromFields") => Some(Type::Function {
            params: vec![Type::Named("PlainMonthDay".to_string())],
            ret: Box::new(Type::Named("PlainMonthDay".to_string())),
        }),
        ("tyrus:temporal", "plainMonthDayToString") => Some(Type::Function {
            params: vec![Type::Named("PlainMonthDay".to_string())],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:temporal", "plainMonthDayToPlainDate") => Some(Type::Function {
            params: vec![Type::Named("PlainMonthDay".to_string()), Type::I32],
            ret: Box::new(Type::Named("PlainDate".to_string())),
        }),
        (
            "tyrus:math",
            "abs" | "sign" | "sqrt" | "cbrt" | "floor" | "ceil" | "trunc" | "round" | "sin" | "cos"
            | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp" | "log" | "log10"
            | "log2",
        ) => Some(Type::Function {
            params: vec![Type::F64],
            ret: Box::new(Type::F64),
        }),
        ("tyrus:math", "atan2") => Some(Type::Function {
            params: vec![Type::F64, Type::F64],
            ret: Box::new(Type::F64),
        }),
        ("tyrus:math", "pow") => Some(Type::Function {
            params: vec![Type::F64, Type::F64],
            ret: Box::new(Type::F64),
        }),
        ("tyrus:math", "max" | "min") => Some(Type::Function {
            params: vec![Type::F64, Type::F64],
            ret: Box::new(Type::F64),
        }),
        ("tyrus:math", "imul") => Some(Type::Function {
            params: vec![Type::I32, Type::I32],
            ret: Box::new(Type::I32),
        }),
        ("tyrus:math", "clz32") => Some(Type::Function {
            params: vec![Type::I32],
            ret: Box::new(Type::I32),
        }),
        ("tyrus:algorithm", "suffixArray") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Array(Box::new(Type::Usize))),
        }),
        ("tyrus:algorithm", "suffixArrayInfo") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("SuffixArrayInfo".to_string())),
        }),
        ("tyrus:algorithm", "SuffixArrayInfo") => Some(Type::Named("SuffixArrayInfo".to_string())),
        ("tyrus:algorithm", "suffixTreeUkkonen") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("SuffixTree".to_string())),
        }),
        ("tyrus:algorithm", "SuffixTree") => Some(Type::Named("SuffixTree".to_string())),
        ("tyrus:algorithm", "lcaBinaryLifting") => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Named("Lca".to_string())),
        }),
        ("tyrus:algorithm", "Lca") => Some(Type::Named("Lca".to_string())),
        ("tyrus:algorithm", "heavyLightDecomposition") => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Named("Hld".to_string())),
        }),
        ("tyrus:algorithm", "Hld") => Some(Type::Named("Hld".to_string())),
        ("tyrus:algorithm", "centroidDecomposition") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))],
            ret: Box::new(Type::Named("Centroid".to_string())),
        }),
        ("tyrus:algorithm", "Centroid") => Some(Type::Named("Centroid".to_string())),
        _ => tyrus_core::module_loader::native_export_info(module, name).map(|(ty, _, _)| ty),
    }
}
