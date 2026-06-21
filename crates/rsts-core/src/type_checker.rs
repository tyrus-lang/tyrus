use crate::ast::{BinOp, Expr, Item, Param, Program, Stmt, TemplatePart, Type};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub code: &'static str,
    pub severity: CheckSeverity,
    pub message: String,
    pub subject: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InferredExpression {
    pub ordinal: u32,
    pub ty: String,
}

#[derive(Debug, Clone, Default)]
pub struct CheckResult {
    pub diagnostics: Vec<CheckDiagnostic>,
    pub expressions: Vec<InferredExpression>,
}

#[derive(Debug, Clone, PartialEq)]
enum ValueType {
    Known(Type),
    IntegerLiteral,
    FloatLiteral,
    Null,
    Unknown,
    Error,
    Object(Vec<(String, ValueType)>),
    Array(Vec<ValueType>),
}

impl ValueType {
    fn display(&self) -> String {
        match self {
            Self::Known(ty) => ty.to_string(),
            Self::IntegerLiteral => "integer literal".to_string(),
            Self::FloatLiteral => "float literal".to_string(),
            Self::Null => "null".to_string(),
            Self::Unknown => "unknown".to_string(),
            Self::Error => "<error>".to_string(),
            Self::Object(_) => "object".to_string(),
            Self::Array(values) => values.first().map_or_else(
                || "never[]".to_string(),
                |value| format!("{}[]", value.display()),
            ),
        }
    }

