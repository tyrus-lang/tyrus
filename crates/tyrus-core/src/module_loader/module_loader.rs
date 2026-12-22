use crate::analysis::{AnalysisDiagnostic, AnalyzeContext, DiagnosticSeverity, render_diagnostic};
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::env::EnvSchema;
use crate::lexer::Token;
pub(crate) use crate::module_types::ModuleExports;
use crate::module_types::{
    ExportError, ForwardError, ImportedSymbols, ModuleRegistry, PublishedModule, path_module_id,
    path_symbols,
};
use crate::parser::ParseError;
use crate::parser::Parser;
use crate::project::{ImportMap, resolve_import_path_in_project};
use crate::span::Span;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

#[path = "http_handler_context/http_handler_context.rs"]
mod http_handler_context;
#[path = "import_errors/import_errors.rs"]
mod import_errors;
#[path = "native_modules/native_modules.rs"]
mod native_modules;
pub(crate) use http_handler_context::awaits_http_context;
use http_handler_context::{HandlerContext, HandlerTarget};
use import_errors::ImportSite;
pub use import_errors::{ImportProblem, missing_export, missing_native_export};
pub(crate) use native_modules::*;
pub use native_modules::{
    NativeImportAnalysisInfo, native_export_analysis_info, native_export_behavior,
    native_export_enum, native_export_info, native_export_names, native_export_target,
    native_interface_module, native_module_exporting, native_target_return_type,
};

pub fn render_parse_error(path: &Path, source: &str, error: &ParseError) -> String {
    let Some(range) = error.span.clone() else {
        return format!("error[parse] in `{}`: {}", path.display(), error.message);
    };
    render_diagnostic(
        path,
        source,
        &AnalysisDiagnostic {
            code: error.code.unwrap_or("parse").to_string(),
            range,
            severity: DiagnosticSeverity::Error,
            message: error.message.clone(),
            related: Vec::new(),
            help: error.help.clone(),
        },
    )
}

pub(crate) fn native_interface_identity(source: &str, name: &str) -> String {
    match (source, name) {
        ("tyrus:web", "BatteryInfo") => {
            crate::builtin_interfaces::WEB_BATTERY_INFO_TYPE.to_string()
        }
        ("tyrus:web", "SafeHtml") => crate::builtin_interfaces::WEB_SAFE_HTML_TYPE.to_string(),
        _ => name.to_string(),
    }
}

pub(crate) fn qualify_native_type(source: &str, ty: &Type) -> Type {
    let qualify = |ty: &Type| qualify_native_type(source, ty);
    match ty {
        Type::Named(name) => Type::Named(native_interface_identity(source, name)),
        Type::Array(inner) => Type::Array(Box::new(qualify(inner))),
        Type::Tuple(items) => Type::Tuple(items.iter().map(qualify).collect()),
        Type::Readonly(inner) => Type::Readonly(Box::new(qualify(inner))),
        Type::Ref(inner) => Type::Ref(Box::new(qualify(inner))),
        Type::MutRef(inner) => Type::MutRef(Box::new(qualify(inner))),
        Type::Optional(inner) => Type::Optional(Box::new(qualify(inner))),
        Type::Result { success, error } => Type::Result {
            success: Box::new(qualify(success)),
            error: Box::new(qualify(error)),
        },
        Type::Range(inner) => Type::Range(Box::new(qualify(inner))),
        Type::Function { params, ret } => Type::Function {
            params: params.iter().map(qualify).collect(),
            ret: Box::new(qualify(ret)),
        },
        Type::GenericFunction {
            type_params,
            params,
            ret,
        } => Type::GenericFunction {
            type_params: type_params
                .iter()
                .map(|param| TypeParam {
                    name: param.name.clone(),
                    constraint: param.constraint.as_ref().map(qualify),
                })
                .collect(),
            params: params.iter().map(qualify).collect(),
            ret: Box::new(qualify(ret)),
        },
        Type::Throws { function, effects } => Type::Throws {
            function: Box::new(qualify(function)),
            effects: effects.iter().map(qualify).collect(),
        },
        Type::Object(fields) => Type::Object(
            fields
                .iter()
                .map(|field| Field {
                    ty: qualify(&field.ty),
                    ..field.clone()
                })
                .collect(),
        ),
        Type::Union(items) => Type::Union(items.iter().map(qualify).collect()),
        Type::Apply { name, args } => Type::Apply {
            name: name.clone(),
            args: args.iter().map(qualify).collect(),
        },
        Type::KeyOf(inner) => Type::KeyOf(Box::new(qualify(inner))),
        Type::Conditional {
            check,
            bound,
            then,
            otherwise,
        } => Type::Conditional {
            check: Box::new(qualify(check)),
            bound: Box::new(qualify(bound)),
            then: Box::new(qualify(then)),
            otherwise: Box::new(qualify(otherwise)),
        },
        Type::Map(key, value) => Type::Map(Box::new(qualify(key)), Box::new(qualify(value))),
        Type::Set(inner) => Type::Set(Box::new(qualify(inner))),
        Type::BinaryHeap(inner) => Type::BinaryHeap(Box::new(qualify(inner))),
        Type::BinomialHeap(inner) => Type::BinomialHeap(Box::new(qualify(inner))),
        Type::UnionFind(inner) => Type::UnionFind(Box::new(qualify(inner))),
        Type::Counter(inner) => Type::Counter(Box::new(qualify(inner))),
        Type::Deque(inner) => Type::Deque(Box::new(qualify(inner))),
        Type::LinkedList(inner) => Type::LinkedList(Box::new(qualify(inner))),
        Type::DoubleLinkedList(inner) => Type::DoubleLinkedList(Box::new(qualify(inner))),
        Type::AvlTree(inner) => Type::AvlTree(Box::new(qualify(inner))),
        Type::RedBlackTree(inner) => Type::RedBlackTree(Box::new(qualify(inner))),
        Type::SplayTree(inner) => Type::SplayTree(Box::new(qualify(inner))),
        Type::Treap(inner) => Type::Treap(Box::new(qualify(inner))),
        Type::SortedSet(inner) => Type::SortedSet(Box::new(qualify(inner))),
        Type::SkipList(inner) => Type::SkipList(Box::new(qualify(inner))),
        Type::SortedMap(key, value) => {
            Type::SortedMap(Box::new(qualify(key)), Box::new(qualify(value)))
        }
        Type::Graph(vertex, weight) => {
            Type::Graph(Box::new(qualify(vertex)), Box::new(qualify(weight)))
        }
        _ => ty.clone(),
    }
}

