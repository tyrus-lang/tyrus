#[cfg(test)]
use crate::analysis;
use crate::ast::*;
use crate::collections::{HashMap, HashSet};
use crate::span::Span;

#[path = "cfg/cfg.rs"]
mod cfg;
#[path = "expressions/expressions.rs"]
mod expressions;
#[path = "field_moves/field_moves.rs"]
mod field_moves;
#[path = "liveness/liveness.rs"]
mod liveness;
#[path = "narrowing/narrowing.rs"]
mod narrowing;
#[path = "references/references.rs"]
mod references;
#[path = "state/state.rs"]
mod state;
#[path = "statements/statements.rs"]
mod statements;

use cfg::*;
use liveness::*;
pub(crate) use state::is_sync_array_method;
use state::*;

#[cfg(test)]
#[path = "../../tests/unit/borrow_checker.rs"]
mod tests;

pub struct BorrowChecker {
    pub(crate) scopes: Vec<Scope>,
    pub(crate) finalizer_scopes: Vec<Vec<ScheduledFinalizer>>,
    pub(crate) errors: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) external_names: HashSet<String>,
    pub(crate) data_interface_names: HashSet<String>,
    pub(crate) enum_namespaces: HashSet<String>,
    pub(crate) external_prefixes: Vec<String>,
    pub(crate) consuming_imports: HashSet<String>,
    pub(crate) replacing_imports: HashSet<String>,
    pub(crate) async_depth: usize,
    pub(crate) in_non_escaping_callback: bool,
    /// The closures that stay in the frame that created them. They work on the
    /// bindings themselves and take nothing from them.
    pub(crate) confined_closures: crate::escape_analysis::ConfinedClosures,
    pub(crate) interface_fields: HashMap<String, Vec<Field>>,
    pub(crate) resolved_bindings: HashMap<String, Type>,
    pub(crate) current_liveness: Option<HashMap<crate::span::Span, HashSet<String>>>,
    pub(crate) field_move_sites: HashMap<(String, String), crate::span::Span>,
    pub(crate) error_move_sites: HashMap<String, crate::span::Span>,
    /// The statement or expression being checked, and the one each error was
    /// reported in.
    pub(crate) current_site: Option<crate::span::Span>,
    pub(crate) error_sites: HashMap<String, crate::span::Span>,
    pub(crate) closure_capture_errors: HashSet<String>,
    /// For every closure being checked, how many scopes enclose it and the
    /// outer bindings it writes to.
    pub(crate) closure_writes: Vec<(usize, Vec<OuterWrite>)>,
    /// The collections whose methods are running the callback being checked,
    /// with the method.
    pub(crate) visited: Vec<(OuterWrite, String)>,
    /// What the closure checked last writes to.
    pub(crate) last_closure_writes: Vec<OuterWrite>,
}
impl Default for BorrowChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl BorrowChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::default()],
            finalizer_scopes: vec![Vec::new()],
            errors: vec![],
            warnings: vec![],
            external_names: HashSet::default(),
            data_interface_names: HashSet::default(),
            enum_namespaces: HashSet::default(),
            external_prefixes: Vec::new(),
            consuming_imports: HashSet::default(),
            replacing_imports: HashSet::default(),
            async_depth: 0,
            in_non_escaping_callback: false,
            confined_closures: crate::escape_analysis::ConfinedClosures::default(),
            interface_fields: HashMap::default(),
            resolved_bindings: HashMap::default(),
            current_liveness: None,
            field_move_sites: HashMap::default(),
            error_move_sites: HashMap::default(),
            current_site: None,
            error_sites: HashMap::default(),
            closure_capture_errors: HashSet::default(),
            closure_writes: Vec::new(),
            visited: Vec::new(),
            last_closure_writes: Vec::new(),
        }
    }

    pub fn set_resolved_bindings(&mut self, bindings: &[crate::type_checker::ResolvedBinding]) {
        for binding in bindings {
            self.resolved_bindings
                .insert(binding.name.clone(), binding.ty.clone());
        }
    }

    pub fn set_resolved_symbols(&mut self, symbols: &HashMap<String, Type>) {
        self.resolved_bindings.extend(symbols.clone());
    }

    pub fn set_interface_fields(&mut self, fields: HashMap<String, Vec<Field>>) {
        self.interface_fields.extend(fields);
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// The expression that moved the field an error reports as moved, for the
    /// rendered error `message`.
    pub fn move_site(&self, message: &str) -> Option<crate::span::Span> {
        self.error_move_sites.get(message).copied()
    }

    /// The smallest statement or expression the rendered error `message` was
    /// reported in.
    pub fn error_site(&self, message: &str) -> Option<crate::span::Span> {
        self.error_sites.get(message).copied()
    }

    /// Whether the value the rendered error `message` reports as moved was
    /// taken by a closure capturing it, at the span `move_site` returns.
    pub fn moved_by_capture(&self, message: &str) -> bool {
        self.closure_capture_errors.contains(message)
    }

    pub fn check_program(&mut self, program: &Program) -> Vec<String> {
        self.confined_closures = crate::escape_analysis::analyze_confined_closures(program);
        for item in &program.items {
            if let Item::InterfaceDecl { name, fields, .. } = item {
                self.interface_fields.insert(name.clone(), fields.clone());
            }
        }
        self.data_interface_names
            .extend(program.items.iter().filter_map(|item| {
                let Item::InterfaceDecl { name, .. } = item else {
                    return None;
                };
                Some(name.clone())
            }));
        self.consuming_imports.extend(
            program
                .imports
                .iter()
                .filter(|import| import.source == "tyrus:memory")
                .flat_map(|import| import.specifiers.iter())
                .filter(|specifier| matches!(specifier.imported.as_str(), "drop" | "zeroize"))
                .map(|specifier| specifier.local.clone()),
        );
        self.replacing_imports.extend(
            program
                .imports
                .iter()
                .filter(|import| import.source == "tyrus:memory")
                .flat_map(|import| import.specifiers.iter())
                .filter(|specifier| specifier.imported == "replace")
                .map(|specifier| specifier.local.clone()),
        );
        self.external_names.extend(
            program
                .imports
                .iter()
                .flat_map(|import| import.specifiers.iter())
                .map(|specifier| specifier.local.clone()),
        );
        self.external_prefixes.extend(
            program
                .imports
                .iter()
                .flat_map(|import| {
                    import
                        .specifiers
                        .iter()
                        .map(move |specifier| (&import.source, specifier))
                })
                .filter(|(source, specifier)| {
                    crate::module_loader::is_namespace_specifier(source, specifier)
                })
                .map(|(_, specifier)| {
                    crate::module_loader::namespace_member_binding(&specifier.local, "")
                }),
        );
        for item in &program.items {
            if let Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        mutable, name, ty, ..
                    },
                ..
            }) = item
            {
                self.declare(name, *mutable, ty.clone());
            } else if let Item::FnDecl {
                name,
                params,
                ret_type,
                ..
            } = item
            {
                self.declare(
                    name,
                    false,
                    Type::Function {
                        params: params.iter().map(Param::received_type).collect(),
                        ret: Box::new(ret_type.clone()),
                    },
                );
            } else if let Item::EnumDecl { name, .. } = item {
                self.declare(name, false, Type::Named(name.clone()));
                self.enum_namespaces.insert(name.clone());
            }
        }
        for item in &program.items {
            self.check_item(item);
        }
        self.errors.clone()
    }

    fn check_item(&mut self, item: &Item) {
        match item {
            Item::InterfaceDecl { .. } => {}
            Item::BehaviorInterfaceDecl { .. } => {}
            Item::TypeAlias { .. } => {}
            Item::EnumDecl { .. } => {}
            Item::FnDecl {
                name: _,
                is_async,
                params,
                ret_type: _,
                body,
                ..
            } => {
                let cfg = Cfg::from_stmts(body);
                let liveness = cfg.compute_liveness();
                let prev_liveness = self.current_liveness.replace(liveness);
                let previous_async_depth = self.async_depth;
                self.async_depth = if *is_async { 1 } else { 0 };
                self.push_scope();
                for p in params {
                    match &p.pattern {
                        ParamPattern::Name(name) => {
                            self.declare_parameter(name, p.mutable, p.ty.clone());
                        }
                        ParamPattern::Array(names) => {
                            let element_ty = if let Type::Array(element) = &p.ty {
                                element.as_ref().clone()
                            } else {
                                p.ty.clone()
                            };
                            for name in names {
                                self.declare_parameter(name, p.mutable, element_ty.clone());
                            }
                        }
                        ParamPattern::Object(names) => {
                            let fields = if let Type::Object(fields) = &p.ty {
                                fields.clone()
                            } else {
                                vec![]
                            };
                            for name in names {
                                let field_ty = fields
                                    .iter()
                                    .find(|f| f.name == *name)
                                    .map(field_borrow_type)
                                    .unwrap_or_else(|| p.ty.clone());
                                self.declare_parameter(name, p.mutable, field_ty);
                            }
                        }
                    }
                }
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.async_depth = previous_async_depth;
                self.current_liveness = prev_liveness;
            }
            Item::Stmt(stmt) => self.check_stmt(stmt),
        }
    }
}