    fn known(ty: &Type) -> Self {
        Self::Known(ty.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SymbolKind {
    Variable,
    Parameter,
    Function,
    Import,
}

#[derive(Debug, Clone)]
struct Symbol {
    ty: ValueType,
    mutable: bool,
    kind: SymbolKind,
    used: bool,
}

pub struct TypeChecker {
    scopes: Vec<HashMap<String, Symbol>>,
    diagnostics: Vec<CheckDiagnostic>,
    expected_return: Option<Type>,
    expressions: Vec<InferredExpression>,
    interfaces: HashMap<String, Vec<crate::ast::Field>>,
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            diagnostics: Vec::new(),
            expected_return: None,
            expressions: Vec::new(),
            interfaces: HashMap::new(),
        }
    }

    pub fn check_program(self, program: &Program) -> Vec<CheckDiagnostic> {
        self.analyze_program_with_imports(program, &HashMap::new())
            .diagnostics
    }

    pub fn check_program_with_imports(
        self,
        program: &Program,
        import_types: &HashMap<String, Type>,
    ) -> Vec<CheckDiagnostic> {
        self.analyze_program_with_imports(program, import_types)
            .diagnostics
    }

    pub fn analyze_program_with_imports(
        mut self,
        program: &Program,
        import_types: &HashMap<String, Type>,
    ) -> CheckResult {
        self.interfaces.insert(
            "HttpRequest".to_string(),
            vec![
                crate::ast::Field {
                    name: "method".to_string(),
                    ty: Type::Str,
                },
                crate::ast::Field {
                    name: "path".to_string(),
                    ty: Type::Str,
                },
                crate::ast::Field {
                    name: "body".to_string(),
                    ty: Type::Str,
                },
            ],
        );
        self.interfaces.insert(
            "HttpResponse".to_string(),
            vec![
                crate::ast::Field {
                    name: "status".to_string(),
                    ty: Type::I32,
                },
                crate::ast::Field {
                    name: "body".to_string(),
                    ty: Type::Str,
                },
            ],
        );
        self.interfaces.insert(
            "CorsOptions".to_string(),
            vec![
                crate::ast::Field {
                    name: "origin".to_string(),
                    ty: Type::Array(Box::new(Type::Str)),
                },
                crate::ast::Field {
                    name: "methods".to_string(),
                    ty: Type::Array(Box::new(Type::Str)),
                },
                crate::ast::Field {
                    name: "allowedHeaders".to_string(),
                    ty: Type::Array(Box::new(Type::Str)),
                },
                crate::ast::Field {
                    name: "exposedHeaders".to_string(),
                    ty: Type::Array(Box::new(Type::Str)),
                },
                crate::ast::Field {
                    name: "credentials".to_string(),
                    ty: Type::Bool,
                },
                crate::ast::Field {
                    name: "maxAge".to_string(),
                    ty: Type::I32,
                },
            ],
        );
        for item in &program.items {
            if let Item::InterfaceDecl { name, fields } = item {
                if self
                    .interfaces
                    .insert(name.clone(), fields.clone())
                    .is_some()
                {
                    self.error(
                        "E0428",
                        format!("interface `{name}` is declared more than once"),
                        Some(name),
                    );
                }
            }
        }
        for import in &program.imports {
            for specifier in &import.specifiers {
                self.declare(
                    &specifier.local,
                    Symbol {
                        ty: import_types
                            .get(&specifier.local)
                            .map(ValueType::known)
                            .unwrap_or(ValueType::Unknown),
                        mutable: false,
                        kind: SymbolKind::Import,
                        used: false,
                    },
                );
            }
        }

        // Top-level declarations are hoisted for forward references and recursion.
        for item in &program.items {
            match item {
                Item::FnDecl {
                    name,
                    type_params,
                    params,
                    ret_type,
                    ..
                } => {
                    let parameter_types = params.iter().map(|param| param.ty.clone()).collect();
                    let ty = if type_params.is_empty() {
                        Type::Function {
                            params: parameter_types,
                            ret: Box::new(ret_type.clone()),
                        }
                    } else {
                        Type::GenericFunction {
                            type_params: type_params.clone(),
                            params: parameter_types,
                            ret: Box::new(ret_type.clone()),
                        }
                    };
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::Known(ty),
                            mutable: false,
                            kind: SymbolKind::Function,
                            used: false,
                        },
                    );
                }
                Item::Stmt(Stmt::VarDecl {
                    mutable, name, ty, ..
                }) => self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(ty),
                        mutable: *mutable,
                        kind: SymbolKind::Variable,
                        used: false,
                    },
                ),
                _ => {}
            }
        }

        for item in &program.items {
            self.check_item(item);
        }
        self.report_unused_imports();
        CheckResult {
            diagnostics: self.diagnostics,
            expressions: self.expressions,
        }
    }

    fn check_item(&mut self, item: &Item) {
        match item {
            Item::InterfaceDecl { .. } => {}
            Item::FnDecl {
                params,
                ret_type,
                body,
                ..
            } => self.check_function(params, ret_type, body),
            Item::Stmt(Stmt::VarDecl {
                name, ty, value, ..
            }) => {
                let actual = self.check_expr(value);
                self.require_assignable(ty, &actual, name, "E0308");
            }
            Item::Stmt(statement) => self.check_stmt(statement),
        }
    }

    fn check_function(&mut self, params: &[Param], ret_type: &Type, body: &[Stmt]) {
        let previous_return = self.expected_return.replace(ret_type.clone());
        self.push_scope();
        for param in params {
            self.declare(
                &param.name,
                Symbol {
                    ty: ValueType::known(&param.ty),
                    mutable: param.mutable,
                    kind: SymbolKind::Parameter,
                    used: false,
                },
            );
        }
        for statement in body {
            self.check_stmt(statement);
        }
        if !matches!(ret_type, Type::Void) && !block_always_returns(body) {
            self.error(
                "E0310",
                format!("function with return type `{ret_type}` does not return on every path"),
                None,
            );
        }
        self.pop_scope();
        self.expected_return = previous_return;
    }

    fn check_stmt(&mut self, statement: &Stmt) {
        match statement {
            Stmt::VarDecl {
                mutable,
                name,
                ty,
                value,
            } => {
                let actual = self.check_expr(value);
                self.require_assignable(ty, &actual, name, "E0308");
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(ty),
                        mutable: *mutable,
                        kind: SymbolKind::Variable,
                        used: false,
                    },
                );
            }
            Stmt::Assign { name, op, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign to immutable variable `{name}`"),
                        Some(name),
                    );
                }
                let actual = self.check_expr(value);
                let ValueType::Known(target_ty) = &target.ty else {
                    return;
                };
                if matches!(op, crate::ast::AssignOp::Assign) {
                    self.require_assignable(target_ty, &actual, name, "E0308");
                } else {
                    self.check_compound_assignment(name, target_ty, &actual, op);
                }
            }
            Stmt::IndexAssign { name, index, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(index);
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign through immutable array `{name}`"),
                        Some(name),
                    );
                }
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(index_ty, ValueType::Known(ref ty) if is_integer_type(transparent_type(ty)))
                {
                    self.error(
                        "E0277",
                        format!(
                            "array index must be an integer, found `{}`",
                            index_ty.display()
                        ),
                        expression_subject(index),
                    );
                }
                let actual = self.check_expr(value);
                match target.ty {
                    ValueType::Known(Type::Array(element)) => {
                        self.require_assignable(&element, &actual, name, "E0308");
                    }
                    other => self.error(
                        "E0608",
                        format!("cannot index into type `{}`", other.display()),
                        Some(name),
                    ),
                }
            }
            Stmt::Return(value) => {
                let expected = self.expected_return.clone();
                match (expected, value) {
                    (None, _) => self.error(
                        "E0572",
                        "return statement outside a function".to_string(),
                        None,
                    ),
                    (Some(Type::Void), None) => {}
                    (Some(Type::Void), Some(expr)) => {
                        self.check_expr(expr);
                        self.error(
                            "E0069",
                            "a void function cannot return a value".to_string(),
                            None,
                        );
                    }
                    (Some(expected), Some(expr)) => {
                        let actual = self.check_expr(expr);
                        self.require_assignable(&expected, &actual, "return", "E0308");
                    }
                    (Some(expected), None) => self.error(
                        "E0069",
                        format!("expected return value of type `{expected}`"),
                        None,
                    ),
                }
            }
            Stmt::While { cond, body } => {
                let condition = self.check_expr(cond);
                self.require_bool(&condition, "while condition");
                self.check_block(body);
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.check_stmt(init);
                let condition = self.check_expr(cond);
                self.require_bool(&condition, "for condition");
                self.check_stmt(update);
                self.check_block(body);
                self.pop_scope();
            }
            Stmt::Expr(expr) => {
                self.check_expr(expr);
            }
        }
    }

    fn check_block(&mut self, statements: &[Stmt]) {
        self.push_scope();
        for statement in statements {
            self.check_stmt(statement);
        }
        self.pop_scope();
    }

    fn check_expr(&mut self, expr: &Expr) -> ValueType {
        let ty = self.check_expr_inner(expr);
        let ordinal = self.expressions.len() as u32;
        self.expressions.push(InferredExpression {
            ordinal,
            ty: ty.display(),
        });
        ty
    }

    fn check_expr_inner(&mut self, expr: &Expr) -> ValueType {
        match expr {
            Expr::StrLit(_) | Expr::TemplateLit(_) => {
                if let Expr::TemplateLit(parts) = expr {
                    for part in parts {
                        if let TemplatePart::Expr(expr) = part {
                            let ty = self.check_expr(expr);
                            if !is_template_value(&ty) {
                                self.error(
                                    "E0277",
                                    format!(
                                        "type `{}` cannot be interpolated into a string",
                                        ty.display()
                                    ),
                                    expression_subject(expr),
                                );
                            }
                        }
                    }
                }
                ValueType::Known(Type::Str)
            }
            Expr::IntLit(_) => ValueType::IntegerLiteral,
            Expr::FloatLit(_) => ValueType::FloatLiteral,
            Expr::BoolLit(_) => ValueType::Known(Type::Bool),
            Expr::Null => ValueType::Null,
            Expr::ObjectLit(fields) => ValueType::Object(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), self.check_expr(value)))
                    .collect(),
            ),
            Expr::ArrayLit(values) => {
                ValueType::Array(values.iter().map(|value| self.check_expr(value)).collect())
            }
            Expr::Ident(name) => self.read_symbol(name),
            Expr::FieldAccess { object, field } => {
                let object_ty = self.check_expr(object);
                if matches!(transparent_value_type(&object_ty), Some(Type::Array(_)))
                    && matches!(field.as_str(), "length" | "capacity")
                {
                    return ValueType::Known(Type::I64);
                }
                let named = match &object_ty {
                    ValueType::Known(Type::Named(name)) => Some(name.clone()),
                    ValueType::Known(Type::Ref(inner)) | ValueType::Known(Type::MutRef(inner)) => {
                        match inner.as_ref() {
                            Type::Named(name) => Some(name.clone()),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some(name) = named {
                    if let Some(field_ty) = self
                        .interfaces
                        .get(&name)
                        .and_then(|fields| fields.iter().find(|candidate| candidate.name == *field))
                        .map(|field| field.ty.clone())
                    {
                        ValueType::Known(field_ty)
                    } else {
                        self.error(
                            "E0609",
                            format!("no field `{field}` on type `{name}`"),
                            Some(field),
                        );
                        ValueType::Error
                    }
                } else {
                    self.error(
                        "E0609",
                        format!("cannot access field `{field}` on `{}`", object_ty.display()),
                        Some(field),
                    );
                    ValueType::Error
                }
            }
            Expr::IndexAccess { object, index } => {
                let object_ty = self.check_expr(object);
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(
                        index_ty,
                        ValueType::Known(ref ty) if is_integer_type(transparent_type(ty))
                    )
                    && !matches!(index_ty, ValueType::Error | ValueType::Unknown)
                {
                    self.error(
                        "E0277",
                        format!(
                            "array index must be an integer, found `{}`",
                            index_ty.display()
                        ),
                        expression_subject(index),
                    );
                }
                match object_ty {
                    ValueType::Known(Type::Array(element)) => ValueType::Known(*element),
                    ValueType::Known(Type::Ref(inner)) | ValueType::Known(Type::MutRef(inner)) => {
                        match *inner {
                            Type::Array(element) => ValueType::Known(*element),
                            other => {
                                self.error(
                                    "E0608",
                                    format!("cannot index into type `{other}`"),
                                    expression_subject(object),
                                );
                                ValueType::Error
                            }
                        }
                    }
                    ValueType::Array(values) => infer_array_element_type(&values)
                        .map(ValueType::Known)
                        .unwrap_or(ValueType::Unknown),
                    ValueType::Error => ValueType::Error,
                    other => {
                        self.error(
                            "E0608",
                            format!("cannot index into type `{}`", other.display()),
                            expression_subject(object),
                        );
                        ValueType::Error
                    }
                }
            }
            Expr::Borrow { name, .. } => match self.read_symbol(name) {
                ValueType::Known(ty) => ValueType::Known(Type::Ref(Box::new(ty))),
                other => other,
            },
            Expr::Unwrap(inner) => match self.check_expr(inner) {
                ValueType::Known(Type::Optional(inner)) => ValueType::Known(*inner),
                ValueType::Error => ValueType::Error,
                actual => {
                    self.error(
                        "E0277",
                        format!("cannot unwrap non-optional type `{}`", actual.display()),
                        expression_subject(inner),
                    );
                    ValueType::Error
                }
            },
            Expr::Not(inner) => {
                let actual = self.check_expr(inner);
                self.require_bool(&actual, "operand of `!`");
                ValueType::Known(Type::Bool)
            }
            Expr::BinOp { op, left, right } => self.check_binary(op, left, right),
            Expr::FnCall {
                callee,
                type_args,
                args,
            } => self.check_call(callee, type_args, args),
            Expr::MethodCall {
                object,
                method,
                args,
            } => self.check_method_call(object, method, args, false),
            Expr::OptionalMethodCall {
                object,
                method,
                args,
            } => self.check_method_call(object, method, args, true),
            Expr::ArrowFn {
                type_params,
                params,
                ret_type,
                body,
            } => {
                self.check_function(params, ret_type, body);
                if type_params.is_empty() {
                    ValueType::Known(Type::Function {
                        params: params.iter().map(|param| param.ty.clone()).collect(),
                        ret: Box::new(ret_type.clone()),
                    })
                } else {
                    ValueType::Known(Type::GenericFunction {
                        type_params: type_params.clone(),
                        params: params.iter().map(|param| param.ty.clone()).collect(),
                        ret: Box::new(ret_type.clone()),
                    })
                }
            }
            Expr::If {
                cond,
                then_block,
                else_block,
            } => {
                let condition = self.check_expr(cond);
                self.require_bool(&condition, "if condition");
                let narrowing = null_narrowing(cond);
                self.check_narrowed_block(then_block, narrowing.as_ref(), true);
                if let Some(block) = else_block {
                    self.check_narrowed_block(block, narrowing.as_ref(), false);
                }
                ValueType::Known(Type::Void)
            }
        }
    }

    fn check_binary(&mut self, op: &BinOp, left: &Expr, right: &Expr) -> ValueType {
        let left_ty = self.check_expr(left);
        let right_ty = self.check_expr(right);
        match op {
            BinOp::Add => {
                if is_string(&left_ty) || is_string(&right_ty) {
                    if is_string(&left_ty) && is_string(&right_ty) {
                        ValueType::Known(Type::Str)
                    } else {
                        self.binary_mismatch("+", &left_ty, &right_ty, left, right)
                    }
                } else {
                    self.numeric_result("+", &left_ty, &right_ty, left, right)
                }
            }
            BinOp::Sub => self.numeric_result("-", &left_ty, &right_ty, left, right),
            BinOp::Mul => self.numeric_result("*", &left_ty, &right_ty, left, right),
            BinOp::Div => self.numeric_result("/", &left_ty, &right_ty, left, right),
            BinOp::Mod => self.numeric_result("%", &left_ty, &right_ty, left, right),
            BinOp::Pow => self.numeric_result("**", &left_ty, &right_ty, left, right),
            BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => {
                self.numeric_result("comparison", &left_ty, &right_ty, left, right);
                ValueType::Known(Type::Bool)
            }
            BinOp::Eq | BinOp::Neq => {
                if !types_overlap(&left_ty, &right_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "cannot compare `{}` with `{}`",
                            left_ty.display(),
                            right_ty.display()
                        ),
                        expression_subject(right),
                    );
                }
                ValueType::Known(Type::Bool)
            }
            BinOp::And | BinOp::Or => {
                self.require_bool(&left_ty, "left logical operand");
                self.require_bool(&right_ty, "right logical operand");
                ValueType::Known(Type::Bool)
            }
            BinOp::NullCoalesce => match &left_ty {
                ValueType::Known(Type::Optional(inner)) => {
                    self.require_assignable(inner, &right_ty, "right operand of `??`", "E0308");
                    ValueType::Known((**inner).clone())
                }
                ValueType::Unknown | ValueType::Error => left_ty,
                _ => {
                    self.error(
                        "E0277",
                        format!(
                            "left operand of `??` must be optional, found `{}`",
                            left_ty.display()
                        ),
                        expression_subject(left),
                    );
                    ValueType::Error
                }
            },
        }
    }

    fn check_call(&mut self, callee: &str, type_args: &[Type], args: &[Expr]) -> ValueType {
        let callee_ty = self.read_symbol(callee);
        if let ValueType::Known(Type::GenericFunction {
            type_params,
            params,
            ret,
        }) = callee_ty.clone()
        {
            if !type_args.is_empty() && type_args.len() != type_params.len() {
                self.error(
                    "E0107",
                    format!(
                        "function `{callee}` expects {} type argument(s), but {} were provided",
                        type_params.len(),
                        type_args.len()
                    ),
                    Some(callee),
                );
            }
            let actuals = args
                .iter()
                .map(|arg| self.check_expr(arg))
                .collect::<Vec<_>>();
            let mut substitutions = HashMap::new();
            for (parameter, explicit) in type_params.iter().zip(type_args) {
                substitutions.insert(parameter.name.clone(), explicit.clone());
            }
            for (expected, actual) in params.iter().zip(&actuals) {
                infer_generic_types(expected, actual, &mut substitutions);
            }
            for parameter in &type_params {
                if !substitutions.contains_key(&parameter.name) {
                    self.error(
                        "E0282",
                        format!(
                            "cannot infer type parameter `{}` for `{callee}`",
                            parameter.name
                        ),
                        Some(callee),
                    );
                }
                if let (Some(constraint), Some(actual)) =
                    (&parameter.constraint, substitutions.get(&parameter.name))
                {
                    if !self.is_assignable(constraint, &ValueType::Known(actual.clone())) {
                        self.error(
                            "E0277",
                            format!("type `{actual}` does not satisfy constraint `{constraint}`"),
                            Some(callee),
                        );
                    }
                }
            }
            for (index, (expected, actual)) in params.iter().zip(&actuals).enumerate() {
                let expected = substitute_generics(expected, &substitutions);
                if !self.is_assignable(&expected, actual) {
                    self.error("E0308", format!("type mismatch for argument {} of `{callee}`: expected `{expected}`, found `{}`", index + 1, actual.display()), Some(callee));
                }
            }
            return ValueType::Known(substitute_generics(&ret, &substitutions));
        }
        let ValueType::Known(Type::Function { params, ret }) = callee_ty else {
            for arg in args {
                self.check_expr(arg);
            }
            if !matches!(callee_ty, ValueType::Unknown | ValueType::Error) {
                self.error("E0618", format!("`{callee}` is not callable"), Some(callee));
            }
            return if matches!(callee_ty, ValueType::Unknown) {
                ValueType::Unknown
            } else {
                ValueType::Error
            };
        };

        if args.len() != params.len() {
            self.error(
                "E0061",
                format!(
                    "function `{callee}` expects {} argument(s), but {} were provided",
                    params.len(),
                    args.len()
                ),
                Some(callee),
            );
        }
        for (index, arg) in args.iter().enumerate() {
            let actual = self.check_expr(arg);
            if let Some(expected) = params.get(index) {
                let label = format!("argument {} of `{callee}`", index + 1);
                if !self.is_assignable(expected, &actual) {
                    self.error(
                        "E0308",
                        format!(
                            "type mismatch for `{label}`: expected `{expected}`, found `{}`",
                            actual.display()
                        ),
                        expression_subject(arg).or(Some(callee)),
                    );
                }
            }
        }
        ValueType::Known(*ret)
    }

    fn check_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
        optional: bool,
    ) -> ValueType {
        if matches!(object, Expr::Ident(name) if name == "console") {
            if !matches!(method, "log" | "error" | "warn") {
                self.error(
                    "E0599",
                    format!("unknown console method `{method}`"),
                    Some(method),
                );
            }
            for arg in args {
                let ty = self.check_expr(arg);
                if !is_console_value(&ty) {
                    self.error(
                        "E0277",
                        format!("console output does not support type `{}`", ty.display()),
                        expression_subject(arg),
                    );
                }
            }
            return ValueType::Known(Type::Void);
        }

        let object_ty = self.check_expr(object);
        if let ValueType::Known(Type::Array(element)) = &object_ty {
            let element = element.as_ref();
            let (minimum, maximum, return_type, mutates) = match method {
                "push" | "unshift" => (0, usize::MAX, Type::I64, true),
                "reverse" => (0, 0, Type::Array(Box::new(element.clone())), true),
                "includes" => (1, 1, Type::Bool, false),
                "indexOf" | "lastIndexOf" => (1, 1, Type::I64, false),
                "slice" => (0, 2, Type::Array(Box::new(element.clone())), false),
                "concat" => (1, 1, Type::Array(Box::new(element.clone())), false),
                "fill" => (1, 3, Type::Array(Box::new(element.clone())), true),
                "copyWithin" => (2, 3, Type::Array(Box::new(element.clone())), true),
                "toReversed" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "with" => (2, 2, Type::Array(Box::new(element.clone())), false),
                "join" if matches!(element, Type::Str) => (0, 1, Type::Str, false),
                "join" => {
                    self.error(
                        "E0277",
                        "`join` currently requires a `string[]` receiver".to_string(),
                        Some(method),
                    );
                    (0, 1, Type::Str, false)
                }
                _ => {
                    self.error(
                        "E0599",
                        format!(
                            "no method named `{method}` for type `{object_ty_display}`",
                            object_ty_display = object_ty.display()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            if mutates {
                if let Expr::Ident(name) = object {
                    if self.lookup(name).is_some_and(|symbol| !symbol.mutable) {
                        self.error(
                            "E0384",
                            format!(
                                "cannot call mutating method `{method}` on immutable array `{name}`"
                            ),
                            Some(name),
                        );
                    }
                }
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                let expected = match method {
                    "push" | "unshift" => Some(element.clone()),
                    "includes" | "indexOf" | "lastIndexOf" | "fill" => {
                        (index == 0).then(|| element.clone())
                    }
                    "concat" => None,
                    "with" => (index == 1).then(|| element.clone()),
                    "join" => Some(Type::Str),
                    _ => None,
                };
                if method == "concat" {
                    self.require_assignable(
                        &Type::Array(Box::new(element.clone())),
                        &actual,
                        method,
                        "E0308",
                    );
                } else if let Some(expected) = expected {
                    self.require_assignable(&expected, &actual, method, "E0308");
                } else {
                    self.require_assignable(&Type::I64, &actual, method, "E0308");
                }
            }
            return ValueType::Known(return_type);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpRouter") {
            let handler = Type::Function {
                params: vec![Type::Ref(Box::new(Type::Named("HttpRequest".to_string())))],
                ret: Box::new(Type::Named("HttpResponse".to_string())),
            };
            let expected = match method {
                "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "connect"
                | "trace" | "all" => Some(vec![Type::Str, handler]),
                "fallback" => Some(vec![handler]),
                "cors" => Some(vec![Type::Named("CorsOptions".to_string())]),
                "listen" => Some(vec![Type::I32]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpRouter`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if args.len() != expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} argument(s), but {} were provided",
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            return ValueType::Known(Type::Void);
        }
        for arg in args {
            self.check_expr(arg);
        }
        if optional
            && !matches!(
                object_ty,
                ValueType::Known(Type::Optional(_)) | ValueType::Unknown
            )
        {
            self.error(
                "E0277",
                format!(
                    "optional chaining requires an optional value, found `{}`",
                    object_ty.display()
                ),
                expression_subject(object),
            );
        }
        self.error(
            "E0599",
            format!(
                "no method named `{method}` for type `{}`",
                object_ty.display()
            ),
            Some(method),
        );
        ValueType::Error
    }

    fn check_narrowed_block(
        &mut self,
        statements: &[Stmt],
        narrowing: Option<&(String, bool)>,
        then_branch: bool,
    ) {
        self.push_scope();
        if let Some((name, non_null_in_then)) = narrowing {
            if *non_null_in_then == then_branch {
                if let Some(symbol) = self.lookup(name).cloned() {
                    if let ValueType::Known(Type::Optional(inner)) = symbol.ty.clone() {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::Known(*inner),
                                ..symbol
                            },
                        );
                    }
                }
            }
        }
        for statement in statements {
            self.check_stmt(statement);
        }
        self.pop_scope();
    }

    fn numeric_result(
        &mut self,
        operator: &str,
        left: &ValueType,
        right: &ValueType,
        left_expr: &Expr,
        right_expr: &Expr,
    ) -> ValueType {
        if !is_numeric(left) || !is_numeric(right) {
            return self.binary_mismatch(operator, left, right, left_expr, right_expr);
        }
        match (left, right) {
            (ValueType::IntegerLiteral, ValueType::IntegerLiteral) => ValueType::Known(Type::I32),
            (ValueType::FloatLiteral, ValueType::FloatLiteral) => ValueType::Known(Type::F64),
            (ValueType::Known(left), ValueType::Known(right))
                if transparent_type(left) == transparent_type(right) =>
            {
                ValueType::Known(transparent_type(left).clone())
            }
            (ValueType::Known(ty), ValueType::IntegerLiteral)
            | (ValueType::IntegerLiteral, ValueType::Known(ty))
                if is_integer_type(transparent_type(ty)) =>
            {
                ValueType::Known(transparent_type(ty).clone())
            }
            (ValueType::Known(ty), ValueType::FloatLiteral)
            | (ValueType::FloatLiteral, ValueType::Known(ty))
                if is_float_type(transparent_type(ty)) =>
            {
                ValueType::Known(transparent_type(ty).clone())
            }
            (ValueType::Unknown, _) | (_, ValueType::Unknown) => ValueType::Unknown,
            (ValueType::Error, _) | (_, ValueType::Error) => ValueType::Error,
            _ => self.binary_mismatch(operator, left, right, left_expr, right_expr),
        }
    }

    fn binary_mismatch(
        &mut self,
        operator: &str,
        left: &ValueType,
        right: &ValueType,
        _left_expr: &Expr,
        right_expr: &Expr,
    ) -> ValueType {
        self.error(
            "E0369",
            format!(
                "operator `{operator}` cannot be applied to `{}` and `{}`",
                left.display(),
                right.display()
            ),
            expression_subject(right_expr),
        );
        ValueType::Error
    }

    fn check_compound_assignment(
        &mut self,
        name: &str,
        target: &Type,
        value: &ValueType,
        op: &crate::ast::AssignOp,
    ) {
        if matches!(
            op,
            crate::ast::AssignOp::AndAssign | crate::ast::AssignOp::OrAssign
        ) {
            if !matches!(target, Type::Bool) {
                self.error(
                    "E0368",
                    format!("logical assignment is not supported for `{name}`"),
                    Some(name),
                );
                return;
            }
            self.require_assignable(&Type::Bool, value, name, "E0308");
            return;
        }
        if matches!(op, crate::ast::AssignOp::NullCoalesceAssign) {
            if !matches!(target, Type::Optional(_)) {
                self.error(
                    "E0368",
                    format!("nullish assignment is not supported for `{name}`"),
                    Some(name),
                );
                return;
            }
            self.require_assignable(target, value, name, "E0308");
            return;
        }
        if matches!(op, crate::ast::AssignOp::AddAssign)
            && is_string(&ValueType::known(target))
            && is_string(value)
        {
            return;
        }
        if !is_numeric(&ValueType::known(target)) || !is_numeric(value) {
            self.error(
                "E0368",
                format!("compound assignment is not supported for `{name}`"),
                Some(name),
            );
            return;
        }
        self.require_assignable(target, value, name, "E0308");
    }

    fn require_assignable(
        &mut self,
        expected: &Type,
        actual: &ValueType,
        subject: &str,
        code: &'static str,
    ) {
        if !self.is_assignable(expected, actual) {
            self.error(
                code,
                format!(
                    "type mismatch for `{subject}`: expected `{expected}`, found `{}`",
                    actual.display()
                ),
                Some(subject),
            );
        }
    }

    fn require_bool(&mut self, actual: &ValueType, context: &str) {
        if !self.is_assignable(&Type::Bool, actual) {
            self.error(
                "E0308",
                format!(
                    "{context} must have type `bool`, found `{}`",
                    actual.display()
                ),
                expression_subject_name(context),
            );
        }
    }

    fn read_symbol(&mut self, name: &str) -> ValueType {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(symbol) = scope.get_mut(name) {
                symbol.used = true;
                return symbol.ty.clone();
            }
        }
        if let Some(ty) = native_function_type(name) {
            return ValueType::Known(ty);
        }
        self.error(
            "E0425",
            format!("use of undeclared identifier `{name}`"),
            Some(name),
        );
        ValueType::Error
    }

    fn is_assignable(&self, expected: &Type, actual: &ValueType) -> bool {
        if let Type::Named(name) = transparent_type(expected) {
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Known(Type::Named(actual)) => actual == name,
                ValueType::Object(values) => self.interfaces.get(name).is_some_and(|fields| {
                    fields.len() == values.len()
                        && fields.iter().all(|field| {
                            values
                                .iter()
                                .find(|(candidate, _)| candidate == &field.name)
                                .is_some_and(|(_, value)| self.is_assignable(&field.ty, value))
                        })
                }),
                _ => false,
            };
        }
        if let Type::Array(element) = transparent_type(expected) {
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Array(values) => values
                    .iter()
                    .all(|value| self.is_assignable(element, value)),
                ValueType::Known(Type::Array(actual)) => {
                    transparent_type(element) == transparent_type(actual)
                }
                _ => false,
            };
        }
        is_assignable(expected, actual)
    }

    fn declare(&mut self, name: &str, symbol: Symbol) {
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            self.error(
                "E0428",
                format!("identifier `{name}` is declared more than once in this scope"),
                Some(name),
            );
        } else {
            scope.insert(name.to_string(), symbol);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Symbol> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn report_unused_imports(&mut self) {
        let unused = self
            .scopes
            .first()
            .into_iter()
            .flat_map(|scope| scope.iter())
            .filter(|(_, symbol)| symbol.kind == SymbolKind::Import && !symbol.used)
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        for name in unused {
            self.warning("W0001", format!("unused import `{name}`"), Some(&name));
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn error(&mut self, code: &'static str, message: String, subject: Option<&str>) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Error,
            message,
            subject: subject.map(str::to_string),
        });
    }

    fn warning(&mut self, code: &'static str, message: String, subject: Option<&str>) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Warning,
            message,
            subject: subject.map(str::to_string),
        });
    }
}

fn native_function_type(name: &str) -> Option<Type> {
    match name {
        "__rsts_fs_readFileSync" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        "__rsts_fs_writeFileSync" => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__rsts_http_serve" => Some(Type::Function {
            params: vec![
                Type::I32,
                Type::Function {
                    params: vec![Type::Ref(Box::new(Type::Named("HttpRequest".to_string())))],
                    ret: Box::new(Type::Named("HttpResponse".to_string())),
                },
            ],
            ret: Box::new(Type::Void),
        }),
        "__rsts_http_createRouter" => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        _ => None,
    }
}

fn transparent_type(ty: &Type) -> &Type {
    match ty {
        Type::Ref(inner) | Type::MutRef(inner) => transparent_type(inner),
        _ => ty,
    }
}

fn is_assignable(expected: &Type, actual: &ValueType) -> bool {
    match actual {
        ValueType::Error | ValueType::Unknown => true,
        ValueType::IntegerLiteral => is_integer_type(transparent_type(expected)),
        ValueType::FloatLiteral => is_float_type(transparent_type(expected)),
        ValueType::Null => matches!(expected, Type::Optional(_)),
        ValueType::Known(actual) => match expected {
            Type::Optional(inner) => transparent_type(inner) == transparent_type(actual),
            _ => transparent_type(expected) == transparent_type(actual),
        },
        ValueType::Object(_) | ValueType::Array(_) => false,
    }
}

fn types_overlap(left: &ValueType, right: &ValueType) -> bool {
    match (left, right) {
        (ValueType::Error | ValueType::Unknown, _) | (_, ValueType::Error | ValueType::Unknown) => {
            true
        }
        (ValueType::Null, ValueType::Known(Type::Optional(_)))
        | (ValueType::Known(Type::Optional(_)), ValueType::Null)
        | (ValueType::Null, ValueType::Null) => true,
        (ValueType::IntegerLiteral, other) | (other, ValueType::IntegerLiteral) => {
            is_numeric(other)
        }
        (ValueType::FloatLiteral, other) | (other, ValueType::FloatLiteral) => is_numeric(other),
        (ValueType::Known(left), ValueType::Known(right)) => {
            transparent_type(left) == transparent_type(right)
        }
        (ValueType::Array(left), ValueType::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| types_overlap(left, right))
        }
        _ => false,
    }
}

fn transparent_value_type(value: &ValueType) -> Option<&Type> {
    match value {
        ValueType::Known(ty) => Some(transparent_type(ty)),
        _ => None,
    }
}

fn infer_generic_types(
    expected: &Type,
    actual: &ValueType,
    substitutions: &mut HashMap<String, Type>,
) {
    let actual = match actual {
        ValueType::Known(ty) => Some(ty.clone()),
        ValueType::IntegerLiteral => Some(Type::I32),
        ValueType::FloatLiteral => Some(Type::F64),
        _ => None,
    };
    match (expected, actual) {
        (Type::Generic(name), Some(actual)) => {
            substitutions.entry(name.clone()).or_insert(actual);
        }
        (Type::Array(expected), Some(Type::Array(actual)))
        | (Type::Ref(expected), Some(Type::Ref(actual)))
        | (Type::MutRef(expected), Some(Type::MutRef(actual)))
        | (Type::Optional(expected), Some(Type::Optional(actual))) => {
            infer_generic_types(expected, &ValueType::Known(*actual), substitutions);
        }
        _ => {}
    }
}

fn substitute_generics(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_generics(inner, substitutions))),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_generics(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_generics(inner, substitutions))),
        Type::Optional(inner) => {
            Type::Optional(Box::new(substitute_generics(inner, substitutions)))
        }
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|param| substitute_generics(param, substitutions))
                .collect(),
            ret: Box::new(substitute_generics(ret, substitutions)),
        },
        _ => ty.clone(),
    }
}

fn infer_array_element_type(values: &[ValueType]) -> Option<Type> {
    let first = values.first()?;
    let inferred = match first {
        ValueType::IntegerLiteral => Type::I32,
        ValueType::FloatLiteral => Type::F64,
        ValueType::Known(ty) => ty.clone(),
        _ => return None,
    };
    values
        .iter()
        .all(|value| is_assignable(&inferred, value))
        .then_some(inferred)
}

fn is_numeric(ty: &ValueType) -> bool {
    matches!(ty, ValueType::IntegerLiteral | ValueType::FloatLiteral)
        || matches!(ty, ValueType::Known(known) if is_numeric_type(transparent_type(known)))
        || matches!(ty, ValueType::Unknown | ValueType::Error)
}

fn is_numeric_type(ty: &Type) -> bool {
    is_integer_type(ty) || is_float_type(ty)
}

fn is_integer_type(ty: &Type) -> bool {
    matches!(ty, Type::I32 | Type::I64)
}

fn is_float_type(ty: &Type) -> bool {
    matches!(ty, Type::F32 | Type::F64)
}

fn is_string(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Known(known) if matches!(transparent_type(known), Type::Str))
}

fn is_console_value(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Unknown | ValueType::Error)
        || is_numeric(ty)
        || is_string(ty)
        || matches!(ty, ValueType::Known(known) if matches!(transparent_type(known), Type::Bool))
}

fn is_template_value(ty: &ValueType) -> bool {
    is_console_value(ty) || matches!(ty, ValueType::Null)
}

fn expression_subject(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Ident(name) | Expr::Borrow { name, .. } => Some(name),
        Expr::FnCall { callee, .. } => Some(callee),
        _ => None,
    }
}

fn expression_subject_name(context: &str) -> Option<&str> {
    context.split_whitespace().last()
}

fn null_narrowing(condition: &Expr) -> Option<(String, bool)> {
    let Expr::BinOp {
        op, left, right, ..
    } = condition
    else {
        return None;
    };
    let name = match (left.as_ref(), right.as_ref()) {
        (Expr::Ident(name), Expr::Null) | (Expr::Null, Expr::Ident(name)) => name.clone(),
        _ => return None,
    };
    match op {
        BinOp::Neq => Some((name, true)),
        BinOp::Eq => Some((name, false)),
        _ => None,
    }
}

fn block_always_returns(body: &[Stmt]) -> bool {
    body.last().is_some_and(stmt_always_returns)
}

fn stmt_always_returns(statement: &Stmt) -> bool {
    match statement {
        Stmt::Return(_) => true,
        Stmt::Expr(Expr::If {
            then_block,
            else_block: Some(else_block),
            ..
        }) => block_always_returns(then_block) && block_always_returns(else_block),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Token;
    use crate::parser::Parser;
    use logos::Logos;

    fn diagnostics(source: &str) -> Vec<CheckDiagnostic> {
        let tokens = Token::lexer(source).collect::<Result<Vec<_>, _>>().unwrap();
        let program = Parser::new(tokens).parse_program().unwrap();
        TypeChecker::new().check_program(&program)
    }

    fn assert_error(source: &str, code: &str) {
        let diagnostics = diagnostics(source);
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == code),
            "expected {code}, got {diagnostics:#?}"
        );
    }

    #[test]
    fn accepts_well_typed_program() {
        let source = r#"
            const add = (left: i32, right: i32): i32 => left + right;
            const result: i32 = add(20, 22);
            console.log(result);
        "#;
        assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
    }

    #[test]
    fn rejects_variable_type_mismatch() {
        assert_error("const age: i32 = \"twenty\";", "E0308");
    }

    #[test]
    fn rejects_invalid_binary_operands() {
        assert_error("const result: bool = 10 + false;", "E0369");
    }

    #[test]
    fn rejects_wrong_call_arity_and_argument_type() {
        let source = r#"
            const add = (a: i32, b: i32): i32 => a + b;
            add("10");
        "#;
        assert_error(source, "E0061");
        assert_error(source, "E0308");
    }

    #[test]
    fn rejects_wrong_return_type() {
        assert_error("const greet = (): i32 => { return \"hello\"; };", "E0308");
    }

    #[test]
    fn rejects_missing_return_path() {
        assert_error("const value = (): i32 => { const x: i32 = 1; };", "E0310");
    }

    #[test]
    fn rejects_undeclared_identifier() {
        assert_error("missing();", "E0425");
    }

    #[test]
    fn rejects_duplicate_declaration_in_scope() {
        assert_error(
            "const main = (): void => { const x: i32 = 1; const x: i32 = 2; };",
            "E0428",
        );
    }
}
