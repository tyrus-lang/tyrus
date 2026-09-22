use super::*;

#[allow(clippy::too_many_lines)]
pub(crate) fn temporal_builtins() -> HashMap<String, ExportInfo> {
    [
        (
            "TimeZone".to_string(),
            ExportInfo {
                target: "TimeZone".to_string(),
                ty: Type::Named("TimeZone".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: Some(time_zone_enum()),
                throws: Vec::new(),
            },
        ),
        (
            "TemporalError".to_string(),
            ExportInfo {
                target: "TemporalError".to_string(),
                ty: Type::Named("TemporalError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::temporal_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "Instant".to_string(),
            ExportInfo {
                target: "Instant".to_string(),
                ty: Type::Named("Instant".to_string()),
                interface_fields: Some(crate::builtin_interfaces::instant_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "ZonedDateTime".to_string(),
            ExportInfo {
                target: "ZonedDateTime".to_string(),
                ty: Type::Named("ZonedDateTime".to_string()),
                interface_fields: Some(crate::builtin_interfaces::zoned_date_time_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "zonedDateTimeFrom".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_from".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("ZonedDateTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "zonedDateTimeToInstant".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_toInstant".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("ZonedDateTime".to_string())],
                    ret: Box::new(Type::Named("Instant".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "zonedDateTimeToString".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_toString".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("ZonedDateTime".to_string())],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "zonedDateTimeEquals".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_equals".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("ZonedDateTime".to_string()),
                        Type::Named("ZonedDateTime".to_string()),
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
            "zonedDateTimeAddDuration".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_addDuration".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("ZonedDateTime".to_string()),
                        Type::Named("Duration".to_string()),
                    ],
                    ret: Box::new(Type::Named("ZonedDateTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "zonedDateTimeUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_until".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("ZonedDateTime".to_string()),
                        Type::Named("ZonedDateTime".to_string()),
                    ],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "zonedDateTimeFormat".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_zonedDateTime_format".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("ZonedDateTime".to_string()), Type::Str],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "PlainDate".to_string(),
            ExportInfo {
                target: "PlainDate".to_string(),
                ty: Type::Named("PlainDate".to_string()),
                interface_fields: Some(crate::builtin_interfaces::plain_date_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "PlainTime".to_string(),
            ExportInfo {
                target: "PlainTime".to_string(),
                ty: Type::Named("PlainTime".to_string()),
                interface_fields: Some(crate::builtin_interfaces::plain_time_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "Duration".to_string(),
            ExportInfo {
                target: "Duration".to_string(),
                ty: Type::Named("Duration".to_string()),
                interface_fields: Some(crate::builtin_interfaces::duration_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "PlainDateTime".to_string(),
            ExportInfo {
                target: "PlainDateTime".to_string(),
                ty: Type::Named("PlainDateTime".to_string()),
                interface_fields: Some(crate::builtin_interfaces::plain_date_time_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "PlainYearMonth".to_string(),
            ExportInfo {
                target: "PlainYearMonth".to_string(),
                ty: Type::Named("PlainYearMonth".to_string()),
                interface_fields: Some(crate::builtin_interfaces::plain_year_month_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "PlainMonthDay".to_string(),
            ExportInfo {
                target: "PlainMonthDay".to_string(),
                ty: Type::Named("PlainMonthDay".to_string()),
                interface_fields: Some(crate::builtin_interfaces::plain_month_day_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "plainDateTimeFrom".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_from",
                vec![Type::Str],
                Type::Named("PlainDateTime".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeFromFields".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_fromFields",
                vec![Type::Named("PlainDateTime".to_string())],
                Type::Named("PlainDateTime".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeToString".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_toString",
                vec![Type::Named("PlainDateTime".to_string())],
                Type::Str,
                true,
            ),
        ),
        (
            "plainDateTimeEquals".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_equals",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                ],
                Type::Bool,
                false,
            ),
        ),
        (
            "plainDateTimeWith".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_with",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                ],
                Type::Named("PlainDateTime".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeAddDuration".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_addDuration",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                Type::Named("PlainDateTime".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeSubtractDuration".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_subtractDuration",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                Type::Named("PlainDateTime".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeUntil".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_until",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeSince".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_since",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainYearMonthFrom".to_string(),
            temporal_function(
                "__tyrus_temporal_plainYearMonth_from",
                vec![Type::Str],
                Type::Named("PlainYearMonth".to_string()),
                true,
            ),
        ),
        (
            "plainYearMonthFromFields".to_string(),
            temporal_function(
                "__tyrus_temporal_plainYearMonth_fromFields",
                vec![Type::Named("PlainYearMonth".to_string())],
                Type::Named("PlainYearMonth".to_string()),
                true,
            ),
        ),
        (
            "plainYearMonthToString".to_string(),
            temporal_function(
                "__tyrus_temporal_plainYearMonth_toString",
                vec![Type::Named("PlainYearMonth".to_string())],
                Type::Str,
                true,
            ),
        ),
        (
            "plainYearMonthAdd".to_string(),
            temporal_function(
                "__tyrus_temporal_plainYearMonth_add",
                vec![Type::Named("PlainYearMonth".to_string()), Type::I64],
                Type::Named("PlainYearMonth".to_string()),
                true,
            ),
        ),
        (
            "plainMonthDayFrom".to_string(),
            temporal_function(
                "__tyrus_temporal_plainMonthDay_from",
                vec![Type::Str],
                Type::Named("PlainMonthDay".to_string()),
                true,
            ),
        ),
        (
            "plainMonthDayFromFields".to_string(),
            temporal_function(
                "__tyrus_temporal_plainMonthDay_fromFields",
                vec![Type::Named("PlainMonthDay".to_string())],
                Type::Named("PlainMonthDay".to_string()),
                true,
            ),
        ),
        (
            "plainMonthDayToString".to_string(),
            temporal_function(
                "__tyrus_temporal_plainMonthDay_toString",
                vec![Type::Named("PlainMonthDay".to_string())],
                Type::Str,
                true,
            ),
        ),
        (
            "plainMonthDayToPlainDate".to_string(),
            temporal_function(
                "__tyrus_temporal_plainMonthDay_toPlainDate",
                vec![Type::Named("PlainMonthDay".to_string()), Type::I32],
                Type::Named("PlainDate".to_string()),
                true,
            ),
        ),
        (
            "durationRound".to_string(),
            temporal_function(
                "__tyrus_temporal_duration_round",
                vec![
                    Type::Named("Duration".to_string()),
                    Type::Str,
                    Type::I64,
                    Type::Str,
                    Type::Named("PlainDate".to_string()),
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainDateUntilWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDate_untilWithOptions",
                vec![
                    Type::Named("PlainDate".to_string()),
                    Type::Named("PlainDate".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainDateSinceWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDate_sinceWithOptions",
                vec![
                    Type::Named("PlainDate".to_string()),
                    Type::Named("PlainDate".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainTimeUntilWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainTime_untilWithOptions",
                vec![
                    Type::Named("PlainTime".to_string()),
                    Type::Named("PlainTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainTimeSinceWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainTime_sinceWithOptions",
                vec![
                    Type::Named("PlainTime".to_string()),
                    Type::Named("PlainTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeUntilWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_untilWithOptions",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "plainDateTimeSinceWithOptions".to_string(),
            temporal_function(
                "__tyrus_temporal_plainDateTime_sinceWithOptions",
                vec![
                    Type::Named("PlainDateTime".to_string()),
                    Type::Named("PlainDateTime".to_string()),
                    Type::Str,
                    Type::Str,
                    Type::I64,
                    Type::Str,
                ],
                Type::Named("Duration".to_string()),
                true,
            ),
        ),
        (
            "timeZone".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_timezone_from".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("TimeZone".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantNow".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_now".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("Instant".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "instantFrom".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_from".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("Instant".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantFromEpochMilliseconds".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_fromEpochMilliseconds".to_string(),
                ty: Type::Function {
                    params: vec![Type::I64],
                    ret: Box::new(Type::Named("Instant".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantToEpochMilliseconds".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_toEpochMilliseconds".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("Instant".to_string())],
                    ret: Box::new(Type::I64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantToString".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_toString".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("Instant".to_string())],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantAddDuration".to_string(),
            temporal_function(
                "__tyrus_temporal_instant_addDuration",
                vec![
                    Type::Named("Instant".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                Type::Named("Instant".to_string()),
                true,
            ),
        ),
        (
            "instantSubtractDuration".to_string(),
            temporal_function(
                "__tyrus_temporal_instant_subtractDuration",
                vec![
                    Type::Named("Instant".to_string()),
                    Type::Named("Duration".to_string()),
                ],
                Type::Named("Instant".to_string()),
                true,
            ),
        ),
        (
            "plainDateFrom".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_from".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "instantToZonedDateTime".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_instant_toZonedDateTime".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("Instant".to_string()),
                        Type::Named("TimeZone".to_string()),
                    ],
                    ret: Box::new(Type::Named("ZonedDateTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateFromFields".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_fromFields".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string())],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateWith".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_with".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("PlainDate".to_string()),
                    ],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateSubtractDuration".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_subtractDuration".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("Duration".to_string()),
                    ],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_until".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("PlainDate".to_string()),
                    ],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateSince".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_since".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("PlainDate".to_string()),
                    ],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeFromFields".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_fromFields".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainTime".to_string())],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeSubtractDuration".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_subtractDuration".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("Duration".to_string()),
                    ],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_until".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("PlainTime".to_string()),
                    ],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeSince".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_since".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("PlainTime".to_string()),
                    ],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateToString".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_toString".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string())],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateEquals".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_equals".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("PlainDate".to_string()),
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
            "plainDateAddDays".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_addDays".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string()), Type::I64],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateDayOfWeek".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_dayOfWeek".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string())],
                    ret: Box::new(Type::U32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateDayOfYear".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_dayOfYear".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string())],
                    ret: Box::new(Type::U32),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateAddMonths".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_addMonths".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string()), Type::I64],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateAddYears".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_addYears".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainDate".to_string()), Type::I64],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateDaysUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_daysUntil".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("PlainDate".to_string()),
                    ],
                    ret: Box::new(Type::I64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeFrom".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_from".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeToString".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_toString".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainTime".to_string())],
                    ret: Box::new(Type::Str),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeEquals".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_equals".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("PlainTime".to_string()),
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
            "plainTimeAddSeconds".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_addSeconds".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainTime".to_string()), Type::I64],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeSecondsUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_secondsUntil".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("PlainTime".to_string()),
                    ],
                    ret: Box::new(Type::I64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeAddNanoseconds".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_addNanoseconds".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("PlainTime".to_string()), Type::I64],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeNanosecondsUntil".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_nanosecondsUntil".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("PlainTime".to_string()),
                    ],
                    ret: Box::new(Type::I64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "durationFromFields".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_duration_fromFields".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("Duration".to_string())],
                    ret: Box::new(Type::Named("Duration".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "durationTotal".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_duration_total".to_string(),
                ty: Type::Function {
                    params: vec![Type::Named("Duration".to_string()), Type::Str],
                    ret: Box::new(Type::I64),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainDateAddDuration".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainDate_addDuration".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainDate".to_string()),
                        Type::Named("Duration".to_string()),
                    ],
                    ret: Box::new(Type::Named("PlainDate".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
        (
            "plainTimeAddDuration".to_string(),
            ExportInfo {
                target: "__tyrus_temporal_plainTime_addDuration".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::Named("PlainTime".to_string()),
                        Type::Named("Duration".to_string()),
                    ],
                    ret: Box::new(Type::Named("PlainTime".to_string())),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("TemporalError".to_string())],
            },
        ),
    ]
    .into_iter()
    .collect()
}
