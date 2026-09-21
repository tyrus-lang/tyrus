//! Shared definitions for the `tyrus:temporal` builtins.

use crate::ast::*;
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

fn temporal_function(target: &str, params: Vec<Type>, ret: Type, throws: bool) -> ExportInfo {
    ExportInfo {
        target: target.to_string(),
        ty: Type::Function {
            params,
            ret: Box::new(ret),
        },
        interface_fields: None,
        behavior_info: None,
        type_alias_ty: None,
        enum_info: None,
        throws: if throws {
            vec![Type::Named("TemporalError".to_string())]
        } else {
            Vec::new()
        },
    }
}

/// The member name of every timezone in the checked in catalog.
///
/// Only the tests read this today, which is why the compiler reports it as
/// unused when the crate is built without `cfg(test)`.
#[cfg(test)]
fn time_zone_names() -> impl Iterator<Item = &'static str> {
    tyrus_temporal_data::TIME_ZONES
        .iter()
        .map(|zone| zone.member)
}

pub fn time_zone_enum() -> ResolvedEnum {
    let members: Vec<(String, Expr)> = tyrus_temporal_data::TIME_ZONES
        .iter()
        .enumerate()
        .map(|(ordinal, zone)| {
            (
                zone.member.to_string(),
                Expr::synthetic(ExprKind::IntLit(ordinal as i128)),
            )
        })
        .collect();
    let count = members.len();
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members,
        member_kinds: vec![EnumPayload::Unit; count],
        is_algebraic: false,
    }
}

pub(crate) fn temporal_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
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
    ])
}

#[cfg(test)]
mod tests {
    use super::{temporal_builtins, time_zone_enum, time_zone_names};

    #[test]
    fn exposes_the_full_checked_in_timezone_catalog() {
        let names: Vec<_> = time_zone_names().collect();
        let timezone = time_zone_enum();

        assert!(names.len() > 500);
        assert_eq!(timezone.members.len(), names.len());
        assert_eq!(timezone.members[0].0, "Africa_Abidjan");
        assert!(timezone
            .members
            .iter()
            .any(|(name, _)| name == "Europe_Paris"));
    }

    #[test]
    fn encodes_timezone_punctuation_without_collisions() {
        let timezone = time_zone_enum();
        let mut names: Vec<_> = timezone.members.iter().map(|(name, _)| name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), timezone.members.len());
        assert!(timezone
            .members
            .iter()
            .any(|(name, _)| name == "Etc_GMT_Plus_1"));
        assert!(timezone
            .members
            .iter()
            .any(|(name, _)| name == "Etc_GMT_Minus_1"));
    }

    #[test]
    fn exports_dynamic_timezone_parsing_and_its_error_type() {
        let builtins = temporal_builtins();
        assert!(builtins.contains_key("timeZone"));
        assert!(builtins.contains_key("TemporalError"));
        assert!(builtins.contains_key("Instant"));
        assert!(builtins.contains_key("PlainTime"));
        assert!(builtins.contains_key("Duration"));
        assert!(builtins.contains_key("ZonedDateTime"));
        assert!(builtins.contains_key("PlainDateTime"));
        assert!(builtins.contains_key("PlainYearMonth"));
        assert!(builtins.contains_key("PlainMonthDay"));
        assert!(builtins.contains_key("zonedDateTimeFrom"));
        assert!(builtins.contains_key("instantToZonedDateTime"));
        assert!(builtins.contains_key("zonedDateTimeEquals"));
        assert!(builtins.contains_key("zonedDateTimeAddDuration"));
        assert!(builtins.contains_key("zonedDateTimeUntil"));
        assert!(builtins.contains_key("zonedDateTimeFormat"));
        assert!(builtins.contains_key("instantNow"));
        assert!(builtins.contains_key("instantFrom"));
        assert!(builtins.contains_key("instantAddDuration"));
        assert!(builtins.contains_key("instantSubtractDuration"));
        assert!(builtins.contains_key("plainDateAddDays"));
        assert!(builtins.contains_key("plainDateFromFields"));
        assert!(builtins.contains_key("plainDateWith"));
        assert!(builtins.contains_key("plainDateSubtractDuration"));
        assert!(builtins.contains_key("plainDateUntil"));
        assert!(builtins.contains_key("plainDateSince"));
        assert!(builtins.contains_key("plainDateUntilWithOptions"));
        assert!(builtins.contains_key("plainDateSinceWithOptions"));
        assert!(builtins.contains_key("plainDateDayOfWeek"));
        assert!(builtins.contains_key("plainDateDayOfYear"));
        assert!(builtins.contains_key("plainDateAddMonths"));
        assert!(builtins.contains_key("plainDateAddYears"));
        assert!(builtins.contains_key("plainDateDaysUntil"));
        assert!(builtins.contains_key("plainTimeFrom"));
        assert!(builtins.contains_key("plainTimeFromFields"));
        assert!(builtins.contains_key("plainTimeSubtractDuration"));
        assert!(builtins.contains_key("plainTimeUntil"));
        assert!(builtins.contains_key("plainTimeSince"));
        assert!(builtins.contains_key("plainTimeUntilWithOptions"));
        assert!(builtins.contains_key("plainTimeSinceWithOptions"));
        assert!(builtins.contains_key("plainTimeToString"));
        assert!(builtins.contains_key("plainTimeEquals"));
        assert!(builtins.contains_key("plainTimeAddSeconds"));
        assert!(builtins.contains_key("plainTimeSecondsUntil"));
        assert!(builtins.contains_key("plainTimeAddNanoseconds"));
        assert!(builtins.contains_key("plainTimeNanosecondsUntil"));
        assert!(builtins.contains_key("durationFromFields"));
        assert!(builtins.contains_key("durationTotal"));
        assert!(builtins.contains_key("plainDateAddDuration"));
        assert!(builtins.contains_key("plainTimeAddDuration"));
        assert!(builtins.contains_key("plainDateTimeFrom"));
        assert!(builtins.contains_key("plainDateTimeAddDuration"));
        assert!(builtins.contains_key("plainDateTimeUntil"));
        assert!(builtins.contains_key("plainDateTimeUntilWithOptions"));
        assert!(builtins.contains_key("plainDateTimeSinceWithOptions"));
        assert!(builtins.contains_key("durationRound"));
        assert!(builtins.contains_key("plainYearMonthFrom"));
        assert!(builtins.contains_key("plainYearMonthAdd"));
        assert!(builtins.contains_key("plainMonthDayFrom"));
        assert!(builtins.contains_key("plainMonthDayToPlainDate"));
        assert_eq!(builtins["timeZone"].throws.len(), 1);
    }
}