#[path = "native_types.rs"]
mod native_types;
pub use native_types::{
    dir_entry_type_enum, file_mode_enum, http_status_enum, math_constant_names, math_constant_value,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModuleRestriction {
    #[default]
    None,
    Sandbox,
    WasmTarget,
    /// A browser runs the program. What it cannot do is a diagnostic of the
    /// analysis, at the place that uses it, so no import is refused here.
    WebTarget,
}

impl ModuleRestriction {
    /// The restriction `project.target` puts on a program.
    #[must_use]
    pub fn of_project(config: &crate::project::ProjectConfig) -> Self {
        if config.project.target.as_deref() == Some("web") {
            Self::WebTarget
        } else {
            Self::None
        }
    }
}

impl ModuleRestriction {
    /// Why a program built this way cannot import the native module `source`.
    fn refusal(self, source: &str) -> Option<ImportProblem> {
        let place = match self {
            Self::None | Self::WebTarget => return None,
            Self::Sandbox => "in a sandboxed build",
            Self::WasmTarget => "when compiling to WebAssembly",
        };
        let reason = if NOT_YET_PORTABLE_MODULES.contains(&source) {
            "yet; it runs its work on a background thread pool that this target does not provide"
        } else if !SANDBOX_FORBIDDEN_MODULES.contains(&source) {
            return None;
        } else if self == Self::Sandbox {
            "; it needs operating system access that the playground does not have"
        } else {
            "; it needs operating system access that the WebAssembly target does not have"
        };
        let space = if reason.starts_with(';') { "" } else { " " };
        Some(ImportProblem::new(
            "E3318",
            format!("module `{source}` is not available {place}{space}{reason}"),
            vec!["build this program for the native target, or remove the import".to_string()],
        ))
    }
}

pub const SANDBOX_FORBIDDEN_MODULES: &[&str] = &[
    "tyrus:archive",
    "tyrus:cli",
    "tyrus:crypto",
    "tyrus:db",
    "tyrus:encoding",
    "tyrus:fs",
    "tyrus:http",
    "tyrus:net",
    "tyrus:os",
    "tyrus:process",
    "tyrus:simd",
    "tyrus:stream",
    "tyrus:task",
];

/// Modules that need no operating system access but depend on runtime
/// support the sandbox and the WebAssembly target do not have yet.
pub const NOT_YET_PORTABLE_MODULES: &[&str] = &["tyrus:compress"];

pub const NATIVE_MODULES: &[&str] = &[
    "tyrus:algorithm",
    "tyrus:archive",
    "tyrus:cli",
    "tyrus:compress",
    "tyrus:crypto",
    "tyrus:db",
    "tyrus:encoding",
    "tyrus:fs",
    "tyrus:http",
    "tyrus:icons/lucide",
    "tyrus:math",
    "tyrus:memory",
    "tyrus:net",
    "tyrus:os",
    "tyrus:process",
    "tyrus:simd",
    "tyrus:stream",
    "tyrus:task",
    "tyrus:temporal",
    "tyrus:utils",
    "tyrus:web",
];

fn task_handle_type_export(name: &str) -> (String, ExportInfo) {
    (
        name.to_string(),
        ExportInfo {
            target: name.to_string(),
            ty: Type::Named(name.to_string()),
            interface_fields: Some(Vec::new()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: Vec::new(),
            db_model: None,
        },
    )
}

pub fn load_program(entry: &Path, env_schema: Option<&EnvSchema>) -> Result<Program, String> {
    load_program_sandboxed(entry, env_schema, ModuleRestriction::None)
}

pub fn load_program_sandboxed(
    entry: &Path,
    env_schema: Option<&EnvSchema>,
    sandbox: ModuleRestriction,
) -> Result<Program, String> {
    load_program_with_db_model_validation(entry, env_schema, sandbox, true)
}

pub fn load_program_for_db_migrations(entry: &Path) -> Result<Program, String> {
    load_program_with_db_model_validation(entry, None, ModuleRestriction::None, false)
}

pub(crate) fn contextualize_http_controller(
    path: &Path,
    program: &mut Program,
    imports: &ImportedSymbols,
) -> Result<Option<HashMap<String, Vec<Field>>>, String> {
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    let root = project_root(&path);
    let mut loader = ModuleLoader {
        imports: ImportMap::load(&root)?,
        root: root.clone(),
        validate_db_models: false,
        ids_from_paths: true,
        db_backend: crate::project::load_project(&root)
            .ok()
            .and_then(|project| project.database.map(|database| database.backend)),
        ..ModuleLoader::default()
    };
    let mut routes = Vec::new();
    collect_route_modules(&root.join("src/routes"), &mut routes)?;
    let entry = root.join("src/main.tyr");
    if entry.is_file() {
        routes.push(entry);
    }
    for route in routes {
        let Ok(route) = route.canonicalize() else {
            continue;
        };
        if route == path {
            continue;
        }
        let source = fs::read_to_string(&route).map_err(|error| error.to_string())?;
        let (_, route_program) = crate::analysis::parse_for_analysis(&source).map_err(|_| {
            format!(
                "error: could not parse HTTP route module `{}`",
                route.display()
            )
        })?;
        loader.prepare_http_handler_contexts(&route, &route_program, &path_symbols(&route))?;
    }
    loader.prepare_http_handler_contexts(&path, program, &path_symbols(&path))?;
    let Some(contexts) = loader.handler_contexts.get(&path) else {
        return Ok(None);
    };
    http_handler_context::apply_handler_contexts(program, contexts, &imports.names);
    let mut interfaces = http_handler_context::received_schemas(contexts, &imports.names);
    if let Some(reply) = native_builtins("tyrus:http")
        .and_then(|exports| exports.get("HttpReply"))
        .and_then(|export| export.interface_fields.clone())
    {
        interfaces.insert("HttpReply".to_string(), reply);
    }
    Ok(Some(interfaces))
}

fn load_program_with_db_model_validation(
    entry: &Path,
    env_schema: Option<&EnvSchema>,
    sandbox: ModuleRestriction,
    validate_db_models: bool,
) -> Result<Program, String> {
    let entry = entry
        .canonicalize()
        .map_err(|error| format!("error: could not resolve `{}`: {error}", entry.display()))?;
    ensure_tyrus_source(&entry)?;
    let root = project_root(&entry);
    let imports = ImportMap::load(&root)?;
    let (db_schema, db_schema_error, db_backend) = if root.join("tyrus.json").is_file() {
        match crate::project::load_project(&root) {
            Ok(project) => match project.database {
                Some(config) => {
                    let backend = config.backend.clone();
                    match crate::db::DbSchemaCache::default().load_configured(&root, &config) {
                        Ok(snapshot) => (Some(snapshot), None, Some(backend)),
                        Err(error) => (None, Some(error), Some(backend)),
                    }
                }
                None => (
                    None,
                    Some(
                        "configure `database` in tyrus.json before calling `db.query`".to_string(),
                    ),
                    None,
                ),
            },
            Err(error) => (None, Some(error), None),
        }
    } else {
        (
            None,
            Some(
                "create tyrus.json with a `database` configuration before calling `db.query`"
                    .to_string(),
            ),
            None,
        )
    };
    let mut loader = ModuleLoader {
        env_schema,
        db_schema,
        db_schema_error,
        db_backend,
        validate_db_models,
        root,
        imports,
        sandbox,
        ..ModuleLoader::default()
    };
    loader.resolve_module(&entry, true)?;
    if crate::project::is_entry_module(&entry) {
        let mut route_modules = Vec::new();
        collect_route_modules(&loader.root.join("src").join("routes"), &mut route_modules)?;
        route_modules.sort();
        for route_module in route_modules {
            let exports = loader.resolve_module(&route_module, false)?;
            if let Some(route_export) = exports.get(DEFAULT_EXPORT) {
                if !is_http_route_plugin(&route_export.ty) {
                    return Err(format!(
                        "error: default export in route module `{}` must have type `(router: HttpRouter) => void`",
                        route_module.display()
                    ));
                }
                loader.auto_route_exports.push(route_export.target.clone());
            } else {
                let mut route_exports = exports
                    .iter()
                    .filter(|(name, route_export)| {
                        name.as_str() != DEFAULT_EXPORT && is_http_route_plugin(&route_export.ty)
                    })
                    .collect::<Vec<_>>();
                route_exports.sort_by_key(|(left, _)| *left);
                loader.auto_route_exports.extend(
                    route_exports
                        .into_iter()
                        .map(|(_, route_export)| route_export.target.clone()),
                );
            }
        }
    }
    Ok(Program {
        imports: Vec::new(),
        exports: Vec::new(),
        items: loader.items,
        auto_route_exports: loader.auto_route_exports,
        module_graph: loader.module_graph,
    })
}

fn project_root(entry: &Path) -> PathBuf {
    let mut dir = entry.parent();
    while let Some(current) = dir {
        if current.join("tyrus.json").is_file() {
            return current.to_path_buf();
        }
        dir = current.parent();
    }
    entry
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

fn module_graph_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[derive(Default)]
struct ModuleLoader<'a> {
    cache: HashMap<PathBuf, ModuleExports>,
    registry: ModuleRegistry,
    root: PathBuf,
    imports: ImportMap,
    visiting: Vec<PathBuf>,
    items: Vec<Item>,
    module_graph: Vec<ModuleGraphModule>,
    auto_route_exports: Vec<String>,
    handler_contexts: HashMap<PathBuf, HashMap<HandlerTarget, HandlerContext>>,
    next_module_id: usize,
    /// Numbers modules by their path, so that the names this loader gives to
    /// types are the ones an editor gives them.
    ids_from_paths: bool,

    env_schema: Option<&'a EnvSchema>,
    db_schema: Option<std::sync::Arc<crate::db::DbSchemaSnapshot>>,
    db_schema_error: Option<String>,
    db_backend: Option<crate::db::DatabaseBackend>,
    validate_db_models: bool,
    sandbox: ModuleRestriction,
}

/// A `protect` export is visible in the directory that declares it and in every
/// descendant of that directory, never in an ancestor or a sibling.
pub fn import_allowed_by_visibility(importer: &Path, scope: Option<&Path>) -> bool {
    let Some(scope) = scope else {
        return true;
    };
    importer
        .parent()
        .is_some_and(|directory| directory.starts_with(scope))
}

#[derive(Debug, Clone)]
pub(crate) struct ExportInfo {
    pub(crate) target: String,
    pub(crate) ty: Type,
    pub(crate) interface_fields: Option<Vec<Field>>,
    pub(crate) behavior_info: Option<BehaviorInterfaceInfo>,
    pub(crate) type_alias_ty: Option<Type>,
    pub(crate) enum_info: Option<ResolvedEnum>,
    pub(crate) throws: Vec<Type>,
    pub(crate) db_model: Option<crate::ast::DbModelMetadata>,
}

pub fn namespace_member_binding(namespace: &str, member: &str) -> String {
    format!("__tyrus_ns${namespace}${member}")
}

pub fn namespace_member_display(binding: &str) -> Option<String> {
    let rest = binding.strip_prefix("__tyrus_ns$")?;
    let (namespace, member) = rest.split_once('$')?;
    Some(format!("{namespace}.{member}"))
}

pub fn is_namespace_specifier(source: &str, specifier: &ImportSpecifier) -> bool {
    specifier.kind == ImportKind::Namespace
        || (source == "tyrus:db"
            && specifier.kind == ImportKind::Named
            && specifier.imported == "db")
}

pub fn specifier_bindings(
    source: &str,
    specifier: &ImportSpecifier,
    import_types: &HashMap<String, Type>,
) -> Vec<String> {
    if !is_namespace_specifier(source, specifier) {
        return vec![specifier.local.clone()];
    }
    let prefix = namespace_member_binding(&specifier.local, "");
    let mut bindings = import_types
        .keys()
        .filter(|name| name.starts_with(&prefix))
        .cloned()
        .collect::<Vec<_>>();
    bindings.sort();
    bindings
}

pub(crate) fn namespace_locals(program: &Program) -> HashSet<String> {
    program
        .imports
        .iter()
        .flat_map(|import| {
            import
                .specifiers
                .iter()
                .map(move |specifier| (&import.source, specifier))
        })
        .filter(|(source, specifier)| is_namespace_specifier(source, specifier))
        .map(|(_, specifier)| specifier.local.clone())
        .collect()
}

pub(crate) fn desugar_namespace_imports(program: &mut Program) {
    let namespaces = namespace_locals(program);
    if namespaces.is_empty() {
        return;
    }
    let mut renamer = Renamer::new(HashMap::default());
    renamer.namespaces = namespaces;
    let items = std::mem::take(&mut program.items);
    program.items = items
        .into_iter()
        .map(|item| renamer.rename_item(item))
        .collect();
}

impl ModuleLoader<'_> {
    fn resolve_export_source(
        &mut self,
        importer: &Path,
        source: &str,
    ) -> Result<ModuleExports, String> {
        if source.starts_with("tyrus:") {
            return native_builtins(source)
                .cloned()
                .map(ModuleExports::from_native)
                .ok_or_else(|| format!("error: unsupported native module `{source}`"));
        }
        let dependency =
            resolve_import_path_in_project(&self.root, &self.imports, importer, source)?;
        self.resolve_module(&dependency, false)
    }

    #[allow(clippy::too_many_lines)]
    fn resolve_module(&mut self, path: &Path, is_entry: bool) -> Result<ModuleExports, String> {
        ensure_tyrus_source(path)?;
        if !is_entry && !self.root.as_os_str().is_empty() && !path.starts_with(&self.root) {
            return Err(format!(
                "error: import `{}` resolves outside the project root `{}`",
                path.display(),
                self.root.display()
            ));
        }
        if let Some(exports) = self.cache.get(path) {
            return Ok(exports.clone());
        }
        if let Some(start) = self.visiting.iter().position(|candidate| candidate == path) {
            let mut cycle = self.visiting[start..]
                .iter()
                .map(|item| item.display().to_string())
                .collect::<Vec<_>>();
            cycle.push(path.display().to_string());
            return Err(format!(
                "error: circular module import: {}",
                cycle.join(" -> ")
            ));
        }

        self.visiting.push(path.to_path_buf());
        let source = fs::read_to_string(path)
            .map_err(|error| format!("error: could not read `{}`: {error}", path.display()))?;
        // Lexed and parsed once here, then handed to the analysis below. Doing
        // it twice, once for the imports and once inside `analyze_with_context`,
        // was the duplicate work the allocation profile showed.
        let (tokens, mut program) =
            crate::analysis::parse_for_analysis(&source).map_err(|error| match error {
                crate::analysis::ParseForAnalysis::Lex(error) => {
                    let mut invalid = crate::parser::ParseError::new("invalid token");
                    invalid.code = Some("E0001");
                    invalid.span = Some(error.range);
                    render_parse_error(path, &source, &invalid)
                }
                crate::analysis::ParseForAnalysis::Parse(error, _) => {
                    render_parse_error(path, &source, &error)
                }
                crate::analysis::ParseForAnalysis::Cancelled => {
                    format!("error: analysis cancelled for `{}`", path.display())
                }
            })?;
        crate::db::apply_backend_model_defaults(&mut program, self.db_backend.as_ref());
        // Reserved before the route contexts: preparing them can resolve schema modules, and the
        // entry module must keep `ENTRY_MODULE_ID`.
        let module_id = if self.ids_from_paths {
            path_module_id(path)
        } else {
            self.next_module_id
        };
        self.next_module_id += 1;
        let site = ImportSite {
            path,
            source: &source,
        };
        self.check_module_sources(site, &program)?;
        let symbol_of = |name: &str| {
            if is_entry {
                entry_symbol(name)
            } else {
                module_symbol(module_id, name)
            }
        };
        self.prepare_http_handler_contexts(path, &program, &symbol_of)?;

        let graph_module_index = self.module_graph.len();
        self.module_graph.push(ModuleGraphModule {
            path: module_graph_path(&self.root, path),
            item_range: 0..0,
            imports: program
                .imports
                .iter()
                .map(|import| ModuleGraphImport {
                    source: import.source.clone(),
                    resolved_path: None,
                    is_type_only: !import.specifiers.is_empty()
                        && import
                            .specifiers
                            .iter()
                            .all(|specifier| specifier.kind == ImportKind::Type),
                    imported_targets: Vec::new(),
                })
                .collect(),
            exports: Vec::new(),
        });

        let mut imports = ImportedSymbols::default();
        let mut occupied = HashSet::default();

        for (import_index, import) in program.imports.iter().enumerate() {
            let is_native = import.source.starts_with("tyrus:");
            let mut resolved_path = None;
            let imported_symbols = if is_native {
                let mut exports = native_builtins(&import.source).cloned().ok_or_else(|| {
                    format!("error: unsupported native module `{}`", import.source)
                })?;
                if import.source == "tyrus:icons/lucide" {
                    for specifier in &import.specifiers {
                        if specifier.kind == ImportKind::Type {
                            continue;
                        }
                        if let Some(export) = crate::web::lucide_icon_export(&specifier.imported) {
                            exports.insert(specifier.imported.clone(), export);
                        }
                    }
                }
                ModuleExports::from_native(exports)
            } else {
                let dependency = resolve_import_path_in_project(
                    &self.root,
                    &self.imports,
                    path,
                    &import.source,
                )?;
                resolved_path = Some(module_graph_path(&self.root, &dependency));
                self.resolve_module(&dependency, false)?
            };
            self.module_graph[graph_module_index].imports[import_index].resolved_path =
                resolved_path;
            self.module_graph[graph_module_index].imports[import_index].imported_targets = import
                .specifiers
                .iter()
                .filter(|specifier| specifier.kind != ImportKind::Type)
                .filter_map(|specifier| {
                    imported_symbols
                        .symbols
                        .get(&specifier.imported)
                        .map(|target| target.target.clone())
                })
                .collect();

            for specifier in &import.specifiers {
                if !occupied.insert(specifier.local.clone()) {
                    return Err(site.duplicate_import(specifier.span, &specifier.local));
                }
                if is_namespace_specifier(&import.source, specifier) {
                    if is_native {
                        imports.import_native_namespace(&import.source, &specifier.local);
                    } else {
                        imports.import_namespace(
                            &specifier.local,
                            &imported_symbols,
                            path,
                            &self.registry,
                        );
                    }
                    continue;
                }
                if !imported_symbols.contains(&specifier.imported) {
                    return Err(site.render(
                        specifier.span,
                        &specifier.imported,
                        missing_export(&imported_symbols, &import.source, &specifier.imported),
                    ));
                }
                let scope = imported_symbols.scopes.get(&specifier.imported);
                if !import_allowed_by_visibility(path, scope.map(PathBuf::as_path)) {
                    let scope = scope.expect("a refused import always carries a scope");
                    return Err(site.render(
                        specifier.span,
                        &specifier.imported,
                        import_errors::protected_export(
                            &specifier.imported,
                            &import.source,
                            path,
                            scope,
                        ),
                    ));
                }
                if is_native {
                    imports.import_native(&import.source, &specifier.imported, &specifier.local);
                } else {
                    imports.import(
                        &specifier.local,
                        &imported_symbols,
                        &specifier.imported,
                        path,
                        &self.registry,
                    );
                }
            }
        }

        register_implicit_timestamp_types(
            &program,
            &imports.db_models,
            &mut imports.types,
            &mut imports.interfaces,
            &mut imports.reachable_interfaces,
        );
        register_implicit_db_error_fields(&program, &imports.db_models, &mut imports.interfaces);
        let handler_contexts = self.handler_contexts.get(path);
        if let Some(contexts) = handler_contexts {
            http_handler_context::reach_schemas(contexts, &mut imports);
        }
        imports.finish(&program, path, &self.registry, &symbol_of);
        if let Some(contexts) = handler_contexts {
            http_handler_context::apply_handler_contexts(&mut program, contexts, &imports.names);
            for (name, fields) in http_handler_context::received_schemas(contexts, &imports.names) {
                imports
                    .types
                    .entry(name.clone())
                    .or_insert_with(|| Type::Named(name.clone()));
                imports.interfaces.entry(name).or_insert(fields);
            }
            if let Some(reply) =
                native_builtins("tyrus:http").and_then(|exports| exports.get("HttpReply"))
            {
                imports
                    .types
                    .entry("HttpReply".to_string())
                    .or_insert_with(|| reply.ty.clone());
                if let Some(fields) = &reply.interface_fields {
                    imports
                        .interfaces
                        .entry("HttpReply".to_string())
                        .or_insert_with(|| fields.clone());
                }
            }
        }
        let analysis_program = program.clone();
        desugar_namespace_imports(&mut program);
        crate::await_hoist::hoist_nested_awaits(&mut program);

        let analyze = if self.validate_db_models {
            crate::analysis::analyze_parsed
        } else {
            crate::analysis::analyze_parsed_for_db_migrations
        };
        let analysis = analyze(
            &source,
            tokens,
            analysis_program,
            AnalyzeContext {
                entry_point: is_entry && crate::project::is_entry_module(path),
                env_schema: self.env_schema,
                db_schema: self.db_schema.as_deref(),
                db_schema_error: self.db_schema_error.as_deref(),
                db_backend: self.db_backend.as_ref(),
                web_target: self.sandbox == ModuleRestriction::WebTarget,
                ..imports.context()
            },
        );
        let errors = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic.severity == DiagnosticSeverity::Error
                    || diagnostic.code == crate::definite_assignment::USE_BEFORE_ASSIGN
            })
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            let rendered = errors
                .into_iter()
                .map(|diagnostic| render_diagnostic(path, &source, diagnostic))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(rendered);
        }

        crate::ctfe::apply_evaluations(&mut program, &analysis.ctfe.evaluations);
        crate::arrow_signatures::annotate(&mut program, &analysis.arrow_signatures);
        crate::arrow_signatures::complete_calls(&mut program, &analysis.omitted_arguments);
        crate::match_results::annotate(&mut program, &analysis.arrow_signatures);
        if let Some(types) = &analysis.web_types {
            crate::web_target::lower(&mut program, types);
        }

        let mut symbols = imports.targets.clone();
        let mut validator_bindings = imports.validators.keys().cloned().collect::<HashSet<_>>();
        for item in &program.items {
            let Some(name) = item_name(item) else {
                continue;
            };
            if !occupied.insert(name.to_string()) {
                return Err(format!(
                    "error: duplicate top-level name `{name}` in `{}`",
                    path.display()
                ));
            }
            if matches!(
                item,
                Item::FnDecl {
                    is_validator: true,
                    ..
                }
            ) {
                validator_bindings.insert(name.to_string());
            }
            symbols.insert(name.to_string(), symbol_of(name));
        }

        let mut exports = PublishedModule {
            path,
            program: &program,
            symbols: &analysis.symbols,
            imports: &imports,
        }
        .declared_exports(&mut self.registry, &symbol_of)
        .map_err(|error| match error {
            ExportError::Undeclared(local) => site.undeclared_export(&program, &local),
            ExportError::Duplicate(name) => site.duplicate_export(&program, &name),
        })?;
        for export in &program.exports {
            let (ExportDecl::Re { source, span, .. } | ExportDecl::All { source, span }) = export
            else {
                continue;
            };
            let forwarded = self.resolve_export_source(path, source)?;
            exports
                .forward(export, &forwarded)
                .map_err(|error| match error {
                    ForwardError::Missing(imported) => site.render(
                        *span,
                        &imported,
                        missing_export(&forwarded, source, &imported),
                    ),
                    ForwardError::Duplicate(name) => site.duplicate_export(&program, &name),
                })?;
        }

        for (local, enum_info) in &imports.enums {
            let target = symbols.get(local).cloned().unwrap_or_else(|| local.clone());
            if self
                .items
                .iter()
                .any(|item| matches!(item, Item::EnumDecl { name, .. } if name == &target))
                || program
                    .items
                    .iter()
                    .any(|item| matches!(item, Item::EnumDecl { name, .. } if name == &target))
            {
                continue;
            }
            self.items.push(Item::EnumDecl {
                span: Span::DUMMY,
                name: target,
                repr: enum_info.repr.clone(),
                members: enum_info
                    .members
                    .iter()
                    .map(|(name, value)| EnumMember {
                        name: name.clone(),
                        value: Some(value.clone()),
                        payload: EnumPayload::Unit,
                    })
                    .collect(),
            });
        }
        for (local, behavior) in &imports.behaviors {
            let target = symbols.get(local).cloned().unwrap_or_else(|| local.clone());
            if self.items.iter().any(
                |item| matches!(item, Item::BehaviorInterfaceDecl { name, .. } if name == &target),
            ) {
                continue;
            }
            self.items.push(Item::BehaviorInterfaceDecl {
                name: target,
                type_params: Vec::new(),
                targets: behavior.targets.clone(),
                extends: behavior.extends.clone(),
                methods: behavior.methods.clone(),
                bindings: behavior.bindings.clone(),
                span: Span::DUMMY,
            });
        }
        let mut renamer = Renamer::new(symbols);
        renamer.validator_bindings = validator_bindings;
        renamer.namespaces = namespace_locals(&program);
        let item_start = self.items.len();
        self.items.extend(
            program
                .items
                .into_iter()
                .map(|item| renamer.rename_item(item)),
        );
        self.module_graph[graph_module_index].item_range = item_start..self.items.len();
        self.module_graph[graph_module_index].exports = exports
            .iter()
            .map(|(name, info)| ModuleGraphExport {
                name: name.clone(),
                target: info.target.clone(),
            })
            .collect();
        self.module_graph[graph_module_index]
            .exports
            .sort_by(|left, right| left.name.cmp(&right.name));
        self.visiting.pop();
        self.cache.insert(path.to_path_buf(), exports.clone());
        Ok(exports)
    }
}

