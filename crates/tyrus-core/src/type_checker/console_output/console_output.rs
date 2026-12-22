//! What `print`, `console` and a template can write.
//!
//! Text, numbers and what is made of them have one; a function, a map or an
//! enum that carries values does not, whether it is written directly or sits
//! in a field of what is.

use super::*;

const JOIN_HELP: &str = "join its elements, as in `values.join(\", \")`";
const FIELDS_HELP: &str =
    "interpolate the parts you want to see, or pass the whole value to `print`";

impl TypeChecker {
    /// Why a value of type `ty` has no text form, or `None` when it has one.
    /// The reasons are the `help:` of the diagnostic, and may be empty.
    pub(super) fn console_refusal(&mut self, ty: &ValueType) -> Option<Vec<String>> {
        match ty {
            ValueType::Unknown
            | ValueType::Error
            | ValueType::IntegerLiteral
            | ValueType::NegativeIntegerLiteral
            | ValueType::UnsignedIntegerLiteral
            | ValueType::FloatLiteral => None,
            ValueType::Known(known) => self.text_refusal(known, &mut Vec::new()),
            ValueType::Union(variants) => variants
                .iter()
                .find_map(|variant| self.console_refusal(variant)),
            ValueType::Array(elements) => {
                if let Some(reasons) = elements
                    .iter()
                    .find_map(|element| self.console_refusal(element))
                {
                    return Some(reasons);
                }
                if let Some(settled) = value_type_to_type(ty) {
                    return self.text_refusal(&settled, &mut Vec::new());
                }
                Some(vec![
                    "bind the array to a name with a type, and print that binding".to_string(),
                ])
            }
            ValueType::Object(_) => Some(vec![
                "bind the object to a name with an interface type, and print that binding"
                    .to_string(),
            ]),
            ValueType::Null => Some(Vec::new()),
        }
    }

    /// A template writes a single value. One made of others has no text there,
    /// since how to write its parts is up to the program.
    pub(super) fn template_refusal(&mut self, ty: &ValueType) -> Option<Vec<String>> {
        match ty {
            ValueType::Null => return None,
            ValueType::Array(_) => return Some(vec![JOIN_HELP.to_string()]),
            ValueType::Union(variants) => {
                return variants
                    .iter()
                    .find_map(|variant| self.template_refusal(variant));
            }
            _ => {}
        }
        if let Some(reasons) = self.console_refusal(ty) {
            return Some(reasons);
        }
        let ValueType::Known(known) = ty else {
            return None;
        };
        self.composed_refusal(known)
    }

    fn composed_refusal(&mut self, ty: &Type) -> Option<Vec<String>> {
        let ty = self.resolve_type_annotation(ty);
        match transparent_type(&ty) {
            Type::Array(_) | Type::Readonly(_) => Some(vec![JOIN_HELP.to_string()]),
            Type::Tuple(_) | Type::Object(_) => Some(vec![FIELDS_HELP.to_string()]),
            Type::Named(name) if self.stored_fields(name).is_some() => {
                Some(vec![FIELDS_HELP.to_string()])
            }
            Type::Union(variants) => variants
                .iter()
                .find_map(|variant| self.composed_refusal(variant)),
            _ => None,
        }
    }

    fn text_refusal(&mut self, ty: &Type, open: &mut Vec<String>) -> Option<Vec<String>> {
        let ty = self.resolve_type_annotation(ty);
        let ty = transparent_type(&ty);
        if is_numeric(&ValueType::Known(ty.clone())) {
            return None;
        }
        match ty {
            Type::Str
            | Type::Regex
            | Type::Bool
            | Type::Char
            | Type::Decimal
            | Type::Unknown
            | Type::Lit(_) => None,
            Type::Array(element) | Type::Readonly(element) => self.text_refusal(element, open),
            Type::Union(elements) | Type::Tuple(elements) => elements
                .iter()
                .find_map(|element| self.text_refusal(element, open)),
            Type::Object(fields) => {
                let fields = fields.clone();
                self.fields_text_refusal(None, &fields, open)
            }
            Type::Named(name) if open.contains(name) => None,
            Type::Named(name) => {
                if let Some(payloads) = self.enum_payload_types(name) {
                    return (!payloads.is_empty()).then(|| {
                        vec![format!(
                            "a variant of `{}` carries values: `match` it and print the parts you want to see",
                            crate::module_loader::original_global_name(name)
                        )]
                    });
                }
                let fields = self.stored_fields(name)?;
                let name = name.clone();
                open.push(name.clone());
                let refusal = self.fields_text_refusal(Some(&name), &fields, open);
                open.pop();
                refusal
            }
            Type::Optional(_) => Some(vec![
                "say what to write when it is absent, as in `value ?? \"none\"`".to_string(),
            ]),
            _ => Some(Vec::new()),
        }
    }

    /// An absent field is left out of the text, so an optional one only needs
    /// its value to be writable.
    fn fields_text_refusal(
        &mut self,
        owner: Option<&str>,
        fields: &[crate::ast::Field],
        open: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        fields.iter().find_map(|field| {
            let stored = match &field.ty {
                Type::Optional(inner) => inner,
                stored => stored,
            };
            let mut reasons = self.text_refusal(stored, open)?;
            let holder = owner.map_or_else(
                || "the object".to_string(),
                |name| format!("`{}`", crate::module_loader::original_global_name(name)),
            );
            reasons.insert(
                0,
                format!(
                    "the field `{}` of {holder} is `{}`, which has no text form; print the fields you want to see",
                    field.name,
                    ValueType::Known(field.ty.clone()).display()
                ),
            );
            Some(reasons)
        })
    }

    pub(super) fn check_console_argument(&mut self, writer: &str, argument: &Expr) {
        let ty = self.check_expr(argument);
        if matches!(ty, ValueType::Known(Type::Infer)) && !self.diagnostics.is_empty() {
            return;
        }
        if let Some(help) = self.console_refusal(&ty) {
            self.refuse_text(
                format!("{writer} does not support type `{}`", ty.display()),
                argument,
                help,
            );
        }
    }

    pub(super) fn refuse_text(&mut self, message: String, value: &Expr, help: Vec<String>) {
        self.error_on_expr("E0277", message, value);
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = help;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/console_output.rs"]
mod tests;
