//! Types that cross a module boundary.
//!
//! A module writes a type by a local name, and two modules can give the same
//! name to different types, or different names to the same one. Every exported
//! type therefore leaves its module spelled by a global identity, and every
//! importer turns that identity back into the name it can write. A type the
//! importer never imported keeps its identity, so it never matches a type that
//! only shares its name.
//!
//! The module loader, the Language Server and the linter resolve imports in
//! different ways, but all of them publish and receive types through here.

use crate::analysis::{AnalyzeContext, Symbol};
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::module_loader::{
    ExportInfo, behavior_interface_info, import_allowed_by_visibility, item_db_model,
    item_enum_info, item_interface_fields, item_name, item_throws, item_type, item_type_alias_ty,
    module_symbol, namespace_member_display, native_export, native_export_names,
    native_interface_identity, qualify_native_type, rename_type_names,
};
use crate::type_resolve::GenericDefs;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Spells a type of the standard library whose name the module gave to a type
/// of its own.
const NATIVE_TYPE_PREFIX: &str = "__tyrus_native_type_";

/// The names a module exports, with the folder that bounds each protected one.
#[derive(Debug, Clone, Default)]
pub struct ModuleExports {
    pub(crate) symbols: HashMap<String, ExportInfo>,
    pub(crate) scopes: HashMap<String, PathBuf>,
}

impl ModuleExports {
    pub(crate) fn get(&self, name: &str) -> Option<&ExportInfo> {
        self.symbols.get(name)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &ExportInfo)> {
        self.symbols.iter()
    }

    pub(crate) fn from_native(symbols: HashMap<String, ExportInfo>) -> Self {
        ModuleExports {
            symbols,
            scopes: HashMap::default(),
        }
    }