/// Renames the types written in `ty`, keeping those `rename` does not know.
pub(crate) fn rename_type_names(ty: &mut Type, rename: &dyn Fn(&str) -> Option<String>) {
    let mut names = Vec::new();
    crate::analysis::named_types_in(ty, &mut names);
    let renamed = names
        .into_iter()
        .filter_map(|name| rename(&name).map(|renamed| (name, renamed)))
        .collect::<HashMap<_, _>>();
    if !renamed.is_empty() {
        Renamer::new(renamed).rename_type(ty);
    }
}

/// Whether `importer` may import a `protect` export declared in
/// `declaring_module`. Canonicalizes both, because the editor resolvers hand
/// over paths that may still contain `..`, which breaks prefix comparison.
#[must_use]
pub fn protect_scope_allows(importer: &Path, declaring_module: &Path) -> bool {
    let importer = importer
        .canonicalize()
        .unwrap_or_else(|_| importer.to_path_buf());
    let declaring = declaring_module
        .canonicalize()
        .unwrap_or_else(|_| declaring_module.to_path_buf());
    import_allowed_by_visibility(&importer, declaring.parent())
}

/// The names a module publishes with `export protect`. The editor index uses it
/// to keep an out-of-scope name out of auto-import completion, so the suggestion
/// never inserts an import the compiler would refuse.
#[must_use]
pub fn protected_export_names(source: &str) -> Vec<String> {
    // Most workspace files do not declare protected exports. Avoid parsing
    // those files just to discover that fact: editor completion calls this
    // helper while indexing every file in the project.
    if !source.contains("protect") {
        return Vec::new();
    }
    let Some(program) = Parser::from_source(source)
        .ok()
        .and_then(|mut parser| parser.parse_program().ok())
    else {
        return Vec::new();
    };
    program
        .exports
        .iter()
        .filter_map(|export| match export {
            ExportDecl::Named {
                exported,
                visibility: Visibility::Protect,
                ..
            } => Some(exported.clone()),
            _ => None,
        })
        .collect()
}

