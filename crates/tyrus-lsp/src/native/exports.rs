use super::signatures::{callable, native_signature};
use super::*;
use std::sync::LazyLock;
use tyrus_core::module_loader::{
    NATIVE_MODULES, NativeImportAnalysisInfo, native_export_analysis_info, native_export_names,
};

static NATIVE_EXPORTS: LazyLock<Vec<IndexedExport>> = LazyLock::new(|| {
    NATIVE_MODULES
        .iter()
        .flat_map(|module| {
            native_export_names(module)
                .into_iter()
                .filter(|name| !reserved_for_generated_code(module, name))
                .filter_map(|name| {
                    let info = native_export_analysis_info(module, &name)?;
                    Some(IndexedExport {
                        is_default: false,
                        module_source: None,
                        ty: native_signature(module, &name, &info),
                        parameters: native_parameter_names(module, &name).unwrap_or_default(),
                        kind: export_kind(module, &info),
                        uri: Url::parse(module).expect("native module URI must be valid"),
                        definition: None,
                        is_protected: false,
                        metadata: Arc::new(IndexedExportMetadata::Value { ty: None }),
                        name,
                    })
                })
        })
        .collect()
});

/// Every export a program can import from a native module, as the compiler
/// lists them.
pub(crate) fn native_exports() -> &'static [IndexedExport] {
    &NATIVE_EXPORTS
}

/// The compiler imports these for the code it generates from markup and from
/// the methods of `db`. A program has no reason to name them.
fn reserved_for_generated_code(module: &str, name: &str) -> bool {
    matches!(
        (module, name),
        (
            "tyrus:web",
            "createElement" | "createFragment" | "createText"
        ) | (
            "tyrus:db",
            "query" | "beginTransaction" | "commitTransaction" | "rollbackTransaction"
        )
    )
}

fn export_kind(module: &str, info: &NativeImportAnalysisInfo) -> SymbolKind {
    if info.enum_info.is_some() {
        return SymbolKind::Enum;
    }
    if callable(&info.ty).is_some() || module == "tyrus:utils" {
        return SymbolKind::Function;
    }
    if info.type_alias_ty.is_some() {
        return SymbolKind::TypeAlias;
    }
    match &info.interface_fields {
        Some(fields) if signatures::has_data(fields) => SymbolKind::Interface,
        Some(_) => SymbolKind::TypeAlias,
        None => SymbolKind::Variable,
    }
}
