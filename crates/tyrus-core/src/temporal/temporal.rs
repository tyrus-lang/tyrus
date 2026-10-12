use crate::ast::*;
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;

#[path = "temporal_builtins/temporal_builtins.rs"]
mod temporal_builtins;

pub(crate) use temporal_builtins::temporal_builtins;

fn temporal_function(target: &str, params: Vec<Type>, ret: Type) -> ExportInfo {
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
        throws: Vec::new(),
        db_model: None,
    }
}

fn temporal_result_function(target: &str, params: Vec<Type>, success: Type) -> ExportInfo {
    let mut export = temporal_function(target, params, success.clone());
    let Type::Function { ret, .. } = &mut export.ty else {
        unreachable!("temporal_function always creates a function export");
    };
    *ret = Box::new(Type::Result {
        success: Box::new(success),
        error: Box::new(Type::Named("TemporalError".to_string())),
    });
    export
}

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

#[cfg(test)]
mod tests {
    use super::{temporal_builtins, time_zone_enum, time_zone_names};
    use crate::ast::Type;

    #[test]
    fn exposes_the_full_checked_in_timezone_catalog() {
        let names: Vec<_> = time_zone_names().collect();
        let timezone = time_zone_enum();

        assert!(names.len() > 500);
        assert_eq!(timezone.members.len(), names.len());
        assert_eq!(timezone.members[0].0, "Africa_Abidjan");
        assert!(
            timezone
                .members
                .iter()
                .any(|(name, _)| name == "Europe_Paris")
        );
    }

    #[test]
    fn encodes_timezone_punctuation_without_collisions() {
        let timezone = time_zone_enum();
        let mut names: Vec<_> = timezone.members.iter().map(|(name, _)| name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), timezone.members.len());
        assert!(
            timezone
                .members
                .iter()
                .any(|(name, _)| name == "Etc_GMT_Plus_1")
        );
        assert!(
            timezone
                .members
                .iter()
                .any(|(name, _)| name == "Etc_GMT_Minus_1")
        );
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
        let Type::Function { ret, .. } = &builtins["timeZone"].ty else {
            panic!("timeZone must export a function");
        };
        assert!(matches!(ret.as_ref(), Type::Result { .. }));
        assert!(builtins["timeZone"].throws.is_empty());
        for name in [
            "instantFrom",
            "instantFromEpochMilliseconds",
            "instantToEpochMilliseconds",
            "instantToString",
            "instantAddDuration",
            "instantSubtractDuration",
            "plainDateFrom",
            "plainTimeFrom",
            "plainDateTimeFrom",
            "plainYearMonthFrom",
            "plainMonthDayFrom",
            "plainDateFromFields",
            "plainDateWith",
            "plainDateSubtractDuration",
            "plainDateUntil",
            "plainDateSince",
            "plainDateToString",
            "plainDateAddDays",
            "plainDateDayOfWeek",
            "plainDateDayOfYear",
            "plainDateAddMonths",
            "plainDateAddYears",
            "plainDateDaysUntil",
            "plainDateAddDuration",
            "plainDateUntilWithOptions",
            "plainDateSinceWithOptions",
            "plainTimeFromFields",
            "plainTimeSubtractDuration",
            "plainTimeUntil",
            "plainTimeSince",
            "plainTimeUntilWithOptions",
            "plainTimeSinceWithOptions",
            "plainTimeToString",
            "plainTimeAddSeconds",
            "plainTimeSecondsUntil",
            "plainTimeAddNanoseconds",
            "plainTimeNanosecondsUntil",
            "plainTimeAddDuration",
            "plainDateTimeFromFields",
            "plainDateTimeToString",
            "plainDateTimeWith",
            "plainDateTimeAddDuration",
            "plainDateTimeSubtractDuration",
            "plainDateTimeUntil",
            "plainDateTimeSince",
            "plainDateTimeUntilWithOptions",
            "plainDateTimeSinceWithOptions",
            "plainYearMonthFromFields",
            "plainYearMonthToString",
            "plainYearMonthAdd",
            "plainMonthDayFromFields",
            "plainMonthDayToString",
            "plainMonthDayToPlainDate",
            "zonedDateTimeFrom",
            "zonedDateTimeToInstant",
            "zonedDateTimeToString",
            "zonedDateTimeAddDuration",
            "zonedDateTimeUntil",
            "zonedDateTimeFormat",
            "instantToZonedDateTime",
            "durationTotal",
            "durationRound",
        ] {
            let Type::Function { ret, .. } = &builtins[name].ty else {
                panic!("{name} must export a function");
            };
            assert!(matches!(ret.as_ref(), Type::Result { .. }));
            assert!(builtins[name].throws.is_empty());
        }
    }
}