/// The `protect` rule for the editor paths. The compiler enforces it inside
/// `resolve_module`, where the export tables are already in hand; the linter and
/// the Language Server resolve one import at a time and call this instead, so
/// the rule itself exists once.
#[derive(Debug, Clone)]
pub struct ProtectedImport {
    pub scope: PathBuf,
    pub declaring_module: PathBuf,
    /// Byte range of ` protect` in the declaring file, from the end of `export`
    /// to the end of the modifier, so deleting it leaves `export` intact. The
    /// Quick Fix edits the declaring file, not the importing one.
    pub modifier: Option<Range<usize>>,
}

impl ProtectedImport {
    #[must_use]
    pub fn folder(&self) -> String {
        display_relative(&self.scope, &self.scope)
    }

    #[must_use]
    pub fn declaring_file(&self) -> String {
        display_relative(&self.declaring_module, &self.scope)
    }

    /// The linter keeps only the first `help:` entry, so the scope belongs in the
    /// message and the actionable fix comes first in the help.
    #[must_use]
    pub fn message(&self, imported: &str, module: &str) -> String {
        format!(
            "`{imported}` is a protected export of `{module}` and cannot be imported here; `export protect` in `{}` limits it to `{}` and its subfolders",
            self.declaring_file(),
            self.folder()
        )
    }

