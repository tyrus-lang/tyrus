use super::*;

#[derive(Clone, PartialEq)]
pub(super) struct HandlerContext {
    request: Type,
    reply: Type,
    /// The schemas of the route, by the global identity that
    /// `request` and `reply` use.
    interfaces: HashMap<String, Vec<Field>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum HandlerTarget {
    Export(String),
    Local(String),
}

const ROUTE_METHODS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "head", "options", "connect", "trace", "query",
];

impl ModuleLoader<'_> {
    pub(super) fn prepare_http_handler_contexts(
        &mut self,
        path: &Path,
        program: &Program,
        symbol_of: &dyn Fn(&str) -> String,
    ) -> Result<(), String> {
        for statement in route_registration_statements(program) {
            let StmtKind::Expr(Expr {
                kind: ExprKind::MethodCall { method, args, .. },
                ..
            }) = statement.kind()
            else {
                continue;
            };
            if !ROUTE_METHODS.contains(&method.as_str()) {
                continue;
            }
            let Some(Expr {
                kind: ExprKind::ObjectLit(options),
                ..
            }) = args.get(1)
            else {
                continue;
            };
            let Some((
                _,
                Expr {
                    kind: ExprKind::Ident(handler),
                    ..
                },
            )) = options.iter().find(|(name, _)| name == "handler")
            else {
                continue;
            };
            let import = program.imports.iter().find(|import| {
                import
                    .specifiers
                    .iter()
                    .any(|specifier| specifier.local == *handler)
            });
            let Some(import) = import else {
                if !function_needs_route_context(program, handler) {
                    continue;
                }
                let Some(context) =
                    self.route_handler_context(path, program, options, false, symbol_of)?
                else {
                    continue;
                };
                self.record_handler_context(
                    path.to_path_buf(),
                    HandlerTarget::Local(handler.clone()),
                    context,
                    handler,
                    path,
                )?;
                continue;
            };
            if import.source.starts_with("tyrus:") {
                continue;
            }
            let Some(specifier) = import
                .specifiers
                .iter()
                .find(|specifier| specifier.local == *handler)
            else {
                continue;
            };
            let Some(context) =
                self.route_handler_context(path, program, options, true, symbol_of)?
            else {
                continue;
            };
            let dependency =
                resolve_import_path_in_project(&self.root, &self.imports, path, &import.source)?;
            if self.cache.contains_key(&dependency) {
                continue;
            }
            if !export_needs_route_context(&dependency, &specifier.imported)? {
                continue;
            }
            self.record_handler_context(
                dependency,
                HandlerTarget::Export(specifier.imported.clone()),
                context,
                handler,
                path,
            )?;
        }
        Ok(())
    }

    fn record_handler_context(
        &mut self,
        module: PathBuf,
        target: HandlerTarget,
        context: HandlerContext,
        handler: &str,
        route_module: &Path,
    ) -> Result<(), String> {
        let contexts = self.handler_contexts.entry(module).or_default();
        match contexts.get(&target) {
            Some(existing) if existing != &context => Err(format!(
                "error: HTTP handler `{handler}` is used by routes with different request or response contracts in `{}`; give `{handler}` explicit parameter types or use a separate handler for each route",
                route_module.display()
            )),
            Some(_) => Ok(()),
            None => {
                contexts.insert(target, context);
                Ok(())
            }
        }
    }

    fn route_handler_context(
        &mut self,
        path: &Path,
        program: &Program,
        options: &[(String, Expr)],
        resolve_schemas: bool,
        symbol_of: &dyn Fn(&str) -> String,
    ) -> Result<Option<HandlerContext>, String> {
        let mut request = Vec::new();
        let mut response = Vec::new();
        let mut names = HashSet::default();
        for (name, value) in options {
            if matches!(
                name.as_str(),
                "body" | "params" | "query" | "headers" | "cookies"
            ) {
                let ExprKind::Ident(schema) = value.kind() else {
                    return Ok(None);
                };
                names.insert(schema.clone());
                request.push(context_field(
                    name,
                    crate::http_body::request_channel_type(name, schema),
                ));
            } else if name == "response" {
                match value.kind() {
                    ExprKind::ObjectLit(statuses) => {
                        for (status, schema) in statuses {
                            let Some(ty) = response_schema_type(schema) else {
                                return Ok(None);
                            };
                            collect_named_types(&ty, &mut names);
                            response.push(context_field(status, ty));
                        }
                    }
                    _ => {
                        let Some(ty) = response_schema_type(value) else {
                            return Ok(None);
                        };
                        collect_named_types(&ty, &mut names);
                        response.push(context_field("200", ty));
                    }
                }
            }
        }
        if response.is_empty() {
            return Ok(None);
        }
        let mut interfaces = HashMap::default();
        let mut identities = HashMap::default();
        let defs = crate::type_resolve::GenericDefs::collect(program);
        // A handler in the route module already sees every schema of it.
        let mut pending = if resolve_schemas {
            names.into_iter().collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut declared = Vec::new();
        while let Some(name) = pending.pop() {
            if identities.contains_key(&name) {
                continue;
            }
            if let Some(item) = program
                .items
                .iter()
                .find(|item| item_name(item) == Some(name.as_str()))
            {
                let identity = symbol_of(&name);
                if let Some(fields) = item_interface_fields(item, &defs) {
                    let mut mentioned = HashSet::default();
                    for field in &fields {
                        collect_named_types(&field.ty, &mut mentioned);
                    }
                    pending.extend(mentioned);
                    declared.push((identity.clone(), fields));
                }
                identities.insert(name, identity);
                continue;
            }
            let Some((import, specifier)) = program.imports.iter().find_map(|import| {
                import
                    .specifiers
                    .iter()
                    .find(|specifier| specifier.local == name)
                    .map(|specifier| (import, specifier))
            }) else {
                continue;
            };
            if import.source.starts_with("tyrus:") {
                continue;
            }
            let dependency =
                resolve_import_path_in_project(&self.root, &self.imports, path, &import.source)?;
            let exports = self.resolve_module(&dependency, false)?;
            let Some(export) = exports.get(&specifier.imported) else {
                continue;
            };
            let Type::Named(identity) = &export.ty else {
                continue;
            };
            identities.insert(name, identity.clone());
            if let Some(fields) = &export.interface_fields {
                interfaces.insert(identity.clone(), fields.clone());
            }
        }
        for (identity, mut fields) in declared {
            for field in &mut fields {
                rename_type_names(&mut field.ty, &|name| identities.get(name).cloned());
            }
            interfaces.insert(identity, fields);
        }
        let mut request = Type::Object(request);
        let mut reply = Type::Apply {
            name: "HttpReply".to_string(),
            args: vec![Type::Object(response)],
        };
        for ty in [&mut request, &mut reply] {
            rename_type_names(ty, &|name| identities.get(name).cloned());
        }
        Ok(Some(HandlerContext {
            request,
            reply,
            interfaces,
        }))
    }
}

