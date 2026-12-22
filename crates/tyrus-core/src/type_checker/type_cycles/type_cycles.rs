//! Refuses types that hold themselves by value.
//!
//! `interface Node { next: Node }` would need room for another `Node` inside
//! every `Node`, so no value of it could exist and no layout would end. An
//! array, an optional, a map or a set keeps its contents elsewhere and breaks
//! the chain.

use super::*;

/// What a declared type holds: the name of the part, when it has one, where it
/// is written and its type.
struct Part {
    name: Option<String>,
    span: Span,
    ty: Type,
}

impl TypeChecker {
    pub(super) fn refuse_types_holding_themselves(&mut self, program: &Program) {
        let mut reported = HashSet::default();
        for item in &program.items {
            let (name, parts) = match item {
                Item::InterfaceDecl {
                    name, type_params, ..
                } if type_params.is_empty() => (name, self.interface_parts(name, item.span())),
                Item::EnumDecl { name, span, .. } => {
                    let parts = self
                        .enums
                        .get(name)
                        .map(ResolvedEnum::payload_types)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|ty| Part {
                            name: None,
                            span: *span,
                            ty,
                        })
                        .collect();
                    (name, parts)
                }
                _ => continue,
            };
            if reported.contains(name) {
                continue;
            }
            let mut seen = HashSet::default();
            for part in parts {
                let mut path = Vec::new();
                if !self.reaches(&part.ty, name, &mut path, &mut seen) {
                    continue;
                }
                reported.extend(path.iter().cloned());
                self.report_type_cycle(name, &part, &path);
                break;
            }
        }
    }

    fn interface_parts(&self, name: &str, declaration: Span) -> Vec<Part> {
        self.interfaces
            .get(name)
            .into_iter()
            .flatten()
            .map(|field| Part {
                name: Some(field.name.clone()),
                span: if field.span.is_dummy() {
                    declaration
                } else {
                    field.span
                },
                ty: field_value_type(field),
            })
            .collect()
    }

    /// Whether a value of `ty` has a `target` in its own bytes. `path` gets the
    /// types in between; `seen` the ones already followed.
    fn reaches(
        &mut self,
        ty: &Type,
        target: &str,
        path: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) -> bool {
        match ty {
            Type::Named(name) if name == target => true,
            Type::Named(name) => {
                if !seen.insert(name.clone()) {
                    return false;
                }
                let held: Vec<Type> = if let Some(info) = self.enums.get(name) {
                    info.payload_types()
                } else if let Some(fields) = self.stored_fields(name) {
                    fields.iter().map(field_value_type).collect()
                } else {
                    Vec::new()
                };
                path.push(name.clone());
                if held.iter().any(|ty| self.reaches(ty, target, path, seen)) {
                    return true;
                }
                path.pop();
                false
            }
            Type::Tuple(parts) | Type::Union(parts) => parts
                .iter()
                .any(|part| self.reaches(part, target, path, seen)),
            Type::Object(fields) => fields
                .iter()
                .any(|field| self.reaches(&field_value_type(field), target, path, seen)),
            Type::Result { success, error } => {
                self.reaches(success, target, path, seen) || self.reaches(error, target, path, seen)
            }
            Type::Readonly(inner) => self.reaches(inner, target, path, seen),
            Type::Apply { .. } => {
                let resolved = self.generic_defs.resolve(ty, &mut Vec::new());
                resolved != *ty && self.reaches(&resolved, target, path, seen)
            }
            _ => false,
        }
    }

    fn report_type_cycle(&mut self, name: &str, part: &Part, path: &[String]) {
        let through = match path {
            [] => String::new(),
            names => format!(
                " through {}",
                names
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        };
        let array = match &part.ty {
            Type::Union(_) => format!("({})[]", part.ty),
            ty => format!("{ty}[]"),
        };
        let (message, help) = match &part.name {
            Some(field) => (
                format!(
                    "field `{field}` makes `{name}` hold a value of itself{through}, so its size would never end"
                ),
                format!(
                    "make the field optional, as in `{field}?: {0}`, or keep the values in an array, as in `{field}: {array}`",
                    part.ty
                ),
            ),
            None => (
                format!(
                    "enum `{name}` holds a value of itself{through}, so its size would never end"
                ),
                format!(
                    "keep the value in an array, as in `{array}`, or make it optional, as in `{0}?`",
                    part.ty
                ),
            ),
        };
        let subject = part.name.clone().unwrap_or_else(|| name.to_string());
        self.error_at_with_subject("E3321", message, part.span, subject);
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = vec![help];
        }
    }
}