    #[must_use]
    pub fn help(&self, imported: &str) -> Vec<String> {
        vec![format!(
            "drop `protect` from the declaration of `{imported}`, or move this file into `{}`",
            self.folder()
        )]
    }
}

#[must_use]
pub fn protected_import_violation(
    importer: &Path,
    target: &Path,
    imported: &str,
) -> Option<ProtectedImport> {
    let importer = importer.canonicalize().ok()?;
    let target = target.canonicalize().ok()?;
    let declaration = protected_declaration(&target, imported, &mut HashSet::default())?;
    if import_allowed_by_visibility(&importer, Some(&declaration.scope)) {
        return None;
    }
    Some(declaration)
}

/// The `protect` modifier does not appear in the AST span of the declaration it
/// prefixes, so the Quick Fix locates it in the token stream: every occurrence is
/// an `export` immediately followed by `protect`, and the statement that follows
/// names what it exports.
#[must_use]
pub fn protect_modifier_range(source: &str, name: &str) -> Option<Range<usize>> {
    let spanned = crate::lexer::lex_spanned(source).ok()?;
    for index in 0..spanned.len().saturating_sub(1) {
        let (Token::Export, export_range) = (&spanned[index].0, &spanned[index].1) else {
            continue;
        };
        let (Token::Protect, protect_range) = (&spanned[index + 1].0, &spanned[index + 1].1) else {
            continue;
        };
        let rest = &spanned[index + 2..];
        let names_it = if matches!(rest.first(), Some((Token::LBrace, _))) {
            rest.iter()
                .skip(1)
                .take_while(|(token, _)| !matches!(token, Token::RBrace))
                .any(|(token, _)| matches!(token, Token::Ident(found) if found == name))
        } else {
            rest.iter()
                .take_while(|(token, _)| !matches!(token, Token::Semicolon | Token::LBrace))
                .any(|(token, _)| matches!(token, Token::Ident(found) if found == name))
        };
        if names_it {
            return Some(export_range.end..protect_range.end);
        }
    }
    None
}

fn protected_declaration(
    module: &Path,
    name: &str,
    visited: &mut HashSet<PathBuf>,
) -> Option<ProtectedImport> {
    if !visited.insert(module.to_path_buf()) {
        return None;
    }
    let source = fs::read_to_string(module).ok()?;
    let program = Parser::from_source(&source)
        .ok()
        .and_then(|mut parser| parser.parse_program().ok())?;
    let mut wildcards = Vec::new();
    for export in &program.exports {
        match export {
            ExportDecl::Named {
                exported,
                visibility,
                ..
            } if exported == name => {
                if *visibility != Visibility::Protect {
                    return None;
                }
                return Some(ProtectedImport {
                    scope: module
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .to_path_buf(),
                    declaring_module: module.to_path_buf(),
                    modifier: protect_modifier_range(&source, name),
                });
            }
            ExportDecl::Re {
                exported,
                imported,
                source,
                ..
            } if exported == name => {
                if source.starts_with("tyrus:") {
                    return None;
                }
                let next = crate::project::resolve_import_path(module, source.as_str())
                    .ok()??
                    .canonicalize()
                    .ok()?;
                return protected_declaration(&next, imported, visited);
            }
            ExportDecl::All { source, .. } if !source.starts_with("tyrus:") => {
                wildcards.push(source.clone());
            }
            _ => {}
        }
    }
    if name == DEFAULT_EXPORT {
        return None;
    }
    for source in wildcards {
        let Ok(Some(next)) = crate::project::resolve_import_path(module, source.as_str()) else {
            continue;
        };
        let Ok(next) = next.canonicalize() else {
            continue;
        };
        if let Some(found) = protected_declaration(&next, name, visited) {
            return Some(found);
        }
    }
    None
}

fn display_relative(path: &Path, scope: &Path) -> String {
    scope
        .parent()
        .and_then(|base| path.strip_prefix(base).ok())
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

fn is_http_route_plugin(ty: &Type) -> bool {
    let Type::Function { params, ret } = ty else {
        return false;
    };
    matches!(params.as_slice(), [Type::Named(name)] if name == "HttpRouter")
        && matches!(ret.as_ref(), Type::Void)
}

fn collect_route_modules(directory: &Path, modules: &mut Vec<PathBuf>) -> Result<(), String> {
    if !directory.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(directory).map_err(|error| {
        format!(
            "error: could not read route directory `{}`: {error}",
            directory.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "error: could not read an entry in route directory `{}`: {error}",
                directory.display()
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            format!(
                "error: could not inspect `{}`: {error}",
                entry.path().display()
            )
        })?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_route_modules(&path, modules)?;
        } else if file_type.is_file()
            && path.extension().is_some_and(|extension| extension == "tyr")
            && !path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| stem.ends_with(".test"))
        {
            modules.push(path);
        }
    }
    Ok(())
}

fn ensure_tyrus_source(path: &Path) -> Result<(), String> {
    if path.extension().is_some_and(|extension| extension == "tyr") {
        return Ok(());
    }
    Err(format!(
        "error: unsupported source file `{}`; Tyrus source files must use the `.tyr` extension",
        path.display()
    ))
}

pub(crate) fn item_name(item: &Item) -> Option<&str> {
    match item {
        Item::FnDecl { name, .. }
        | Item::Stmt(Stmt {
            kind: StmtKind::VarDecl { name, .. },
            ..
        })
        | Item::TypeAlias { name, .. }
        | Item::EnumDecl { name, .. }
        | Item::InterfaceDecl { name, .. }
        | Item::BehaviorInterfaceDecl { name, .. } => Some(name),
        _ => None,
    }
}

pub(crate) fn item_type(item: &Item) -> Option<Type> {
    match item {
        Item::FnDecl {
            type_params,
            params,
            ret_type,
            ..
        } => {
            let params = params.iter().map(Param::received_type).collect();
            let ret = Box::new(ret_type.clone());
            Some(if type_params.is_empty() {
                Type::Function { params, ret }
            } else {
                Type::GenericFunction {
                    type_params: type_params.clone(),
                    params,
                    ret,
                }
            })
        }
        Item::Stmt(Stmt {
            kind: StmtKind::VarDecl { ty, .. },
            ..
        }) => Some(ty.clone()),
        Item::TypeAlias { ty, .. } => Some(ty.clone()),
        Item::EnumDecl { name, .. }
        | Item::InterfaceDecl { name, .. }
        | Item::BehaviorInterfaceDecl { name, .. } => Some(Type::Named(name.clone())),
        _ => None,
    }
}

/// The consumer of an export never sees the declaring module's items, so an
/// interface has to cross the boundary already flattened: with the raw fields,
/// everything it inherits through `extends` is lost on the other side, and an
/// intersection alias, whose operands all live in `extends`, arrives empty.
pub(crate) fn item_interface_fields(
    item: &Item,
    defs: &crate::type_resolve::GenericDefs,
) -> Option<Vec<Field>> {
    match item {
        Item::InterfaceDecl { name, fields, .. } => {
            let mut ignored = Vec::new();
            Some(
                defs.interface_fields(name, &mut ignored)
                    .unwrap_or_else(|| fields.clone()),
            )
        }
        Item::BehaviorInterfaceDecl { .. } => Some(Vec::new()),
        _ => None,
    }
}

