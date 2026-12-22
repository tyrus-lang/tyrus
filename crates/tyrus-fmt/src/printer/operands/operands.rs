//! Where an expression needs parentheses to be read back as it was.
//!
//! The levels mirror the parser, from the loosest to the tightest: an operand
//! is wrapped when the parser would not read it whole at that position.

use super::*;

pub(super) type Level = u8;

pub(super) const TERNARY: Level = 0;
pub(super) const PIPELINE: Level = 1;
pub(super) const NULLISH: Level = 2;
pub(super) const OR: Level = 3;
pub(super) const AND: Level = 4;
pub(super) const BIT_OR: Level = 5;
pub(super) const BIT_XOR: Level = 6;
pub(super) const BIT_AND: Level = 7;
pub(super) const INEQUALITY: Level = 8;
pub(super) const MEMBERSHIP: Level = 9;
pub(super) const COMPARISON: Level = 10;
pub(super) const RANGE: Level = 11;
pub(super) const SHIFT: Level = 12;
pub(super) const ADDITION: Level = 13;
pub(super) const MULTIPLICATION: Level = 14;
pub(super) const POWER: Level = 15;
pub(super) const UNARY: Level = 16;
pub(super) const POSTFIX: Level = 17;
pub(super) const PRIMARY: Level = 18;

/// What is written right after an expression that a postfix form applies to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Suffix {
    /// `.member`, `?.member` or `(arguments)`.
    Access,
    /// `[index]`.
    Index,
    /// `!` or `?`.
    Mark,
    /// `as T` or `as const`.
    Assertion,
    /// `++` or `--`.
    Step,
}

fn binop_level(op: &BinOp) -> Level {
    match op {
        BinOp::NullCoalesce => NULLISH,
        BinOp::Or => OR,
        BinOp::And => AND,
        BinOp::BitOr => BIT_OR,
        BinOp::BitXor => BIT_XOR,
        BinOp::BitAnd => BIT_AND,
        BinOp::Neq => INEQUALITY,
        BinOp::Eq | BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => COMPARISON,
        BinOp::Shl | BinOp::Shr | BinOp::UShr => SHIFT,
        BinOp::Add | BinOp::Sub => ADDITION,
        BinOp::Mul | BinOp::Div | BinOp::Mod => MULTIPLICATION,
        BinOp::Pow => POWER,
    }
}

/// An expression that ends in a block, which would be taken for a statement or
/// swallow what follows when something is written after it.
fn ends_in_block(expr: &Expr) -> bool {
    matches!(
        expr.kind(),
        ExprKind::ArrowFn { .. } | ExprKind::If { .. } | ExprKind::Loop { .. }
    )
}

/// `await load()?` and what is read from it, which begin with a prefix although
/// they end in a postfix form.
fn begins_with_await(expr: &Expr) -> bool {
    match expr.kind() {
        ExprKind::Await(_) => true,
        ExprKind::Try(value)
        | ExprKind::ConstAssert(value)
        | ExprKind::TypeAssert { value, .. }
        | ExprKind::IndexAccess { object: value, .. } => begins_with_await(value),
        _ => false,
    }
}

fn negates_a_membership_test(inner: &Expr) -> bool {
    matches!(inner.kind(), ExprKind::Is { .. } | ExprKind::In { .. })
}

impl Printer {
    pub(super) fn print_wrapped(&mut self, expr: &Expr, wrapped: bool) {
        if wrapped {
            self.push("(");
        }
        self.print_expr(expr);
        if wrapped {
            self.push(")");
        }
    }

    fn level(&self, expr: &Expr) -> Level {
        match expr.kind() {
            ExprKind::Ternary { .. } => TERNARY,
            ExprKind::Pipeline { .. } => PIPELINE,
            ExprKind::BinOp { op, .. } => binop_level(op),
            ExprKind::In { .. } | ExprKind::Is { .. } => MEMBERSHIP,
            ExprKind::Not(inner) if negates_a_membership_test(inner) => MEMBERSHIP,
            ExprKind::ChainedComparison { .. } => COMPARISON,
            ExprKind::Range { .. } => RANGE,
            ExprKind::Not(_)
            | ExprKind::Neg(_)
            | ExprKind::BitNot(_)
            | ExprKind::Typeof(_)
            | ExprKind::Await(_)
            | ExprKind::PrefixIncr(_)
            | ExprKind::PrefixDecr(_)
            | ExprKind::Borrow { .. } => UNARY,
            ExprKind::IntLit(value) if *value < 0 => UNARY,
            ExprKind::TypeAssert { .. } => match self.typed_numeric_source(expr) {
                Some(source) if source.starts_with('-') => UNARY,
                Some(_) => PRIMARY,
                None => POSTFIX,
            },
            ExprKind::ConstAssert(_)
            | ExprKind::PostfixIncr(_)
            | ExprKind::PostfixDecr(_)
            | ExprKind::Unwrap(_)
            | ExprKind::Try(_)
            | ExprKind::FieldAccess { .. }
            | ExprKind::OptionalFieldAccess { .. }
            | ExprKind::IndexAccess { .. }
            | ExprKind::MethodCall { .. }
            | ExprKind::OptionalMethodCall { .. }
            | ExprKind::CallValue { .. } => POSTFIX,
            _ => PRIMARY,
        }
    }

