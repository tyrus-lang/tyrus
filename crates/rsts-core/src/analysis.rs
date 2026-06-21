use crate::ast::{Expr, Item, Param, Program, Stmt, TemplatePart, Type};
use crate::borrow_checker::BorrowChecker;
use crate::lexer::Token;
use crate::parser::Parser;
use crate::type_checker::{CheckSeverity, TypeChecker};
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
    pub code: String,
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
    pub semantic_type: Option<Type>,
    pub parameters: Vec<Param>,
    pub kind: SymbolKind,
    pub declaration: Range<usize>,
    pub scope: Range<usize>,
    pub exported: bool,
    pub import_source: Option<String>,
    pub imported_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Reference {
    pub name: String,
    pub range: Range<usize>,
    pub definition: Option<Range<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AstNodeKind {
    Program,
    Import,
    ImportSpecifier,
    Item,
    Parameter,
    Statement,
    Expression,
}

#[derive(Debug, Clone)]
pub struct NodeSpan {
    pub id: u32,
    pub kind: AstNodeKind,
    pub range: Range<usize>,
}

#[derive(Debug, Clone)]
pub struct ExpressionTypeInfo {
    pub range: Range<usize>,
    pub ty: String,
}

#[derive(Debug, Clone)]
pub struct CallSite {
    pub callee: String,
    pub arguments: Vec<Range<usize>>,
}

#[derive(Debug, Clone, Default)]
pub struct DocumentAnalysis {
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,
    pub diagnostics: Vec<AnalysisDiagnostic>,
    pub node_spans: Vec<NodeSpan>,
    pub expression_types: Vec<ExpressionTypeInfo>,
    pub call_sites: Vec<CallSite>,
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
        reference.definition.as_ref().and_then(|definition| {
            self.symbols
                .iter()
                .find(|symbol| symbol.declaration == *definition)
        })
    }

    pub fn symbol_named(&self, name: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|symbol| symbol.name == name)
    }

    pub fn type_at(&self, offset: usize) -> Option<&ExpressionTypeInfo> {
        self.expression_types
            .iter()
            .rev()
            .filter(|expression| expression.range.contains(&offset))
            .min_by_key(|expression| expression.range.end - expression.range.start)
    }
}

#[derive(Debug, Clone)]
struct SpannedToken {
    token: Token,
    range: Range<usize>,
}

#[derive(Debug, Clone)]
struct SymbolPrototype {
    ty: Type,
    display_ty: Option<String>,
    parameters: Vec<Param>,
    kind: SymbolKind,
}

pub fn analyze(source: &str) -> DocumentAnalysis {
    analyze_with_imports(source, &HashMap::new())
}