    #[must_use]
    pub fn of_native_module(source: &str) -> Option<Self> {
        crate::module_loader::native_builtins(source)
            .cloned()
            .map(Self::from_native)
    }

    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.symbols.contains_key(name)
    }

    #[must_use]
    pub fn is_default_only(&self, name: &str) -> bool {
        !self.contains(name)
            && self.symbols.get(DEFAULT_EXPORT).is_some_and(|info| {
                crate::module_loader::original_global_name(&info.target) == name
            })
    }

    /// Publishes again what `export ... from` takes from another module.
    pub fn forward(
        &mut self,
        export: &ExportDecl,
        from: &ModuleExports,
    ) -> Result<(), ForwardError> {
        match export {
            ExportDecl::Named { .. } => Ok(()),
            ExportDecl::Re {
                exported, imported, ..
            } => {
                let info = from
                    .get(imported)
                    .ok_or_else(|| ForwardError::Missing(imported.clone()))?;
                self.publish(exported, info.clone(), from.scopes.get(imported).cloned())
            }
            ExportDecl::All { .. } => {
                let mut names = from.symbols.keys().collect::<Vec<_>>();
                names.sort();
                for name in names {
                    if name != DEFAULT_EXPORT {
                        self.publish(
                            name,
                            from.symbols[name].clone(),
                            from.scopes.get(name).cloned(),
                        )?;
                    }
                }
                Ok(())
            }
        }
    }

    pub(crate) fn publish(
        &mut self,
        name: &str,
        info: ExportInfo,
        scope: Option<PathBuf>,
    ) -> Result<(), ForwardError> {
        if self.symbols.insert(name.to_string(), info).is_some() {
            return Err(ForwardError::Duplicate(name.to_string()));
        }
        if let Some(scope) = scope {
            self.scopes.insert(name.to_string(), scope);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardError {
    Missing(String),
    Duplicate(String),
}

/// How an importer expands a type that has no values of its own: an alias, or
/// a generic interface, which only becomes a type once it gets its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDefinition {
    pub type_params: Vec<TypeParam>,
    pub body: TypeDefinitionBody,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeDefinitionBody {
    Alias(Type),
    Interface(Vec<Field>),
}

/// A type that reaches a module without being imported by it.
#[derive(Debug, Clone, PartialEq)]
pub struct ForeignType {
    pub name: String,
    /// How the importing module would write the path of the declaring one.
    pub module: String,
    /// The name the declaring module exports it by, when it does.
    pub exported: Option<String>,
    /// What a constraint checks and an async frame stores. A program cannot
    /// read these fields until it imports the type.
    pub fields: Option<Vec<Field>>,
    /// The types its variants carry, when it is an enum.
    pub enum_payloads: Option<Vec<Type>>,
}

impl ForeignType {
    /// The import that brings the type in as `local`.
    #[must_use]
    pub fn import_as(&self, local: &str) -> Option<String> {
        let exported = self.exported.as_deref()?;
        Some(if exported == local {
            format!("import {{ {local} }} from \"{}\";", self.module)
        } else {
            format!(
                "import {{ {exported} as {local} }} from \"{}\";",
                self.module
            )
        })
    }
}

#[derive(Debug, Clone)]
struct TypeDeclaration {
    name: String,
    module: PathBuf,
    exported: Option<String>,
    fields: Option<Vec<Field>>,
    enum_payloads: Option<Vec<Type>>,
    definition: Option<TypeDefinition>,
}

/// Every type declared by the modules resolved so far, by global identity.
#[derive(Debug, Clone, Default)]
pub struct ModuleRegistry {
    types: HashMap<String, TypeDeclaration>,
    validators: HashSet<String>,
}

impl ModuleRegistry {
    pub(crate) fn add_validator(&mut self, target: String) {
        self.validators.insert(target);
    }

    fn fields_of(&self, identity: &str) -> Option<Vec<Field>> {
        match self.types.get(identity) {
            Some(declaration) => declaration.fields.clone(),
            None => crate::builtin_interfaces::builtin_interfaces()
                .get(identity)
                .cloned(),
        }
    }
}

/// The names by which one module writes types, and what each one identifies.
#[derive(Debug, Clone, Default)]
pub struct TypeNames {
    identities: HashMap<String, String>,
    spellings: HashMap<String, String>,
}

impl TypeNames {
    fn insert(&mut self, local: &str, identity: &str) {
        self.identities
            .insert(local.to_string(), identity.to_string());
        if !is_module_symbol(identity) {
            return;
        }
        // Two imports can name the same type. One of them is used everywhere,
        // and the one the program wrote is preferred over a namespace member.
        let rank = |name: &str| (namespace_member_display(name).is_some(), name.to_string());
        let spelling = self
            .spellings
            .entry(identity.to_string())
            .or_insert_with(|| local.to_string());
        if rank(local) < rank(spelling) {
            *spelling = local.to_string();
        }
    }

    /// Adds the types the module itself declares.
    pub(crate) fn declare(&mut self, program: &Program, symbol_of: &dyn Fn(&str) -> String) {
        for item in &program.items {
            if let (true, Some(name)) = (declares_type(item), item_name(item)) {
                self.insert(name, &symbol_of(name));
            }
        }
    }

    fn identity_of(&self, name: &str) -> Option<String> {
        if let Some(native) = name.strip_prefix(NATIVE_TYPE_PREFIX) {
            return Some(native.to_string());
        }
        self.identities.get(name).cloned()
    }

    fn spelling_of(&self, identity: &str) -> Option<String> {
        if let Some(local) = self.spellings.get(identity) {
            return Some(local.clone());
        }
        if is_module_symbol(identity) {
            return None;
        }
        self.identities
            .get(identity)
            .filter(|meaning| *meaning != identity)
            .map(|_| format!("{NATIVE_TYPE_PREFIX}{identity}"))
    }

    /// Spells a type of this module so that any module can read it.
    fn publish(&self, ty: &mut Type) {
        rename_type_names(ty, &|name| self.identity_of(name));
    }

    /// Spells a published type by the names of this module.
    pub(crate) fn receive(&self, ty: &mut Type) {
        rename_type_names(ty, &|identity| self.spelling_of(identity));
    }

    pub(crate) fn received(&self, identity: &str) -> String {
        self.spelling_of(identity)
            .unwrap_or_else(|| identity.to_string())
    }
}

fn is_module_symbol(name: &str) -> bool {
    crate::module_loader::original_global_name(name) != name
}

pub(crate) fn native_type_spelling(name: &str) -> Option<&str> {
    name.strip_prefix(NATIVE_TYPE_PREFIX)
}

fn declares_type(item: &Item) -> bool {
    matches!(
        item,
        Item::TypeAlias { .. }
            | Item::EnumDecl { .. }
            | Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
    )
}

fn each_field_type(fields: &mut [Field], apply: &dyn Fn(&mut Type)) {
    for field in fields {
        apply(&mut field.ty);
    }
}

fn each_param_type(type_params: &mut [TypeParam], apply: &dyn Fn(&mut Type)) {
    for param in type_params {
        if let Some(constraint) = &mut param.constraint {
            apply(constraint);
        }
    }
}

fn each_enum_type(info: &mut ResolvedEnum, apply: &dyn Fn(&mut Type)) {
    apply(&mut info.repr);
    for kind in &mut info.member_kinds {
        match kind {
            EnumPayload::Unit => {}
            EnumPayload::Tuple(types) => types.iter_mut().for_each(apply),
            EnumPayload::Struct(fields) => each_field_type(fields, apply),
        }
    }
}

fn each_behavior_type(info: &mut BehaviorInterfaceInfo, apply: &dyn Fn(&mut Type)) {
    info.targets.iter_mut().for_each(apply);
    info.extends.iter_mut().for_each(apply);
    for method in info.methods.iter_mut().chain(&mut info.binding_methods) {
        each_param_type(&mut method.type_params, apply);
        for param in &mut method.params {
            apply(&mut param.ty);
        }
        apply(&mut method.ret_type);
        method.throws.iter_mut().for_each(apply);
    }
}

fn each_definition_type(definition: &mut TypeDefinition, apply: &dyn Fn(&mut Type)) {
    each_param_type(&mut definition.type_params, apply);
    match &mut definition.body {
        TypeDefinitionBody::Alias(ty) => apply(ty),
        TypeDefinitionBody::Interface(fields) => each_field_type(fields, apply),
    }
}

/// The type an exported name stands for, when it is a type with an identity.
fn exported_identity(info: &ExportInfo) -> Option<&str> {
    let names_a_type =
        info.interface_fields.is_some() || info.behavior_info.is_some() || info.enum_info.is_some();
    match &info.ty {
        Type::Named(name) if names_a_type => Some(name),
        _ => None,
    }
}

/// A module being published: what it declares, what its analysis settled, and
/// the names its types go by.
pub struct PublishedModule<'a> {
    pub path: &'a Path,
    pub program: &'a Program,
    pub symbols: &'a [Symbol],
    pub imports: &'a ImportedSymbols,
}

impl PublishedModule<'_> {
    /// The exports this module declares, without those it takes from another.
    pub fn declared_exports(
        &self,
        registry: &mut ModuleRegistry,
        symbol_of: &dyn Fn(&str) -> String,
    ) -> Result<ModuleExports, ExportError> {
        let declarations = self.declarations(registry, symbol_of);
        let mut exports = ModuleExports::default();
        for export in &self.program.exports {
            let ExportDecl::Named {
                exported,
                local,
                visibility,
                ..
            } = export
            else {
                continue;
            };
            let info = declarations
                .get(local)
                .ok_or_else(|| ExportError::Undeclared(local.clone()))?;
            if let Some(declaration) = registry.types.get_mut(&info.target)
                && (exported != DEFAULT_EXPORT || declaration.exported.is_none())
            {
                declaration.exported = Some(exported.clone());
            }
            let scope = match visibility {
                Visibility::Protect => Some(
                    canonical(self.path)
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .to_path_buf(),
                ),
                Visibility::Public => None,
            };
            exports
                .publish(exported, info.clone(), scope)
                .map_err(|_| ExportError::Duplicate(exported.clone()))?;
        }
        Ok(exports)
    }

    fn declarations(
        &self,
        registry: &mut ModuleRegistry,
        symbol_of: &dyn Fn(&str) -> String,
    ) -> HashMap<String, ExportInfo> {
        let names = &self.imports.names;
        let inferred = self.inferred_types();
        let mut defs = GenericDefs::collect(self.program);
        self.imports.define_in(&mut defs);
        let publish = |ty: &mut Type| {
            // What does not resolve here was already reported where it was
            // written, and keeps its spelling.
            let mut unresolved = Vec::new();
            let resolved = defs.resolve(ty, &mut unresolved);
            if unresolved.is_empty() {
                *ty = resolved;
            }
            names.publish(ty);
        };
        let mut declarations = HashMap::default();
        for item in &self.program.items {
            let (Some(name), Some(mut ty)) = (item_name(item), item_type(item)) else {
                continue;
            };
            let target = symbol_of(name);
            if contains_infer(&ty)
                && let Some(inferred) = inferred.get(name)
            {
                ty = (*inferred).clone();
            }
            let type_params = item_type_params(item);
            let mut interface_fields = item_interface_fields(item, &defs);
            let mut definition = None;
            if type_params.is_empty() || matches!(item, Item::FnDecl { .. }) {
                publish(&mut ty);
                if let Some(fields) = &mut interface_fields {
                    each_field_type(fields, &publish);
                }
                if matches!(item, Item::TypeAlias { .. }) {
                    definition = Some(TypeDefinitionBody::Alias(ty.clone()));
                }
            } else {
                // Its parameters are still open, so nothing in the body can be
                // resolved before an importer supplies the arguments.
                names.publish(&mut ty);
                if let Some(fields) = &mut interface_fields {
                    each_field_type(fields, &|ty| names.publish(ty));
                }
                definition = Some(match &interface_fields {
                    Some(fields) => TypeDefinitionBody::Interface(fields.clone()),
                    None => TypeDefinitionBody::Alias(ty.clone()),
                });
            }
            let mut enum_info = item_enum_info(item);
            if let Some(info) = &mut enum_info {
                each_enum_type(info, &publish);
            }
            if declares_type(item) {
                let mut type_params = type_params.to_vec();
                each_param_type(&mut type_params, &|ty| names.publish(ty));
                registry.types.insert(
                    target.clone(),
                    TypeDeclaration {
                        name: name.to_string(),
                        module: self.path.to_path_buf(),
                        exported: None,
                        fields: interface_fields.clone(),
                        enum_payloads: enum_info.as_ref().map(ResolvedEnum::payload_types),
                        definition: definition.map(|body| TypeDefinition { type_params, body }),
                    },
                );
            }
            if matches!(
                item,
                Item::FnDecl {
                    is_validator: true,
                    ..
                }
            ) {
                registry.add_validator(target.clone());
            }
            let mut throws = item_throws(item);
            throws.iter_mut().for_each(&publish);
            let mut behavior_info = behavior_interface_info(item, &self.program.items);
            if let Some(behavior) = &mut behavior_info {
                each_behavior_type(behavior, &publish);
            }
            let mut db_model = item_db_model(item);
            if let Some(model) = &mut db_model {
                for relation in &mut model.relations {
                    if let Some(identity) = names.identity_of(&relation.target_model) {
                        relation.target_model = identity;
                    }
                }
                for field in &mut model.fields {
                    publish(&mut field.ty);
                }
            }
            declarations.insert(
                name.to_string(),
                ExportInfo {
                    target,
                    type_alias_ty: item_type_alias_ty(item).map(|_| ty.clone()),
                    ty,
                    interface_fields,
                    behavior_info,
                    enum_info,
                    throws,
                    db_model,
                },
            );
        }
        declarations
    }

    /// The outermost type the analysis settled for each name.
    fn inferred_types(&self) -> HashMap<&str, &Type> {
        let mut types: HashMap<&str, &Type> = HashMap::default();
        let mut widths: HashMap<&str, usize> = HashMap::default();
        for symbol in self.symbols {
            let Some(ty) = &symbol.semantic_type else {
                continue;
            };
            if matches!(ty, Type::Infer) {
                continue;
            }
            let width = symbol.scope.end.saturating_sub(symbol.scope.start);
            if widths
                .get(symbol.name.as_str())
                .is_none_or(|current| width > *current)
            {
                widths.insert(symbol.name.as_str(), width);
                types.insert(symbol.name.as_str(), ty);
            }
        }
        types
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    Undeclared(String),
    Duplicate(String),
}

fn item_type_params(item: &Item) -> &[TypeParam] {
    match item {
        Item::FnDecl { type_params, .. }
        | Item::InterfaceDecl { type_params, .. }
        | Item::TypeAlias { type_params, .. }
        | Item::BehaviorInterfaceDecl { type_params, .. } => type_params,
        _ => &[],
    }
}

fn contains_infer(ty: &Type) -> bool {
    match ty {
        Type::Infer => true,
        Type::Array(inner)
        | Type::Readonly(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Optional(inner)
        | Type::Set(inner) => contains_infer(inner),
        Type::Map(first, second)
        | Type::Result {
            success: first,
            error: second,
        } => contains_infer(first) || contains_infer(second),
        Type::Apply { args: types, .. } | Type::Tuple(types) | Type::Union(types) => {
            types.iter().any(contains_infer)
        }
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => {
            params.iter().any(contains_infer) || contains_infer(ret)
        }
        _ => false,
    }
}

/// Everything the imports of one module bring into it, by local name.
#[derive(Debug, Clone, Default)]
pub struct ImportedSymbols {
    pub types: HashMap<String, Type>,
    pub interfaces: HashMap<String, Vec<Field>>,
    pub behaviors: HashMap<String, BehaviorInterfaceInfo>,
    pub type_aliases: HashMap<String, Type>,
    pub enums: HashMap<String, ResolvedEnum>,
    pub throws: HashMap<String, Vec<Type>>,
    pub db_models: HashMap<String, DbModelMetadata>,
    pub validators: HashMap<String, Type>,
    pub targets: HashMap<String, String>,
    pub reachable_interfaces: HashMap<String, Vec<Field>>,
    pub definitions: HashMap<String, TypeDefinition>,
    pub foreign_types: HashMap<String, ForeignType>,
    pub(crate) names: TypeNames,
    /// The types this module took from another by name.
    imported_identities: HashSet<String>,
    /// Types whose fields are readable here although nothing imports them.
    reached_identities: Vec<String>,
}

impl ImportedSymbols {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
            && self.interfaces.is_empty()
            && self.behaviors.is_empty()
            && self.type_aliases.is_empty()
            && self.enums.is_empty()
            && self.throws.is_empty()
            && self.db_models.is_empty()
            && self.validators.is_empty()
            && self.targets.is_empty()
            && self.reachable_interfaces.is_empty()
    }

    /// The imports as an analysis reads them, with no project context.
    #[must_use]
    pub fn context(&self) -> AnalyzeContext<'_> {
        AnalyzeContext {
            import_types: Some(&self.types),
            import_targets: Some(&self.targets),
            import_interfaces: Some(&self.interfaces),
            import_behaviors: Some(&self.behaviors),
            import_type_aliases: Some(&self.type_aliases),
            import_enums: Some(&self.enums),
            import_throws: Some(&self.throws),
            import_db_models: Some(&self.db_models),
            import_validators: Some(&self.validators),
            reachable_interfaces: Some(&self.reachable_interfaces),
            type_definitions: Some(&self.definitions),
            foreign_types: Some(&self.foreign_types),
            ..AnalyzeContext::default()
        }
    }

    pub(crate) fn reach(&mut self, identity: &str) {
        self.reached_identities.push(identity.to_string());
    }

    /// A controller leaves the parameters of its handlers to the routes that
    /// name them. Writes those types into `program`, with the schemas they
    /// mention, and returns whether there were any.
    pub fn adopt_http_context(&mut self, path: &Path, program: &mut Program) -> bool {
        if !program
            .items
            .iter()
            .any(crate::module_loader::awaits_http_context)
        {
            return false;
        }
        let Ok(Some(schemas)) =
            crate::module_loader::contextualize_http_controller(path, program, self)
        else {
            return false;
        };
        for (name, fields) in schemas {
            self.types
                .entry(name.clone())
                .or_insert_with(|| Type::Named(name.clone()));
            self.interfaces.entry(name).or_insert(fields);
        }
        true
    }

    /// Imports one name of the standard library. Returns whether it exists.
    pub fn import_native(&mut self, source: &str, name: &str, local: &str) -> bool {
        let Some(info) = native_export(source, name) else {
            return false;
        };
        self.targets.insert(local.to_string(), info.target.clone());
        let ty = if info.enum_info.is_some() {
            Type::Named(local.to_string())
        } else {
            qualify_native_type(source, &info.ty)
        };
        self.types.insert(local.to_string(), ty);
        let mut identity = None;
        if let Some(fields) = info.interface_fields {
            let interface = native_interface_identity(source, name);
            self.interfaces.insert(local.to_string(), fields.clone());
            self.interfaces.insert(interface.clone(), fields.clone());
            self.interfaces.entry(name.to_string()).or_insert(fields);
            identity = Some(interface);
        }
        if let Some(enum_info) = info.enum_info {
            self.enums.insert(local.to_string(), enum_info);
            identity = Some(name.to_string());
        }
        if let Some(behavior) = info.behavior_info {
            self.behaviors.insert(local.to_string(), behavior);
        }
        if let Some(alias) = info.type_alias_ty {
            self.type_aliases
                .insert(local.to_string(), qualify_native_type(source, &alias));
        }
        if let Some(identity) = identity {
            self.names.insert(local, &identity);
            if local != identity {
                self.type_aliases
                    .insert(local.to_string(), Type::Named(identity));
            }
        }
        if !info.throws.is_empty() {
            let effects = info
                .throws
                .iter()
                .map(|ty| qualify_native_type(source, ty))
                .collect();
            self.throws.insert(local.to_string(), effects);
        }
        if let Some(model) = info.db_model {
            self.db_models.insert(local.to_string(), model);
        }
        true
    }

    pub fn import_native_namespace(&mut self, source: &str, namespace: &str) {
        for name in native_export_names(source) {
            if source == "tyrus:db" && name == "db" {
                continue;
            }
            let local = crate::module_loader::namespace_member_binding(namespace, &name);
            self.import_native(source, &name, &local);
        }
    }

    /// Imports one name another module exports. Returns whether it exists and
    /// `importer` is allowed to see it.
    pub fn import(
        &mut self,
        local: &str,
        exports: &ModuleExports,
        imported: &str,
        importer: &Path,
        registry: &ModuleRegistry,
    ) -> bool {
        let Some(info) = exports.get(imported) else {
            return false;
        };
        let scope = exports.scopes.get(imported).map(PathBuf::as_path);
        if scope.is_some() && !import_allowed_by_visibility(&canonical(importer), scope) {
            return false;
        }
        self.add(local, info, registry);
        true
    }

    pub fn import_namespace(
        &mut self,
        namespace: &str,
        exports: &ModuleExports,
        importer: &Path,
        registry: &ModuleRegistry,
    ) {
        let mut names = exports.symbols.keys().collect::<Vec<_>>();
        names.sort();
        for name in names {
            let local = crate::module_loader::namespace_member_binding(namespace, name);
            self.import(&local, exports, name, importer, registry);
        }
    }

    fn add(&mut self, local: &str, info: &ExportInfo, registry: &ModuleRegistry) {
        self.targets.insert(local.to_string(), info.target.clone());
        if registry.validators.contains(&info.target) {
            self.validators.insert(local.to_string(), info.ty.clone());
        }
        self.types.insert(local.to_string(), info.ty.clone());
        if let Some(fields) = &info.interface_fields {
            self.interfaces.insert(local.to_string(), fields.clone());
        }
        if let Some(behavior) = &info.behavior_info {
            self.behaviors.insert(local.to_string(), behavior.clone());
        }
        if let Some(alias) = &info.type_alias_ty {
            self.type_aliases.insert(local.to_string(), alias.clone());
        }
        if let Some(enum_info) = &info.enum_info {
            self.enums.insert(local.to_string(), enum_info.clone());
        }
        if !info.throws.is_empty() {
            self.throws.insert(local.to_string(), info.throws.clone());
        }
        if let Some(model) = &info.db_model {
            self.db_models.insert(local.to_string(), model.clone());
        }
        if let Some(declaration) = registry.types.get(&info.target) {
            self.names.insert(local, &info.target);
            self.imported_identities.insert(info.target.clone());
            if let Some(definition) = &declaration.definition {
                self.definitions
                    .insert(local.to_string(), definition.clone());
            }
        } else if let Some(identity) = exported_identity(info) {
            // A type of the standard library that a project module exports
            // again: the language knows it by its own name.
            self.names.insert(local, identity);
            if local != identity {
                if let Some(fields) = &info.interface_fields {
                    self.interfaces.insert(identity.to_string(), fields.clone());
                }
                self.type_aliases
                    .insert(local.to_string(), Type::Named(identity.to_string()));
            }
        }
    }

    /// Spells every imported type by the names of the importing module, and
    /// finds the types that reach it without being imported.
    pub fn finish(
        &mut self,
        program: &Program,
        importer: &Path,
        registry: &ModuleRegistry,
        symbol_of: &dyn Fn(&str) -> String,
    ) {
        self.names.declare(program, symbol_of);
        self.collect_foreign_types(importer, registry);
        let names = self.names.clone();
        let receive = |ty: &mut Type| names.receive(ty);
        for map in [
            &mut self.types,
            &mut self.type_aliases,
            &mut self.validators,
        ] {
            map.values_mut().for_each(receive);
        }
        for map in [&mut self.interfaces, &mut self.reachable_interfaces] {
            for fields in map.values_mut() {
                each_field_type(fields, &receive);
            }
        }
        for foreign in self.foreign_types.values_mut() {
            if let Some(fields) = &mut foreign.fields {
                each_field_type(fields, &receive);
            }
            if let Some(payloads) = &mut foreign.enum_payloads {
                payloads.iter_mut().for_each(receive);
            }
        }
        for behavior in self.behaviors.values_mut() {
            each_behavior_type(behavior, &receive);
        }
        for info in self.enums.values_mut() {
            each_enum_type(info, &receive);
        }
        for effects in self.throws.values_mut() {
            effects.iter_mut().for_each(receive);
        }
        for definition in self.definitions.values_mut() {
            each_definition_type(definition, &receive);
        }
        for model in self.db_models.values_mut() {
            for relation in &mut model.relations {
                relation.target_model = names.received(&relation.target_model);
            }
            for field in &mut model.fields {
                receive(&mut field.ty);
            }
        }
        for (local, identity) in &names.identities {
            let spelling = names.received(identity);
            if is_module_symbol(identity)
                && spelling != *local
                && !self.definitions.contains_key(local)
            {
                self.definitions.insert(
                    local.clone(),
                    TypeDefinition {
                        type_params: Vec::new(),
                        body: TypeDefinitionBody::Alias(Type::Named(spelling)),
                    },
                );
            }
        }
    }

    /// Walks the types that came in. The fields of a type found inside an
    /// imported one are readable here, and those of any other are not.
    fn collect_foreign_types(&mut self, importer: &Path, registry: &ModuleRegistry) {
        let mut pending = std::mem::take(&mut self.reached_identities)
            .into_iter()
            .map(|identity| (identity, true))
            .collect::<Vec<_>>();
        for (local, fields) in &self.interfaces {
            let readable = self
                .names
                .identities
                .get(local)
                .is_some_and(|identity| self.imported_identities.contains(identity));
            for field in fields {
                enqueue(&field.ty, readable, &mut pending);
            }
        }
        for ty in self.types.values().chain(self.throws.values().flatten()) {
            enqueue(ty, false, &mut pending);
        }
        for kind in self.enums.values().flat_map(|info| &info.member_kinds) {
            match kind {
                EnumPayload::Unit => {}
                EnumPayload::Tuple(types) => {
                    for ty in types {
                        enqueue(ty, true, &mut pending);
                    }
                }
                EnumPayload::Struct(fields) => {
                    for field in fields {
                        enqueue(&field.ty, true, &mut pending);
                    }
                }
            }
        }
        for definition in self.definitions.values() {
            enqueue_definition(definition, &mut pending);
        }
        let mut visited: HashSet<(String, bool)> = HashSet::default();
        while let Some((identity, readable)) = pending.pop() {
            if !visited.insert((identity.clone(), readable)) {
                continue;
            }
            let imported = self.imported_identities.contains(&identity);
            let Some(declaration) = registry.types.get(&identity) else {
                if readable && let Some(fields) = registry.fields_of(&identity) {
                    self.add_reachable(&identity, &fields, &mut pending);
                }
                continue;
            };
            if !imported {
                self.foreign_types
                    .entry(identity.clone())
                    .or_insert_with(|| ForeignType {
                        name: declaration.name.clone(),
                        module: crate::project::relative_module_source(
                            &canonical(importer),
                            &canonical(&declaration.module),
                        )
                        .unwrap_or_else(|| declaration.module.display().to_string()),
                        exported: declaration.exported.clone(),
                        fields: declaration.fields.clone(),
                        enum_payloads: declaration.enum_payloads.clone(),
                    });
                for payload in declaration.enum_payloads.iter().flatten() {
                    enqueue(payload, false, &mut pending);
                }
                if let Some(definition) = &declaration.definition {
                    enqueue_definition(definition, &mut pending);
                    self.definitions
                        .insert(identity.clone(), definition.clone());
                }
            }
            if !imported && let Some(fields) = &declaration.fields {
                if readable {
                    self.add_reachable(&identity, fields, &mut pending);
                } else {
                    for field in fields {
                        enqueue(&field.ty, false, &mut pending);
                    }
                }
            }
        }
    }

    fn add_reachable(
        &mut self,
        identity: &str,
        fields: &[Field],
        pending: &mut Vec<(String, bool)>,
    ) {
        for field in fields {
            enqueue(&field.ty, true, pending);
        }
        self.reachable_interfaces
            .insert(self.names.received(identity), fields.to_vec());
    }

    fn define_in(&self, defs: &mut GenericDefs) {
        for (name, definition) in &self.definitions {
            defs.register_definition(name, definition);
        }
        for (name, fields) in self.interfaces.iter().chain(&self.reachable_interfaces) {
            defs.register_imported_interface(name, fields.clone());
        }
        if self.types.contains_key("Page") {
            defs.register_db_page();
        }
        for (alias, ty) in &self.type_aliases {
            if let Type::Named(canonical) = ty {
                defs.register_stream_alias(alias, canonical);
            }
        }
    }
}

