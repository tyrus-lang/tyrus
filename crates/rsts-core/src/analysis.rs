use crate::ast::{Expr, Item, Param, Program, Stmt, TemplatePart, Type};
use crate::borrow_checker::BorrowChecker;
use crate::lexer::Token;
use crate::parser::Parser;
use logos::Logos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct AnalysisDiagnostic {
    pub range: Range<usize>,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Variable,
    Parameter,
    Import,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub ty: String,
    pub kind: SymbolKind,
    pub declaration: Range<usize>,
    pub exported: bool,
    pub import_source: Option<String>,
    pub imported_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Reference {
    pub name: String,
    pub range: Range<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct DocumentAnalysis {
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,
    pub diagnostics: Vec<AnalysisDiagnostic>,
}

impl DocumentAnalysis {
    pub fn symbol_at(&self, offset: usize) -> Option<&Symbol> {
        if let Some(symbol) = self
            .symbols
            .iter()
            .find(|symbol| symbol.declaration.contains(&offset))
        {
            return Some(symbol);
        }
        let reference = self
            .references
            .iter()
            .find(|reference| reference.range.contains(&offset))?;
        self.symbols
            .iter()
            .rev()
            .find(|symbol| symbol.name == reference.name && symbol.declaration.start <= offset)
            .or_else(|| {
                self.symbols
                    .iter()
                    .find(|symbol| symbol.name == reference.name)
            })
    }

    pub fn symbol_named(&self, name: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|symbol| symbol.name == name)
    }
}

#[derive(Debug, Clone)]
struct SpannedToken {
    token: Token,
    range: Range<usize>,
}

#[derive(Debug, Clone)]
struct SymbolPrototype {
    ty: String,
    kind: SymbolKind,
}

pub fn analyze(source: &str) -> DocumentAnalysis {
    let mut diagnostics = Vec::new();
    let tokens = Token::lexer(source)
        .spanned()
        .filter_map(|(result, range)| match result {
            Ok(token) => Some(SpannedToken { token, range }),
            Err(_) => {
                diagnostics.push(AnalysisDiagnostic {
                    range,
                    severity: DiagnosticSeverity::Error,
                    message: "invalid token".to_string(),
                });
                None
            }
        })
        .collect::<Vec<_>>();

    let parser_tokens = tokens.iter().map(|token| token.token.clone()).collect();
    let program = match Parser::new(parser_tokens).parse_program() {
        Ok(program) => program,
        Err(message) => {
            diagnostics.push(AnalysisDiagnostic {
                range: 0..source.len().min(1),
                severity: DiagnosticSeverity::Error,
                message,
            });
            return DocumentAnalysis {
                diagnostics,
                ..DocumentAnalysis::default()
            };
        }
    };

    let mut prototypes: HashMap<String, VecDeque<SymbolPrototype>> = HashMap::new();
    collect_program_prototypes(&program, &mut prototypes);
    let exported = program.exports.iter().cloned().collect::<HashSet<_>>();
    let mut symbols = Vec::new();
    let mut declaration_tokens = HashSet::new();
    let mut import_tokens = HashSet::new();

    collect_import_symbols(
        &program,
        &tokens,
        &mut symbols,
        &mut declaration_tokens,
        &mut import_tokens,
    );

    for (index, token) in tokens.iter().enumerate() {
        let Token::Ident(name) = &token.token else {
            continue;
        };
        let variable_declaration =
            index > 0 && matches!(tokens[index - 1].token, Token::Const | Token::Let);
        let parameter_declaration = index + 1 < tokens.len()
            && matches!(tokens[index + 1].token, Token::Colon)
            && !import_tokens.contains(&index);
        if !variable_declaration && !parameter_declaration {
            continue;
        }
        if declaration_tokens.contains(&index) {
            continue;
        }
        let prototype = prototypes
            .get_mut(name)
            .and_then(VecDeque::pop_front)
            .unwrap_or(SymbolPrototype {
                ty: "unknown".to_string(),
                kind: if parameter_declaration {
                    SymbolKind::Parameter
                } else {
                    SymbolKind::Variable
                },
            });
        declaration_tokens.insert(index);
        symbols.push(Symbol {
            name: name.clone(),
            ty: prototype.ty,
            kind: prototype.kind,
            declaration: token.range.clone(),
            exported: exported.contains(name),
            import_source: None,
            imported_name: None,
        });
    }

    let mut references = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Token::Ident(name) = &token.token else {
            continue;
        };
        if declaration_tokens.contains(&index)
            || import_tokens.contains(&index)
            || name == "mut"
            || (index > 0 && matches!(tokens[index - 1].token, Token::Dot | Token::OptChain))
        {
            continue;
        }
        references.push(Reference {
            name: name.clone(),
            range: token.range.clone(),
        });
    }

    let declared = symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect::<HashSet<_>>();
    let builtins = ["console"];
    for reference in &references {
        if !declared.contains(reference.name.as_str())
            && !builtins.contains(&reference.name.as_str())
        {
            diagnostics.push(AnalysisDiagnostic {
                range: reference.range.clone(),
                severity: DiagnosticSeverity::Error,
                message: format!("use of undeclared identifier `{}`", reference.name),
            });
        }
    }

    for symbol in symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import)
    {
        if !references
            .iter()
            .any(|reference| reference.name == symbol.name)
        {
            diagnostics.push(AnalysisDiagnostic {
                range: symbol.declaration.clone(),
                severity: DiagnosticSeverity::Warning,
                message: format!("unused import `{}`", symbol.name),
            });
        }
    }

    let mut checker = BorrowChecker::new();
    for message in checker.check_program(&program) {
        push_checker_diagnostic(
            &mut diagnostics,
            &symbols,
            &references,
            DiagnosticSeverity::Error,
            message,
        );
    }
    for message in checker.warnings() {
        push_checker_diagnostic(
            &mut diagnostics,
            &symbols,
            &references,
            DiagnosticSeverity::Warning,
            message.clone(),
        );
    }

    DocumentAnalysis {
        symbols,
        references,
        diagnostics,
    }
}