pub fn analyze_with_imports(
    source: &str,
    import_types: &HashMap<String, Type>,
) -> DocumentAnalysis {
    let mut diagnostics = Vec::new();
    let tokens = Token::lexer(source)
        .spanned()
        .filter_map(|(result, range)| match result {
            Ok(token) => Some(SpannedToken { token, range }),
            Err(_) => {
                diagnostics.push(AnalysisDiagnostic {
                    code: "E0001".to_string(),
                    range,
                    severity: DiagnosticSeverity::Error,
                    message: "invalid token".to_string(),
                });
                None
            }
        })
        .collect::<Vec<_>>();

    let parser_tokens = tokens.iter().map(|token| token.token.clone()).collect();
    let mut parser = Parser::new(parser_tokens);
    let program = match parser.parse_program() {
        Ok(program) => program,
        Err(message) => {
            let range = tokens
                .get(parser.position())
                .map(|token| token.range.clone())
                .unwrap_or(0..source.len().min(1));
            diagnostics.push(AnalysisDiagnostic {
                code: "E0002".to_string(),
                range,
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
    let (node_spans, call_sites) = NodeSpanCollector::new(&tokens, source.len()).collect(&program);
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
    for symbol in &mut symbols {
        if let Some(ty) = import_types.get(&symbol.name) {
            symbol.ty = ty.to_string();
            symbol.semantic_type = Some(ty.clone());
        }
    }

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
                ty: Type::Void,
                display_ty: None,
                parameters: Vec::new(),
                kind: if parameter_declaration {
                    SymbolKind::Parameter
                } else {
                    SymbolKind::Variable
                },
            });
        declaration_tokens.insert(index);
        let display_ty = prototype
            .display_ty
            .unwrap_or_else(|| prototype.ty.to_string());
        symbols.push(Symbol {
            name: name.clone(),
            ty: display_ty,
            semantic_type: Some(prototype.ty),
            parameters: prototype.parameters,
            kind: prototype.kind,
            declaration: token.range.clone(),
            scope: 0..source.len(),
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
            definition: None,
        });
    }

    assign_symbol_scopes(&mut symbols, &tokens, source.len());
    for reference in &mut references {
        reference.definition = symbols
            .iter()
            .filter(|symbol| {
                symbol.name == reference.name
                    && symbol.scope.start <= reference.range.start
                    && reference.range.start <= symbol.scope.end
                    && (symbol.declaration.start <= reference.range.start
                        || matches!(symbol.kind, SymbolKind::Function | SymbolKind::Import))
            })
            .max_by_key(|symbol| (symbol.scope.start, symbol.declaration.start))
            .map(|symbol| symbol.declaration.clone());
    }

    let check_result = TypeChecker::new().analyze_program_with_imports(&program, import_types);
    let expression_types = node_spans
        .iter()
        .filter(|node| node.kind == AstNodeKind::Expression)
        .zip(check_result.expressions.iter())
        .map(|(node, inferred)| ExpressionTypeInfo {
            range: node.range.clone(),
            ty: inferred.ty.clone(),
        })
        .collect::<Vec<_>>();
    for diagnostic in check_result.diagnostics {
        let range = diagnostic
            .subject
            .as_deref()
            .and_then(|subject| find_subject_range(subject, &symbols, &references))
            .unwrap_or_else(|| fallback_diagnostic_range(&diagnostic.message, &tokens));
        diagnostics.push(AnalysisDiagnostic {
            code: diagnostic.code.to_string(),
            range,
            severity: match diagnostic.severity {
                CheckSeverity::Error => DiagnosticSeverity::Error,
                CheckSeverity::Warning => DiagnosticSeverity::Warning,
            },
            message: diagnostic.message,
        });
    }

    let mut checker = BorrowChecker::new();
    for message in checker.check_program(&program) {
        push_checker_diagnostic(
            &mut diagnostics,
            &symbols,
            &references,
            DiagnosticSeverity::Error,
            "E0500",
            message,
        );
    }
    for message in checker.warnings() {
        push_checker_diagnostic(
            &mut diagnostics,
            &symbols,
            &references,
            DiagnosticSeverity::Warning,
            "W0500",
            message.clone(),
        );
    }

    DocumentAnalysis {
        symbols,
        references,
        diagnostics,
        node_spans,
        expression_types,
        call_sites,
    }
}

struct NodeSpanCollector<'a> {
    tokens: &'a [SpannedToken],
    cursor: usize,
    next_id: u32,
    nodes: Vec<NodeSpan>,
    calls: Vec<CallSite>,
    source_len: usize,
}

impl<'a> NodeSpanCollector<'a> {
    fn new(tokens: &'a [SpannedToken], source_len: usize) -> Self {
        Self {
            tokens,
            cursor: 0,
            next_id: 0,
            nodes: Vec::new(),
            calls: Vec::new(),
            source_len,
        }
    }