/// Notes the types written in `ty`, and whether the module can read their
/// fields.
fn enqueue(ty: &Type, readable: bool, pending: &mut Vec<(String, bool)>) {
    let mut found = Vec::new();
    crate::analysis::named_types_in(ty, &mut found);
    pending.extend(found.into_iter().map(|name| (name, readable)));
}

fn enqueue_definition(definition: &TypeDefinition, pending: &mut Vec<(String, bool)>) {
    match &definition.body {
        TypeDefinitionBody::Alias(ty) => enqueue(ty, true, pending),
        TypeDefinitionBody::Interface(fields) => {
            for field in fields {
                enqueue(&field.ty, true, pending);
            }
        }
    }
}

/// Names what a module declares by its path, for a tool that does not number
/// modules as it loads a program.
pub fn path_symbols(module: &Path) -> impl Fn(&str) -> String + use<> {
    let id = path_module_id(module);
    move |name| module_symbol(id, name)
}

/// An editor can hold a path that goes through `..`, or one not saved yet.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn path_module_id(module: &Path) -> usize {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    canonical(module).hash(&mut hasher);
    // Zero is the entry module of a loaded program.
    (hasher.finish() as usize) | 1
}

/// Rewrites the internal names in a text as the program writes them.
#[must_use]
pub fn readable(text: &str) -> Cow<'_, str> {
    if !text.contains("__tyrus_") {
        return Cow::Borrowed(text);
    }
    let is_name = |character: char| character.is_alphanumeric() || matches!(character, '_' | '$');
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("__tyrus_") {
        let (before, tail) = rest.split_at(start);
        output.push_str(before);
        let end = tail
            .find(|character| !is_name(character))
            .unwrap_or(tail.len());
        let (name, tail) = tail.split_at(end);
        output.push_str(&readable_name(name));
        rest = tail;
    }
    output.push_str(rest);
    Cow::Owned(output)
}

