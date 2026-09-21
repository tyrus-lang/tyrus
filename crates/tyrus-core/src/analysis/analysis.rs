use crate::ast::ExprKind;
use crate::ast::{
    contains_outer_topic, resolve_enum, BehaviorInterfaceInfo, Expr, Field, Item, Param,
    ParamPattern, Program, Stmt, TemplatePart, Type,
};
use crate::ast::{DeferKind, StmtKind};
use crate::borrow_checker::BorrowChecker;
use crate::doc_comments::{doc_comment_before_decl, extract_doc_comments, DocComment};
use crate::lexer::Token;
use crate::parser::Parser;
use crate::span::Span;
use crate::type_checker::{CheckSeverity, TypeChecker};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};

#[path = "diagnostics/diagnostics.rs"]
mod diagnostics;
pub use diagnostics::render_diagnostic;
pub(crate) use diagnostics::*;
#[path = "symbols/symbols.rs"]
mod symbols;
pub(crate) use symbols::*;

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
    pub related: Vec<AnalysisRelatedInformation>,
    pub help: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AnalysisRelatedInformation {
    pub range: Range<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Variable,
    Parameter,
    Import,
    Interface,
    TypeAlias,
    Property,
    Enum,
    EnumMember,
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
    pub documentation: Option<DocComment>,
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
    Binding,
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
    pub arg_offset: usize,
    pub piped_value: Option<Range<usize>>,
    pub range: Range<usize>,
    pub receiver: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DocumentAnalysis {
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,
    pub diagnostics: Vec<AnalysisDiagnostic>,
    pub node_spans: Vec<NodeSpan>,
    pub expression_types: Vec<ExpressionTypeInfo>,
    pub call_sites: Vec<CallSite>,
    pub comptime_facts: crate::comptime::ComptimeFacts,
    pub ctfe: crate::ctfe::CtfeResult,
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

    pub fn parameter_refs(&self, source: &str) -> Vec<Range<usize>> {
        let mut refs = Vec::new();
        let params: Vec<&Symbol> = self
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Parameter)
            .collect();
        if params.is_empty() {
            return refs;
        }
        for span in &self.node_spans {
            if span.kind != AstNodeKind::Expression {
                continue;
            }
            let text = match source.get(span.range.clone()) {
                Some(t) => t,
                None => continue,
            };
            if text.is_empty() {
                continue;
            }
            let mut chars = text.chars();
            let first = chars.next().unwrap();
            if !first.is_alphabetic() && first != '_' {
                continue;
            }
            if !chars.all(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            for param in &params {
                if param.name == text
                    && param.scope.contains(&span.range.start)
                    && span.range != param.declaration
                {
                    refs.push(span.range.clone());
                    break;
                }
            }
        }
        refs
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SpannedToken {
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

#[derive(Default, Clone, Copy)]
pub struct AnalyzeContext<'a> {
    pub import_types: Option<&'a HashMap<String, Type>>,
    pub import_targets: Option<&'a HashMap<String, String>>,
    pub entry_point: bool,
    pub import_interfaces: Option<&'a HashMap<String, Vec<Field>>>,
    pub import_behaviors: Option<&'a HashMap<String, BehaviorInterfaceInfo>>,
    pub import_type_aliases: Option<&'a HashMap<String, Type>>,
    pub import_enums: Option<&'a HashMap<String, crate::ast::ResolvedEnum>>,
    pub import_throws: Option<&'a HashMap<String, Vec<Type>>>,
    pub reachable_interfaces: Option<&'a HashMap<String, Vec<Field>>>,
    pub env_schema: Option<&'a crate::env::EnvSchema>,
}

pub fn collect_reachable_interfaces(
    roots: &[Vec<Field>],
    lookup: &dyn Fn(&str) -> Option<Vec<Field>>,
    reachable: &mut HashMap<String, Vec<Field>>,
) {
    let mut pending = roots
        .iter()
        .flatten()
        .map(|field| field.ty.clone())
        .collect::<Vec<_>>();
    while let Some(ty) = pending.pop() {
        let mut names = Vec::new();
        named_types_in(&ty, &mut names);
        for name in names {
            if reachable.contains_key(&name) {
                continue;
            }
            if let Some(fields) = lookup(&name) {
                pending.extend(fields.iter().map(|field| field.ty.clone()));
                reachable.insert(name, fields);
            }
        }
    }
}

fn named_types_in(ty: &Type, names: &mut Vec<String>) {
    match ty {
        Type::Named(name) => names.push(name.clone()),
        Type::Apply { name, args } => {
            names.push(name.clone());
            for arg in args {
                named_types_in(arg, names);
            }
        }
        Type::Array(inner)
        | Type::Optional(inner)
        | Type::Readonly(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::KeyOf(inner) => named_types_in(inner, names),
        Type::Result { success, error } => {
            named_types_in(success, names);
            named_types_in(error, names);
        }
        Type::Tuple(items) | Type::Union(items) => {
            for item in items {
                named_types_in(item, names);
            }
        }
        Type::Object(fields) => {
            for field in fields {
                named_types_in(&field.ty, names);
            }
        }
        _ => {}
    }
}

pub fn analyze(source: &str) -> DocumentAnalysis {
    analyze_with_context(source, AnalyzeContext::default())
}

pub fn analyze_with_imports(
    source: &str,
    import_types: &HashMap<String, Type>,
    import_interfaces: &HashMap<String, Vec<Field>>,
    import_type_aliases: &HashMap<String, Type>,
) -> DocumentAnalysis {
    analyze_with_context(
        source,
        AnalyzeContext {
            import_types: Some(import_types),
            import_targets: None,
            entry_point: false,
            import_interfaces: Some(import_interfaces),
            import_behaviors: None,
            import_type_aliases: Some(import_type_aliases),
            import_enums: None,
            import_throws: None,
            reachable_interfaces: None,
            env_schema: None,
        },
    )
}

pub fn analyze_with_context(source: &str, context: AnalyzeContext) -> DocumentAnalysis {
    let empty_types = HashMap::new();
    let empty_interfaces = HashMap::new();
    let empty_aliases = HashMap::new();
    let empty_enums = HashMap::new();
    let empty_throws = HashMap::new();
    let import_types = context.import_types.unwrap_or(&empty_types);
    let import_interfaces = context.import_interfaces.unwrap_or(&empty_interfaces);
    let empty_behaviors = HashMap::new();
    let import_behaviors = context.import_behaviors.unwrap_or(&empty_behaviors);
    let import_type_aliases = context.import_type_aliases.unwrap_or(&empty_aliases);
    let import_enums = context.import_enums.unwrap_or(&empty_enums);
    let import_throws = context.import_throws.unwrap_or(&empty_throws);
    let empty_reachable = HashMap::new();
    let reachable_interfaces = context.reachable_interfaces.unwrap_or(&empty_reachable);
    let mut diagnostics = Vec::new();
    let tokens = match crate::lexer::lex_spanned(source) {
        Ok(tokens) => tokens
            .into_iter()
            .map(|(token, range)| SpannedToken { token, range })
            .collect::<Vec<_>>(),
        Err(error) => {
            diagnostics.push(AnalysisDiagnostic {
                code: "E0001".to_string(),
                range: error.range,
                severity: DiagnosticSeverity::Error,
                message: "invalid token".to_string(),
                related: Vec::new(),
                help: Vec::new(),
            });
            Vec::new()
        }
    };

    let parser_tokens = tokens.iter().map(|token| token.token.clone()).collect();
    let parser_ranges = tokens.iter().map(|token| token.range.clone()).collect();
    let mut parser = Parser::new_with_ranges(parser_tokens, parser_ranges);
    let mut program = match parser.parse_program() {
        Ok(program) => program,
        Err(error) => {
            let range = error.span.clone().unwrap_or_else(|| {
                tokens
                    .get(parser.position())
                    .map(|token| token.range.clone())
                    .unwrap_or(0..source.len().min(1))
            });
            diagnostics.push(AnalysisDiagnostic {
                code: error.code.unwrap_or("E0002").to_string(),
                range,
                severity: DiagnosticSeverity::Error,
                message: error.message,
                related: Vec::new(),
                help: error.help,
            });
            return DocumentAnalysis {
                diagnostics,
                ..DocumentAnalysis::default()
            };
        }
    };

    crate::module_loader::desugar_namespace_imports(&mut program);
    let resolve_diagnostics =
        crate::type_resolve::normalize_program_with_imports(&mut program, import_type_aliases);

    let mut prototypes: HashMap<String, VecDeque<SymbolPrototype>> = HashMap::new();
    let (node_spans, call_sites) = NodeSpanCollector::new(&tokens, source.len()).collect(&program);
    let interface_fields = collect_interface_fields(&program);
    collect_program_prototypes(&program, &mut prototypes, &interface_fields);
    let exported = program
        .exports
        .iter()
        .filter_map(|export| match export {
            crate::ast::ExportDecl::Named { local, .. } => Some(local.clone()),
            crate::ast::ExportDecl::Re { .. } | crate::ast::ExportDecl::All { .. } => None,
        })
        .collect::<HashSet<_>>();
    let doc_comments = extract_doc_comments(source);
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
    collect_type_declaration_symbols(
        &program,
        &tokens,
        source,
        &doc_comments,
        &exported,
        &mut symbols,
        &mut declaration_tokens,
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
        let variable_declaration = index > 0
            && matches!(tokens[index - 1].token, Token::Const | Token::Let)
            || node_spans.iter().any(|node| {
                node.kind == AstNodeKind::Binding
                    && node.range.start <= token.range.start
                    && token.range.end <= node.range.end
            });
        let parameter_declaration = node_spans.iter().any(|node| {
            node.kind == AstNodeKind::Parameter
                && node.range.start <= token.range.start
                && token.range.end <= node.range.end
        });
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
            documentation: None,
        });
    }

    attach_documentation(source, &doc_comments, &mut symbols);

    let mut references = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if let Token::TemplateLit(content) = &token.token {
            collect_template_references(content, token.range.start + 1, &mut references);
        }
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

    let mut checker = TypeChecker::new();
    if let Some(schema) = context.env_schema {
        checker.set_env_schema(schema.object_type());
    }
    if let Some(targets) = context.import_targets {
        checker.set_import_targets(targets.clone());
    }
    checker.set_entry_point(context.entry_point);
    let mut check_result = checker.analyze_program_with_imports(
        &program,
        crate::type_checker::ImportedProgramSymbols {
            types: import_types,
            interfaces: import_interfaces,
            behaviors: import_behaviors,
            type_aliases: import_type_aliases,
            enums: import_enums,
            throws: import_throws,
            reachable_interfaces,
        },
    );
    for binding in &check_result.onfail_bindings {
        let range = binding.span.to_range();
        symbols.push(Symbol {
            name: binding.name.clone(),
            ty: binding.ty.to_string(),
            semantic_type: Some(binding.ty.clone()),
            parameters: Vec::new(),
            kind: SymbolKind::Variable,
            declaration: range.clone(),
            scope: range,
            exported: false,
            import_source: None,
            imported_name: None,
            documentation: None,
        });
    }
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
    for symbol in symbols
        .iter_mut()
        .filter(|symbol| matches!(symbol.kind, SymbolKind::Function | SymbolKind::Variable))
    {
        if let Some(ty) = check_result.resolved_symbols.get(&symbol.name) {
            symbol.ty = display_symbol_type(symbol, ty);
            symbol.semantic_type = Some(ty.clone());
        }
    }
    for diagnostic in resolve_diagnostics {
        check_result
            .diagnostics
            .push(crate::type_checker::CheckDiagnostic {
                code: diagnostic.code,
                severity: crate::type_checker::CheckSeverity::Error,
                message: diagnostic.message,
                subject: diagnostic.subject,
                help: Vec::new(),
                prefer_declaration: false,
                span: None,
            });
    }
    let contextual_parameters = &check_result.contextual_parameters;
    for symbol in symbols.iter_mut().filter(|symbol| {
        matches!(symbol.kind, SymbolKind::Parameter | SymbolKind::Variable)
            && matches!(symbol.semantic_type, Some(Type::Infer))
    }) {
        if let Some(inferred) = contextual_parameters
            .iter()
            .find(|parameter| parameter.name == symbol.name)
        {
            symbol.ty = inferred.ty.to_string();
            symbol.semantic_type = Some(inferred.ty.clone());
        }
    }
    let expression_types = node_spans
        .iter()
        .filter(|node| node.kind == AstNodeKind::Expression)
        .zip(check_result.expressions.iter())
        .map(|(node, inferred)| ExpressionTypeInfo {
            range: node.range.clone(),
            ty: inferred.ty.clone(),
        })
        .collect::<Vec<_>>();
    let mut oob_sites_used: Vec<Range<usize>> = Vec::new();
    let mut validator_sites_used: Vec<Range<usize>> = Vec::new();
    let mut process_env_sites_used: Vec<Range<usize>> = Vec::new();
    let mut style_text_sites_used: Vec<Range<usize>> = Vec::new();
    let mut figlet_sites_used: Vec<Range<usize>> = Vec::new();
    let mut async_return_sites_used: Vec<Range<usize>> = Vec::new();
    let mut await_sites_used: Vec<Range<usize>> = Vec::new();
    let mut break_sites_used: Vec<Range<usize>> = Vec::new();
    let mut continue_sites_used: Vec<Range<usize>> = Vec::new();
    for diagnostic in check_result.diagnostics {
        let node = diagnostic.span.map(Span::to_range);
        let mut range = diagnostic
            .subject
            .as_deref()
            .and_then(|subject| {
                find_subject_range(
                    subject,
                    &symbols,
                    &references,
                    diagnostic.prefer_declaration,
                )
            })
            .or_else(|| node.clone())
            .unwrap_or_else(|| fallback_diagnostic_range(&diagnostic.message, &tokens));
        let mut message = diagnostic.message;
        let mut related = Vec::new();
        let mut help = diagnostic.help.clone();
        if matches!(
            diagnostic.code,
            "E3160" | "E3161" | "E3162" | "E3163" | "E3164"
        ) {
            if let Some(precise) = locate_validator(
                diagnostic.subject.as_deref(),
                &tokens,
                &mut validator_sites_used,
            ) {
                range = precise;
            }
        }
        if diagnostic.code == "E0606" {
            if let Some(precise) = locate_index_access(
                diagnostic.subject.as_deref(),
                &message,
                &tokens,
                &mut oob_sites_used,
            ) {
                range = precise;
            }
        }
        if diagnostic.code == "E0268" || diagnostic.code == "E0269" {
            let (token, sites) = match diagnostic.subject.as_deref() {
                Some("continue") => (Token::Continue, &mut continue_sites_used),
                _ => (Token::Break, &mut break_sites_used),
            };
            if let Some(precise) = locate_token(token, &tokens, sites) {
                range = precise;
            }
            if diagnostic.code == "E0269" {
                help.push(
                    "`match` arms do not fall through, so `break` here is not needed; move it outside the `match` to exit the enclosing control structure"
                        .to_string(),
                );
            } else {
                let keyword = diagnostic.subject.as_deref().unwrap_or("break");
                let target = if keyword == "break" {
                    "a loop or switch"
                } else {
                    "a loop"
                };
                help.push(format!("`{keyword}` can only be used inside {target}"));
            }
        }
        if diagnostic.code == "E0716" {
            if let Some(precise) = locate_force_unwrap(diagnostic.subject.as_deref(), &tokens) {
                range = precise;
            }
            if let Some(name) = diagnostic.subject.as_deref() {
                help.push(format!(
                    "check `{name}` before use: `if ({name}) {{ ... }}`"
                ));
            } else {
                help.push("check the optional value with `if (value)` before using it".to_string());
            }
        }
        if diagnostic.code == "E0308" {
            if let Some(enriched) = enrich_callback_parameter_type_mismatch(
                &message,
                diagnostic.subject.as_deref(),
                &tokens,
            ) {
                range = enriched.range;
                message = enriched.message;
                related = enriched.related;
                help = enriched.help;
            }
            if let Some(enriched) =
                enrich_reference_type_mismatch(&message, &tokens, &symbols, &references)
            {
                range = enriched.range;
                message = enriched.message;
                related = enriched.related;
                help = enriched.help;
            }
        }
        if diagnostic.code == "E0309" {
            if let Some(precise) = locate_unsupported_regex_flag(&message, source, &tokens) {
                range = precise;
            }
        }
        if diagnostic.code == "E0428" {
            if let Some(subject) = &diagnostic.subject {
                if let Some(enriched) = enrich_duplicate_declaration(subject, &range, &symbols) {
                    related = enriched.related;
                }
            }
        }
        if diagnostic.code == "E0034" {
            if let Some(owners) = message.split_once(" through ").map(|(_, owners)| owners) {
                for symbol in symbols.iter().filter(|symbol| {
                    symbol.kind == SymbolKind::Interface
                        && owners.contains(&format!("`{}`", symbol.name))
                }) {
                    related.push(AnalysisRelatedInformation {
                        range: symbol.declaration.clone(),
                        message: format!(
                            "behavior interface `{}` contributes this method",
                            symbol.name
                        ),
                    });
                }
            }
        }
        if diagnostic.code == "E0795" {
            if let Some(keyword) = locate_typeof_compared_with(&tokens, &range) {
                related.push(AnalysisRelatedInformation {
                    range: keyword,
                    message: "the `typeof` result is compared with this category".to_string(),
                });
            }
        }
        if diagnostic.code == "E3003" {
            if let Some(precise) =
                locate_async_return_annotation(&tokens, &mut async_return_sites_used)
            {
                range = precise;
            }
        }
        if diagnostic.code == "E3296" {
            if let Some(annotation) = locate_async_return_annotation_before(&tokens, range.start) {
                related.push(AnalysisRelatedInformation {
                    range: annotation,
                    message: "async return payload type is declared here".to_string(),
                });
            }
        }
        if diagnostic.code == "E3004" {
            if let Some(annotation) =
                locate_async_return_annotation(&tokens, &mut async_return_sites_used)
            {
                if let Some(fallthrough) = locate_async_fallthrough(&tokens, &annotation) {
                    related.push(AnalysisRelatedInformation {
                        range: fallthrough,
                        message: "control can reach the end of this async function".to_string(),
                    });
                }
                range = annotation;
            }
        }
        if diagnostic.code == "E3000" {
            if let Some(precise) = locate_token(Token::Await, &tokens, &mut await_sites_used) {
                range = precise;
            }
        }
        if diagnostic.code == "E3001" {
            if let Some(await_range) = locate_token(Token::Await, &tokens, &mut await_sites_used) {
                if range != await_range {
                    related.push(AnalysisRelatedInformation {
                        range: range.clone(),
                        message: "awaited expression is not a `Promise<T>`".to_string(),
                    });
                }
                range = await_range;
            }
        }
        if diagnostic.code == "E0D01" {
            if let Some(annotation) = locate_return_annotation_before(&tokens, range.start) {
                related.push(AnalysisRelatedInformation {
                    range: annotation,
                    message: "the enclosing return type is declared here".to_string(),
                });
            }
        }
        if matches!(
            diagnostic.code,
            "E0D02" | "E0D03" | "E0D04" | "E0D05" | "E0D06" | "E0D08"
        ) {
            if let Some(finalizer) = locate_finalizer_keyword_before(&tokens, range.start) {
                related.push(AnalysisRelatedInformation {
                    range: finalizer,
                    message: "this finalizer is registered here".to_string(),
                });
            }
            match diagnostic.code {
                "E0D02" => help.push(
                    "finish the cleanup body without `return`; the enclosing structured exit resumes after cleanup"
                        .to_string(),
                ),
                "E0D03" => help.push(
                    "finish the cleanup body without `break`; the enclosing structured exit resumes after cleanup"
                        .to_string(),
                ),
                "E0D04" => help.push(
                    "finish the cleanup body without `continue`; the enclosing structured exit resumes after cleanup"
                        .to_string(),
                ),
                "E0D06" => help.push(
                    "handle the cleanup failure inside the finalizer; `?` cannot replace the exit already in progress"
                        .to_string(),
                ),
                "E0D08" => help.push(
                    "handle the cleanup failure before the finalizer completes".to_string(),
                ),
                _ => {}
            }
        }
        if diagnostic.code == "E3002" {
            if let Some(await_range) =
                locate_token_after(Token::Await, &tokens, range.start.saturating_sub(1))
            {
                range = await_range;
            }
            if let Some(annotation) = locate_async_return_annotation_before(&tokens, range.start) {
                related.push(AnalysisRelatedInformation {
                    range: annotation,
                    message: "this async function is lowered as a resumable state machine"
                        .to_string(),
                });
            }
            if help.is_empty() {
                help.push(
                    "move the suspension to a standalone statement, for example `const value = await promise;`"
                        .to_string(),
                );
            }
        }
        if diagnostic.code == "E3010" {
            if let Some(await_range) =
                locate_token_after(Token::Await, &tokens, range.start.saturating_sub(1))
            {
                range = await_range;
            }
            if let Some(guard) = locate_loop_guard_before_await(&tokens, range.start) {
                related.push(AnalysisRelatedInformation {
                    range: guard,
                    message: "this guard is evaluated first and can skip the suspension"
                        .to_string(),
                });
            }
            help.push(
                "keep the guard in the condition and bind the awaited value in the body, for example `while (guard) { const value = await next(); if (value >= limit) { break; } }`; swapping the operands is not equivalent, because the `await` would then run even when the guard is false"
                    .to_string(),
            );
        }
        if diagnostic.code == "E3085" {
            if let (Some(name), Some(node)) = (diagnostic.subject.as_deref(), node.as_ref()) {
                if let Some(reference) = references.iter().find(|reference| {
                    reference.name == name
                        && reference.range.start >= node.start
                        && reference.range.end <= node.end
                }) {
                    range = reference.range.clone();
                    if let Some(declaration) = reference.definition.clone().or_else(|| {
                        symbols
                            .iter()
                            .find(|symbol| symbol.name == name)
                            .map(|symbol| symbol.declaration.clone())
                    }) {
                        related.push(AnalysisRelatedInformation {
                            range: declaration,
                            message: format!("captured value `{name}` is declared here"),
                        });
                    }
                }
                help.push(format!(
                    "pass `{name}` as an explicit parameter to the async closure until captured environment frames are supported"
                ));
            }
        }
        if diagnostic.code == "E3086" {
            help.push(
                "use Copy or string array elements, or an object whose stored fields are Copy, string, or string arrays; other owned parameter patterns require deep frame cleanup"
                    .to_string(),
            );
        }
        if diagnostic.code == "E3087" {
            help.push(
                "pass a Copy value or a native `Promise<T>` handle until deep async frame cleanup supports this type"
                    .to_string(),
            );
        }
        if diagnostic.code == "E3088" {
            if let Some(name) = diagnostic.subject.as_deref() {
                let declaration = symbols
                    .iter()
                    .find(|symbol| {
                        symbol.name == name
                            && node.as_ref().is_none_or(|node| {
                                symbol.declaration.start >= node.start
                                    && symbol.declaration.end <= node.end
                            })
                    })
                    .map(|symbol| symbol.declaration.clone());
                if let Some(declaration) = declaration {
                    range = declaration;
                }
                if let Some(await_range) = locate_token_after(Token::Await, &tokens, range.end) {
                    related.push(AnalysisRelatedInformation {
                        range: await_range,
                        message: format!(
                            "local `{name}` must be stored before this suspension point"
                        ),
                    });
                }
                if message.contains("async object local") {
                    help.push(format!(
                        "initialize `{name}` as a `const` object literal whose required fields are Copy values, string literals, or string-literal arrays, or move its declaration after the suspension"
                    ));
                } else if message.contains("[]") {
                    help.push(format!(
                        "initialize `{name}` as an array literal with Copy elements or string literals, use a fresh Copy-element array method result or `string.split`, keep mutable Copy-array assignments on fresh owned forms and mutable string-array assignments on string literals or `string.split`, or move its declaration after the suspension"
                    ));
                } else if message.contains("`string`") {
                    help.push(format!(
                        "initialize and reassign `{name}` only with string literals or string methods that produce owned storage, move its declaration after the suspension, or use a Copy value"
                    ));
                } else {
                    help.push(format!(
                        "move `{name}` after the suspension or use a value type with ownership-safe async frame cleanup"
                    ));
                }
            }
        }
        if diagnostic.code == "E3007" {
            help.push(
                "return a Copy value, `string`, or an array of Copy elements until this payload has a deep-drop implementation"
                    .to_string(),
            );
        }
        if diagnostic.code == "E3082" {
            if let Some(await_range) = locate_token_after(Token::Await, &tokens, range.end) {
                related.push(AnalysisRelatedInformation {
                    range: await_range,
                    message: "borrow is still live at this suspension point".to_string(),
                });
            }
        }
        if matches!(diagnostic.code, "E3270" | "E3272" | "E3271") {
            if let Some(precise) = locate_style_text(
                diagnostic.code,
                diagnostic.subject.as_deref(),
                &tokens,
                &mut style_text_sites_used,
            ) {
                range = precise;
            }
        }
        if matches!(diagnostic.code, "E3277" | "E3274" | "E3276" | "E3275") {
            if let Some(precise) = locate_figlet(
                diagnostic.code,
                diagnostic.subject.as_deref(),
                &tokens,
                &mut figlet_sites_used,
            ) {
                range = precise;
            }
        }
        if matches!(diagnostic.code, "E3141" | "E3140" | "E3145" | "E3144") {
            if let Some(precise) = locate_process_env(
                diagnostic.code,
                diagnostic.subject.as_deref(),
                &tokens,
                &mut process_env_sites_used,
            ) {
                range = precise;
            }
            let env_file = context
                .env_schema
                .map(|schema| schema.file_path.display().to_string());
            match diagnostic.code {
                "E3141" => {
                    if let Some(name) = diagnostic.subject.as_deref() {
                        let env_file = env_file.as_deref().unwrap_or(".env");
                        help.push(format!(
                            "declare `{name}` in `{env_file}` or remove this access"
                        ));
                    }
                }
                "E3140" => {
                    help.push(
                        "add `\"security\": { \"envFile\": \".env\" }` to tyrus.json or run `tyrus --init`"
                            .to_string(),
                    );
                }
                _ => {
                    help.push("access environment variables with `process.env.<NAME>`".to_string());
                }
            }
        }
        if diagnostic.code == "E0308" {
            if let Some((expected, found)) = numeric_mismatch_types(&message) {
                help.push(format!(
                    "`{found}` does not convert to `{expected}` on its own; write the conversion explicitly with `as {expected}`"
                ));
                let value_range = node.as_ref().and_then(|node| {
                    locate_assignment_value_range(diagnostic.subject.as_deref(), node, &tokens)
                });
                if let Some(value_range) = value_range {
                    related.push(AnalysisRelatedInformation {
                        range: value_range,
                        message: format!("value of type `{found}` found here"),
                    });
                }
            }
        }
        if help.is_empty() && !diagnostic.help.is_empty() {
            help.extend(diagnostic.help.iter().cloned());
        }
        if help.is_empty() {
            if let Some(hint) = common_help(diagnostic.code, diagnostic.subject.as_deref()) {
                help.push(hint);
            }
        }
        if let Some(node) = node {
            let refines_the_node = range.start >= node.start && range.end <= node.end;
            if !refines_the_node {
                range = node;
            }
        }
        diagnostics.push(AnalysisDiagnostic {
            code: diagnostic.code.to_string(),
            range,
            severity: match diagnostic.severity {
                CheckSeverity::Error => DiagnosticSeverity::Error,
                CheckSeverity::Warning => DiagnosticSeverity::Warning,
            },
            message,
            related,
            help,
        });
    }

    let comptime_facts = crate::comptime::analyze(&program, source);
    diagnostics.extend(comptime_facts.diagnostics.iter().map(|diagnostic| {
        AnalysisDiagnostic {
            code: diagnostic.code.to_string(),
            range: diagnostic.span.to_range(),
            severity: DiagnosticSeverity::Error,
            message: diagnostic.message.clone(),
            related: diagnostic
                .related
                .iter()
                .map(|related| AnalysisRelatedInformation {
                    range: related.span.to_range(),
                    message: related.message.clone(),
                })
                .collect(),
            help: diagnostic.help.clone(),
        }
    }));

    let ctfe = crate::ctfe::evaluate(&program, &comptime_facts);
    diagnostics.extend(ctfe.diagnostics.iter().map(|diagnostic| {
        AnalysisDiagnostic {
            code: diagnostic.code.to_string(),
            range: diagnostic.span.to_range(),
            severity: DiagnosticSeverity::Error,
            message: diagnostic.message.clone(),
            related: diagnostic
                .related
                .iter()
                .map(|related| AnalysisRelatedInformation {
                    range: related.span.to_range(),
                    message: related.message.clone(),
                })
                .collect(),
            help: diagnostic.help.clone(),
        }
    }));

    let mut projected_program = program.clone();
    crate::ctfe::apply_evaluations(&mut projected_program, &ctfe.evaluations);
    let mut checker = BorrowChecker::new();
    let mut interface_fields = crate::builtin_interfaces::builtin_interfaces();
    interface_fields.extend(
        import_interfaces
            .iter()
            .chain(reachable_interfaces.iter())
            .map(|(name, fields)| (name.clone(), fields.clone())),
    );
    checker.set_interface_fields(interface_fields);
    for message in checker.check_program(&projected_program) {
        push_checker_diagnostic(
            &mut diagnostics,
            &symbols,
            &references,
            &tokens,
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
            &tokens,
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
        comptime_facts,
        ctfe,
    }
}

fn object_key_matches(token: &Token, name: &str) -> bool {
    matches!(token, Token::Ident(field) if field == name)
        || crate::parser::keyword_as_name(token) == Some(name)
}

struct NodeSpanCollector<'a> {
    tokens: &'a [SpannedToken],
    cursor: usize,
    next_id: u32,
    nodes: Vec<NodeSpan>,
    calls: Vec<CallSite>,
    source_len: usize,
    pipe_rhs: bool,
    pending_piped: Option<Range<usize>>,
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
            pipe_rhs: false,
            pending_piped: None,
        }
    }

    fn collect(mut self, program: &Program) -> (Vec<NodeSpan>, Vec<CallSite>) {
        for import in &program.imports {
            let start = self.current_start();
            self.seek(|token| matches!(token, Token::Import));
            for specifier in &import.specifiers {
                let specifier_start = self.current_start();
                let writes_imported_ident = specifier.kind == crate::ast::ImportKind::Named
                    && specifier.imported != crate::ast::DEFAULT_EXPORT;
                if writes_imported_ident {
                    self.seek(
                        |token| matches!(token, Token::Ident(name) if name == &specifier.imported),
                    );
                }
                if !writes_imported_ident || specifier.imported != specifier.local {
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
            Item::InterfaceDecl {
                name,
                fields,
                from_type_alias,
                ..
            } => {
                if *from_type_alias {
                    self.seek(|token| matches!(token, Token::Type));
                } else {
                    self.seek(|token| matches!(token, Token::Interface));
                }
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                for field in fields {
                    self.seek(|token| matches!(token, Token::Ident(value) if value == &field.name));
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
            Item::BehaviorInterfaceDecl { name, .. } => {
                self.seek(|token| matches!(token, Token::Interface));
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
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
            Item::TypeAlias { .. } => {}
            Item::EnumDecl { name, members, .. } => {
                self.seek(|token| matches!(token, Token::Enum));
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                for member in members {
                    self.seek(
                        |token| matches!(token, Token::Ident(value) if value == &member.name),
                    );
                }
                self.seek(|token| matches!(token, Token::RBrace));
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
        match &param.pattern {
            ParamPattern::Name(name) => {
                self.seek(|token| matches!(token, Token::Ident(n) if n == name));
            }
            ParamPattern::Array(names) => {
                self.seek(|token| matches!(token, Token::LBracket));
                for name in names {
                    self.seek(|token| matches!(token, Token::Ident(n) if n == name));
                }
                self.seek(|token| matches!(token, Token::RBracket));
            }
            ParamPattern::Object(names) => {
                self.seek(|token| matches!(token, Token::LBrace));
                for name in names {
                    self.seek(|token| matches!(token, Token::Ident(n) if n == name));
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
        }
        let range = start..self.last_end();
        self.record(AstNodeKind::Parameter, range.clone());
        range
    }

    fn statement(&mut self, statement: &Stmt) -> Range<usize> {
        let start = self.current_start();
        match statement.kind() {
            StmtKind::VarDecl { name, value, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                if let Some(value) = value {
                    self.seek(|token| matches!(token, Token::Eq));
                    self.expression(value);
                }
            }
            StmtKind::Assign { name, value, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.expression(value);
            }
            StmtKind::IndexAssign { name, index, value } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.expression(index);
                self.expression(value);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.expression(object);
                self.expression(value);
            }
            StmtKind::Return(Some(expr)) => {
                let explicit_return = self.tokens[self.cursor..]
                    .iter()
                    .take_while(|token| !matches!(token.token, Token::Semicolon | Token::RBrace))
                    .any(|token| matches!(token.token, Token::Return));
                if explicit_return {
                    self.seek(|token| matches!(token, Token::Return));
                }
                self.expression(expr);
            }
            StmtKind::Return(None) => {
                self.seek(|token| matches!(token, Token::Return));
            }

            StmtKind::Break(value) => {
                self.seek(|token| matches!(token, Token::Break));
                if let Some(value) = value {
                    self.expression(value);
                }
            }

            StmtKind::Continue => {
                self.seek(|token| matches!(token, Token::Continue));
            }

            StmtKind::Defer { kind, body, .. } => {
                self.seek(|token| {
                    matches!(
                        (kind, token),
                        (DeferKind::Always, Token::Defer) | (DeferKind::OnError, Token::ErrDefer)
                    )
                });
                for statement in body {
                    self.statement(statement);
                }
            }

            StmtKind::ArrayDestructure {
                bindings, value, ..
            } => {
                self.seek(|token| matches!(token, Token::LBracket));
                for binding in bindings {
                    if binding.discarded {
                        self.seek(|token| matches!(token, Token::Ident(n) if n == "_"));
                    } else {
                        self.seek(|token| matches!(token, Token::Ident(n) if n == &binding.name));
                    }
                    self.record(AstNodeKind::Binding, self.last_start()..self.last_end());
                }
                self.expression(value);
            }
            StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                self.seek(|token| matches!(token, Token::LBrace));
                for binding in bindings {
                    self.seek(|token| matches!(token, Token::Ident(n) if n == &binding.name));
                    self.record(AstNodeKind::Binding, self.last_start()..self.last_end());
                }
                self.expression(value);
            }
            StmtKind::While { cond, body } => {
                self.seek(|token| matches!(token, Token::While));
                self.expression(cond);
                for statement in body {
                    self.statement(statement);
                }
            }
            StmtKind::DoWhile { body, cond } => {
                self.seek(|token| matches!(token, Token::Do));
                for statement in body {
                    self.statement(statement);
                }
                self.seek(|token| matches!(token, Token::While));
                self.expression(cond);
            }
            StmtKind::For {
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
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => {
                self.seek(|token| matches!(token, Token::For));
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.record(AstNodeKind::Parameter, self.last_start()..self.last_end());
                self.expression(iterable);
                for statement in body {
                    self.statement(statement);
                }
            }
            StmtKind::ForIn { name, object, body } => {
                self.seek(|token| matches!(token, Token::For));
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                self.record(AstNodeKind::Parameter, self.last_start()..self.last_end());
                self.expression(object);
                for statement in body {
                    self.statement(statement);
                }
            }
            StmtKind::Expr(expr) => {
                self.expression(expr);
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.expression(expr);
                for case in cases {
                    self.expression(&case.value);
                    for stmt in &case.body {
                        self.statement(stmt);
                    }
                }
                if let Some(default_body) = default {
                    for stmt in default_body {
                        self.statement(stmt);
                    }
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.expression(expr);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        self.expression(guard);
                    }
                    for stmt in &arm.body {
                        self.statement(stmt);
                    }
                }
                if let Some(default_body) = default {
                    for stmt in default_body {
                        self.statement(stmt);
                    }
                }
            }
            StmtKind::Throw(expr) => {
                self.expression(expr);
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                for stmt in try_body {
                    self.statement(stmt);
                }
                for stmt in catch_body {
                    self.statement(stmt);
                }
                if let Some(stmts) = finally_body {
                    for stmt in stmts {
                        self.statement(stmt);
                    }
                }
            }
        }
        let range = start..self.last_end();
        self.record(AstNodeKind::Statement, range.clone());
        range
    }

    fn expression(&mut self, expr: &Expr) -> Range<usize> {
        let mut start = self.current_start();
        match expr.kind() {
            ExprKind::StrLit(value) => {
                self.seek(|token| matches!(token, Token::StringLit(text) if text == value));
                start = self.last_start();
            }
            ExprKind::RegexLit { pattern, flags } => {
                self.seek(|token| {
                    matches!(token, Token::RegexLit(literal) if literal.pattern == *pattern && literal.flags == *flags)
                });
                start = self.last_start();
            }
            ExprKind::DecimalLit(value) => {
                self.seek(|token| matches!(token, Token::DecimalLit(text) if text == value));
                start = self.last_start();
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                self.seek(
                    |token| matches!(token, Token::Ident(name) if name == "Set" || name == "Map"),
                );
                start = self.last_start();
                if let Some(initial) = initial {
                    self.expression(initial);
                }
            }
            ExprKind::TemplateLit(parts) => {
                self.seek(|token| matches!(token, Token::TemplateLit(_)));
                start = self.last_start();
                let template_range = start..self.last_end();
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.synthetic_expression(expr, &template_range);
                    }
                }
            }
            ExprKind::IntLit(value) => {
                self.seek(|token| {
                    matches!(token, Token::IntLit(number) if number == value)
                        || matches!(token, Token::IntOverflowLit(raw) if *value == i128::MIN && raw.parse::<u128>().is_ok_and(|magnitude| magnitude == i128::MAX as u128 + 1))
                });
                start = self.last_start();
            }
            ExprKind::UIntLit(value) => {
                self.seek(|token| {
                    matches!(token, Token::IntOverflowLit(raw) if raw.parse::<u128>().is_ok_and(|number| number == *value))
                });
                start = self.last_start();
            }
            ExprKind::FloatLit(value) => {
                self.seek(|token| {
                    matches!(token, Token::FloatLit(number) if number == value)
                        || matches!(token, Token::SpecialFloatLit(number) if (number.value() == value.value()) || (number.value().is_nan() && value.value().is_nan()))
                });
                start = self.last_start();
            }
            ExprKind::BoolLit(value) => {
                self.seek(|token| {
                    matches!((token, value), (Token::True, true) | (Token::False, false))
                });
                start = self.last_start();
            }
            ExprKind::Null | ExprKind::None => {
                self.seek(|token| matches!(token, Token::Null));
                start = self.last_start();
            }
            ExprKind::ObjectLit(fields) => {
                self.seek(|token| matches!(token, Token::LBrace));
                start = self.last_start();
                for (name, value) in fields {
                    let key_start = self.current_start();
                    self.seek(|token| object_key_matches(token, name));
                    let value_range = if matches!(value.kind(), ExprKind::Ident(ident) if ident == name)
                    {
                        let range = key_start..self.last_end();
                        self.record(AstNodeKind::Expression, range.clone());
                        range
                    } else {
                        self.expression(value)
                    };
                    if let Some(node) = self.nodes.iter_mut().rev().find(|node| {
                        node.kind == AstNodeKind::Expression && node.range == value_range
                    }) {
                        node.range.start = key_start;
                    }
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.seek(|token| matches!(token, Token::LBrace));
                start = self.last_start();
                self.expression(base);
                for (name, value) in fields {
                    let key_start = self.current_start();
                    self.seek(|token| object_key_matches(token, name));
                    if !matches!(value.kind(), ExprKind::Ident(ident) if ident == name) {
                        self.expression(value);
                    } else {
                        let range = key_start..self.last_end();
                        self.record(AstNodeKind::Expression, range);
                    }
                }
                self.seek(|token| matches!(token, Token::RBrace));
            }
            ExprKind::ArrayLit(values) => {
                self.seek(|token| matches!(token, Token::LBracket));
                start = self.last_start();
                for value in values {
                    self.expression(value);
                }
                self.seek(|token| matches!(token, Token::RBracket));
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.seek(|token| matches!(token, Token::LBracket));
                start = self.last_start();
                self.expression(value);
                self.seek(|token| matches!(token, Token::Semicolon));
                self.expression(count);
                self.seek(|token| matches!(token, Token::RBracket));
            }
            ExprKind::Ident(name) => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
                start = self.last_start();
            }
            ExprKind::Topic => {
                self.seek(|token| matches!(token, Token::Percent));
                start = self.last_start();
            }
            ExprKind::FieldAccess { object, field }
            | ExprKind::OptionalFieldAccess { object, field } => {
                start = self.expression(object).start;
                self.seek(|token| matches!(token, Token::Ident(name) if name == field));
            }
            ExprKind::IndexAccess { object, index } => {
                start = self.expression(object).start;
                self.expression(index);
                self.seek(|token| matches!(token, Token::RBracket));
            }
            ExprKind::Borrow { name, .. } => {
                self.seek(|token| matches!(token, Token::Ident(value) if value == name));
            }
            ExprKind::BinOp { left, right, .. } => {
                start = self.expression(left).start;
                self.expression(right);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                start = self.expression(&terms[0]).start;
                for term in &terms[1..] {
                    self.expression(term);
                }
            }
            ExprKind::Pipeline { left, right } => {
                let piped = self.expression(left);
                start = piped.start;
                let previous_pipe_rhs = self.pipe_rhs;
                let previous_piped = self.pending_piped.take();
                let has_topic = contains_outer_topic(right);
                self.pipe_rhs = !has_topic;
                self.pending_piped = (!has_topic).then_some(piped);
                self.expression(right);
                self.pipe_rhs = previous_pipe_rhs;
                self.pending_piped = previous_piped;
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Await(inner)
            | ExprKind::Try(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Spread(inner) => {
                self.expression(inner);
            }
            ExprKind::TypeAssert { value, .. } => {
                self.expression(value);
            }
            ExprKind::Is { expr, .. } => {
                self.expression(expr);
            }
            ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => {
                self.expression(inner);
            }
            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => {
                self.expression(inner);
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.expression(cond);
                self.expression(then_expr);
                self.expression(else_expr);
            }
            ExprKind::FnCall { callee, args, .. } => {
                let arg_offset = usize::from(std::mem::take(&mut self.pipe_rhs));
                let piped_value = self.pending_piped.take();
                self.seek(|token| matches!(token, Token::Ident(name) if name == callee));
                start = self.last_start();
                let mut arguments = Vec::with_capacity(args.len());
                for arg in args {
                    arguments.push(self.expression(arg));
                }
                self.seek(|token| matches!(token, Token::RParen));
                self.calls.push(CallSite {
                    callee: callee.clone(),
                    arguments,
                    arg_offset,
                    piped_value,
                    range: start..self.last_end(),
                    receiver: None,
                });
            }
            ExprKind::CallValue { callee, args, .. } => {
                self.expression(callee);
                for arg in args {
                    self.expression(arg);
                }
                self.seek(|token| matches!(token, Token::RParen));
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                start = self.expression(object).start;
                self.seek(|token| matches!(token, Token::Ident(name) if name == method));
                let callee = if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Promise")
                {
                    format!("Promise.{method}")
                } else {
                    method.clone()
                };
                let mut arguments = Vec::with_capacity(args.len());
                for arg in args {
                    arguments.push(self.expression(arg));
                }
                self.seek(|token| matches!(token, Token::RParen));
                self.calls.push(CallSite {
                    callee,
                    arguments,
                    arg_offset: 0,
                    piped_value: None,
                    range: start..self.last_end(),
                    receiver: match object.as_ref().kind() {
                        ExprKind::Ident(name) => Some(name.clone()),
                        _ => None,
                    },
                });
            }
            ExprKind::ArrowFn { params, body, .. } => {
                for param in params {
                    self.param(param);
                }
                for statement in body {
                    self.statement(statement);
                }
            }
            ExprKind::If {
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
            ExprKind::Loop { body } => {
                self.seek(|token| matches!(token, Token::Loop));
                for statement in body {
                    self.statement(statement);
                }
            }
            ExprKind::In { key, object } => {
                self.expression(key);
                self.seek(|token| matches!(token, Token::In));
                self.expression(object);
            }
            ExprKind::Range {
                start: lo, end: hi, ..
            } => {
                start = self.expression(lo).start;
                self.seek(|token| matches!(token, Token::DotDot | Token::DotDotEq));
                self.expression(hi);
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
        match expr.kind() {
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.synthetic_expression(value, range);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.synthetic_expression(base, range);
                for (_, value) in fields {
                    self.synthetic_expression(value, range);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.synthetic_expression(value, range);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.synthetic_expression(value, range);
                self.synthetic_expression(count, range);
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                self.synthetic_expression(object, range)
            }
            ExprKind::IndexAccess { object, index } => {
                self.synthetic_expression(object, range);
                self.synthetic_expression(index, range);
            }
            ExprKind::BinOp { left, right, .. } => {
                self.synthetic_expression(left, range);
                self.synthetic_expression(right, range);
            }
            ExprKind::Pipeline { left, right } => {
                self.synthetic_expression(left, range);
                self.synthetic_expression(right, range);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.synthetic_expression(term, range);
                }
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Await(inner)
            | ExprKind::Try(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Spread(inner) => self.synthetic_expression(inner, range),
            ExprKind::TypeAssert { value, .. } => self.synthetic_expression(value, range),
            ExprKind::Is { expr, .. } => self.synthetic_expression(expr, range),
            ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => {
                self.synthetic_expression(inner, range)
            }
            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => self.synthetic_expression(inner, range),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.synthetic_expression(cond, range);
                self.synthetic_expression(then_expr, range);
                self.synthetic_expression(else_expr, range);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.synthetic_expression(expr, range);
                    }
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                self.synthetic_expression(object, range);
                for arg in args {
                    self.synthetic_expression(arg, range);
                }
            }
            ExprKind::FnCall { args, .. } => {
                for arg in args {
                    self.synthetic_expression(arg, range);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                self.synthetic_expression(callee, range);
                for arg in args {
                    self.synthetic_expression(arg, range);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    self.synthetic_expression(initial, range);
                }
            }
            ExprKind::If {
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
            ExprKind::Loop { body } => {
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            ExprKind::ArrowFn { body, .. } => {
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            ExprKind::In { key, object } => {
                self.synthetic_expression(key, range);
                self.synthetic_expression(object, range);
            }
            ExprKind::Range { start, end, .. } => {
                self.synthetic_expression(start, range);
                self.synthetic_expression(end, range);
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
            | ExprKind::Ident(_)
            | ExprKind::Topic
            | ExprKind::Borrow { .. } => {}
        }
        self.record(AstNodeKind::Expression, range.clone());
    }

    fn synthetic_statement(&mut self, statement: &Stmt, range: &Range<usize>) {
        match statement.kind() {
            StmtKind::VarDecl { value, .. } => {
                if let Some(value) = value {
                    self.synthetic_expression(value, range);
                }
            }
            StmtKind::Assign { value, .. }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value) => self.synthetic_expression(value, range),
            StmtKind::IndexAssign { index, value, .. } => {
                self.synthetic_expression(index, range);
                self.synthetic_expression(value, range);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.synthetic_expression(object, range);
                self.synthetic_expression(value, range);
            }
            StmtKind::Return(None) => {}
            StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.synthetic_expression(value, range);
                }
            }
            StmtKind::Continue => {}
            StmtKind::Defer { body, .. } => {
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                for binding in bindings {
                    self.record(
                        AstNodeKind::Parameter,
                        range.start..range.start + binding.name.len(),
                    );
                }
                self.synthetic_expression(value, range);
            }
            StmtKind::While { cond, body } => {
                self.synthetic_expression(cond, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            StmtKind::DoWhile { body, cond } => {
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
                self.synthetic_expression(cond, range);
            }
            StmtKind::For {
                init,
                cond,
                update: _,
                body,
            } => {
                self.synthetic_statement(init, range);
                self.synthetic_expression(cond, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => {
                self.record(
                    AstNodeKind::Parameter,
                    range.start..range.start + name.len(),
                );
                self.synthetic_expression(iterable, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            StmtKind::ForIn { name, object, body } => {
                self.record(
                    AstNodeKind::Parameter,
                    range.start..range.start + name.len(),
                );
                self.synthetic_expression(object, range);
                for statement in body {
                    self.synthetic_statement(statement, range);
                }
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.synthetic_expression(expr, range);
                for case in cases {
                    for stmt in &case.body {
                        self.synthetic_statement(stmt, range);
                    }
                }
                if let Some(default_body) = default {
                    for stmt in default_body {
                        self.synthetic_statement(stmt, range);
                    }
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.synthetic_expression(expr, range);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        self.synthetic_expression(guard, range);
                    }
                    for stmt in &arm.body {
                        self.synthetic_statement(stmt, range);
                    }
                }
                if let Some(default_body) = default {
                    for stmt in default_body {
                        self.synthetic_statement(stmt, range);
                    }
                }
            }
            StmtKind::Throw(expr) => {
                self.synthetic_expression(expr, range);
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                for stmt in try_body {
                    self.synthetic_statement(stmt, range);
                }
                for stmt in catch_body {
                    self.synthetic_statement(stmt, range);
                }
                if let Some(stmts) = finally_body {
                    for stmt in stmts {
                        self.synthetic_statement(stmt, range);
                    }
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

fn checker_related_information(
    message: &str,
    references: &[Reference],
) -> Vec<AnalysisRelatedInformation> {
    let moved = message.contains("use of moved value");
    let dropped = message.contains("use of dropped value");
    if !moved && !dropped {
        return Vec::new();
    }
    let Some(name) = message.split('`').nth(1) else {
        return Vec::new();
    };
    let matching = references
        .iter()
        .filter(|reference| reference.name == name)
        .collect::<Vec<_>>();
    let Some(primary) = matching.last() else {
        return Vec::new();
    };
    matching
        .iter()
        .rev()
        .skip(1)
        .find(|reference| reference.range.start < primary.range.start)
        .map(|reference| {
            vec![AnalysisRelatedInformation {
                range: reference.range.clone(),
                message: if moved {
                    format!("value moved here; borrow `{name}` instead if it must remain usable")
                } else {
                    format!("value dropped here; `{name}` cannot be used afterward")
                },
            }]
        })
        .unwrap_or_default()
}

pub fn numeric_mismatch_types(message: &str) -> Option<(String, String)> {
    const NUMERIC: [&str; 16] = [
        "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        "f32", "f64", "f128", "decimal",
    ];
    let (_, tail) = message.split_once("expected `")?;
    let (expected, tail) = tail.split_once('`')?;
    let (_, tail) = tail.split_once("found `")?;
    let (found, _) = tail.split_once('`')?;
    (NUMERIC.contains(&expected) && NUMERIC.contains(&found) && expected != found)
        .then(|| (expected.to_string(), found.to_string()))
}

fn display_function_params(symbol: &Symbol, params: &[Type]) -> String {
    params
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            let name = symbol
                .parameters
                .get(index)
                .and_then(|param| param.pattern.binding_names().first().copied())
                .unwrap_or("param");
            format!("{name}: {ty}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn locate_async_return_annotation(
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    for (index, token) in tokens.iter().enumerate() {
        if token.token != Token::Async {
            continue;
        }
        let mut cursor = index + 1;
        if matches!(
            tokens.get(cursor).map(|token| &token.token),
            Some(Token::Function)
        ) {
            cursor += 1;
            if matches!(
                tokens.get(cursor).map(|token| &token.token),
                Some(Token::Ident(_))
            ) {
                cursor += 1;
            }
        }
        let Some(params_start) = tokens[cursor..]
            .iter()
            .position(|token| token.token == Token::LParen)
            .map(|offset| cursor + offset)
        else {
            continue;
        };
        let Some(params_end) = matching_token(tokens, params_start, Token::LParen, Token::RParen)
        else {
            continue;
        };
        let Some(colon_index) = tokens[params_end + 1..]
            .iter()
            .position(|token| token.token == Token::Colon)
            .map(|offset| params_end + 1 + offset)
        else {
            continue;
        };
        let Some(end_index) = tokens[colon_index + 1..]
            .iter()
            .position(|token| matches!(token.token, Token::LBrace | Token::Arrow))
            .map(|offset| colon_index + 1 + offset)
        else {
            continue;
        };
        if end_index <= colon_index + 1 {
            continue;
        }
        let range = tokens[colon_index + 1].range.start..tokens[end_index - 1].range.end;
        if used.iter().any(|claimed| claimed == &range) {
            continue;
        }
        used.push(range.clone());
        return Some(range);
    }
    None
}

fn locate_async_return_annotation_before(
    tokens: &[SpannedToken],
    before: usize,
) -> Option<Range<usize>> {
    let mut used = Vec::new();
    let mut closest = None;
    while let Some(range) = locate_async_return_annotation(tokens, &mut used) {
        if range.end <= before {
            closest = Some(range);
        }
    }
    closest
}

fn locate_return_annotation_before(tokens: &[SpannedToken], before: usize) -> Option<Range<usize>> {
    let mut closest = None;
    for (colon, token) in tokens.iter().enumerate() {
        if token.token != Token::Colon {
            continue;
        }
        let Some(end) = tokens[colon + 1..]
            .iter()
            .position(|candidate| matches!(candidate.token, Token::LBrace | Token::Arrow))
            .map(|offset| colon + 1 + offset)
        else {
            continue;
        };
        if end <= colon + 1 || tokens[end].range.start > before {
            continue;
        }
        if tokens[colon + 1..end]
            .iter()
            .any(|candidate| matches!(candidate.token, Token::Eq | Token::Semicolon | Token::Comma))
        {
            continue;
        }
        closest = Some(tokens[colon + 1].range.start..tokens[end - 1].range.end);
    }
    closest
}

fn locate_finalizer_keyword_before(tokens: &[SpannedToken], before: usize) -> Option<Range<usize>> {
    tokens
        .iter()
        .rev()
        .find(|token| {
            token.range.end <= before && matches!(token.token, Token::Defer | Token::ErrDefer)
        })
        .map(|token| token.range.clone())
}

fn locate_async_fallthrough(
    tokens: &[SpannedToken],
    annotation: &Range<usize>,
) -> Option<Range<usize>> {
    let body_start = tokens
        .iter()
        .position(|token| token.range.start >= annotation.end && token.token == Token::LBrace)?;
    let body_end = matching_token(tokens, body_start, Token::LBrace, Token::RBrace)?;
    Some(tokens[body_end].range.clone())
}

fn locate_typeof_compared_with(
    tokens: &[SpannedToken],
    literal: &Range<usize>,
) -> Option<Range<usize>> {
    let index = tokens.iter().position(|token| token.range == *literal)?;
    let before = tokens[index.saturating_sub(8)..index]
        .iter()
        .rev()
        .find(|token| token.token == Token::Typeof);
    let after = tokens
        .get(index + 2)
        .filter(|token| token.token == Token::Typeof);
    after.or(before).map(|token| token.range.clone())
}

fn locate_token(
    needle: Token,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    for token in tokens.iter().filter(|token| token.token == needle) {
        if used.iter().any(|claimed| claimed == &token.range) {
            continue;
        }
        used.push(token.range.clone());
        return Some(token.range.clone());
    }
    None
}

fn locate_loop_guard_before_await(
    tokens: &[SpannedToken],
    await_start: usize,
) -> Option<Range<usize>> {
    let and_index = tokens
        .iter()
        .rposition(|token| token.token == Token::And && token.range.end <= await_start)?;
    let mut depth = 0usize;
    for index in (0..and_index).rev() {
        match tokens[index].token {
            Token::RParen => depth += 1,
            Token::LParen => {
                if depth == 0 {
                    let start = tokens.get(index + 1)?.range.start;
                    let end = tokens.get(and_index.checked_sub(1)?)?.range.end;
                    return (start < end).then_some(start..end);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn locate_field_access(tokens: &[SpannedToken], owner: &str, field: &str) -> Option<Range<usize>> {
    let mut wanted: Vec<&str> = owner.split('.').collect();
    wanted.push(field);
    if wanted.iter().any(|segment| segment.is_empty()) {
        return None;
    }
    let span = wanted.len() * 2 - 1;
    let mut first = None;
    for (start, window) in tokens.windows(span).enumerate() {
        let mut matched = true;
        for (index, expected) in wanted.iter().enumerate() {
            let Token::Ident(found) = &window[index * 2].token else {
                matched = false;
                break;
            };
            if found != expected
                || (index + 1 < wanted.len() && window[index * 2 + 1].token != Token::Dot)
            {
                matched = false;
                break;
            }
        }
        if !matched {
            continue;
        }
        let range = window[0].range.start..window[span - 1].range.end;
        if start > 0 && tokens[start - 1].token == Token::Eq {
            return Some(range);
        }
        first.get_or_insert(range);
    }
    first
}

fn locate_last_field_access(
    tokens: &[SpannedToken],
    owner: &str,
    field: &str,
) -> Option<Range<usize>> {
    let mut wanted: Vec<&str> = owner.split('.').collect();
    wanted.push(field);
    if wanted.iter().any(|segment| segment.is_empty()) {
        return None;
    }
    let span = wanted.len() * 2 - 1;
    tokens
        .windows(span)
        .rfind(|window| {
            wanted.iter().enumerate().all(|(index, expected)| {
                matches!(&window[index * 2].token, Token::Ident(found) if found == expected)
                    && (index + 1 == wanted.len() || window[index * 2 + 1].token == Token::Dot)
            })
        })
        .map(|window| window[0].range.start..window[span - 1].range.end)
}

fn locate_token_after(
    needle: Token,
    tokens: &[SpannedToken],
    after: usize,
) -> Option<Range<usize>> {
    tokens
        .iter()
        .find(|token| token.token == needle && token.range.start >= after)
        .map(|token| token.range.clone())
}

fn matching_token(
    tokens: &[SpannedToken],
    start: usize,
    open: Token,
    close: Token,
) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        if token.token == open {
            depth += 1;
        } else if token.token == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

fn moved_value_fix_example(
    moved_name: &str,
    related: &[AnalysisRelatedInformation],
    symbols: &[Symbol],
) -> Option<String> {
    let move_site = related.first()?.range.start;
    let target = symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Variable)
        .filter(|symbol| symbol.declaration.start < move_site)
        .filter(|symbol| symbol.scope.contains(&move_site))
        .max_by_key(|symbol| symbol.declaration.start)?;
    let borrowed_ty = match target.ty.strip_prefix("mut ") {
        Some(ty) => format!("mut &{ty}"),
        None => format!("&{}", target.ty),
    };
    Some(format!(
        "const {}: {} = &{};",
        target.name, borrowed_ty, moved_name
    ))
}

pub(crate) struct EnrichedDiagnostic {
    range: Range<usize>,
    message: String,
    related: Vec<AnalysisRelatedInformation>,
    help: Vec<String>,
}

fn enrich_duplicate_declaration(
    subject: &str,
    duplicate_range: &Range<usize>,
    symbols: &[Symbol],
) -> Option<EnrichedDiagnostic> {
    let original = symbols
        .iter()
        .find(|s| s.name == subject && s.declaration != *duplicate_range)?;
    Some(EnrichedDiagnostic {
        range: duplicate_range.clone(),
        message: format!("identifier `{subject}` is declared more than once in this scope"),
        related: vec![AnalysisRelatedInformation {
            range: original.declaration.clone(),
            message: format!("previous declaration of `{subject}` is here"),
        }],
        help: Vec::new(),
    })
}

struct TypeMismatch<'a> {
    subject: &'a str,
    expected: &'a str,
    found: &'a str,
}

fn parse_type_mismatch(message: &str) -> Option<TypeMismatch<'_>> {
    if !message.starts_with("type mismatch for `") {
        return None;
    }
    let mut quoted = message.split('`').skip(1).step_by(2);
    let subject = quoted.next()?;
    let expected = quoted.next()?;
    let found = quoted.next()?;
    Some(TypeMismatch {
        subject,
        expected,
        found,
    })
}

fn enrich_callback_parameter_type_mismatch(
    message: &str,
    subject: Option<&str>,
    tokens: &[SpannedToken],
) -> Option<EnrichedDiagnostic> {
    let target = parse_callback_parameter_subject(subject?)?;
    let mismatch = parse_type_mismatch(message)?;
    if mismatch.subject != subject? {
        return None;
    }
    let range = locate_callback_parameter_annotation(tokens, &target)?;
    Some(EnrichedDiagnostic {
        range,
        message: format!(
            "type mismatch for callback parameter `{}` of `{}`: expected `{}`, found `{}`",
            target.name, target.method, mismatch.expected, mismatch.found
        ),
        related: Vec::new(),
        help: vec![format!(
            "change the callback parameter type to `{}`",
            mismatch.expected
        )],
    })
}

struct CallbackParameterSubject<'a> {
    method: &'a str,
    index: usize,
    name: &'a str,
}

fn parse_callback_parameter_subject(subject: &str) -> Option<CallbackParameterSubject<'_>> {
    let mut parts = subject.strip_prefix("callback-param:")?.splitn(3, ':');
    let method = parts.next()?;
    let index = parts.next()?.parse().ok()?;
    let name = parts.next()?;
    Some(CallbackParameterSubject {
        method,
        index,
        name,
    })
}

fn locate_callback_parameter_annotation(
    tokens: &[SpannedToken],
    target: &CallbackParameterSubject<'_>,
) -> Option<Range<usize>> {
    let mut cursor = 0;
    while cursor + 2 < tokens.len() {
        if !matches!(&tokens[cursor].token, Token::Dot) {
            cursor += 1;
            continue;
        }
        let Token::Ident(method) = &tokens[cursor + 1].token else {
            cursor += 1;
            continue;
        };
        if method != target.method || !matches!(tokens[cursor + 2].token, Token::LParen) {
            cursor += 1;
            continue;
        }
        if let Some(range) =
            locate_callback_parameter_annotation_in_call(tokens, cursor + 2, target)
        {
            return Some(range);
        }
        cursor += 1;
    }
    None
}

fn locate_callback_parameter_annotation_in_call(
    tokens: &[SpannedToken],
    lparen: usize,
    target: &CallbackParameterSubject<'_>,
) -> Option<Range<usize>> {
    let callback_start = lparen + 1;
    let params_lparen = if matches!(tokens.get(callback_start)?.token, Token::LParen) {
        callback_start
    } else {
        return None;
    };
    let arrow = find_matching_arrow(tokens, params_lparen)?;
    let mut current_param = 0usize;
    let mut cursor = params_lparen + 1;
    while cursor < arrow {
        match &tokens[cursor].token {
            Token::Ident(name) if current_param == target.index && name == target.name => {
                if !matches!(tokens.get(cursor + 1)?.token, Token::Colon) {
                    return None;
                }
                let type_start = cursor + 2;
                let type_end = tokens
                    .iter()
                    .enumerate()
                    .take(arrow)
                    .skip(type_start)
                    .find(|(_, token)| matches!(token.token, Token::Comma | Token::RParen))
                    .map(|(index, _)| index)?;
                let first = tokens.get(type_start)?;
                let last = tokens.get(type_end.checked_sub(1)?)?;
                return Some(first.range.start..last.range.end);
            }
            Token::Comma => current_param += 1,
            _ => {}
        }
        cursor += 1;
    }
    None
}

fn find_matching_arrow(tokens: &[SpannedToken], params_lparen: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(params_lparen) {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.checked_sub(1)?,
            Token::Arrow if depth == 0 => return Some(index),
            _ => {}
        }
        if depth == 0 && index > params_lparen {
            return tokens
                .iter()
                .enumerate()
                .skip(index + 1)
                .find(|(_, token)| matches!(token.token, Token::Arrow))
                .map(|(arrow, _)| arrow);
        }
    }
    None
}

fn find_type_annotation_range(
    tokens: &[SpannedToken],
    declaration_start: usize,
    expected: &str,
) -> Option<Range<usize>> {
    let start = tokens
        .iter()
        .position(|token| token.range.start == declaration_start)?;
    let colon = tokens
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, token)| token.token == Token::Colon)?
        .0;
    let end = tokens
        .iter()
        .enumerate()
        .skip(colon + 1)
        .find(|(_, token)| matches!(token.token, Token::Eq | Token::Semicolon | Token::Comma))
        .map(|(index, _)| index)
        .unwrap_or(tokens.len());
    tokens[colon + 1..end]
        .iter()
        .find(|token| token_text(token, expected))
        .map(|token| token.range.clone())
        .or_else(|| {
            let first = tokens.get(colon + 1)?;
            let last = tokens.get(end.checked_sub(1)?)?;
            Some(first.range.start..last.range.end)
        })
}

fn find_borrowed_initializer_range(
    tokens: &[SpannedToken],
    references: &[Reference],
    declaration: &Range<usize>,
) -> Option<Range<usize>> {
    let declaration_token = tokens
        .iter()
        .position(|token| token.range.start == declaration.start)?;
    let equals = tokens
        .iter()
        .enumerate()
        .skip(declaration_token)
        .find(|(_, token)| token.token == Token::Eq)?
        .0;
    let end = tokens
        .iter()
        .enumerate()
        .skip(equals + 1)
        .find(|(_, token)| token.token == Token::Semicolon)
        .map(|(index, _)| index)
        .unwrap_or(tokens.len());
    let ampersand = tokens
        .iter()
        .enumerate()
        .take(end)
        .skip(equals + 1)
        .find(|(_, token)| token.token == Token::Ampersand)?
        .0;
    let reference = references.iter().find(|reference| {
        reference.range.start >= tokens[ampersand].range.end
            && reference.range.end <= tokens[end - 1].range.end
    })?;
    Some(tokens[ampersand].range.start..reference.range.end)
}

fn token_text(token: &SpannedToken, text: &str) -> bool {
    token.range.end.saturating_sub(token.range.start) == text.len()
}

fn locate_process_env(
    code: &str,
    subject: Option<&str>,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    let is_ident = |index: usize, name: &str| {
        tokens
            .get(index)
            .is_some_and(|token| matches!(&token.token, Token::Ident(value) if value == name))
    };
    let is_dot = |index: usize| {
        tokens
            .get(index)
            .is_some_and(|token| token.token == Token::Dot)
    };
    for (index, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Ident(name) if name == "process") {
            continue;
        }
        let candidate = match code {
            "E3141" => subject.and_then(|name| {
                (is_dot(index + 1)
                    && is_ident(index + 2, "env")
                    && is_dot(index + 3)
                    && is_ident(index + 4, name))
                .then(|| tokens[index + 4].range.clone())
            }),
            "E3140" | "E3144" => (is_dot(index + 1) && is_ident(index + 2, "env"))
                .then(|| token.range.start..tokens[index + 2].range.end),
            "E3145" => match subject {
                Some(field) => (is_dot(index + 1) && is_ident(index + 2, field))
                    .then(|| token.range.start..tokens[index + 2].range.end),
                None => (!is_dot(index + 1)).then(|| token.range.clone()),
            },
            _ => None,
        };
        if let Some(range) = candidate {
            if used.contains(&range) {
                continue;
            }
            used.push(range.clone());
            return Some(range);
        }
    }
    None
}

fn locate_index_access(
    subject: Option<&str>,
    message: &str,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    let index_value: i64 = message
        .strip_prefix("array index ")?
        .split(' ')
        .next()?
        .parse()
        .ok()?;
    for (position, token) in tokens.iter().enumerate() {
        if !matches!(token.token, Token::LBracket) {
            continue;
        }
        let Some(object) = position.checked_sub(1).and_then(|prev| tokens.get(prev)) else {
            continue;
        };
        let start = match &object.token {
            Token::Ident(name) if subject == Some(name.as_str()) => object.range.start,
            Token::RBracket if subject.is_none() => token.range.start,
            _ => continue,
        };
        let mut cursor = position + 1;
        let negative = matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::Minus));
        if negative {
            cursor += 1;
        }
        let Some(Token::IntLit(literal)) = tokens.get(cursor).map(|t| &t.token) else {
            continue;
        };
        let value = if negative { -*literal } else { *literal };
        if value != i128::from(index_value) {
            continue;
        }
        let Some(close) = tokens.get(cursor + 1) else {
            continue;
        };
        if !matches!(close.token, Token::RBracket) {
            continue;
        }
        let range = start..close.range.end;
        if used.contains(&range) {
            continue;
        }
        used.push(range.clone());
        return Some(range);
    }
    None
}

const ASSIGNMENT_OPERATORS: [Token; 16] = [
    Token::Eq,
    Token::PlusEq,
    Token::MinusEq,
    Token::StarEq,
    Token::SlashEq,
    Token::PercentEq,
    Token::PowerEq,
    Token::AndEq,
    Token::OrEq,
    Token::AmpersandEq,
    Token::PipeEq,
    Token::CaretEq,
    Token::ShlEq,
    Token::ShrEq,
    Token::UShrEq,
    Token::NullCoalesceEq,
];

fn locate_assignment_value_range(
    subject: Option<&str>,
    node: &Range<usize>,
    tokens: &[SpannedToken],
) -> Option<Range<usize>> {
    let subject = subject?;
    let mut last: Option<(usize, usize)> = None;
    for (index, token) in tokens.iter().enumerate() {
        if token.range.end > node.end {
            break;
        }
        if token.range.start < node.start {
            continue;
        }
        if !matches!(&token.token, Token::Ident(name) if name == subject) {
            continue;
        }
        let Some(assign) = tokens.get(index + 1) else {
            continue;
        };
        if !ASSIGNMENT_OPERATORS.contains(&assign.token) {
            continue;
        }
        let within_node = |cursor: &(usize, &SpannedToken)| cursor.1.range.end <= node.end;
        let value_start = index + 2;
        let end = tokens
            .iter()
            .enumerate()
            .skip(value_start)
            .take_while(within_node)
            .find(|(_, token)| token.token == Token::Semicolon)
            .map(|(cursor, _)| cursor)
            .or_else(|| {
                tokens
                    .iter()
                    .enumerate()
                    .skip(value_start)
                    .take_while(within_node)
                    .last()
                    .map(|(cursor, _)| cursor + 1)
            })?;
        if end == value_start {
            continue;
        }
        last = Some((value_start, end.saturating_sub(1)));
    }
    let (start, end) = last?;
    Some(tokens[start].range.start..tokens[end].range.end)
}

fn locate_force_unwrap(subject: Option<&str>, tokens: &[SpannedToken]) -> Option<Range<usize>> {
    for (position, token) in tokens.iter().enumerate() {
        if !matches!(token.token, Token::Bang) {
            continue;
        }
        let Some(previous) = position.checked_sub(1).and_then(|index| tokens.get(index)) else {
            continue;
        };
        match (&previous.token, subject) {
            (Token::Ident(name), Some(subject)) if name == subject => {
                return Some(previous.range.start..token.range.end);
            }
            (Token::RParen | Token::RBracket, None) => {
                return Some(previous.range.start..token.range.end);
            }
            _ => {}
        }
    }
    None
}

fn locate_validator(
    subject: Option<&str>,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    let subject = subject?;
    let (target, validator) = match subject.split_once('\u{1f}') {
        Some((target, validator)) => (Some(target), validator),
        None => (None, subject),
    };
    let raw_name = validator.strip_prefix('@')?;
    let (name, occurrence) = raw_name
        .split_once('#')
        .map(|(name, occurrence)| (name, occurrence.parse::<usize>().ok()))
        .unwrap_or((raw_name, None));

    let Some(target) = target else {
        return find_validator_in_block(name, occurrence, tokens, used);
    };

    for (field_index, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Ident(value) if value == target) {
            continue;
        }
        if !matches!(
            tokens.get(field_index + 1).map(|token| &token.token),
            Some(Token::Colon)
        ) {
            continue;
        }
        let block_start = tokens[..field_index]
            .iter()
            .rposition(|token| {
                matches!(
                    token.token,
                    Token::Semicolon | Token::LBrace | Token::RBrace | Token::Comma
                )
            })
            .map_or(0, |position| position + 1);
        if let Some(range) =
            find_validator_in_block(name, occurrence, &tokens[block_start..field_index], used)
        {
            return Some(range);
        }
    }
    None
}

fn find_validator_in_block(
    name: &str,
    occurrence: Option<usize>,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    let mut seen = 0;
    for (index, token) in tokens.iter().enumerate() {
        if !matches!(token.token, Token::AtSign) {
            continue;
        }
        let Some(next) = tokens.get(index + 1) else {
            continue;
        };
        if !matches!(&next.token, Token::Ident(value) if value == name) {
            continue;
        }
        seen += 1;
        if occurrence.is_some_and(|target| seen != target) {
            continue;
        }
        let range = token.range.start..next.range.end;
        if used.contains(&range) {
            continue;
        }
        used.push(range.clone());
        return Some(range);
    }
    None
}

struct StyleTextShape {
    range: Range<usize>,
    is_chain: bool,
    piped: bool,
    called: bool,
    arg_count: usize,
    first_arg_is_literal: bool,
}

impl StyleTextShape {
    fn semantic_args(&self) -> usize {
        self.arg_count + usize::from(self.piped)
    }

    fn matches(&self, code: &str) -> bool {
        match code {
            "E3271" => !self.called && !self.piped,
            "E3270" => {
                let expected = if self.is_chain { 1 } else { 2 };
                (self.called || self.piped) && self.semantic_args() != expected
            }
            "E3272" => !self.is_chain && self.semantic_args() == 2 && !self.first_arg_is_literal,
            _ => false,
        }
    }
}

fn style_text_shape(tokens: &[SpannedToken], index: usize) -> Option<StyleTextShape> {
    let piped = index
        .checked_sub(1)
        .and_then(|prev| tokens.get(prev))
        .is_some_and(|token| matches!(token.token, Token::PipeOperator));
    let next = tokens.get(index + 1).map(|token| &token.token);
    if !piped && !matches!(next, Some(Token::LParen) | Some(Token::Dot)) {
        return None;
    }
    let start = tokens[index].range.start;
    let mut cursor = index + 1;
    let mut is_chain = false;
    while matches!(
        tokens.get(cursor).map(|token| &token.token),
        Some(Token::Dot) | Some(Token::Ident(_))
    ) {
        if matches!(tokens[cursor].token, Token::Dot) {
            is_chain = true;
        }
        cursor += 1;
    }
    let (called, arg_count, first_arg_is_literal, end) =
        if matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::LParen)) {
            let first_arg_is_literal = matches!(
                tokens.get(cursor + 1).map(|token| &token.token),
                Some(Token::StringLit(_)) | Some(Token::LBracket)
            );
            let mut depth = 0_i32;
            let mut close = None;
            let mut arg_count = 0usize;
            let mut seen_token = false;
            for token in tokens.iter().skip(cursor) {
                match &token.token {
                    Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                    Token::RParen if depth == 1 => {
                        if seen_token {
                            arg_count += 1;
                        }
                        close = Some(token.range.end);
                        break;
                    }
                    Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                    Token::Comma if depth == 1 => {
                        arg_count += 1;
                        continue;
                    }
                    _ => {}
                }
                if depth >= 1 && !matches!(token.token, Token::LParen if depth == 1) {
                    seen_token = true;
                }
            }
            (
                true,
                arg_count,
                first_arg_is_literal,
                close.unwrap_or(tokens[cursor].range.end),
            )
        } else {
            let end = tokens
                .get(cursor.saturating_sub(1))
                .map(|token| token.range.end)
                .unwrap_or(tokens[index].range.end);
            (false, 0, false, end)
        };
    Some(StyleTextShape {
        range: start..end,
        is_chain,
        piped,
        called,
        arg_count,
        first_arg_is_literal,
    })
}

fn locate_style_text(
    code: &str,
    subject: Option<&str>,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    if subject? != "styleText" {
        return None;
    }
    for (index, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Ident(name) if name == "styleText") {
            continue;
        }
        let Some(shape) = style_text_shape(tokens, index) else {
            continue;
        };
        if !shape.matches(code) {
            continue;
        }
        if used.contains(&shape.range) {
            continue;
        }
        used.push(shape.range.clone());
        return Some(shape.range);
    }
    None
}

fn locate_figlet(
    code: &str,
    subject: Option<&str>,
    tokens: &[SpannedToken],
    used: &mut Vec<Range<usize>>,
) -> Option<Range<usize>> {
    let subject = subject?;
    for (index, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Ident(name) if name == "figlet") {
            continue;
        }
        if code == "E3275" {
            let range = token.range.clone();
            if used.contains(&range) {
                continue;
            }
            used.push(range.clone());
            return Some(range);
        }
        if !matches!(
            tokens.get(index + 1).map(|token| &token.token),
            Some(Token::LParen)
        ) {
            continue;
        }
        let mut depth = 0_i32;
        let mut close = None;
        let mut font = None;
        let mut non_literal_font = None;
        let mut top_level_arg = 0_usize;
        for token in tokens.iter().skip(index + 1) {
            match &token.token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(token.range.end);
                        break;
                    }
                }
                Token::Comma if depth == 1 => top_level_arg += 1,
                Token::StringLit(value)
                    if code == "E3277"
                        && top_level_arg == 1
                        && value == subject
                        && font.is_none() =>
                {
                    font = Some(token.range.clone());
                }
                Token::Ident(value)
                    if code == "E3276"
                        && top_level_arg == 1
                        && value == subject
                        && non_literal_font.is_none() =>
                {
                    non_literal_font = Some(token.range.clone());
                }
                _ => {}
            }
        }
        let range = match code {
            "E3277" => match font {
                Some(range) => range,
                None => continue,
            },
            "E3276" => match non_literal_font {
                Some(range) => range,
                None => token.range.start..close.unwrap_or(token.range.end),
            },
            _ => token.range.start..close.unwrap_or(token.range.end),
        };
        if used.contains(&range) {
            continue;
        }
        used.push(range.clone());
        return Some(range);
    }
    None
}

fn find_subject_range(
    subject: &str,
    symbols: &[Symbol],
    references: &[Reference],
    prefer_declaration: bool,
) -> Option<Range<usize>> {
    let declaration = || {
        symbols
            .iter()
            .rfind(|symbol| symbol.name == subject)
            .map(|symbol| symbol.declaration.clone())
    };
    let reference = || {
        references
            .iter()
            .rfind(|reference| reference.name == subject)
            .map(|reference| reference.range.clone())
    };
    if prefer_declaration {
        declaration().or_else(reference)
    } else {
        reference().or_else(declaration)
    }
}

fn locate_unsupported_regex_flag(
    message: &str,
    source: &str,
    tokens: &[SpannedToken],
) -> Option<Range<usize>> {
    let flag = message.split('`').nth(3)?.chars().next()?;
    tokens.iter().find_map(|token| {
        let Token::RegexLit(literal) = &token.token else {
            return None;
        };
        if !literal.flags.contains(flag) {
            return None;
        }
        let text = source.get(token.range.clone())?;
        let flags_start = text.rfind('/').map(|index| index + 1)?;
        let relative = text[flags_start..]
            .char_indices()
            .find(|(_, character)| *character == flag)
            .map(|(index, _)| flags_start + index)?;
        let start = token.range.start + relative;
        Some(start..start + flag.len_utf8())
    })
}

fn attach_documentation(source: &str, docs: &[DocComment], symbols: &mut [Symbol]) {
    for symbol in symbols {
        symbol.documentation =
            doc_comment_before_decl(source, symbol.declaration.start, docs).cloned();
    }
}

fn advance_token(
    tokens: &[SpannedToken],
    from: usize,
    predicate: impl Fn(&Token) -> bool,
) -> usize {
    let mut index = from;
    while index < tokens.len() {
        if predicate(&tokens[index].token) {
            return index + 1;
        }
        index += 1;
    }
    index
}

fn collect_program_prototypes(
    program: &Program,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    interfaces: &HashMap<String, Vec<Field>>,
) {
    for item in &program.items {
        match item {
            Item::InterfaceDecl { .. } => {}
            Item::BehaviorInterfaceDecl { .. } => {}
            Item::TypeAlias { .. } => {}
            Item::EnumDecl { .. } => {}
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
                        .map(|param| {
                            let pattern_str = match &param.pattern {
                                ParamPattern::Name(n) => n.clone(),
                                ParamPattern::Array(names) => format!("[{}]", names.join(", ")),
                                ParamPattern::Object(names) => format!("{{{}}}", names.join(", ")),
                            };
                            format!("{pattern_str}: {}", param.ty)
                        })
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
                collect_params(params, prototypes, interfaces);
                collect_statements(body, prototypes, interfaces);
            }
            Item::Stmt(statement) => collect_statement(statement, prototypes, interfaces),
        }
    }
}

fn collect_params(
    params: &[Param],
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    interfaces: &HashMap<String, Vec<Field>>,
) {
    for param in params {
        match &param.pattern {
            ParamPattern::Name(name) => {
                push_prototype(prototypes, name, param.ty.clone(), SymbolKind::Parameter);
            }
            ParamPattern::Array(names) => {
                let element_ty = match &param.ty {
                    Type::Array(element) => (**element).clone(),
                    _ => Type::Infer,
                };
                for name in names {
                    push_prototype(prototypes, name, element_ty.clone(), SymbolKind::Parameter);
                }
            }
            ParamPattern::Object(names) => {
                let fields = destructured_param_fields(&param.ty, interfaces);
                for name in names {
                    let field_ty = fields
                        .iter()
                        .find(|field| &field.name == name)
                        .map(|field| field.ty.clone())
                        .unwrap_or(Type::Infer);
                    push_prototype(prototypes, name, field_ty, SymbolKind::Parameter);
                }
            }
        }
    }
}

fn destructured_param_fields<'a>(
    ty: &'a Type,
    interfaces: &'a HashMap<String, Vec<Field>>,
) -> &'a [Field] {
    match ty {
        Type::Named(name) => interfaces.get(name).map(Vec::as_slice).unwrap_or(&[]),
        Type::Object(fields) => fields,
        _ => &[],
    }
}

fn collect_interface_fields(program: &Program) -> HashMap<String, Vec<Field>> {
    program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::InterfaceDecl { name, fields, .. } => Some((name.clone(), fields.clone())),
            _ => None,
        })
        .collect()
}

fn collect_statements(
    statements: &[Stmt],
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    interfaces: &HashMap<String, Vec<Field>>,
) {
    for statement in statements {
        collect_statement(statement, prototypes, interfaces);
    }
}

fn collect_statement(
    statement: &Stmt,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    interfaces: &HashMap<String, Vec<Field>>,
) {
    match statement.kind() {
        StmtKind::VarDecl {
            name, ty, value, ..
        } => {
            push_prototype(prototypes, name, ty.clone(), SymbolKind::Variable);
            if let Some(value) = value {
                collect_expr(value, prototypes, interfaces);
            }
        }
        StmtKind::Assign { value, .. } | StmtKind::Return(Some(value)) | StmtKind::Expr(value) => {
            collect_expr(value, prototypes, interfaces)
        }
        StmtKind::IndexAssign { index, value, .. } => {
            collect_expr(index, prototypes, interfaces);
            collect_expr(value, prototypes, interfaces);
        }
        StmtKind::FieldAssign { object, value, .. } => {
            collect_expr(object, prototypes, interfaces);
            collect_expr(value, prototypes, interfaces);
        }
        StmtKind::Return(None) => {}
        StmtKind::Break(value) => {
            if let Some(value) = value {
                collect_expr(value, prototypes, interfaces);
            }
        }
        StmtKind::Continue => {}
        StmtKind::Defer { body, .. } => collect_statements(body, prototypes, interfaces),
        StmtKind::ArrayDestructure {
            bindings, value, ..
        }
        | StmtKind::ObjectDestructure {
            bindings, value, ..
        } => {
            for binding in bindings {
                push_prototype(
                    prototypes,
                    &binding.name,
                    binding.ty.clone(),
                    SymbolKind::Variable,
                );
            }
            collect_expr(value, prototypes, interfaces);
        }
        StmtKind::While { cond, body } => {
            collect_expr(cond, prototypes, interfaces);
            collect_statements(body, prototypes, interfaces);
        }
        StmtKind::DoWhile { body, cond } => {
            collect_statements(body, prototypes, interfaces);
            collect_expr(cond, prototypes, interfaces);
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            collect_statement(init, prototypes, interfaces);
            collect_expr(cond, prototypes, interfaces);
            collect_statement(update, prototypes, interfaces);
            collect_statements(body, prototypes, interfaces);
        }
        StmtKind::ForOf {
            name,
            iterable,
            body,
            ..
        } => {
            push_prototype(prototypes, name, Type::Infer, SymbolKind::Parameter);
            collect_expr(iterable, prototypes, interfaces);
            collect_statements(body, prototypes, interfaces);
        }
        StmtKind::ForIn { name, object, body } => {
            push_prototype(prototypes, name, Type::Str, SymbolKind::Parameter);
            collect_expr(object, prototypes, interfaces);
            collect_statements(body, prototypes, interfaces);
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => {
            collect_expr(expr, prototypes, interfaces);
            for case in cases {
                collect_statements(&case.body, prototypes, interfaces);
            }
            if let Some(default_body) = default {
                collect_statements(default_body, prototypes, interfaces);
            }
        }
        StmtKind::Match {
            expr,
            arms,
            default,
        } => {
            collect_expr(expr, prototypes, interfaces);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_expr(guard, prototypes, interfaces);
                }
                collect_statements(&arm.body, prototypes, interfaces);
            }
            if let Some(default_body) = default {
                collect_statements(default_body, prototypes, interfaces);
            }
        }
        StmtKind::Throw(expr) => {
            collect_expr(expr, prototypes, interfaces);
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            collect_statements(try_body, prototypes, interfaces);
            collect_statements(catch_body, prototypes, interfaces);
            if let Some(stmts) = finally_body {
                collect_statements(stmts, prototypes, interfaces);
            }
        }
    }
}

fn collect_expr(
    expr: &Expr,
    prototypes: &mut HashMap<String, VecDeque<SymbolPrototype>>,
    interfaces: &HashMap<String, Vec<Field>>,
) {
    match expr.kind() {
        ExprKind::ObjectLit(fields) => {
            for (_, value) in fields {
                collect_expr(value, prototypes, interfaces);
            }
        }
        ExprKind::ObjectUpdate { base, fields } => {
            collect_expr(base, prototypes, interfaces);
            for (_, value) in fields {
                collect_expr(value, prototypes, interfaces);
            }
        }
        ExprKind::ArrayLit(values) => {
            for value in values {
                collect_expr(value, prototypes, interfaces);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_expr(value, prototypes, interfaces);
            collect_expr(count, prototypes, interfaces);
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            collect_expr(object, prototypes, interfaces)
        }
        ExprKind::IndexAccess { object, index } => {
            collect_expr(object, prototypes, interfaces);
            collect_expr(index, prototypes, interfaces);
        }
        ExprKind::ArrowFn { params, body, .. } => {
            collect_params(params, prototypes, interfaces);
            collect_statements(body, prototypes, interfaces);
        }
        ExprKind::BinOp { left, right, .. } => {
            collect_expr(left, prototypes, interfaces);
            collect_expr(right, prototypes, interfaces);
        }
        ExprKind::Pipeline { left, right } => {
            collect_expr(left, prototypes, interfaces);
            collect_expr(right, prototypes, interfaces);
        }
        ExprKind::ChainedComparison { terms, .. } => {
            for term in terms {
                collect_expr(term, prototypes, interfaces);
            }
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Await(inner)
        | ExprKind::Try(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Spread(inner) => collect_expr(inner, prototypes, interfaces),
        ExprKind::TypeAssert { value, .. } => collect_expr(value, prototypes, interfaces),
        ExprKind::Is { expr, .. } => collect_expr(expr, prototypes, interfaces),
        ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => {
            collect_expr(inner, prototypes, interfaces)
        }
        ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner) => collect_expr(inner, prototypes, interfaces),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr(cond, prototypes, interfaces);
            collect_expr(then_expr, prototypes, interfaces);
            collect_expr(else_expr, prototypes, interfaces);
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expr, _) = part {
                    collect_expr(expr, prototypes, interfaces);
                }
            }
        }
        ExprKind::MethodCall { object, args, .. }
        | ExprKind::OptionalMethodCall { object, args, .. } => {
            collect_expr(object, prototypes, interfaces);
            for arg in args {
                collect_expr(arg, prototypes, interfaces);
            }
        }
        ExprKind::CallValue { callee, args, .. } => {
            collect_expr(callee, prototypes, interfaces);
            for arg in args {
                collect_expr(arg, prototypes, interfaces);
            }
        }
        ExprKind::FnCall { args, .. } => {
            for arg in args {
                collect_expr(arg, prototypes, interfaces);
            }
        }
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            if let Some(initial) = initial {
                collect_expr(initial, prototypes, interfaces);
            }
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            collect_expr(cond, prototypes, interfaces);
            collect_statements(then_block, prototypes, interfaces);
            if let Some(block) = else_block {
                collect_statements(block, prototypes, interfaces);
            }
        }
        ExprKind::Loop { body } => collect_statements(body, prototypes, interfaces),
        ExprKind::In { key, object } => {
            collect_expr(key, prototypes, interfaces);
            collect_expr(object, prototypes, interfaces);
        }
        ExprKind::Range { start, end, .. } => {
            collect_expr(start, prototypes, interfaces);
            collect_expr(end, prototypes, interfaces);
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
        | ExprKind::Ident(_)
        | ExprKind::Topic
        | ExprKind::Borrow { .. } => {}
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
    if source.starts_with('#') {
        return crate::project::resolve_import_path(document, source)
            .ok()
            .flatten();
    }
    if !source.starts_with('.') {
        return None;
    }
    let mut path = document.parent()?.join(source);
    if path.is_dir() {
        path = path.join("index.tyr");
    } else if path.extension().is_none() {
        path.set_extension("tyr");
    }
    Some(path)
}

#[cfg(test)]
#[path = "../../tests/unit/analysis.rs"]
mod tests;