pub(super) fn reach_schemas(
    contexts: &HashMap<HandlerTarget, HandlerContext>,
    imports: &mut ImportedSymbols,
) {
    for identity in contexts
        .values()
        .flat_map(|context| context.interfaces.keys())
    {
        imports.reach(identity);
    }
}

/// The schemas of the routes, by the names the controller knows them by.
pub(super) fn received_schemas(
    contexts: &HashMap<HandlerTarget, HandlerContext>,
    names: &crate::module_types::TypeNames,
) -> HashMap<String, Vec<Field>> {
    contexts
        .values()
        .flat_map(|context| &context.interfaces)
        .map(|(identity, fields)| {
            let mut fields = fields.clone();
            for field in &mut fields {
                names.receive(&mut field.ty);
            }
            (names.received(identity), fields)
        })
        .collect()
}

pub(super) fn apply_handler_contexts(
    program: &mut Program,
    contexts: &HashMap<HandlerTarget, HandlerContext>,
    names: &crate::module_types::TypeNames,
) {
    for (target, context) in contexts {
        let local = match target {
            HandlerTarget::Local(local) => local.clone(),
            HandlerTarget::Export(exported) => {
                let Some(local) = program.exports.iter().find_map(|export| match export {
                    ExportDecl::Named {
                        exported: name,
                        local,
                        ..
                    } if name == exported => Some(local.clone()),
                    _ => None,
                }) else {
                    continue;
                };
                local
            }
        };
        let Some(item) = program
            .items
            .iter_mut()
            .find(|item| item_name(item) == Some(local.as_str()))
        else {
            continue;
        };
        let (params, return_type, is_async) = match item {
            Item::FnDecl {
                params,
                ret_type,
                is_async,
                ..
            } => (params, ret_type, *is_async),
            Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        value:
                            Some(Expr {
                                kind:
                                    ExprKind::ArrowFn {
                                        params,
                                        ret_type,
                                        is_async,
                                        ..
                                    },
                                ..
                            }),
                        ..
                    },
                ..
            }) => (params, ret_type, *is_async),
            _ => continue,
        };
        if params.len() == 2 {
            for (parameter, inferred) in params.iter_mut().zip([&context.request, &context.reply]) {
                if matches!(parameter.ty, Type::Infer) {
                    parameter.ty = inferred.clone();
                    // A handler next to its route already shares its names.
                    if matches!(target, HandlerTarget::Export(_)) {
                        names.receive(&mut parameter.ty);
                    }
                }
            }
        }
        if matches!(return_type, Type::Infer) {
            *return_type = if is_async {
                Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                }
            } else {
                Type::Void
            };
        }
    }
}