    fn collect(mut self, program: &Program) -> (Vec<NodeSpan>, Vec<CallSite>) {
        for import in &program.imports {
            let start = self.current_start();
            self.seek(|token| matches!(token, Token::Import));
            for specifier in &import.specifiers {
                let specifier_start = self.current_start();
                self.seek(
                    |token| matches!(token, Token::Ident(name) if name == &specifier.imported),
                );
                if specifier.imported != specifier.local {
                    self.seek(
                        |token| matches!(token, Token::Ident(name) if name == &specifier.local),
                    );
                }
                self.record(
                    AstNodeKind::ImportSpecifier,
                    specifier_start..self.last_end(),
                );
            }
            self.seek(
                |token| matches!(token, Token::StringLit(source) if source == &import.source),
            );
            self.record(AstNodeKind::Import, start..self.last_end());
        }
        for item in &program.items {
            self.item(item);
        }
        self.record(AstNodeKind::Program, 0..self.source_len);
        (self.nodes, self.calls)
    }

    fn item(&mut self, item: &Item) -> Range<usize> {
        let start = self.current_start();
        match item {
            Item::InterfaceDecl { name, fields } => {
                self.seek(|token| matches!(token, Token::Interface));
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                for field in fields {
                    self.seek(|token| matches!(token, Token::Ident(value) if value == &field.name));
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
            Item::FnDecl {
                name, params, body, ..
            } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                for param in params {
                    self.param(param);
                }
                for statement in body {
                    self.statement(statement);
                }
            }
            Item::Stmt(statement) => {
                self.statement(statement);
            }
        }
        let range = start..self.last_end();
        self.record(AstNodeKind::Item, range.clone());
        range
    }

    fn param(&mut self, param: &Param) -> Range<usize> {
        let start = self.current_start();
        self.seek(|token| matches!(token, Token::Ident(name) if name == &param.name));
        let range = start..self.last_end();
        self.record(AstNodeKind::Parameter, range.clone());
        range
    }

    fn statement(&mut self, statement: &Stmt) -> Range<usize> {
        let start = self.current_start();
        match statement {
            Stmt::VarDecl { name, value, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.expression(value);
            }
            Stmt::Assign { name, value, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.expression(value);
            }
            Stmt::IndexAssign { name, index, value } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.expression(index);
                self.expression(value);
            }
            Stmt::Return(Some(expr)) => {
                let explicit_return = self.tokens[self.cursor..]
                    .iter()
                    .take_while(|token| !matches!(token.token, Token::Semicolon | Token::RBrace))
                    .any(|token| matches!(token.token, Token::Return));
                if explicit_return {
                    self.seek(|token| matches!(token, Token::Return));
                }
                self.expression(expr);
            }
            Stmt::Return(None) => {
                self.seek(|token| matches!(token, Token::Return));
            }
            Stmt::While { cond, body } => {
                self.seek(|token| matches!(token, Token::While));
                self.expression(cond);
                for statement in body {
                    self.statement(statement);
                }
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                self.seek(|token| matches!(token, Token::For));
                self.statement(init);
                self.expression(cond);
                self.statement(update);
                for statement in body {
                    self.statement(statement);
                }
            }
            Stmt::Expr(expr) => {
                self.expression(expr);
            }
        }
        let range = start..self.last_end();
        self.record(AstNodeKind::Statement, range.clone());
        range
    }

