use crate::analysis::{analyze_with_imports, DiagnosticSeverity};
use crate::ast::*;
use crate::lexer::Token;
use crate::parser::Parser;
use logos::Logos;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn fs_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "readFileSync".to_string(),
            ExportInfo {
                target: "__rsts_fs_readFileSync".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str],
                    ret: Box::new(Type::Str),
                },
            },
        ),
        (
            "writeFileSync".to_string(),
            ExportInfo {
                target: "__rsts_fs_writeFileSync".to_string(),
                ty: Type::Function {
                    params: vec![Type::Str, Type::Str, Type::Str],
                    ret: Box::new(Type::Void),
                },
            },
        ),
    ])
}

fn http_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "createRouter".to_string(),
            ExportInfo {
                target: "__rsts_http_createRouter".to_string(),
                ty: Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Named("HttpRouter".to_string())),
                },
            },
        ),
        (
            "serve".to_string(),
            ExportInfo {
                target: "__rsts_http_serve".to_string(),
                ty: Type::Function {
                    params: vec![
                        Type::I32,
                        Type::Function {
                            params: vec![Type::Ref(Box::new(Type::Named(
                                "HttpRequest".to_string(),
                            )))],
                            ret: Box::new(Type::Named("HttpResponse".to_string())),
                        },
                    ],
                    ret: Box::new(Type::Void),
                },
            },
        ),
    ])
}

fn native_builtins(source: &str) -> Option<HashMap<String, ExportInfo>> {
    match source {
        "rsts:fs" => Some(fs_builtins()),
        "rsts:http" => Some(http_builtins()),
        _ => None,
    }
}

pub fn load_program(entry: &Path) -> Result<Program, String> {
    let entry = entry
        .canonicalize()
        .map_err(|error| format!("error: could not resolve `{}`: {error}", entry.display()))?;
    let mut loader = ModuleLoader::default();
    loader.resolve_module(&entry, true)?;
    Ok(Program {
        imports: Vec::new(),
        exports: Vec::new(),
        items: loader.items,
    })
}

#[derive(Default)]
struct ModuleLoader {
    cache: HashMap<PathBuf, HashMap<String, ExportInfo>>,
    visiting: Vec<PathBuf>,
    items: Vec<Item>,
    next_module_id: usize,
}

#[derive(Debug, Clone)]
struct ExportInfo {
    target: String,
    ty: Type,
}

impl ModuleLoader {
    fn resolve_module(
        &mut self,
        path: &Path,
        is_entry: bool,
    ) -> Result<HashMap<String, ExportInfo>, String> {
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
        let tokens: Vec<Token> = Token::lexer(&source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens)
            .parse_program()
            .map_err(|error| format!("error[parse] in `{}`: {error}", path.display()))?;

        let module_id = self.next_module_id;
        self.next_module_id += 1;
        let mut symbols = HashMap::new();
        let mut import_types = HashMap::new();
        let mut occupied = HashSet::new();

        for import in &program.imports {
            let imported_symbols = if import.source.starts_with("rsts:") {
                native_builtins(&import.source).ok_or_else(|| {
                    format!("error: unsupported native module `{}`", import.source)
                })?
            } else {
                let dependency = resolve_local_path(path, &import.source)?;
                self.resolve_module(&dependency, false)?
            };

            for specifier in &import.specifiers {
                if !occupied.insert(specifier.local.clone()) {
                    return Err(format!(
                        "error: duplicate imported name `{}` in `{}`",
                        specifier.local,
                        path.display()
                    ));
                }
                let target = imported_symbols.get(&specifier.imported).ok_or_else(|| {
                    format!(
                        "error: module `{}` does not export `{}`",
                        import.source, specifier.imported
                    )
                })?;
                symbols.insert(specifier.local.clone(), target.target.clone());
                import_types.insert(specifier.local.clone(), target.ty.clone());
            }
        }

        let analysis = analyze_with_imports(&source, &import_types);
        let errors = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            let rendered = errors
                .into_iter()
                .map(|diagnostic| render_diagnostic(path, &source, diagnostic))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(rendered);
        }

        let mut declarations = HashMap::new();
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
            let target = if is_entry {
                name.to_string()
            } else {
                format!("__rsts_module_{module_id}_{name}")
            };
            let info = ExportInfo {
                target: target.clone(),
                ty: item_type(item).unwrap(),
            };
            declarations.insert(name.to_string(), info);
            symbols.insert(name.to_string(), target);
        }

        let mut exports = HashMap::new();
        for exported in &program.exports {
            let target = declarations.get(exported).ok_or_else(|| {
                format!(
                    "error: cannot export undeclared name `{exported}` from `{}`",
                    path.display()
                )
            })?;
            if exports.insert(exported.clone(), target.clone()).is_some() {
                return Err(format!(
                    "error: duplicate export `{exported}` in `{}`",
                    path.display()
                ));
            }
        }

        let mut renamer = Renamer::new(symbols);
        self.items.extend(
            program
                .items
                .into_iter()
                .map(|item| renamer.rename_item(item)),
        );
        self.visiting.pop();
        self.cache.insert(path.to_path_buf(), exports.clone());
        Ok(exports)
    }
}