fn readable_name(name: &str) -> String {
    if let Some(display) = namespace_member_display(name) {
        return display;
    }
    native_type_spelling(name)
        .unwrap_or_else(|| crate::module_loader::original_global_name(name))
        .to_string()
}

/// Explains a message in which two different types read the same once their
/// internal names are gone.
pub(crate) fn homonym_help(
    message: &str,
    foreign_types: &HashMap<String, ForeignType>,
) -> Vec<String> {
    let mut mentioned = foreign_types
        .iter()
        .filter(|(identity, _)| message.contains(identity.as_str()))
        .collect::<Vec<_>>();
    mentioned.sort_by_key(|(identity, _)| *identity);
    let text = readable(message);
    let mut help = Vec::from_iter(native_homonym_help(message, &text));
    help.extend(mentioned
        .into_iter()
        .filter(|(identity, foreign)| {
            count_names(&text, &foreign.name) > count_names(message, identity)
        })
        .map(|(_, foreign)| {
            let ForeignType { name, module, .. } = foreign;
            match foreign.import_as(&format!("Other{name}")) {
                Some(import) => format!(
                    "two different types are named `{name}` here, and one of them is declared in \"{module}\"; import it under another name to write it in this module: `{import}`"
                ),
                None => format!(
                    "two different types are named `{name}` here, and one of them is declared in \"{module}\", which does not export it"
                ),
            }
        }));
    help
}

fn native_homonym_help(message: &str, text: &str) -> Option<String> {
    let start = message.find(NATIVE_TYPE_PREFIX)?;
    let name = message[start + NATIVE_TYPE_PREFIX.len()..]
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .next()?;
    let native = format!("{NATIVE_TYPE_PREFIX}{name}");
    if count_names(text, name) <= count_names(message, &native) {
        return None;
    }
    let module = crate::module_loader::native_interface_module(name)?;
    Some(format!(
        "two different types are named `{name}` here, and one of them belongs to `{module}`; import it under another name to write it in this module: `import {{ {name} as Other{name} }} from \"{module}\";`"
    ))
}

pub(crate) fn count_names(text: &str, name: &str) -> usize {
    let is_name = |character: char| character.is_alphanumeric() || matches!(character, '_' | '$');
    text.match_indices(name)
        .filter(|(start, _)| {
            !text[..*start].chars().next_back().is_some_and(is_name)
                && !text[start + name.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_name)
        })
        .count()
}

#[cfg(test)]
#[path = "../../tests/unit/module_types.rs"]
mod tests;