fn register_implicit_timestamp_types(
    program: &Program,
    imported_models: &HashMap<String, DbModelMetadata>,
    import_types: &mut HashMap<String, Type>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
    reachable_interfaces: &mut HashMap<String, Vec<Field>>,
) {
    let imported_timestamps = imported_models.values().any(|model| model.timestamps);
    let local_timestamps = program.items.iter().any(|item| {
        matches!(
            item,
            Item::InterfaceDecl {
                db_model: Some(model),
                ..
            } if model.timestamps
        )
    });
    if !imported_timestamps && !local_timestamps {
        return;
    }
    let Some(instant) =
        native_builtins("tyrus:temporal").and_then(|exports| exports.get("Instant"))
    else {
        return;
    };
    import_types
        .entry("Instant".to_string())
        .or_insert_with(|| instant.ty.clone());
    if let Some(fields) = &instant.interface_fields {
        import_interfaces
            .entry("Instant".to_string())
            .or_insert_with(|| fields.clone());
        reachable_interfaces
            .entry("Instant".to_string())
            .or_insert_with(|| fields.clone());
    }
}

fn register_implicit_db_error_fields(
    program: &Program,
    imported_models: &HashMap<String, DbModelMetadata>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
) {
    let local_models = program.items.iter().any(|item| {
        matches!(
            item,
            Item::InterfaceDecl {
                db_model: Some(_),
                ..
            }
        )
    });
    let imports_db_api = program.imports.iter().any(|import| {
        import.source == "tyrus:db"
            && import.specifiers.iter().any(|specifier| {
                specifier.imported == "db" || is_namespace_specifier(&import.source, specifier)
            })
    });
    if imported_models.is_empty() && !local_models && !imports_db_api {
        return;
    }
    import_interfaces
        .entry("DbError".to_string())
        .or_insert_with(crate::db::db_error_fields);
}

pub(crate) fn item_db_model(item: &Item) -> Option<crate::ast::DbModelMetadata> {
    match item {
        Item::InterfaceDecl { db_model, .. } => db_model.clone(),
        _ => None,
    }
}

pub const ENTRY_MODULE_ID: usize = 0;

pub(crate) fn module_symbol(module_id: usize, name: &str) -> String {
    format!("__tyrus_module_{module_id}_{name}")
}

pub fn entry_symbol(name: &str) -> String {
    if name == "main" {
        name.to_string()
    } else {
        module_symbol(ENTRY_MODULE_ID, name)
    }
}

pub fn original_global_name(symbol: &str) -> &str {
    symbol
        .strip_prefix("__tyrus_module_")
        .and_then(|rest| rest.split_once('_'))
        .filter(|(module_id, _)| {
            !module_id.is_empty() && module_id.chars().all(|c| c.is_ascii_digit())
        })
        .map(|(_, name)| name)
        .unwrap_or(symbol)
}

pub fn behavior_interface_info(item: &Item, items: &[Item]) -> Option<BehaviorInterfaceInfo> {
    let Item::BehaviorInterfaceDecl {
        targets,
        extends,
        methods,
        bindings,
        ..
    } = item
    else {
        return None;
    };
    let binding_methods = bindings
        .iter()
        .filter_map(|binding| {
            let item = items.iter().find(|item| match item {
                Item::FnDecl { name, .. } => name == binding,
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl { name, .. },
                    ..
                }) => name == binding,
                _ => false,
            })?;
            match item {
                Item::FnDecl {
                    name,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    span,
                    ..
                } => Some(BehaviorMethod {
                    name: name.clone(),
                    type_params: type_params.clone(),
                    params: params.clone(),
                    ret_type: ret_type.clone(),
                    throws: throws.clone(),
                    body: Vec::new(),
                    span: *span,
                }),
                Item::Stmt(Stmt {
                    kind:
                        StmtKind::VarDecl {
                            value:
                                Some(Expr {
                                    kind:
                                        ExprKind::ArrowFn {
                                            params, ret_type, ..
                                        },
                                    ..
                                }),
                            ..
                        },
                    span,
                }) => Some(BehaviorMethod {
                    name: binding.clone(),
                    type_params: Vec::new(),
                    params: params.clone(),
                    ret_type: ret_type.clone(),
                    throws: Vec::new(),
                    body: Vec::new(),
                    span: *span,
                }),
                _ => None,
            }
        })
        .collect();
    Some(BehaviorInterfaceInfo {
        targets: targets.clone(),
        extends: extends.clone(),
        methods: methods.clone(),
        bindings: bindings.clone(),
        binding_methods,
    })
}

pub(crate) fn item_throws(item: &Item) -> Vec<Type> {
    let Item::FnDecl { params, throws, .. } = item else {
        return Vec::new();
    };
    let mut effects = throws.clone();
    if params.iter().any(|param| !param.decorators.is_empty())
        && !effects
            .iter()
            .any(|ty| ty == &Type::Named("ValidationError".to_string()))
    {
        effects.push(Type::Named("ValidationError".to_string()));
    }
    effects
}

pub(crate) fn item_type_alias_ty(item: &Item) -> Option<Type> {
    match item {
        Item::TypeAlias { ty, .. } => Some(ty.clone()),
        _ => None,
    }
}

pub(crate) fn item_enum_info(item: &Item) -> Option<ResolvedEnum> {
    match item {
        Item::EnumDecl { repr, members, .. } => Some(resolve_enum(repr, members).0),
        _ => None,
    }
}

struct Renamer {
    symbols: HashMap<String, String>,
    scopes: Vec<HashSet<String>>,
    namespaces: HashSet<String>,
    validator_bindings: HashSet<String>,
}

impl Renamer {
    fn new(symbols: HashMap<String, String>) -> Self {
        Self {
            symbols,
            scopes: Vec::new(),
            namespaces: HashSet::default(),
            validator_bindings: HashSet::default(),
        }
    }

