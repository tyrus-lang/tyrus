//! Settles the return type of a function that does not write one.

use super::*;

/// One `return` of a function whose return type is being inferred.
#[derive(Debug, Clone)]
pub(super) struct ReturnedValue {
    pub(super) ty: ValueType,
    pub(super) span: Span,
}

impl TypeChecker {
    pub(super) fn record_inferred_return(&mut self, ty: ValueType, span: Span) {
        if let Some(returns) = self.inferred_returns.last_mut() {
            returns.push(ReturnedValue { ty, span });
        }
    }

    /// The type every `return` of the function agrees on. Values that do not
    /// agree are reported: calling the function `void` instead would let the
    /// program build and drop what it returns.
    pub(super) fn settle_inferred_return(
        &mut self,
        returned: &[ReturnedValue],
        function: Span,
        is_async: bool,
    ) -> Type {
        if returned.is_empty() {
            return Type::Void;
        }
        if let Some(agreed) = agreed_return_type(returned) {
            return agreed;
        }
        if returned
            .iter()
            .any(|value| matches!(value.ty, ValueType::Unknown | ValueType::Error))
        {
            return Type::Void;
        }
        self.report_uninferred_return(returned, function, is_async);
        Type::Unknown
    }

    fn report_uninferred_return(
        &mut self,
        returned: &[ReturnedValue],
        function: Span,
        is_async: bool,
    ) {
        let annotate = |ty: &str| {
            if is_async {
                format!("annotate the return type as `: Promise<{ty}>`")
            } else {
                format!("annotate the return type as `: {ty}`")
            }
        };
        let first = &returned[0];
        let (offending, message, help) = if let Some((value, object, suffix)) = returned
            .iter()
            .find_map(|value| returned_object(&value.ty).map(|(ty, suffix)| (value, ty, suffix)))
        {
            let candidates = match self.infer_named_object_binding_type(object) {
                ObjectBindingInference::Unique(name) => vec![name],
                ObjectBindingInference::Ambiguous(names) => names,
                ObjectBindingInference::None => Vec::new(),
            };
            (
                value,
                "a function that returns an object literal requires an explicit return type"
                    .to_string(),
                candidates
                    .iter()
                    .map(|name| annotate(&format!("{name}{suffix}")))
                    .collect::<Vec<_>>(),
            )
        } else if let Some((value, payload)) = value_beside_empty_return(returned) {
            (
                value,
                format!(
                    "cannot infer the return type: this returns `{payload}`, but another `return` has no value"
                ),
                vec![annotate(&format!("{payload}?"))],
            )
        } else if let Some(other) = returned
            .iter()
            .skip(1)
            .find(|value| value.ty.display() != first.ty.display())
        {
            (
                other,
                format!(
                    "cannot infer the return type: this returns `{}`, but an earlier `return` gives `{}`",
                    returned_type_name(&other.ty),
                    returned_type_name(&first.ty)
                ),
                vec!["write the return type the function should have".to_string()],
            )
        } else {
            (
                first,
                "cannot infer the return type of this function from the value it returns"
                    .to_string(),
                vec!["write the return type the function should have".to_string()],
            )
        };
        let span = offending.span;
        self.error_at_with_help("E0283", message, span, help);
        let signature = self
            .source_text
            .as_deref()
            .and_then(|source| parameter_list_span(source, function));
        if let (Some(signature), Some(last)) = (signature, self.diagnostics.last_mut()) {
            last.related.push((
                signature,
                "the return type belongs after this parameter list".to_string(),
            ));
        }
    }
}

/// The object literal a returned value is, or is an array of.
fn returned_object(value: &ValueType) -> Option<(&ValueType, &'static str)> {
    match value {
        ValueType::Object(_) => Some((value, "")),
        ValueType::Array(items) => items
            .first()
            .filter(|item| matches!(item, ValueType::Object(_)))
            .map(|item| (item, "[]")),
        _ => None,
    }
}

fn returned_type_name(value: &ValueType) -> String {
    concrete_value_type(value).map_or_else(|| value.display(), |ty| ty.to_string())
}

fn agreed_return_type(returned: &[ReturnedValue]) -> Option<Type> {
    returned
        .iter()
        .filter_map(|value| concrete_value_type(&value.ty))
        .find(|candidate| {
            returned
                .iter()
                .all(|value| returns_as(&value.ty, candidate))
        })
}

/// Whether the value needs no conversion to be returned as `ty`. An integer
/// literal takes a wider type on its own; a narrower one could lose digits.
fn returns_as(value: &ValueType, ty: &Type) -> bool {
    match (value, ty) {
        (
            ValueType::IntegerLiteral,
            Type::I32 | Type::I64 | Type::I128 | Type::U64 | Type::U128 | Type::Usize,
        )
        | (ValueType::NegativeIntegerLiteral, Type::I32 | Type::I64 | Type::I128) => true,
        (_, Type::Optional(inner)) if returns_as(value, inner) => true,
        _ => concrete_value_type(value).as_ref() == Some(ty),
    }
}

fn value_beside_empty_return(returned: &[ReturnedValue]) -> Option<(&ReturnedValue, Type)> {
    let (empty, values): (Vec<_>, Vec<_>) = returned
        .iter()
        .partition(|value| matches!(value.ty, ValueType::Known(Type::Void)));
    if empty.is_empty() {
        return None;
    }
    let first = *values.first()?;
    let payload = concrete_value_type(&first.ty)?;
    (!matches!(payload, Type::Optional(_))
        && values.iter().all(|value| returns_as(&value.ty, &payload)))
    .then_some((first, payload))
}

/// The parentheses around the parameters of the function that starts at
/// `function`.
fn parameter_list_span(source: &str, function: Span) -> Option<Span> {
    let text = source.get(function.start..function.end.min(source.len()))?;
    let open = text.find('(')?;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in text[open..].char_indices() {
        if let Some(delimiter) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == delimiter {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' | '`' => quote = Some(character),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(Span {
                        start: function.start + open,
                        end: function.start + open + index + 1,
                    });
                }
            }
            _ => {}
        }
    }
    None
}
