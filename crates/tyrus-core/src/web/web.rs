use crate::ast::*;
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;
use crate::span::Span;

mod builtins_advanced;
mod builtins_components;
mod builtins_core;
mod builtins_dom;
mod builtins_listeners;
mod builtins_utils;
mod interfaces;
mod targets;
mod types_browser;
mod types_core;

pub use interfaces::*;
pub use targets::*;
pub use types_browser::*;
pub use types_core::*;

pub const LUCIDE_MINUS_TARGET: &str = "__tyrus_module_lucide_minus";
pub const LUCIDE_PLUS_TARGET: &str = "__tyrus_module_lucide_plus";
pub const LUCIDE_SCREEN_SHARE_TARGET: &str = "__tyrus_module_lucide_screen_share";
const LUCIDE_TARGET_PREFIX: &str = "__tyrus_module_lucide_";

fn lucide_icon_prop(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: true,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn lucide_icon_component_type() -> Type {
    let dimension = Type::Union(vec![Type::I32, Type::Str]);
    Type::Function {
        params: vec![Type::Object(vec![
            lucide_icon_prop("size", dimension.clone()),
            lucide_icon_prop("width", dimension.clone()),
            lucide_icon_prop("height", dimension),
            lucide_icon_prop("color", Type::Str),
            lucide_icon_prop("strokeWidth", Type::F64),
            lucide_icon_prop("class", Type::Str),
            lucide_icon_prop("ariaLabel", Type::Str),
            lucide_icon_prop("ariaHidden", Type::Bool),
        ])],
        ret: Box::new(Type::Named("VNode".to_string())),
    }
}

pub(crate) fn lucide_icon_export(name: &str) -> Option<ExportInfo> {
    let slug = lucide_component_slug(name)?;
    Some(ExportInfo {
        target: format!("{LUCIDE_TARGET_PREFIX}{}", slug.replace('-', "_")),
        ty: lucide_icon_component_type(),
        interface_fields: None,
        behavior_info: None,
        type_alias_ty: None,
        enum_info: None,
        throws: Vec::new(),
        db_model: None,
    })
}

fn lucide_component_slug(name: &str) -> Option<String> {
    if name.is_empty() || !name.as_bytes()[0].is_ascii_uppercase() {
        return None;
    }
    let bytes = name.as_bytes();
    if !bytes.iter().all(u8::is_ascii_alphanumeric) {
        return None;
    }
    let mut slug = String::with_capacity(name.len() + 8);
    for (index, byte) in bytes.iter().copied().enumerate() {
        if index > 0 {
            let previous = bytes[index - 1];
            let next_is_lowercase = bytes.get(index + 1).is_some_and(u8::is_ascii_lowercase);
            if byte.is_ascii_uppercase()
                && (previous.is_ascii_lowercase()
                    || previous.is_ascii_digit()
                    || previous.is_ascii_uppercase() && next_is_lowercase)
                || byte.is_ascii_digit() && previous.is_ascii_alphabetic()
                || byte.is_ascii_alphabetic() && previous.is_ascii_digit()
            {
                slug.push('-');
            }
        }
        slug.push(char::from(byte).to_ascii_lowercase());
    }
    Some(slug)
}

pub(crate) fn lucide_icon_builtins() -> HashMap<String, ExportInfo> {
    ["Minus", "Plus", "ScreenShare"]
        .into_iter()
        .map(|name| {
            (
                name.to_string(),
                lucide_icon_export(name).expect("built-in Lucide names are valid PascalCase"),
            )
        })
        .collect()
}

/// Export table for the `tyrus:web` module.
pub(crate) fn web_builtins() -> HashMap<String, ExportInfo> {
    let mut map = HashMap::default();
    builtins_core::populate_web_builtins_core(&mut map);
    builtins_dom::populate_web_builtins_dom(&mut map);
    builtins_components::populate_web_builtins_components(&mut map);
    builtins_utils::populate_web_builtins_utils(&mut map);
    builtins_listeners::populate_web_builtins_listeners(&mut map);
    builtins_advanced::populate_web_builtins_advanced(&mut map);
    map
}

/// What the function of `tyrus:web` behind `target` returns.
pub fn function_result(target: &str) -> Option<crate::ast::Type> {
    crate::module_loader::native_builtins("tyrus:web")?
        .values()
        .find(|export| export.target == target)
        .and_then(|export| match &export.ty {
            crate::ast::Type::Function { ret, .. } => Some(ret.as_ref().clone()),
            _ => None,
        })
}

#[cfg(test)]
mod route_prefetch_type_tests {
    use super::{link_props_fields, nav_link_props_fields};
    use crate::ast::Type;

    #[test]
    fn route_prefetch_is_an_optional_boolean_on_both_link_types() {
        for fields in [link_props_fields(), nav_link_props_fields()] {
            let prefetch = fields
                .iter()
                .find(|field| field.name == "prefetch")
                .expect("Link props should expose prefetch");
            assert!(prefetch.optional);
            assert_eq!(prefetch.ty, Type::Bool);
        }
    }

    #[test]
    fn raw_html_injection_api_is_explicitly_unsafe() {
        let exports = super::web_builtins();
        assert!(!exports.contains_key("rawHtml"));
        assert_eq!(
            exports
                .get("unsafeRawHtml")
                .expect("unsafeRawHtml should be a public web export")
                .target,
            super::UNSAFE_RAW_HTML_TARGET
        );
    }
}
