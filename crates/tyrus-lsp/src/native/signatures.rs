use super::notes::export_note;
use super::parameters::written_parameter_names;
use super::written::{named_callback_signature, special_signature};
use super::*;
use crate::backend::signature_parameter_names;
use std::collections::HashMap as StdHashMap;
use tyrus_core::module_loader::{NativeImportAnalysisInfo, native_export_analysis_info};

/// Enums with more members than this are shown by name alone.
const LISTED_ENUM_MEMBERS: usize = 12;

/// The signature the editor shows for a native export. The type is the one the
/// compiler checks calls against.
pub(crate) fn native_import_detail(module: &str, name: &str) -> Option<String> {
    native_export_analysis_info(module, name).map(|info| native_signature(module, name, &info))
}

/// The names of the parameters of a native function, or `None` when the export
/// does not exist. A name nobody wrote comes from the type of its parameter.
pub(crate) fn native_parameter_names(module: &str, name: &str) -> Option<Vec<String>> {
    let ty = native_import_type(module, name)?;
    let count = callable(&ty).map_or(0, |(_, params, _)| params.len());
    if let Some(signature) =
        special_signature(module, name).or_else(|| named_callback_signature(module, name))
    {
        let mut names = signature_parameter_names(signature);
        if count > 0 {
            names.truncate(count);
        }
        return Some(names);
    }
    Some(
        written_parameter_names(module, name)
            .filter(|names| names.len() == count)
            .map_or_else(
                || labels_from_types(&ty),
                |names| names.iter().map(|name| (*name).to_string()).collect(),
            ),
    )
}

pub(super) fn native_signature(
    module: &str,
    name: &str,
    info: &NativeImportAnalysisInfo,
) -> String {
    let signature = special_signature(module, name)
        .or_else(|| named_callback_signature(module, name))
        .map_or_else(|| derived_signature(module, name, info), str::to_string);
    match export_note(module, name) {
        Some(note) => format!("{signature}, {note}"),
        None => signature,
    }
}