    fn namespace_of(&self, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(name)
                if self.namespaces.contains(name)
                    && !self.scopes.iter().any(|scope| scope.contains(name)) =>
            {
                Some(name.clone())
            }
            _ => None,
        }
    }

    /// The same for a name written with its namespace where a type or an enum
    /// is expected, as in `shapes.Point`.
    fn collapse_namespace_name(&self, name: &mut String) {
        if let Some((namespace, member)) = name.split_once('.')
            && self.namespaces.contains(namespace)
        {
            *name = namespace_member_binding(namespace, member);
        }
    }

    fn collapse_namespace_access(&mut self, expr: &mut Expr) {
        match &mut expr.kind {
            ExprKind::FieldAccess { object, field } => {
                if let Some(namespace) = self.namespace_of(object) {
                    expr.kind = ExprKind::Ident(namespace_member_binding(&namespace, field));
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                type_args,
                args,
                ..
            } => {
                if let Some(namespace) = self.namespace_of(object) {
                    let callee = namespace_member_binding(&namespace, method);
                    expr.kind = ExprKind::FnCall {
                        callee,
                        type_args: std::mem::take(type_args),
                        args: std::mem::take(args),
                    };
                }
            }
            _ => {}
        }
    }

    fn rename_item(&mut self, item: Item) -> Item {
        match item {
            Item::InterfaceDecl {
                name,
                mut type_params,
                mut extends,
                mut fields,
                db_model,
                from_type_alias,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                for ty in &mut extends {
                    self.rename_type(ty);
                }
                for field in &mut fields {
                    self.rename_type(&mut field.ty);
                    self.rename_decorators(&mut field.decorators);
                }
                Item::InterfaceDecl {
                    name: self.rename_global(&name),
                    type_params,
                    extends,
                    fields,
                    db_model,
                    from_type_alias,
                    span,
                }
            }
            Item::BehaviorInterfaceDecl {
                name,
                mut type_params,
                mut targets,
                mut extends,
                mut methods,
                mut bindings,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                for target in &mut targets {
                    self.rename_type(target);
                }
                for supertype in &mut extends {
                    self.rename_type(supertype);
                }
                for method in &mut methods {
                    self.rename_type_param_constraints(&mut method.type_params);
                    for param in &mut method.params {
                        self.rename_type(&mut param.ty);
                        self.rename_decorators(&mut param.decorators);
                    }
                    self.rename_type(&mut method.ret_type);
                    for ty in &mut method.throws {
                        self.rename_type(ty);
                    }
                    self.push_scope();
                    for param in &method.params {
                        for binding in param.pattern.binding_names() {
                            self.declare_local(binding);
                        }
                    }
                    self.rename_stmts(&mut method.body);
                    self.pop_scope();
                }
                for binding in &mut bindings {
                    *binding = self.rename_global(binding);
                }
                Item::BehaviorInterfaceDecl {
                    name: self.rename_global(&name),
                    type_params,
                    targets,
                    extends,
                    methods,
                    bindings,
                    span,
                }
            }
            Item::TypeAlias {
                name,
                mut type_params,
                mut ty,
                mut merged_fields,
                span,
            } => {
                self.rename_type_param_constraints(&mut type_params);
                self.rename_type(&mut ty);
                for field in &mut merged_fields {
                    self.rename_type(&mut field.ty);
                    self.rename_decorators(&mut field.decorators);
                }
                Item::TypeAlias {
                    name: self.rename_global(&name),
                    type_params,
                    ty,
                    merged_fields,
                    span,
                }
            }
            Item::EnumDecl {
                name,
                mut repr,
                mut members,
                span,
            } => {
                self.rename_type(&mut repr);
                for member in &mut members {
                    match &mut member.payload {
                        EnumPayload::Unit => {}
                        EnumPayload::Tuple(types) => {
                            for ty in types {
                                self.rename_type(ty);
                            }
                        }
                        EnumPayload::Struct(fields) => {
                            for field in fields {
                                self.rename_type(&mut field.ty);
                            }
                        }
                    }
                }
                Item::EnumDecl {
                    name: self.rename_global(&name),
                    repr,
                    members,
                    span,
                }
            }
            Item::FnDecl {
                name,
                is_async,
                is_comptime,
                is_validator,
                mut type_params,
                mut params,
                mut ret_type,
                mut throws,
                mut body,
                span,
            } => {
                let renamed = self.rename_global(&name);
                self.rename_type_param_constraints(&mut type_params);
                for param in &mut params {
                    self.rename_type(&mut param.ty);
                    self.rename_decorators(&mut param.decorators);
                }
                self.rename_type(&mut ret_type);
                for ty in &mut throws {
                    self.rename_type(ty);
                }
                self.push_scope();
                for param in &params {
                    for name in param.pattern.binding_names() {
                        self.declare_local(name);
                    }
                }
                self.rename_stmts(&mut body);
                self.pop_scope();
                Item::FnDecl {
                    name: renamed,
                    is_async,
                    is_comptime,
                    is_validator,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    span,
                }
            }
            Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        mutable,
                        name,
                        mut ty,
                        mut value,
                        onfail,
                    },
                span,
            }) => {
                self.rename_type(&mut ty);
                if let Some(value) = &mut value {
                    self.rename_expr(value);
                }
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl {
                        mutable,
                        name: self.rename_global(&name),
                        ty,
                        value,
                        onfail,
                    },
                    span,
                })
            }
            Item::Stmt(mut stmt) => {
                self.rename_stmt(&mut stmt);
                Item::Stmt(stmt)
            }
        }
    }

    fn rename_stmts(&mut self, statements: &mut [Stmt]) {
        for statement in statements {
            self.rename_stmt(statement);
        }
    }

    fn rename_stmt(&mut self, statement: &mut Stmt) {
        match &mut statement.kind {
            StmtKind::VarDecl {
                name,
                ty,
                value,
                onfail,
                ..
            } => {
                self.rename_type(ty);
                if let Some(value) = value {
                    self.rename_expr(value);
                }
                if let Some(onfail) = onfail {
                    self.push_scope();
                    self.declare_local(name);
                    match &mut onfail.handler {
                        OnFailHandler::Expr(handler) => self.rename_expr(handler),
                        OnFailHandler::Block(handler) => self.rename_stmts(handler),
                    }
                    self.pop_scope();
                }
                self.declare_local(name);
            }
            StmtKind::Assign { name, value, .. } => {
                *name = self.rename_reference(name);
                self.rename_expr(value);
            }
            StmtKind::IndexAssign { name, index, value } => {
                *name = self.rename_reference(name);
                self.rename_expr(index);
                self.rename_expr(value);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.rename_expr(object);
                self.rename_expr(value);
            }
            StmtKind::Return(Some(expr)) | StmtKind::Expr(expr) => self.rename_expr(expr),
            StmtKind::Return(None) => {}
            StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.rename_expr(value);
                }
            }
            StmtKind::Continue => {}
            StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                self.rename_expr(value);
                for binding in bindings {
                    self.declare_local(&binding.name);
                }
            }
            StmtKind::While { cond, body } => {
                self.rename_expr(cond);
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::DoWhile { body, cond } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
                self.rename_expr(cond);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.rename_stmt(init);
                self.rename_expr(cond);
                self.rename_stmt(update);
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
                self.pop_scope();
            }
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => {
                self.rename_expr(iterable);
                self.push_scope();
                self.declare_local(name);
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::ForIn { name, object, body } => {
                self.rename_expr(object);
                self.push_scope();
                self.declare_local(name);
                self.rename_stmts(body);
                self.pop_scope();
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.rename_expr(expr);
                for case in cases {
                    self.rename_expr(&mut case.value);
                    self.rename_scope(&[], &mut case.body);
                }
                if let Some(default_body) = default {
                    self.rename_scope(&[], default_body);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
                ..
            } => {
                self.rename_expr(expr);
                crate::payload_literals::rewrite(arms);
                for arm in arms {
                    self.rename_pattern(&mut arm.pattern);
                    self.push_scope();
                    for name in arm.pattern.binding_names() {
                        self.declare_local(name);
                    }
                    if let Some(guard) = &mut arm.guard {
                        self.rename_expr(guard);
                    }
                    self.rename_stmts(&mut arm.body);
                    self.pop_scope();
                }
                if let Some(default_body) = default {
                    self.rename_scope(&[], default_body);
                }
            }
            StmtKind::Throw(expr) => {
                self.rename_expr(expr);
            }
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_body,
                finally_body,
                ..
            } => {
                self.rename_type(catch_type);
                self.rename_scope(&[], try_body);
                self.rename_scope(&[catch_binding], catch_body);
                if let Some(stmts) = finally_body {
                    self.rename_scope(&[], stmts);
                }
            }
            StmtKind::Defer { body, .. } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
        }
    }

    /// Renames a block whose variables, `names` included, end with it.
    fn rename_scope(&mut self, names: &[&str], body: &mut [Stmt]) {
        self.push_scope();
        for name in names {
            self.declare_local(name);
        }
        self.rename_stmts(body);
        self.pop_scope();
    }

    fn rename_pattern(&mut self, pattern: &mut MatchPattern) {
        match pattern {
            MatchPattern::EnumVariant {
                enum_name, binding, ..
            } => {
                self.collapse_namespace_name(enum_name);
                *enum_name = self.rename_reference(enum_name);
                if let Some(binding) = binding {
                    self.rename_pattern(binding);
                }
            }
            MatchPattern::Lit(value) => self.rename_expr(value),
            MatchPattern::Range { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    self.rename_expr(bound);
                }
            }
            MatchPattern::Object(fields) => {
                for literal in fields.iter_mut().filter_map(|field| field.literal.as_mut()) {
                    self.rename_expr(literal);
                }
            }
            MatchPattern::Array { elements, .. } => {
                for element in elements {
                    self.rename_pattern(&mut element.pattern);
                }
            }
            MatchPattern::Tuple(patterns) | MatchPattern::Or(patterns) => {
                for pattern in patterns {
                    self.rename_pattern(pattern);
                }
            }
            MatchPattern::Wildcard
            | MatchPattern::Binding(_)
            | MatchPattern::ResultVariant { .. } => {}
        }
    }

    fn rename_expr(&mut self, expr: &mut Expr) {
        if !self.namespaces.is_empty() {
            self.collapse_namespace_access(expr);
        }
        match &mut expr.kind {
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.rename_expr(value);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.rename_expr(base);
                for (_, value) in fields {
                    self.rename_expr(value);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.rename_expr(value);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.rename_expr(value);
                self.rename_expr(count);
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                self.rename_expr(object);
            }
            ExprKind::IndexAccess { object, index } => {
                self.rename_expr(object);
                self.rename_expr(index);
            }
            ExprKind::Ident(name) => *name = self.rename_reference(name),
            ExprKind::Borrow { name, .. } => *name = self.rename_reference(name),
            ExprKind::CallValue {
                callee,
                type_args,
                args,
            } => {
                self.rename_expr(callee);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::FnCall {
                callee,
                type_args,
                args,
            } => {
                *callee = self.rename_reference(callee);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::BinOp { left, right, .. } => {
                self.rename_expr(left);
                self.rename_expr(right);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.rename_expr(term);
                }
            }
            ExprKind::Pipeline { left, right } => {
                self.rename_expr(left);
                self.rename_expr(right);
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Try(inner)
            | ExprKind::Spread(inner) => self.rename_expr(inner),
            ExprKind::TypeAssert { value, ty } => {
                self.rename_expr(value);
                self.rename_type(ty);
            }
            ExprKind::Is { expr, ty } => {
                self.rename_expr(expr);
                self.rename_type(ty);
            }
            ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => self.rename_expr(inner),
            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => self.rename_expr(inner),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.rename_expr(cond);
                self.rename_expr(then_expr);
                self.rename_expr(else_expr);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.rename_expr(expr);
                    }
                }
            }
            ExprKind::MethodCall {
                object,
                type_args,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                type_args,
                args,
                ..
            } => {
                self.rename_expr(object);
                for ty in type_args {
                    self.rename_type(ty);
                }
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            ExprKind::NewSet { ty, initial } => {
                if let Some(ty) = ty {
                    self.rename_type(ty);
                }
                if let Some(initial) = initial {
                    self.rename_expr(initial);
                }
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => {
                if let Some(key) = key {
                    self.rename_type(key);
                }
                if let Some(value) = value {
                    self.rename_type(value);
                }
                if let Some(initial) = initial {
                    self.rename_expr(initial);
                }
            }
            ExprKind::ArrowFn {
                type_params,
                params,
                ret_type,
                throws,
                body,
                ..
            } => {
                self.rename_type_param_constraints(type_params);
                self.push_scope();
                for param in params {
                    self.rename_type(&mut param.ty);
                    for name in param.pattern.binding_names() {
                        self.declare_local(name);
                    }
                }
                self.rename_type(ret_type);
                for ty in throws {
                    self.rename_type(ty);
                }
                self.rename_stmts(body);
                self.pop_scope();
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.rename_expr(cond);
                self.push_scope();
                self.rename_stmts(then_block);
                self.pop_scope();
                if let Some(block) = else_block {
                    self.push_scope();
                    self.rename_stmts(block);
                    self.pop_scope();
                }
            }
            ExprKind::Loop { body } => {
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
            ExprKind::In { key, object } => {
                self.rename_expr(key);
                self.rename_expr(object);
            }
            ExprKind::Range { start, end, .. } => {
                self.rename_expr(start);
                self.rename_expr(end);
            }
            ExprKind::Await(inner) => {
                self.rename_expr(inner);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}
            ExprKind::JsxElement(elem) => {
                if let Some(target) = self.symbols.get(&elem.tag) {
                    elem.tag = target.clone();
                }
                for attr in &mut elem.attributes {
                    if let Some(crate::ast::JsxAttributeValue::Expr(expr)) = &mut attr.value {
                        self.rename_expr(expr);
                    }
                }
                for child in &mut elem.children {
                    match child {
                        crate::ast::JsxChild::Element(child_elem) => {
                            let mut child_expr =
                                Expr::synthetic(ExprKind::JsxElement(child_elem.clone()));
                            self.rename_expr(&mut child_expr);
                            if let ExprKind::JsxElement(new_elem) = child_expr.kind {
                                *child_elem = new_elem;
                            }
                        }
                        crate::ast::JsxChild::Fragment(child_frag) => {
                            let mut child_expr =
                                Expr::synthetic(ExprKind::JsxFragment(child_frag.clone()));
                            self.rename_expr(&mut child_expr);
                            if let ExprKind::JsxFragment(new_frag) = child_expr.kind {
                                *child_frag = new_frag;
                            }
                        }
                        crate::ast::JsxChild::Expr(expr) => self.rename_expr(expr),
                        crate::ast::JsxChild::Text(_) => {}
                    }
                }
            }
            ExprKind::JsxFragment(frag) => {
                for child in &mut frag.children {
                    match child {
                        crate::ast::JsxChild::Element(child_elem) => {
                            let mut child_expr =
                                Expr::synthetic(ExprKind::JsxElement(child_elem.clone()));
                            self.rename_expr(&mut child_expr);
                            if let ExprKind::JsxElement(new_elem) = child_expr.kind {
                                *child_elem = new_elem;
                            }
                        }
                        crate::ast::JsxChild::Fragment(child_frag) => {
                            let mut child_expr =
                                Expr::synthetic(ExprKind::JsxFragment(child_frag.clone()));
                            self.rename_expr(&mut child_expr);
                            if let ExprKind::JsxFragment(new_frag) = child_expr.kind {
                                *child_frag = new_frag;
                            }
                        }
                        crate::ast::JsxChild::Expr(expr) => self.rename_expr(expr),
                        crate::ast::JsxChild::Text(_) => {}
                    }
                }
            }
        }
    }

    fn rename_decorators(&self, decorators: &mut [crate::ast::ValidatorDecorator]) {
        for decorator in decorators {
            if self.validator_bindings.contains(&decorator.name)
                && let Some(target) = self.symbols.get(&decorator.name)
            {
                decorator.name = target.clone();
            }
        }
    }

    fn rename_type(&mut self, ty: &mut Type) {
        match ty {
            Type::Named(name) => {
                if name == "Semaphore" {
                    return;
                }
                self.collapse_namespace_name(name);
                let renamed = self.rename_global(name);
                if !crate::algorithm::is_algorithm_type_name(name)
                    || renamed.starts_with("__tyrus_module_")
                {
                    *name = renamed;
                }
            }
            Type::Array(inner)
            | Type::Readonly(inner)
            | Type::Ref(inner)
            | Type::MutRef(inner)
            | Type::Optional(inner)
            | Type::KeyOf(inner)
            | Type::Set(inner)
            | Type::BinaryHeap(inner)
            | Type::BinomialHeap(inner)
            | Type::UnionFind(inner)
            | Type::Counter(inner)
            | Type::Deque(inner)
            | Type::LinkedList(inner)
            | Type::DoubleLinkedList(inner)
            | Type::AvlTree(inner)
            | Type::RedBlackTree(inner)
            | Type::SplayTree(inner)
            | Type::Treap(inner)
            | Type::SortedSet(inner)
            | Type::SkipList(inner)
            | Type::Range(inner) => self.rename_type(inner),
            Type::Throws { function, effects } => {
                self.rename_type(function);
                for effect in effects {
                    self.rename_type(effect);
                }
            }
            Type::Result { success, error } => {
                self.rename_type(success);
                self.rename_type(error);
            }
            Type::SortedMap(key, value) => {
                self.rename_type(key);
                self.rename_type(value);
            }
            Type::Graph(node, weight) => {
                self.rename_type(node);
                self.rename_type(weight);
            }
            Type::Tuple(elements) | Type::Union(elements) => {
                for element in elements {
                    self.rename_type(element);
                }
            }
            Type::Function { params, ret } => {
                for param in params {
                    self.rename_type(param);
                }
                self.rename_type(ret);
            }
            Type::GenericFunction {
                type_params,
                params,
                ret,
            } => {
                self.rename_type_param_constraints(type_params);
                for param in params {
                    self.rename_type(param);
                }
                self.rename_type(ret);
            }
            Type::Object(fields) => {
                for field in fields {
                    self.rename_type(&mut field.ty);
                    self.rename_decorators(&mut field.decorators);
                }
            }
            Type::Apply { name, args } => {
                self.collapse_namespace_name(name);
                if !matches!(
                    name.as_str(),
                    "Mutex" | "MutexGuard" | "RwLock" | "RwReadGuard" | "RwWriteGuard"
                ) {
                    let renamed = self.rename_global(name);
                    if !crate::algorithm::is_algorithm_type_name(name)
                        || renamed.starts_with("__tyrus_module_")
                    {
                        *name = renamed;
                    }
                }
                for arg in args {
                    self.rename_type(arg);
                }
            }
            Type::Conditional {
                check,
                bound,
                then,
                otherwise,
            } => {
                self.rename_type(check);
                self.rename_type(bound);
                self.rename_type(then);
                self.rename_type(otherwise);
            }
            Type::Map(key, value) => {
                self.rename_type(key);
                self.rename_type(value);
            }
            Type::TypeQuery(expr) | Type::Lit(expr) => self.rename_expr(expr),
            Type::Infer
            | Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
            | Type::F32
            | Type::F64
            | Type::F128
            | Type::Decimal
            | Type::Char
            | Type::Bool
            | Type::Regex
            | Type::Str
            | Type::Void
            | Type::Generic(_)
            | Type::Unknown
            | Type::Never
            | Type::InferVar(_)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SegmentTreeLazy
            | Type::SparseTable
            | Type::BitSet
            | Type::Trie
            | Type::BloomFilter
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid => {}
        }
    }

    fn rename_type_param_constraints(&mut self, type_params: &mut [TypeParam]) {
        for type_param in type_params {
            if let Some(constraint) = &mut type_param.constraint {
                self.rename_type(constraint);
            }
        }
    }

    fn rename_global(&self, name: &str) -> String {
        self.symbols.get(name).cloned().unwrap_or_else(|| {
            crate::module_types::native_type_spelling(name)
                .unwrap_or(name)
                .to_string()
        })
    }

    fn rename_reference(&self, name: &str) -> String {
        if self.scopes.iter().rev().any(|scope| scope.contains(name)) {
            name.to_string()
        } else {
            self.rename_global(name)
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashSet::default());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_local(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/module_loader.rs"]
mod tests;

#[cfg(test)]
#[path = "implicit_id_tests.rs"]
mod implicit_id_tests;