    fn expression(&mut self, expr: &Expr) -> Range<usize> {
        let mut start = self.current_start();
        match expr {
            Expr::StrLit(value) => {
                self.seek(|token| matches!(token, Token::StringLit(text) if text == value));
                start = self.last_start();
            }
            Expr::TemplateLit(parts) => {
                self.seek(|token| matches!(token, Token::TemplateLit(_)));
                start = self.last_start();
                let template_range = start..self.last_end();
                for part in parts {
                    if let TemplatePart::Expr(expr) = part {
                        self.synthetic_expression(expr, &template_range);
                    }
                }
            }
            Expr::IntLit(value) => {
                self.seek(|token| matches!(token, Token::IntLit(number) if number == value));
                start = self.last_start();
            }
            Expr::FloatLit(value) => {
                self.seek(|token| matches!(token, Token::FloatLit(number) if number == value));
                start = self.last_start();
            }
            Expr::BoolLit(value) => {
                self.seek(|token| {
                    matches!((token, value), (Token::True, true) | (Token::False, false))
                });
                start = self.last_start();
            }
            Expr::Null => {
                self.seek(|token| matches!(token, Token::Null));
                start = self.last_start();
            }
            Expr::ObjectLit(fields) => {
                self.seek(|token| matches!(token, Token::LBrace));
                start = self.last_start();
                for (name, value) in fields {
                    self.seek(|token| matches!(token, Token::Ident(field) if field == name));
                    self.expression(value);
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
            Expr::ArrayLit(values) => {
                self.seek(|token| matches!(token, Token::LBracket));
                start = self.last_start();
                for value in values {
                    self.expression(value);
                }
                self.seek(|token| matches!(token, Token::RBracket));
            }
            Expr::Ident(name) => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                start = self.last_start();
            }
            Expr::FieldAccess { object, field } => {
                start = self.expression(object).start;
                self.seek(|token| matches!(token, Token::Ident(name) if name == field));
            }
            Expr::IndexAccess { object, index } => {
                start = self.expression(object).start;
                self.expression(index);
                self.seek(|token| matches!(token, Token::RBracket));
            }
            Expr::Borrow { name, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
            }
            Expr::BinOp { left, right, .. } => {
                start = self.expression(left).start;
                self.expression(right);
            }
            Expr::Not(inner) | Expr::Unwrap(inner) => {
                self.expression(inner);
            }
            Expr::FnCall { callee, args, .. } => {
                self.seek(|token| matches!(token, Token::Ident(name) if name == callee));
                start = self.last_start();
                let mut arguments = Vec::with_capacity(args.len());
                for arg in args {
                    arguments.push(self.expression(arg));
                }
                self.calls.push(CallSite {
                    callee: callee.clone(),
                    arguments,
                });
            }
            Expr::MethodCall {
                object,
                method,
                args,
            }
            | Expr::OptionalMethodCall {
                object,
                method,
                args,
            } => {
                start = self.expression(object).start;
                self.seek(|token| matches!(token, Token::Ident(name) if name == method));
                for arg in args {
                    self.expression(arg);
                }
            }
            Expr::ArrowFn { params, body, .. } => {
                for param in params {
                    self.param(param);
                }
                for statement in body {
                    self.statement(statement);
                }
            }
            Expr::If {
                cond,
                then_block,
                else_block,
            } => {
                self.seek(|token| matches!(token, Token::If));
                self.expression(cond);
                for statement in then_block {
                    self.statement(statement);
                }
                if let Some(block) = else_block {
                    for statement in block {
                        self.statement(statement);
                    }
                }
            }
        }
        let range = start..self.last_end();
        self.record(AstNodeKind::Expression, range.clone());
        range
    }

    fn seek(&mut self, predicate: impl Fn(&Token) -> bool) {
        while let Some(token) = self.tokens.get(self.cursor) {
            self.cursor += 1;
            if predicate(&token.token) {
                break;
            }
        }
    }

    fn synthetic_expression(&mut self, expr: &Expr, range: &Range<usize>) {
        match expr {
            Expr::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.synthetic_expression(value, range);
                }
            }
            Expr::ArrayLit(values) => {
                for value in values {
                    self.synthetic_expression(value, range);
                }
            }
            Expr::FieldAccess { object, .. } => self.synthetic_expression(object, range),
            Expr::IndexAccess { object, index } => {
                self.synthetic_expression(object, range);
                self.synthetic_expression(index, range);
            }
            Expr::BinOp { left, right, .. } => {
                self.synthetic_expression(left, range);
                self.synthetic_expression(right, range);
            }
            Expr::Not(inner) | Expr::Unwrap(inner) => self.synthetic_expression(inner, range),
            Expr::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr) = part {
                        self.synthetic_expression(expr, range);
                    }
                }
            }
            Expr::MethodCall { object, args, .. }
            | Expr::OptionalMethodCall { object, args, .. } => {
                self.synthetic_expression(object, range);
                for arg in args {
                    self.synthetic_expression(arg, range);
                }
            }
            Expr::FnCall { args, .. } => {
                for arg in args {
                    self.synthetic_expression(arg, range);
                }
            }
            Expr::If {
                cond,
                then_block,
                else_block,
            } => {
                self.synthetic_expression(cond, range);
                for statement in then_block {
                    self.synthetic_statement(statement, range);
                }
                if let Some(block) = else_block {
                    for statement in block {
                        self.synthetic_statement(statement, range);
                    }
                }
            }
            Expr::ArrowFn { body, .. } => {
                for statement in body {
                    self.synthetic_statement(statement, range);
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
        self.record(AstNodeKind::Expression, range.clone());
    }

    fn synthetic_statement(&mut self, statement: &Stmt, range: &Range<usize>) {
        match statement {
            Stmt::VarDecl { value, .. }
            | Stmt::Assign { value, .. }
            | Stmt::Return(Some(value))
            | Stmt::Expr(value) => self.synthetic_expression(value, range),
            Stmt::IndexAssign { index, value, .. } => {
                self.synthetic_expression(index, range);
                self.synthetic_expression(value, range);
            }
            Stmt::Return(None) => {}
            Stmt::While { cond, body } => {
                self.synthetic_expression(cond, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                self.synthetic_statement(init, range);
                self.synthetic_expression(cond, range);
                self.synthetic_statement(update, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
        }
        self.record(AstNodeKind::Statement, range.clone());
    }

    fn current_start(&self) -> usize {
        self.tokens
            .get(self.cursor)
            .map(|token| token.range.start)
            .unwrap_or(self.source_len)
    }

    fn last_end(&self) -> usize {
        self.cursor
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map(|token| token.range.end)
            .unwrap_or(0)
    }

    fn last_start(&self) -> usize {
        self.cursor
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map(|token| token.range.start)
            .unwrap_or(0)
    }

    fn record(&mut self, kind: AstNodeKind, range: Range<usize>) {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.push(NodeSpan { id, kind, range });
    }
}

fn push_checker_diagnostic(
    diagnostics: &mut Vec<AnalysisDiagnostic>,
    symbols: &[Symbol],
    references: &[Reference],
    severity: DiagnosticSeverity,
    code: &str,
    message: String,
) {
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message == message)
    {
        return;
    }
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
        code: code.to_string(),
        range: quoted,
        severity,
        message,
    });
}