fn push_checker_diagnostic(
    diagnostics: &mut Vec<AnalysisDiagnostic>,
    symbols: &[Symbol],
    references: &[Reference],
    severity: DiagnosticSeverity,
    message: String,
) {
    let quoted = message
        .split('`')
        .nth(1)
        .and_then(|name| {
            references
                .iter()
                .find(|reference| reference.name == name)
                .map(|reference| reference.range.clone())
                .or_else(|| {
                    symbols
                        .iter()
                        .find(|symbol| symbol.name == name)
                        .map(|symbol| symbol.declaration.clone())
                })
        })
        .unwrap_or(0..0);
    diagnostics.push(AnalysisDiagnostic {
        range: quoted,
        severity,
        message,
    });
}

fn collect_import_symbols(
    program: &Program,
    tokens: &[SpannedToken],
    symbols: &mut Vec<Symbol>,
    declarations: &mut HashSet<usize>,
    import_tokens: &mut HashSet<usize>,
) {
    let mut token_index = 0;
    for import in &program.imports {
        while token_index < tokens.len() && !matches!(tokens[token_index].token, Token::Import) {
            token_index += 1;
        }
        let start = token_index;
        while token_index < tokens.len() && !matches!(tokens[token_index].token, Token::Semicolon) {
            import_tokens.insert(token_index);
            token_index += 1;
        }
        import_tokens.insert(token_index);
        let end = token_index.min(tokens.len().saturating_sub(1));

        for specifier in &import.specifiers {
            let candidates = (start..=end)
                .filter(|index| {
                    matches!(&tokens[*index].token, Token::Ident(name) if name == &specifier.local)
                })
                .collect::<Vec<_>>();
            let Some(index) = candidates.last().copied() else {
                continue;
            };
            declarations.insert(index);
            symbols.push(Symbol {
                name: specifier.local.clone(),
                ty: format!("import {}", specifier.imported),
                kind: SymbolKind::Import,
                declaration: tokens[index].range.clone(),
                exported: false,
                import_source: Some(import.source.clone()),
                imported_name: Some(specifier.imported.clone()),
            });
        }
        token_index = token_index.saturating_add(1);
    }
}