fn render_diagnostic(
    path: &Path,
    source: &str,
    diagnostic: &crate::analysis::AnalysisDiagnostic,
) -> String {
    let offset = diagnostic.range.start.min(source.len());
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = source[line_start..offset].chars().count() + 1;
    let line_text = source[offset..]
        .find('\n')
        .map(|length| &source[line_start..offset + length])
        .unwrap_or(&source[line_start..]);
    let underline_width = diagnostic
        .range
        .end
        .saturating_sub(diagnostic.range.start)
        .max(1);
    format!(
        "error[{}]: {}\n --> {}:{line}:{column}\n  |\n{line:>3} | {line_text}\n  | {}{}",
        diagnostic.code,
        diagnostic.message,
        path.display(),
        " ".repeat(column.saturating_sub(1)),
        "^".repeat(underline_width),
    )
}

fn resolve_local_path(importer: &Path, source: &str) -> Result<PathBuf, String> {
    if !source.starts_with('.') {
        return Err(format!(
            "error: unsupported module `{source}`; use a relative path or an `rsts:` module"
        ));
    }
    let parent = importer.parent().unwrap_or_else(|| Path::new("."));
    let mut candidate = parent.join(source);
    if candidate.is_dir() {
        candidate = candidate.join("index.rsts");
    } else if candidate.extension().is_none() {
        candidate.set_extension("rsts");
    }
    candidate.canonicalize().map_err(|error| {
        format!(
            "error: could not resolve module `{source}` from `{}`: {error}",
            importer.display()
        )
    })
}

fn item_name(item: &Item) -> Option<&str> {
    match item {
        Item::FnDecl { name, .. } | Item::Stmt(Stmt::VarDecl { name, .. }) => Some(name),
        _ => None,
    }
}

fn item_type(item: &Item) -> Option<Type> {
    match item {
        Item::FnDecl {
            params, ret_type, ..
        } => Some(Type::Function {
            params: params.iter().map(|param| param.ty.clone()).collect(),
            ret: Box::new(ret_type.clone()),
        }),
        Item::Stmt(Stmt::VarDecl { ty, .. }) => Some(ty.clone()),
        _ => None,
    }
}

struct Renamer {
    symbols: HashMap<String, String>,
    scopes: Vec<HashSet<String>>,
}

impl Renamer {
    fn new(symbols: HashMap<String, String>) -> Self {
        Self {
            symbols,
            scopes: Vec::new(),
        }
    }

    fn rename_item(&mut self, item: Item) -> Item {
        match item {
            item @ Item::InterfaceDecl { .. } => item,
            Item::FnDecl {
                name,
                type_params,
                params,
                ret_type,
                mut body,
            } => {
                let renamed = self.rename_global(&name);
                self.push_scope();
                for param in &params {
                    self.declare_local(&param.name);
                }
                self.rename_stmts(&mut body);
                self.pop_scope();
                Item::FnDecl {
                    name: renamed,
                    type_params,
                    params,
                    ret_type,
                    body,
                }
            }
            Item::Stmt(Stmt::VarDecl {
                mutable,
                name,
                ty,
                mut value,
            }) => {
                self.rename_expr(&mut value);
                Item::Stmt(Stmt::VarDecl {
                    mutable,
                    name: self.rename_global(&name),
                    ty,
                    value,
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
        match statement {
            Stmt::VarDecl { name, value, .. } => {
                self.rename_expr(value);
                self.declare_local(name);
            }
            Stmt::Assign { name, value, .. } => {
                *name = self.rename_reference(name);
                self.rename_expr(value);
            }
            Stmt::IndexAssign { name, index, value } => {
                *name = self.rename_reference(name);
                self.rename_expr(index);
                self.rename_expr(value);
            }
            Stmt::Return(Some(expr)) | Stmt::Expr(expr) => self.rename_expr(expr),
            Stmt::Return(None) => {}
            Stmt::While { cond, body } => {
                self.rename_expr(cond);
                self.push_scope();
                self.rename_stmts(body);
                self.pop_scope();
            }
            Stmt::For {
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
        }
    }

    fn rename_expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.rename_expr(value);
                }
            }
            Expr::ArrayLit(values) => {
                for value in values {
                    self.rename_expr(value);
                }
            }
            Expr::FieldAccess { object, .. } => self.rename_expr(object),
            Expr::IndexAccess { object, index } => {
                self.rename_expr(object);
                self.rename_expr(index);
            }
            Expr::Ident(name) => *name = self.rename_reference(name),
            Expr::Borrow { name, .. } => *name = self.rename_reference(name),
            Expr::FnCall { callee, args, .. } => {
                *callee = self.rename_reference(callee);
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            Expr::BinOp { left, right, .. } => {
                self.rename_expr(left);
                self.rename_expr(right);
            }
            Expr::Not(inner) | Expr::Unwrap(inner) => self.rename_expr(inner),
            Expr::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr) = part {
                        self.rename_expr(expr);
                    }
                }
            }
            Expr::MethodCall { object, args, .. }
            | Expr::OptionalMethodCall { object, args, .. } => {
                self.rename_expr(object);
                for arg in args {
                    self.rename_expr(arg);
                }
            }
            Expr::ArrowFn { params, body, .. } => {
                self.push_scope();
                for param in params {
                    self.declare_local(&param.name);
                }
                self.rename_stmts(body);
                self.pop_scope();
            }
            Expr::If {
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
            Expr::StrLit(_)
            | Expr::IntLit(_)
            | Expr::FloatLit(_)
            | Expr::BoolLit(_)
            | Expr::Null => {}
        }
    }

