use super::{TypeChecker, ValueType};
use crate::ast::{Expr, ExprKind, Type};
use crate::keywords::PRIMITIVE_TYPES;
use crate::module_loader::original_global_name;
use crate::span::Span;

/// Names that other languages give to a primitive type.
const FAMILIAR_NAMES: &[(&str, &str)] = &[
    ("Boolean", "boolean"),
    ("String", "string"),
    ("bigint", "i128"),
    ("bool", "boolean"),
    ("byte", "u8"),
    ("double", "f64"),
    ("float", "f64"),
    ("int", "i32"),
    ("long", "i64"),
    ("number", "f64"),
    ("str", "string"),
    ("uint", "u32"),
];

/// Whether `ty` keeps a `void` among its values, as `void[]` does. The result
/// of a function, a promise or a `Result` can be `void`: it is never stored.
fn keeps_void(ty: &Type) -> bool {
    let is_void = |ty: &Type| matches!(ty, Type::Void) || keeps_void(ty);
    match ty {
        Type::Array(inner)
        | Type::Optional(inner)
        | Type::Readonly(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Set(inner) => is_void(inner),
        Type::Map(key, value) => is_void(key) || is_void(value),
        Type::Tuple(items) | Type::Union(items) => items.iter().any(is_void),
        Type::Object(fields) => fields.iter().any(|field| is_void(&field.ty)),
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => {
            params.iter().any(is_void) || keeps_void(ret)
        }
        Type::Throws { function, .. } => keeps_void(function),
        Type::Result { success, error } => keeps_void(success) || is_void(error),
        // The contract of a route lists its responses in an object, where
        // `204: void` says that one has no body.
        Type::Apply { args, .. } => args
            .iter()
            .any(|arg| !matches!(arg, Type::Object(_)) && keeps_void(arg)),
        _ => false,
    }
}

/// `Promise<void[]>` as `Promise<void>`: waiting for calls that give nothing
/// gives nothing either.
pub(super) fn without_void_elements(ty: Type) -> Type {
    match ty {
        Type::Apply { name, mut args }
            if name == "Promise"
                && matches!(args.as_slice(), [Type::Array(element)] if matches!(**element, Type::Void)) =>
        {
            args[0] = Type::Void;
            Type::Apply { name, args }
        }
        other => other,
    }
}

impl TypeChecker {
    /// Reports `void` written as the type of a value.
    pub(super) fn check_value_type(&mut self, ty: &Type, span: Span) {
        if matches!(ty, Type::Void) || keeps_void(ty) {
            self.error_at_with_help(
                "E3325",
                "`void` is not the type of a value".to_string(),
                span,
                vec![
                    "`void` says that a function, a promise or a `Result` gives nothing; write the type of the value that is kept here"
                        .to_string(),
                ],
            );
            if let Some(last) = self.diagnostics.last_mut() {
                last.subject = Some("void".to_string());
            }
        }
    }

    /// Reports an expression that gives nothing where its value would be kept.
    /// Returns whether it did.
    pub(super) fn refuse_no_value(&mut self, value: &Expr, actual: &ValueType) -> bool {
        if !matches!(actual, ValueType::Known(Type::Void)) {
            return false;
        }
        let help = if matches!(value.kind(), ExprKind::Loop { .. }) {
            "a `loop` gives the value of its `break`: write `break value;` where it ends"
        } else {
            "call it as a statement of its own, or return a value from the function it calls"
        };
        self.error_at_with_help(
            "E3325",
            "this expression gives no value: its type is `void`".to_string(),
            value.span,
            vec![help.to_string()],
        );
        true
    }

    /// Whether an error already says that a type named in `ty` does not exist,
    /// which leaves nothing to say about the values given to it.
    pub(super) fn reported_as_unknown_type(&self, ty: &Type) -> bool {
        let mut missing = Vec::new();
        self.collect_unknown_type_names(ty, &mut missing);
        missing.iter().any(|name| {
            let reported = format!("cannot find type `{name}` in this scope");
            self.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "E0412" && diagnostic.message == reported)
        })
    }

    /// The type a name that does not exist was probably meant to be.
    pub(super) fn similar_type_help(&self, name: &str) -> Vec<String> {
        let written = original_global_name(name);
        let similar = FAMILIAR_NAMES
            .iter()
            .find(|(familiar, _)| *familiar == written)
            .map(|(_, primitive)| (*primitive).to_string())
            .or_else(|| self.closest_type_name(written));
        match similar.as_deref() {
            Some("f64") if written == "number" => vec![
                "replace `number` with `f64`".to_string(),
                "every number has a size: use `f64` for values with a fraction, and `i32` or `i64` for whole ones".to_string(),
            ],
            Some(similar) => vec![format!("replace `{written}` with `{similar}`")],
            None => Vec::new(),
        }
    }

    fn closest_type_name(&self, written: &str) -> Option<String> {
        closest_name(
            written,
            PRIMITIVE_TYPES
                .iter()
                .copied()
                .chain(self.interfaces.keys().map(String::as_str))
                .chain(self.enums.keys().map(String::as_str))
                .chain(self.type_aliases.keys().map(String::as_str))
                .map(original_global_name)
                .filter(|candidate| !candidate.starts_with("__")),
        )
    }
}

/// The one name `written` was most likely meant to be. Short names, and names
/// that resemble two others equally, get no answer.
pub(crate) fn closest_name<'a>(
    written: &str,
    candidates: impl Iterator<Item = &'a str>,
) -> Option<String> {
    let allowed = match written.chars().count() {
        0..=3 => return None,
        4..=6 => 1,
        _ => 2,
    };
    let mut near = candidates
        .filter(|candidate| *candidate != written)
        .map(|candidate| (edits_between(written, candidate), candidate))
        .filter(|(edits, _)| *edits <= allowed)
        .collect::<Vec<_>>();
    near.sort_unstable();
    near.dedup();
    match near.as_slice() {
        [(_, only)] => Some((*only).to_string()),
        [(best, first), (second, _), ..] if best < second => Some((*first).to_string()),
        _ => None,
    }
}

/// How many letters have to be added, removed, changed or swapped with their
/// neighbour to turn one name into the other.
fn edits_between(left: &str, right: &str) -> usize {
    let left = left.chars().collect::<Vec<_>>();
    let right = right.chars().collect::<Vec<_>>();
    let mut before = Vec::new();
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    for (row, letter) in left.iter().enumerate() {
        let mut current = vec![row + 1];
        for (column, other) in right.iter().enumerate() {
            let mut edits = (previous[column] + usize::from(letter != other))
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
            if row > 0 && column > 0 && *letter == right[column - 1] && left[row - 1] == *other {
                let swapped: &Vec<usize> = &before;
                edits = edits.min(swapped[column - 1] + 1);
            }
            current.push(edits);
        }
        before = std::mem::replace(&mut previous, current);
    }
    previous[right.len()]
}

#[cfg(test)]
mod tests {
    use super::edits_between;

    #[test]
    fn counts_the_letters_that_differ() {
        assert_eq!(edits_between("string", "string"), 0);
        assert_eq!(edits_between("strin", "string"), 1);
        assert_eq!(edits_between("stirng", "string"), 1);
        assert_eq!(edits_between("Usre", "User"), 1);
        assert_eq!(edits_between("", "User"), 4);
        assert_eq!(edits_between("Order", "User"), 3);
    }
}