fn collect_program_prototypes(
    program: &Program,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
) {
    for item in &program.items {
        match item {
            Item::FnDecl {
                name,
                params,
                ret_type,
                body,
            } => {
                push_prototype(
                    prototypes,
                    name,
                    Type::Function {
                        params: params.iter().map(|param| param.ty.clone()).collect(),
                        ret: Box::new(ret_type.clone()),
                    }
                    .to_string(),
                    SymbolKind::Function,
                );
                collect_params(params, prototypes);
                collect_statements(body, prototypes);
            }
            Item::Stmt(statement) => collect_statement(statement, prototypes),
        }
    }
}

fn collect_params(params: &[Param], prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>) {
    for param in params {
        push_prototype(
            prototypes,
            &param.name,
            param.ty.to_string(),
            SymbolKind::Parameter,
        );
    }
}

fn collect_statements(
    statements: &[Stmt],
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
) {
    for statement in statements {
        collect_statement(statement, prototypes);
    }
}

fn collect_statement(
    statement: &Stmt,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
) {
    match statement {
        Stmt::VarDecl {
            name, ty, value, ..
        } => {
            push_prototype(prototypes, name, ty.to_string(), SymbolKind::Variable);
            collect_expr(value, prototypes);
        }
        Stmt::Assign { value, .. } | Stmt::Return(Some(value)) | Stmt::Expr(value) => {
            collect_expr(value, prototypes)
        }
        Stmt::Return(None) => {}
        Stmt::While { cond, body } => {
            collect_expr(cond, prototypes);
            collect_statements(body, prototypes);
        }
        Stmt::For {
            init,
            cond,
            update,
            body,
        } => {
            collect_statement(init, prototypes);
            collect_expr(cond, prototypes);
            collect_statement(update, prototypes);
            collect_statements(body, prototypes);
        }
    }
}

fn collect_expr(expr: &Expr, prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>) {
    match expr {
        Expr::ArrowFn { params, body, .. } => {
            collect_params(params, prototypes);
            collect_statements(body, prototypes);
        }
        Expr::BinOp { left, right, .. } => {
            collect_expr(left, prototypes);
            collect_expr(right, prototypes);
        }
        Expr::Not(inner) | Expr::Unwrap(inner) => collect_expr(inner, prototypes),
        Expr::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expr) = part {
                    collect_expr(expr, prototypes);
                }
            }
        }
        Expr::MethodCall { object, args, .. } | Expr::OptionalMethodCall { object, args, .. } => {
            collect_expr(object, prototypes);
            for arg in args {
                collect_expr(arg, prototypes);
            }
        }
        Expr::FnCall { args, .. } => {
            for arg in args {
                collect_expr(arg, prototypes);
            }
        }
        Expr::If {
            cond,
            then_block,
            else_block,
        } => {
            collect_expr(cond, prototypes);
            collect_statements(then_block, prototypes);
            if let Some(block) = else_block {
                collect_statements(block, prototypes);
            }
        }
        Expr::StrLit(_)
        | Expr::IntLit(_)
        | Expr::FloatLit(_)
        | Expr::BoolLit(_)
        | Expr::Null
        | Expr::Ident(_)
        | Expr::Borrow { .. } => {}
    }
}

fn push_prototype(
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    name: &str,
    ty: String,
    kind: SymbolKind,
) {
    prototypes
        .entry(name.to_string())
        .or_default()
        .push_back(SymbolPrototype { ty, kind });
}

pub fn resolve_import_path(document: &Path, source: &str) -> Option<PathBuf> {
    if !source.starts_with('.') {
        return None;
    }
    let mut path = document.parent()?.join(source);
    if path.is_dir() {
        path = path.join("index.rsts");
    } else if path.extension().is_none() {
        path.set_extension("rsts");
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unused_import_and_unknown_function() {
        let analysis = analyze(
            r#"import { readFileSync } from "rsts:fs";
               missing();"#,
        );
        assert!(analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message == "unused import `readFileSync`"));
        assert!(analysis.diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("undeclared identifier `missing`")));
    }

    #[test]
    fn exposes_types_for_hover() {
        let source = "const greet = (name: &string): void => { console.log(name); };";
        let analysis = analyze(source);
        let offset = source.rfind("name").unwrap();
        let symbol = analysis.symbol_at(offset).unwrap();
        assert_eq!(symbol.name, "name");
        assert_eq!(symbol.ty, "&string");
    }
}
