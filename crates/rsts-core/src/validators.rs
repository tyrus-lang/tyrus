use crate::ast::{Expr, Type, ValidatorDecorator};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidatorTargetKind {
    Field,
    Parameter,
}

#[derive(Debug, Clone)]
pub struct ValidatorDiagnostic {
    pub code: &'static str,
    pub message: String,
    pub help: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValidatorTarget {
    Numeric,
    String,
    Array,
    Any,
    Optional,
    Parameter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgKind {
    Number,
    Integer,
    String,
    Primitive,
    Array,
}

#[derive(Debug, Clone, Copy)]
struct ValidatorSpec {
    name: &'static str,
    target: ValidatorTarget,
    required_args: &'static [ArgKind],
    optional_args: &'static [ArgKind],
}

const NUMBER: &[ArgKind] = &[ArgKind::Number];
const NUMBER_NUMBER: &[ArgKind] = &[ArgKind::Number, ArgKind::Number];
const INTEGER: &[ArgKind] = &[ArgKind::Integer];
const INTEGER_STRING: &[ArgKind] = &[ArgKind::Integer, ArgKind::String];
const STRING: &[ArgKind] = &[ArgKind::String];
const PRIMITIVE: &[ArgKind] = &[ArgKind::Primitive];
const ARRAY: &[ArgKind] = &[ArgKind::Array];

const VALIDATORS: &[ValidatorSpec] = &[
    ValidatorSpec {
        name: "body",
        target: ValidatorTarget::Parameter,
        required_args: &[],
        optional_args: &[],
    },
    ValidatorSpec {
        name: "cep",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "cnpj",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "cpf",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "e164",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "email",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "endsWith",
        target: ValidatorTarget::String,
        required_args: STRING,
        optional_args: &[],
    },
    ValidatorSpec {
        name: "equal",
        target: ValidatorTarget::Any,
        required_args: PRIMITIVE,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "in",
        target: ValidatorTarget::Any,
        required_args: ARRAY,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "includes",
        target: ValidatorTarget::String,
        required_args: STRING,
        optional_args: &[],
    },
    ValidatorSpec {
        name: "integer",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "ip",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "ipv4",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "ipv6",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "isLowercase",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "isTrimmed",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "isUppercase",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "length",
        target: ValidatorTarget::String,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "lengthItems",
        target: ValidatorTarget::Array,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "max",
        target: ValidatorTarget::Numeric,
        required_args: NUMBER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "maxItems",
        target: ValidatorTarget::Array,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "maxLength",
        target: ValidatorTarget::String,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "min",
        target: ValidatorTarget::Numeric,
        required_args: NUMBER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "minItems",
        target: ValidatorTarget::Array,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "minLength",
        target: ValidatorTarget::String,
        required_args: INTEGER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "multipleOf",
        target: ValidatorTarget::Numeric,
        required_args: NUMBER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "negative",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "nonNegative",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "nonPositive",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notBlank",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notEmpty",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notEmptyItems",
        target: ValidatorTarget::Array,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notEqual",
        target: ValidatorTarget::Any,
        required_args: PRIMITIVE,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notIn",
        target: ValidatorTarget::Any,
        required_args: ARRAY,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "notNull",
        target: ValidatorTarget::Optional,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "port",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "positive",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "powerOfTwo",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "range",
        target: ValidatorTarget::Numeric,
        required_args: NUMBER_NUMBER,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "regex",
        target: ValidatorTarget::String,
        required_args: STRING,
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "required",
        target: ValidatorTarget::Any,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "safeInteger",
        target: ValidatorTarget::Numeric,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "startsWith",
        target: ValidatorTarget::String,
        required_args: STRING,
        optional_args: &[],
    },
    ValidatorSpec {
        name: "unique",
        target: ValidatorTarget::Array,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "url",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: STRING,
    },
    ValidatorSpec {
        name: "uuid",
        target: ValidatorTarget::String,
        required_args: &[],
        optional_args: INTEGER_STRING,
    },
];

pub fn validate_decorator(
    decorator: &ValidatorDecorator,
    target_type: &Type,
    target_kind: ValidatorTargetKind,
) -> Vec<ValidatorDiagnostic> {
    let Some(spec) = VALIDATORS
        .iter()
        .find(|spec| spec.name == decorator.name.as_str())
    else {
        return vec![ValidatorDiagnostic {
            code: "unknown-validator",
            message: format!("unknown validator `@{}`", decorator.name),
            help: Some(
                "use a built-in validator such as `@min`, `@email`, or `@notEqual`".to_string(),
            ),
        }];
    };

    let mut diagnostics = Vec::new();
    if !target_matches(spec.target, target_type, target_kind) {
        diagnostics.push(ValidatorDiagnostic {
            code: "invalid-validator-target",
            message: format!(
                "`@{}` cannot be used with `{}`",
                decorator.name, target_type
            ),
            help: Some(target_help(spec.target).to_string()),
        });
    }
    if let Some(message) = validate_args(spec, &decorator.args) {
        diagnostics.push(ValidatorDiagnostic {
            code: "invalid-validator-argument",
            message,
            help: Some(format!("expected signature `{}`", signature(spec))),
        });
    }
    diagnostics
}

fn target_matches(target: ValidatorTarget, ty: &Type, kind: ValidatorTargetKind) -> bool {
    match target {
        ValidatorTarget::Any => true,
        ValidatorTarget::Parameter => kind == ValidatorTargetKind::Parameter,
        ValidatorTarget::Optional => matches!(ty, Type::Optional(_)),
        ValidatorTarget::Numeric => is_numeric(unwrap_optional(ty)),
        ValidatorTarget::String => matches!(unwrap_optional(ty), Type::Str),
        ValidatorTarget::Array => matches!(unwrap_optional(ty), Type::Array(_)),
    }
}

fn unwrap_optional(ty: &Type) -> &Type {
    match ty {
        Type::Optional(inner) => inner,
        other => other,
    }
}

fn is_numeric(ty: &Type) -> bool {
    matches!(
        ty,
        Type::I32
            | Type::I64
            | Type::I128
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::F32
            | Type::F64
            | Type::F128
    )
}

fn validate_args(spec: &ValidatorSpec, args: &[Expr]) -> Option<String> {
    let min = spec.required_args.len();
    let max = min + spec.optional_args.len();
    if args.len() < min || args.len() > max {
        return Some(format!(
            "`@{}` expects {} argument{}, got {}",
            spec.name,
            if min == max {
                min.to_string()
            } else {
                format!("{min} to {max}")
            },
            if max == 1 { "" } else { "s" },
            args.len()
        ));
    }
    for (index, arg) in args.iter().enumerate() {
        let expected = if index < spec.required_args.len() {
            spec.required_args[index]
        } else {
            spec.optional_args[index - spec.required_args.len()]
        };
        if !arg_matches(expected, arg) {
            return Some(format!(
                "`@{}` argument {} must be {}",
                spec.name,
                index + 1,
                arg_kind_label(expected)
            ));
        }
    }
    None
}

fn arg_matches(kind: ArgKind, arg: &Expr) -> bool {
    match kind {
        ArgKind::Number => matches!(arg, Expr::IntLit(_) | Expr::FloatLit(_)),
        ArgKind::Integer => matches!(arg, Expr::IntLit(_)),
        ArgKind::String => matches!(arg, Expr::StrLit(_)),
        ArgKind::Primitive => matches!(
            arg,
            Expr::IntLit(_) | Expr::FloatLit(_) | Expr::StrLit(_) | Expr::BoolLit(_) | Expr::Null
        ),
        ArgKind::Array => matches!(arg, Expr::ArrayLit(_)),
    }
}

fn arg_kind_label(kind: ArgKind) -> &'static str {
    match kind {
        ArgKind::Number => "a numeric literal",
        ArgKind::Integer => "an integer literal",
        ArgKind::String => "a string literal",
        ArgKind::Primitive => "a primitive literal",
        ArgKind::Array => "an array literal",
    }
}

fn target_help(target: ValidatorTarget) -> &'static str {
    match target {
        ValidatorTarget::Numeric => "use this validator on a numeric type",
        ValidatorTarget::String => "use this validator on `string`",
        ValidatorTarget::Array => "use this validator on an array type",
        ValidatorTarget::Any => "use a supported validator for this target",
        ValidatorTarget::Optional => "use this validator on a nullable `T?` type",
        ValidatorTarget::Parameter => "use this validator on a function or handler parameter",
    }
}

fn signature(spec: &ValidatorSpec) -> String {
    let mut args = spec
        .required_args
        .iter()
        .map(|kind| arg_kind_signature(*kind, false))
        .collect::<Vec<_>>();
    args.extend(
        spec.optional_args
            .iter()
            .map(|kind| arg_kind_signature(*kind, true)),
    );
    format!("@{}({})", spec.name, args.join(", "))
}

fn arg_kind_signature(kind: ArgKind, optional: bool) -> String {
    let label = match kind {
        ArgKind::Number => "number",
        ArgKind::Integer => "integer",
        ArgKind::String => "string",
        ArgKind::Primitive => "primitive",
        ArgKind::Array => "array",
    };
    if optional {
        format!("{label}?")
    } else {
        label.to_string()
    }
}
