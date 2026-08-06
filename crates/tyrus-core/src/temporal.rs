//! Shared definitions for the `tyrus:temporal` builtins.

use crate::ast::*;
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub fn time_zone_names() -> impl Iterator<Item = &'static str> {
    tyrus_temporal_data::TIME_ZONES.iter().map(|zone| zone.id)
}

pub fn time_zone_enum() -> ResolvedEnum {
    ResolvedEnum {
        repr: Type::I32,
        nominal: false,
        members: tyrus_temporal_data::TIME_ZONES
            .iter()
            .enumerate()
            .map(|(ordinal, zone)| {
                (
                    zone.member.to_string(),
                    Expr::synthetic(ExprKind::IntLit(ordinal as i128)),
                )
            })
            .collect(),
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
        assert!(builtins.contains_key("instantNow"));
        assert_eq!(builtins["timeZone"].throws.len(), 1);
    }
}