fn derived_signature(module: &str, name: &str, info: &NativeImportAnalysisInfo) -> String {
    if let Some(definition) = &info.enum_info {
        if definition.members.len() > LISTED_ENUM_MEMBERS {
            return format!("enum {name}");
        }
        let members = definition
            .members
            .iter()
            .map(|(member, _)| member.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return format!("enum {name} {{ {members} }}");
    }
    let generics = type_parameters(module, name);
    if let Some((written, params, ret)) = callable(&info.ty) {
        let names = native_parameter_names(module, name).unwrap_or_default();
        let list = params
            .iter()
            .zip(names)
            .map(|(param, name)| match param {
                Type::Optional(inner) => format!("{name}?: {}", public_label(inner)),
                _ => format!("{name}: {}", public_label(param)),
            })
            .collect::<Vec<_>>()
            .join(", ");
        // A collection is created by calling its own name.
        if matches!(ret, Type::Named(returned) if returned == name) {
            return format!("{generics}({list}) => {name}{generics}");
        }
        let written = if written.is_empty() {
            String::new()
        } else {
            format!("<{}>", written.join(", "))
        };
        return format!("{written}({list}) => {}", public_label(ret));
    }
    if matches!(module, "tyrus:crypto" | "tyrus:encoding") && info.ty != named(name) {
        return "namespace".to_string();
    }
    if module == "tyrus:db" && name == "db" {
        return "database client".to_string();
    }
    if let Some(alias) = &info.type_alias_ty {
        let alias = alias.to_string();
        return if alias.contains("__") {
            format!("type {name}{generics}")
        } else {
            format!("type {name} = {alias}")
        };
    }
    match &info.interface_fields {
        Some(fields) if has_data(fields) => {
            let fields = fields
                .iter()
                .filter(|field| !field.name.starts_with("__"))
                .map(|field| {
                    format!(
                        "{}{}{}: {}",
                        if field.readonly { "readonly " } else { "" },
                        field.name,
                        if field.optional { "?" } else { "" },
                        public_label(&field.ty)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("interface {name}{generics} {{ {fields} }}")
        }
        Some(_) => format!("type {name}{generics}"),
        None => public_label(&info.ty),
    }
}

fn named(name: &str) -> Type {
    Type::Named(name.to_string())
}

/// Whether a type carries values a program reads, and not only methods.
pub(super) fn has_data(fields: &[Field]) -> bool {
    fields.iter().any(|field| {
        !field.name.starts_with("__")
            && !matches!(
                field.ty,
                Type::Function { .. } | Type::GenericFunction { .. }
            )
    })
}

/// The type parameters, the parameters and the result of a type that is called.
pub(super) fn callable(ty: &Type) -> Option<(Vec<&str>, &[Type], &Type)> {
    match ty {
        Type::Function { params, ret } => Some((Vec::new(), params, ret)),
        Type::GenericFunction {
            type_params,
            params,
            ret,
            ..
        } => Some((
            type_params
                .iter()
                .map(|param| param.name.as_str())
                .collect(),
            params,
            ret,
        )),
        _ => None,
    }
}

/// The type parameters of the native types a program writes with arguments.
/// The compiler checks them in the type resolver and keeps no names for them.
fn type_parameters(module: &str, name: &str) -> &'static str {
    match (module, name) {
        ("tyrus:http", "HttpReply")
        | ("tyrus:stream", "ReadableStream" | "WritableStream")
        | ("tyrus:task", "JoinHandle" | "Sender" | "Receiver")
        | ("tyrus:db", "Page")
        | ("tyrus:web", "Resource" | "Signal")
        | (
            "tyrus:algorithm",
            "BinaryHeap" | "BinomialHeap" | "Counter" | "Deque" | "LinkedList" | "DoubleLinkedList"
            | "AvlTree" | "RedBlackTree" | "SplayTree" | "Treap" | "SortedSet" | "SkipList",
        ) => "<T>",
        ("tyrus:algorithm", "SortedMap") => "<K, V>",
        ("tyrus:algorithm", "Graph") => "<N, W>",
        ("tyrus:web", "TaskHandle") => "<T, E>",
        ("tyrus:stream", "DuplexStream") => "<TRead, TWrite>",
        ("tyrus:stream", "TransformStream") => "<TInput, TOutput>",
        _ => "",
    }
}

/// A type with the names a program writes, in place of the ones the compiler
/// keeps for itself.
fn public_label(ty: &Type) -> String {
    crate::backend::type_label(ty)
        .replace("<inferred>", "N")
        .replace("__TyrusWebTask<", "TaskHandle<")
        .replace("__TyrusWebResource<", "Resource<")
}

/// Labels for the parameters of a function whose names were not written down.
pub(super) fn labels_from_types(ty: &Type) -> Vec<String> {
    let Some((_, params, _)) = callable(ty) else {
        return Vec::new();
    };
    let labels = params.iter().map(type_word).collect::<Vec<_>>();
    let mut uses = StdHashMap::<&str, usize>::new();
    for label in &labels {
        *uses.entry(label).or_default() += 1;
    }
    labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            if uses[label.as_str()] > 1 {
                format!("{label}{}", index + 1)
            } else {
                label.clone()
            }
        })
        .collect()
}

fn type_word(ty: &Type) -> String {
    match ty {
        Type::Optional(inner) | Type::Readonly(inner) | Type::Ref(inner) | Type::MutRef(inner) => {
            type_word(inner)
        }
        Type::Array(_) => "values".to_string(),
        Type::Str => "text".to_string(),
        Type::Function { .. } | Type::GenericFunction { .. } => "callback".to_string(),
        Type::Object(_) => "options".to_string(),
        Type::Named(name) if !name.starts_with("__") => {
            let mut characters = name.chars();
            characters
                .next()
                .map(|first| first.to_ascii_lowercase().to_string() + characters.as_str())
                .unwrap_or_default()
        }
        _ => "value".to_string(),
    }
}