fn find_subject_range(
    subject: &str,
    symbols: &[Symbol],
    references: &[Reference],
) -> Option<Range<usize>> {
    references
        .iter()
        .find(|reference| reference.name == subject)
        .map(|reference| reference.range.clone())
        .or_else(|| {
            symbols
                .iter()
                .find(|symbol| symbol.name == subject)
                .map(|symbol| symbol.declaration.clone())
        })
}

fn fallback_diagnostic_range(message: &str, tokens: &[SpannedToken]) -> Range<usize> {
    let keyword = if message.contains("return") {
        Some(Token::Return)
    } else if message.contains("condition") {
        tokens
            .iter()
            .find(|token| matches!(token.token, Token::If | Token::While | Token::For))
            .map(|token| token.token.clone())
    } else {
        None
    };
    keyword
        .and_then(|keyword| {
            tokens
                .iter()
                .find(|token| token.token == keyword)
                .map(|token| token.range.clone())
        })
        .unwrap_or(0..0)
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
                ty: "unknown".to_string(),
                semantic_type: None,
                parameters: Vec::new(),
                kind: SymbolKind::Import,
                declaration: tokens[index].range.clone(),
                scope: 0..usize::MAX,
                exported: false,
                import_source: Some(import.source.clone()),
                imported_name: Some(specifier.imported.clone()),
            });
        }
        token_index = token_index.saturating_add(1);
    }
}