    fn rename_global(&self, name: &str) -> String {
        self.symbols
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }

    fn rename_reference(&self, name: &str) -> String {
        if self.scopes.iter().rev().any(|scope| scope.contains(name)) {
            name.to_string()
        } else {
            self.rename_global(name)
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashSet::new());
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
mod tests {
    use super::*;

    #[test]
    fn resolves_local_and_native_named_imports() {
        let root = std::env::temp_dir().join(format!("rsts-modules-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("math.rsts"),
            "export const add = (left: i32, right: i32): i32 => left + right;",
        )
        .unwrap();
        fs::write(
            root.join("main.rsts"),
            r#"
                import { add as sum } from "./math";
                import { readFileSync } from "rsts:fs";
                const result: i32 = sum(20, 22);
                const text: string = readFileSync("message.txt", "utf8");
            "#,
        )
        .unwrap();

        let program = load_program(&root.join("main.rsts")).unwrap();
        assert!(program.imports.is_empty());
        assert!(program.exports.is_empty());
        assert!(matches!(
            &program.items[0],
            Item::FnDecl { name, .. } if name.starts_with("__rsts_module_") && name.ends_with("_add")
        ));
        let Item::Stmt(Stmt::VarDecl { value, .. }) = &program.items[1] else {
            panic!("expected imported function call");
        };
        assert!(matches!(
            value,
            Expr::FnCall { callee, .. } if callee.starts_with("__rsts_module_") && callee.ends_with("_add")
        ));
        let Item::Stmt(Stmt::VarDecl { value, .. }) = &program.items[2] else {
            panic!("expected native function call");
        };
        assert!(matches!(
            value,
            Expr::FnCall { callee, .. } if callee == "__rsts_fs_readFileSync"
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolves_native_http_router_import() {
        let root =
            std::env::temp_dir().join(format!("rsts-http-module-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("main.rsts"),
            r#"
                import { createRouter } from "rsts:http";
                const handler = (request: &HttpRequest): HttpResponse => {
                    return { status: 200, body: '{ "status": "ok" }' };
                };
                const app: HttpRouter = createRouter();
                app.get("/health", handler);
                app.listen(3000);
            "#,
        )
        .unwrap();

        let program = load_program(&root.join("main.rsts")).unwrap();
        assert!(program.items.iter().any(|item| matches!(
            item,
            Item::Stmt(Stmt::VarDecl {
                value: Expr::FnCall { callee, .. },
                ..
            }) if callee == "__rsts_http_createRouter"
        )));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_circular_imports() {
        let root =
            std::env::temp_dir().join(format!("rsts-module-cycle-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("a.rsts"),
            "import { b } from \"./b\"; export const a: i32 = b;",
        )
        .unwrap();
        fs::write(
            root.join("b.rsts"),
            "import { a } from \"./a\"; export const b: i32 = a;",
        )
        .unwrap();

        let error = load_program(&root.join("a.rsts")).unwrap_err();
        assert!(error.contains("circular module import"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_arguments_across_modules_with_source_location() {
        let root =
            std::env::temp_dir().join(format!("rsts-module-types-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("math.rsts"),
            "export const add = (left: i32, right: i32): i32 => left + right;",
        )
        .unwrap();
        fs::write(
            root.join("main.rsts"),
            "import { add } from \"./math\";\nadd(\"wrong\", 2);",
        )
        .unwrap();

        let error = load_program(&root.join("main.rsts")).unwrap_err();
        assert!(error.contains("error[E0308]"));
        assert!(error.contains("main.rsts:2:1"));
        fs::remove_dir_all(root).unwrap();
    }
}
