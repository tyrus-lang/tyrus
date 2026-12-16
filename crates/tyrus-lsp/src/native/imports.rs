use super::*;

/// The type a native module gives to one of its exports. The compiler owns the
/// table, so the editor cannot disagree with it.
pub(crate) fn native_import_type(module: &str, name: &str) -> Option<Type> {
    tyrus_core::module_loader::native_export_info(module, name).map(|(ty, _, _)| ty)
}