    /// The type written at the very end of `expr`, which would go on reading a
    /// `?`, a `|`, a `&` or a `<` that follows it.
    fn trailing_type<'a>(&self, expr: &'a Expr) -> Option<&'a Type> {
        match expr.kind() {
            ExprKind::TypeAssert { ty, .. } if self.level(expr) == POSTFIX => Some(ty),
            ExprKind::Is { ty, .. } => Some(ty),
            ExprKind::BinOp { op, right, .. } => (!self.wraps_right(op, right))
                .then(|| self.trailing_type(right))
                .flatten(),
            ExprKind::ChainedComparison { terms, .. } => {
                terms.last().and_then(|term| self.trailing_type(term))
            }
            ExprKind::In { object: last, .. }
            | ExprKind::Range { end: last, .. }
            | ExprKind::Pipeline { right: last, .. } => self.trailing_type(last),
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::Await(inner) => self.trailing_type(inner),
            _ => None,
        }
    }

    /// Whether `expr` ends in a `!` or a `?`. Either one would join a `not` after
    /// it, and a `?` would join the dots of a range.
    fn ends_in_mark(&self, expr: &Expr) -> bool {
        match expr.kind() {
            ExprKind::Unwrap(_) | ExprKind::Try(_) => true,
            ExprKind::BinOp { op, right, .. } => {
                !self.wraps_right(op, right) && self.ends_in_mark(right)
            }
            ExprKind::ChainedComparison { terms, .. } => {
                terms.last().is_some_and(|term| self.ends_in_mark(term))
            }
            ExprKind::In { object: last, .. } | ExprKind::Range { end: last, .. } => {
                self.ends_in_mark(last)
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::Await(inner) => self.ends_in_mark(inner),
            _ => false,
        }
    }

    /// Whether the first `?` of `expr` would be taken by an `await` in front of
    /// it: `await f()?` propagates the failure of the awaited value.
    fn propagates_before_await(&self, expr: &Expr) -> bool {
        match expr.kind() {
            ExprKind::Try(_) => true,
            ExprKind::IndexAccess { object, .. } => {
                !self.wraps_base(object, Suffix::Index) && self.propagates_before_await(object)
            }
            ExprKind::FieldAccess { object, .. }
            | ExprKind::OptionalFieldAccess { object, .. }
            | ExprKind::MethodCall { object, .. }
            | ExprKind::OptionalMethodCall { object, .. } => {
                !self.wraps_base(object, Suffix::Access) && self.propagates_before_await(object)
            }
            ExprKind::CallValue { callee, .. } => {
                !self.wraps_callee(callee) && self.propagates_before_await(callee)
            }
            ExprKind::Unwrap(object) => {
                !self.wraps_base(object, Suffix::Mark) && self.propagates_before_await(object)
            }
            ExprKind::TypeAssert { value, .. } | ExprKind::ConstAssert(value) => {
                !self.wraps_base(value, Suffix::Assertion) && self.propagates_before_await(value)
            }
            ExprKind::PostfixIncr(value) | ExprKind::PostfixDecr(value) => {
                !self.wraps_base(value, Suffix::Step) && self.propagates_before_await(value)
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::Typeof(inner) => {
                self.level(expr) == UNARY
                    && !self.wraps_unary_operand(inner)
                    && self.propagates_before_await(inner)
            }
            _ => false,
        }
    }

    fn wraps_below(&self, expr: &Expr, level: Level) -> bool {
        self.level(expr) < level
    }

    pub(super) fn wraps_left(&self, op: &BinOp, left: &Expr) -> bool {
        let level = match op {
            BinOp::Eq | BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => RANGE,
            BinOp::Pow => UNARY,
            _ => binop_level(op),
        };
        self.wraps_below(left, level)
            || ends_in_block(left)
            || match op {
                BinOp::BitOr | BinOp::BitAnd => self.trailing_type(left).is_some(),
                BinOp::Lt | BinOp::Shl => {
                    matches!(self.trailing_type(left), Some(Type::Named(_)))
                }
                _ => false,
            }
    }

    pub(super) fn wraps_right(&self, op: &BinOp, right: &Expr) -> bool {
        let level = match op {
            BinOp::Pow => POWER,
            _ => binop_level(op) + 1,
        };
        self.wraps_below(right, level)
    }

    /// `next` is the operator written after the term, when there is one.
    pub(super) fn wraps_comparison_term(&self, term: &Expr, next: Option<&BinOp>) -> bool {
        match next {
            Some(op) => self.wraps_left(op, term),
            None => self.wraps_below(term, RANGE),
        }
    }

    pub(super) fn wraps_range_start(&self, start: &Expr) -> bool {
        self.wraps_range_end(start) || ends_in_block(start) || self.ends_in_mark(start)
    }

    pub(super) fn wraps_range_end(&self, end: &Expr) -> bool {
        self.wraps_below(end, SHIFT)
    }

    pub(super) fn wraps_condition(&self, cond: &Expr) -> bool {
        self.wraps_below(cond, PIPELINE)
            || ends_in_block(cond)
            || self.trailing_type(cond).is_some()
    }

    pub(super) fn wraps_pipeline_source(&self, source: &Expr) -> bool {
        self.wraps_below(source, PIPELINE) || ends_in_block(source)
    }

    pub(super) fn wraps_pipeline_stage(&self, stage: &Expr) -> bool {
        self.wraps_below(stage, POSTFIX) || begins_with_await(stage)
    }

    /// The left side of `in` and `is`. A key before `in` cannot itself be an
    /// `is` test, and a `!` right before either word would negate the test.
    pub(super) fn wraps_membership_subject(&self, subject: &Expr, before_in: bool) -> bool {
        let tests_a_type = match subject.kind() {
            ExprKind::Is { .. } => true,
            ExprKind::Not(inner) => matches!(inner.kind(), ExprKind::Is { .. }),
            _ => false,
        };
        self.wraps_below(subject, MEMBERSHIP)
            || ends_in_block(subject)
            || self.ends_in_mark(subject)
            || (before_in && tests_a_type)
    }

    pub(super) fn wraps_membership_object(&self, object: &Expr) -> bool {
        self.wraps_below(object, COMPARISON)
    }

    pub(super) fn wraps_unary_operand(&self, operand: &Expr) -> bool {
        self.wraps_below(operand, UNARY)
    }

    /// `- -x` without the space is the decrement operator.
    pub(super) fn wraps_negated(&self, operand: &Expr) -> bool {
        self.wraps_unary_operand(operand)
            || match operand.kind() {
                ExprKind::Neg(_) | ExprKind::PrefixDecr(_) => true,
                ExprKind::IntLit(value) => *value < 0,
                ExprKind::TypeAssert { .. } => self
                    .typed_numeric_source(operand)
                    .is_some_and(|source| source.starts_with('-')),
                _ => false,
            }
    }

    pub(super) fn wraps_awaited(&self, operand: &Expr) -> bool {
        self.wraps_unary_operand(operand) || self.propagates_before_await(operand)
    }

    /// The expression a postfix form applies to.
    pub(super) fn wraps_base(&self, base: &Expr, suffix: Suffix) -> bool {
        match base.kind() {
            ExprKind::Try(_) => !matches!(suffix, Suffix::Assertion | Suffix::Index),
            // `await load()?` applies the `?` to the awaited value.
            ExprKind::Await(_) => true,
            ExprKind::TypeAssert { .. } if self.level(base) == PRIMARY => {
                matches!(suffix, Suffix::Access)
            }
            ExprKind::TypeAssert { .. } | ExprKind::ConstAssert(_) => suffix != Suffix::Assertion,
            ExprKind::PostfixIncr(_) | ExprKind::PostfixDecr(_) => true,
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) => {
                matches!(suffix, Suffix::Access) || self.wraps_below(base, POSTFIX)
            }
            _ => self.wraps_below(base, POSTFIX) || ends_in_block(base),
        }
    }

    /// The value called in `callee(arguments)`. A member that is read and then
    /// called is not the same as a method, nor is a name in parentheses the same
    /// as a function.
    pub(super) fn wraps_callee(&self, callee: &Expr) -> bool {
        self.wraps_base(callee, Suffix::Access)
            || matches!(
                callee.kind(),
                ExprKind::Ident(_)
                    | ExprKind::FieldAccess { .. }
                    | ExprKind::OptionalFieldAccess { .. }
            )
    }

    pub(super) fn wraps_propagated(&self, value: &Expr) -> bool {
        match value.kind() {
            ExprKind::Await(awaited) => {
                matches!(awaited.kind(), ExprKind::Await(_) | ExprKind::Typeof(_))
                    || self.trailing_type(value).is_some()
            }
            _ => self.wraps_base(value, Suffix::Mark),
        }
    }
}