fn assign_symbol_scopes(symbols: &mut [Symbol], tokens: &[SpannedToken], source_len: usize) {
    let mut stack = Vec::new();
    let mut scopes = Vec::new();
    for token in tokens {
        match token.token {
            Token::LBrace => stack.push(token.range.start),
            Token::RBrace => {
                if let Some(start) = stack.pop() {
                    scopes.push(start..token.range.end);
                }
            }
            _ => {}
        }
    }
    scopes.sort_by_key(|scope| (scope.start, scope.end));

    for symbol in symbols {
        symbol.scope = match symbol.kind {
            SymbolKind::Import | SymbolKind::Function => 0..source_len,
            SymbolKind::Parameter => scopes
                .iter()
                .filter(|scope| scope.start > symbol.declaration.end)
                .min_by_key(|scope| scope.start)
                .cloned()
                .unwrap_or(0..source_len),
            SymbolKind::Variable => scopes
                .iter()
                .filter(|scope| {
                    scope.start <= symbol.declaration.start && symbol.declaration.end <= scope.end
                })
                .min_by_key(|scope| scope.end - scope.start)
                .cloned()
                .unwrap_or(0..source_len),
        };
    }
}

fn collect_program_prototypes(
    program: &Program,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
) {
    for item in &program.items {
        match item {
            Item::InterfaceDecl { .. } => {}
            Item::FnDecl {
                name,
                params,
                ret_type,
                body,
                ..
            } => {
                let ty = Type::Function {
                    params: params.iter().map(|param| param.ty.clone()).collect(),
                    ret: Box::new(ret_type.clone()),
                };
                let display_ty = format!(
                    "({}) => {ret_type}",
                    params
                        .iter()
                        .map(|param| format!("{}: {}", param.name, param.ty))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                prototypes
                    .entry(name.clone())
                    .or_default()
                    .push_back(SymbolPrototype {
                        ty,
                        display_ty: Some(display_ty),
                        parameters: params.clone(),
                        kind: SymbolKind::Function,
                    });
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
            param.ty.clone(),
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
            push_prototype(prototypes, name, ty.clone(), SymbolKind::Variable);
            collect_expr(value, prototypes);
        }
        Stmt::Assign { value, .. } | Stmt::Return(Some(value)) | Stmt::Expr(value) => {
            collect_expr(value, prototypes)
        }
        Stmt::IndexAssign { index, value, .. } => {
            collect_expr(index, prototypes);
            collect_expr(value, prototypes);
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
        Expr::ObjectLit(fields) => {
            for (_, value) in fields {
                collect_expr(value, prototypes);
            }
        }
        Expr::ArrayLit(values) => {
            for value in values {
                collect_expr(value, prototypes);
            }
        }
        Expr::FieldAccess { object, .. } => collect_expr(object, prototypes),
        Expr::IndexAccess { object, index } => {
            collect_expr(object, prototypes);
            collect_expr(index, prototypes);
        }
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
    ty: Type,
    kind: SymbolKind,
) {
    prototypes
        .entry(name.to_string())
        .or_default()
        .push_back(SymbolPrototype {
            ty,
            display_ty: None,
            parameters: Vec::new(),
            kind,
        });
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

    #[test]
    fn preserves_function_parameter_names_in_symbol_details() {
        let analysis = analyze("export const sum = (left: i32, right: i32): i32 => left + right;");
        let symbol = analysis.symbol_named("sum").unwrap();

        assert_eq!(symbol.ty, "(left: i32, right: i32) => i32");
        assert!(matches!(symbol.semantic_type, Some(Type::Function { .. })));
    }

    #[test]
    fn exposes_function_call_argument_ranges() {
        let source = "const sum = (left: i32, right: i32): i32 => left + right; sum(20, 22);";
        let analysis = analyze(source);
        let call = analysis.call_sites.first().unwrap();

        assert_eq!(call.callee, "sum");
        assert_eq!(&source[call.arguments[0].clone()], "20");
        assert_eq!(&source[call.arguments[1].clone()], "22");
    }

    #[test]
    fn assigns_source_ranges_to_all_semantic_nodes() {
        let source = "const add = (left: i32, right: i32): i32 => left + right;";
        let analysis = analyze(source);
        assert!(analysis
            .node_spans
            .iter()
            .any(|node| node.kind == AstNodeKind::Program && node.range == (0..source.len())));
        assert!(
            analysis
                .node_spans
                .iter()
                .filter(|node| node.kind == AstNodeKind::Parameter)
                .count()
                >= 2
        );
        assert!(analysis
            .node_spans
            .iter()
            .all(|node| node.range.start <= node.range.end && node.range.end <= source.len()));
    }

    #[test]
    fn positions_parser_diagnostics_at_the_offending_token() {
        let source = "const value: i32 = ;";
        let analysis = analyze(source);
        let diagnostic = analysis.diagnostics.first().unwrap();
        assert_eq!(diagnostic.code, "E0002");
        assert!(diagnostic.range.start > 0);
    }

    #[test]
    fn positions_type_errors_at_the_declaration() {
        let source = "const age: i32 = \"twenty\";";
        let analysis = analyze(source);
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "E0308")
            .unwrap();
        assert_eq!(&source[diagnostic.range.clone()], "age");
    }

    #[test]
    fn positions_mutating_array_method_errors_at_the_receiver() {
        let source = r#"const words: string[] = ["rsts"]; words.push("test");"#;
        let analysis = analyze(source);
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "E0384")
            .unwrap();
        assert_eq!(&source[diagnostic.range.clone()], "words");
        assert!(diagnostic.range.start > source.find(';').unwrap());
    }

    #[test]
    fn resolves_shadowed_names_to_their_lexical_scope() {
        let source = r#"
            const main = (): void => {
                const value: i32 = 1;
                if (true) {
                    const value: i32 = 2;
                    console.log(value);
                }
                console.log(value);
            };
        "#;
        let analysis = analyze(source);
        let declarations = analysis
            .symbols
            .iter()
            .filter(|symbol| symbol.name == "value")
            .collect::<Vec<_>>();
        let references = analysis
            .references
            .iter()
            .filter(|reference| reference.name == "value")
            .collect::<Vec<_>>();
        assert_eq!(declarations.len(), 2);
        assert_eq!(references.len(), 2);
        assert_eq!(
            references[0].definition,
            Some(declarations[1].declaration.clone())
        );
        assert_eq!(
            references[1].definition,
            Some(declarations[0].declaration.clone())
        );
    }

    #[test]
    fn checks_calls_using_resolved_import_types() {
        let source = r#"
            import { add } from "./math";
            add("wrong", 2);
        "#;
        let imports = HashMap::from([(
            "add".to_string(),
            Type::Function {
                params: vec![Type::I32, Type::I32],
                ret: Box::new(Type::I32),
            },
        )]);
        let analysis = analyze_with_imports(source, &imports);
        assert!(analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0308"));
    }

    #[test]
    fn exposes_inferred_expression_types_by_source_range() {
        let source = "const result: i32 = 20 + 22;";
        let analysis = analyze(source);
        let operator = source.find('+').unwrap();
        assert_eq!(analysis.type_at(operator).unwrap().ty, "i32");
        assert_eq!(
            analysis.expression_types.len(),
            analysis
                .node_spans
                .iter()
                .filter(|node| node.kind == AstNodeKind::Expression)
                .count()
        );
    }

    #[test]
    fn keeps_template_interpolation_types_aligned_with_spans() {
        let source = "const message: string = `sum: ${1 + 2}`;";
        let analysis = analyze(source);
        assert_eq!(
            analysis.expression_types.len(),
            analysis
                .node_spans
                .iter()
                .filter(|node| node.kind == AstNodeKind::Expression)
                .count()
        );
        assert_eq!(
            analysis.type_at(source.find('`').unwrap()).unwrap().ty,
            "string"
        );
    }
}
