use crate::ast::{EnumPayload, Expr, ExprKind, ResolvedEnum, Type};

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
        #[allow(clippy::excessive_precision)]
        "PHI" => Some(1.618_033_988_749_894_848_204_586_834_365_638_118),
        _ => None,
    }
}