fn context_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn response_schema_type(value: &Expr) -> Option<Type> {
    match value.kind() {
        ExprKind::Ident(name) => Some(match name.as_str() {
            "void" => Type::Void,
            "string" => Type::Str,
            "boolean" => Type::Bool,
            "i32" => Type::I32,
            "i64" => Type::I64,
            "u32" => Type::U32,
            "u64" => Type::U64,
            "f32" => Type::F32,
            "f64" => Type::F64,
            _ => Type::Named(name.clone()),
        }),
        ExprKind::TypeAssert { ty, .. } => Some(ty.clone()),
        _ => None,
    }
}

fn collect_named_types(ty: &Type, names: &mut HashSet<String>) {
    let mut found = Vec::new();
    crate::analysis::named_types_in(ty, &mut found);
    names.extend(found);
}

fn export_needs_route_context(path: &Path, exported: &str) -> Result<bool, String> {
    let source = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let (_, program) = crate::analysis::parse_for_analysis(&source).map_err(|_| {
        format!(
            "error: could not parse HTTP controller `{}`",
            path.display()
        )
    })?;
    let Some(local) = program.exports.iter().find_map(|export| match export {
        ExportDecl::Named {
            exported: name,
            local,
            ..
        } if name == exported => Some(local),
        _ => None,
    }) else {
        return Ok(false);
    };
    Ok(function_needs_route_context(&program, local))
}

fn route_registration_statements(program: &Program) -> Vec<&Stmt> {
    let mut statements = Vec::new();
    for item in &program.items {
        match item {
            Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        value:
                            Some(Expr {
                                kind: ExprKind::ArrowFn { body, .. },
                                ..
                            }),
                        ..
                    },
                ..
            })
            | Item::FnDecl { body, .. } => statements.extend(body.iter()),
            Item::Stmt(statement) => statements.push(statement),
            _ => {}
        }
    }
    statements
}

fn function_needs_route_context(program: &Program, name: &str) -> bool {
    program
        .items
        .iter()
        .any(|item| item_name(item) == Some(name) && awaits_http_context(item))
}

/// Whether the item is a function of two parameters that leaves one untyped,
/// which is what a handler written without annotations looks like.
pub(crate) fn awaits_http_context(item: &Item) -> bool {
    let params = match item {
        Item::FnDecl { params, .. }
        | Item::Stmt(Stmt {
            kind:
                StmtKind::VarDecl {
                    value:
                        Some(Expr {
                            kind: ExprKind::ArrowFn { params, .. },
                            ..
                        }),
                    ..
                },
            ..
        }) => params,
        _ => return false,
    };
    params.len() == 2 && params.iter().any(|param| matches!(param.ty, Type::Infer))
}
