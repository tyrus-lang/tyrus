//! Gives a literal inside the payload of an enum pattern its meaning.
//!
//! `Shape.Rect(width, 2.0)` matches only rectangles of height 2. The arm is
//! rewritten, after every check, to bind that field and compare it in the
//! guard, which runs once the variant is known and its payload can be read.

use crate::ast::{
    BinOp, Expr, ExprKind, MatchArm, MatchArrayElement, MatchPattern, ObjectMatchField,
};
use crate::span::Span;

pub(crate) fn rewrite(arms: &mut Vec<MatchArm>) {
    if !arms.iter().any(|arm| compares_payload(&arm.pattern)) {
        return;
    }
    let mut rewritten = Vec::with_capacity(arms.len());
    for arm in arms.drain(..) {
        if !compares_payload(&arm.pattern) {
            rewritten.push(arm);
            continue;
        }
        // Each alternative compares its own fields, so it becomes its own arm.
        let alternatives = match arm.pattern.clone() {
            MatchPattern::Or(alternatives) => alternatives,
            pattern => vec![pattern],
        };
        for pattern in alternatives {
            let mut arm = MatchArm {
                pattern,
                ..arm.clone()
            };
            let mut comparisons = Vec::new();
            if let MatchPattern::EnumVariant {
                binding: Some(payload),
                ..
            } = &mut arm.pattern
            {
                take_literals(payload, arm.pattern_span, &mut comparisons);
            }
            arm.guard = comparisons
                .into_iter()
                .chain(arm.guard.take())
                .reduce(|left, right| binary(BinOp::And, left, right));
            rewritten.push(arm);
        }
    }
    *arms = rewritten;
}

/// Whether the pattern matches only some values of the variants it names.
pub(crate) fn compares_payload(pattern: &MatchPattern) -> bool {
    match pattern {
        MatchPattern::EnumVariant {
            binding: Some(payload),
            ..
        } => holds_literal(payload),
        MatchPattern::Or(alternatives) => alternatives.iter().any(compares_payload),
        _ => false,
    }
}

fn holds_literal(pattern: &MatchPattern) -> bool {
    match pattern {
        MatchPattern::Lit(_) => true,
        MatchPattern::Tuple(elements) => elements
            .iter()
            .any(|element| matches!(element, MatchPattern::Lit(_))),
        MatchPattern::Array { elements, .. } => elements
            .iter()
            .any(|element: &MatchArrayElement| matches!(element.pattern, MatchPattern::Lit(_))),
        MatchPattern::Object(fields) => fields
            .iter()
            .any(|field: &ObjectMatchField| field.literal.is_some()),
        _ => false,
    }
}

fn take_literals(payload: &mut MatchPattern, span: Span, comparisons: &mut Vec<Expr>) {
    match payload {
        MatchPattern::Lit(_) => take_literal(payload, span, comparisons),
        MatchPattern::Tuple(elements) => {
            for element in elements {
                take_literal(element, span, comparisons);
            }
        }
        MatchPattern::Array { elements, .. } => {
            for element in elements {
                take_literal(&mut element.pattern, span, comparisons);
            }
        }
        MatchPattern::Object(fields) => {
            for field in fields {
                if let Some(literal) = field.literal.take() {
                    let name = field
                        .binding
                        .get_or_insert_with(|| field_name(span, comparisons.len()))
                        .clone();
                    comparisons.push(compares(name, literal));
                }
            }
        }
        _ => {}
    }
}

fn take_literal(pattern: &mut MatchPattern, span: Span, comparisons: &mut Vec<Expr>) {
    if !matches!(pattern, MatchPattern::Lit(_)) {
        return;
    }
    let name = field_name(span, comparisons.len());
    if let MatchPattern::Lit(literal) =
        std::mem::replace(pattern, MatchPattern::Binding(name.clone()))
    {
        comparisons.push(compares(name, literal));
    }
}

fn field_name(span: Span, index: usize) -> String {
    format!("__tyrus_field_{}_{index}", span.start)
}

fn compares(name: String, literal: Expr) -> Expr {
    let field = Expr {
        kind: ExprKind::Ident(name),
        span: literal.span,
    };
    binary(BinOp::Eq, field, literal)
}

fn binary(op: BinOp, left: Expr, right: Expr) -> Expr {
    let span = right.span;
    Expr {
        kind: ExprKind::BinOp {
            op,
            left: Box::new(left),
            right: Box::new(right),
        },
        span,
    }
}
