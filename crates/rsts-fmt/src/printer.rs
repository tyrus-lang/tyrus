use rsts_core::ast::*;

use crate::config::Config;

pub struct Printer {
    pub config: Config,
    buf: String,
    indent: usize,
    line_len: usize,
}

impl Printer {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            buf: String::new(),
            indent: 0,
            line_len: 0,
        }
    }

    pub fn into_string(self) -> String {
        self.buf
    }

    fn indent_str(&self) -> String {
        self.config.indent_string()
    }

    fn push(&mut self, s: &str) {
        self.buf.push_str(s);
        self.line_len += s.len();
    }

    fn newline(&mut self) {
        self.buf.push('\n');
        self.line_len = 0;
        let indent = self.indent_str();
        for _ in 0..self.indent {
            self.buf.push_str(&indent);
            self.line_len += indent.len();
        }
    }

    fn newline_dedent(&mut self) {
        self.indent = self.indent.saturating_sub(1);
        self.newline();
    }

    fn newline_indent(&mut self) {
        self.indent += 1;
        self.newline();
    }

    fn push_space(&mut self) {
        if self.config.bracket_spacing {
            self.push(" ");
        }
    }

    // ── Program ───────────────────────────────────────────────────────────────

    pub fn print_program(&mut self, program: &Program) {
        let mut first = true;
        for import in &program.imports {
            if !first {
                self.newline();
            }
            first = false;
            self.print_import(import);
        }
        if !program.imports.is_empty() && !program.items.is_empty() {
            if matches!(self.config.blank_lines, crate::config::BlankLines::Collapse) {
                self.newline();
                self.newline();
            } else {
                self.newline();
            }
            first = true;
        }
        for item in &program.items {
            if !first {
                self.newline();
            }
            first = false;
            let exported = program.exports.iter().any(|e| match item {
                Item::FnDecl { name, .. }
                | Item::InterfaceDecl { name, .. }
                | Item::Stmt(Stmt::VarDecl { name, .. }) => e == name,
                _ => false,
            });
            self.print_item(item, exported);
        }
        if !first && self.config.final_newline {
            self.newline();
        }
    }

    // ── Import ─────────────────────────────────────────────────────────────────

    fn print_import(&mut self, import: &ImportDecl) {
        self.push("import { ");
        let mut first = true;
        for spec in &import.specifiers {
            if !first {
                self.push(", ");
            }
            first = false;
            if spec.imported == spec.local {
                self.push(&spec.imported);
            } else {
                self.push(&spec.imported);
                self.push(" as ");
                self.push(&spec.local);
            }
        }
        self.push(" } from \"");
        self.push(&import.source);
        self.push("\";");
    }

    // ── Items ─────────────────────────────────────────────────────────────────

    fn print_item(&mut self, item: &Item, exported: bool) {
        if exported {
            self.push("export ");
        }
        match item {
            Item::InterfaceDecl { name, fields } => {
                self.print_interface(name, fields);
            }
            Item::FnDecl {
                name,
                type_params,
                params,
                ret_type,
                body,
            } => {
                self.push("const ");
                self.push(name);
                self.push(" = ");
                self.print_type_params(type_params);
                self.push("(");
                self.print_params(params);
                self.push("): ");
                self.print_type(ret_type);
                self.push(" =>");
                self.push_space();
                if body.is_empty() {
                    self.push("{}");
                } else {
                    self.push("{");
                    self.print_body(body);
                    self.newline();
                    self.push("}");
                }
                self.push(";");
            }
            Item::Stmt(stmt) => {
                self.print_stmt(stmt, true);
            }
        }
    }

    fn print_interface(&mut self, name: &str, fields: &[Field]) {
        self.push("interface ");
        self.push(name);
        self.push_space();
        self.push("{");
        if fields.is_empty() {
            self.push(" }");
            return;
        }
        self.newline_indent();
        let mut first = true;
        for field in fields {
            if !first {
                self.push(";");
                self.newline();
            }
            first = false;
            self.push(&field.name);
            self.push(": ");
            self.print_type(&field.ty);
        }
        self.push(";");
        self.newline_dedent();
        self.push("}");
    }

    // ── Type ──────────────────────────────────────────────────────────────────

    fn print_type(&mut self, ty: &Type) {
        match ty {
            Type::Infer => self.push("/* inferred */"),
            Type::I32 => self.push("i32"),
            Type::I64 => self.push("i64"),
            Type::F32 => self.push("f32"),
            Type::F64 => self.push("f64"),
            Type::Bool => self.push("bool"),
            Type::Str => self.push("string"),
            Type::Void => self.push("void"),
            Type::Named(name) | Type::Generic(name) => self.push(name),
            Type::Array(element) => {
                self.print_type(element);
                self.push("[]");
            }
            Type::Ref(t) => {
                self.push("&");
                self.print_type(t);
            }
            Type::MutRef(t) => {
                self.push("&mut ");
                self.print_type(t);
            }
            Type::Optional(t) => {
                self.print_type(t);
                self.push("?");
            }
            Type::Function { params, ret } => {
                self.push("(");
                let mut first = true;
                for param in params {
                    if !first {
                        self.push(", ");
                    }
                    first = false;
                    self.print_type(param);
                }
                self.push(") => ");
                self.print_type(ret);
            }
            Type::GenericFunction {
                type_params,
                params,
                ret,
            } => {
                self.print_type_params_list(type_params);
                self.push("(");
                let mut first = true;
                for param in params {
                    if !first {
                        self.push(", ");
                    }
                    first = false;
                    self.print_type(param);
                }
                self.push(") => ");
                self.print_type(ret);
            }
        }
    }

    fn print_type_params(&mut self, type_params: &[TypeParam]) {
        if type_params.is_empty() {
            return;
        }
        self.push("<");
        let mut first = true;
        for tp in type_params {
            if !first {
                self.push(", ");
            }
            first = false;
            self.push(&tp.name);
            if let Some(constraint) = &tp.constraint {
                self.push(" extends ");
                self.print_type(constraint);
            }
        }
        self.push(">");
    }

    fn print_type_params_list(&mut self, type_params: &[TypeParam]) {
        if type_params.is_empty() {
            return;
        }
        self.push("<");
        let mut first = true;
        for tp in type_params {
            if !first {
                self.push(", ");
            }
            first = false;
            self.push(&tp.name);
            if let Some(constraint) = &tp.constraint {
                self.push(" extends ");
                self.print_type(constraint);
            }
        }
        self.push(">");
    }

    fn print_params(&mut self, params: &[Param]) {
        let mut first = true;
        for param in params {
            if !first {
                self.push(", ");
            }
            first = false;
            if param.mutable {
                self.push("mut ");
            }
            self.push(&param.name);
            self.push(": ");
            self.print_type(&param.ty);
        }
    }

    // ── Statements ────────────────────────────────────────────────────────────

    fn print_stmt(&mut self, stmt: &Stmt, top_level: bool) {
        match stmt {
            Stmt::VarDecl {
                mutable,
                name,
                ty,
                value,
            } => {
                if *mutable {
                    self.push("let ");
                } else {
                    self.push("const ");
                }
                self.push(name);
                self.push(": ");
                self.print_type(ty);
                self.push(" = ");
                self.print_expr(value);
                if top_level {
                    self.push(";");
                }
            }
            Stmt::Assign { name, op, value } => {
                self.push(name);
                self.push(Self::assign_op_str(op));
                self.print_expr(value);
                if top_level {
                    self.push(";");
                }
            }
            Stmt::IndexAssign { name, index, value } => {
                self.push(name);
                self.push("[");
                self.print_expr(index);
                self.push("] = ");
                self.print_expr(value);
                if !top_level {
                    self.push(";");
                }
            }
            Stmt::Return(expr) => {
                self.push("return");
                if let Some(e) = expr {
                    self.push(" ");
                    self.print_expr(e);
                }
                self.push(";");
            }
            Stmt::Break => self.push("break;"),
            Stmt::Continue => self.push("continue;"),
            Stmt::While { cond, body } => {
                self.push("while (");
                self.print_expr(cond);
                self.push(")");
                self.push_space();
                self.push("{");
                self.print_body(body);
                self.newline();
                self.push("}");
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push("for (");
                self.print_stmt(init, false);
                self.push("; ");
                self.print_expr(cond);
                self.push("; ");
                self.print_stmt(update, false);
                self.push(")");
                self.push_space();
                self.push("{");
                self.print_body(body);
                self.newline();
                self.push("}");
            }
            Stmt::Expr(expr) => {
                let is_if = matches!(expr, Expr::If { .. });
                self.print_expr(expr);
                if top_level && !is_if {
                    self.push(";");
                }
            }
        }
    }

    fn print_body(&mut self, stmts: &[Stmt]) {
        if stmts.is_empty() {
            return;
        }
        self.indent += 1;
        for (i, stmt) in stmts.iter().enumerate() {
            if i > 0 && (self.is_control_stmt(stmt) || self.is_control_stmt(&stmts[i - 1])) {
                self.buf.push('\n');
                self.line_len = 0;
            }
            self.newline();
            self.print_stmt(stmt, true);
        }
        self.indent -= 1;
    }

    fn is_control_stmt(&self, stmt: &Stmt) -> bool {
        matches!(
            stmt,
            Stmt::While { .. } | Stmt::For { .. } | Stmt::Expr(Expr::If { .. })
        )
    }

    fn assign_op_str(op: &AssignOp) -> &'static str {
        match op {
            AssignOp::Assign => " = ",
            AssignOp::AddAssign => " += ",
            AssignOp::SubAssign => " -= ",
            AssignOp::MulAssign => " *= ",
            AssignOp::DivAssign => " /= ",
            AssignOp::ModAssign => " %= ",
            AssignOp::PowAssign => " **= ",
            AssignOp::AndAssign => " &&= ",
            AssignOp::OrAssign => " ||= ",
            AssignOp::NullCoalesceAssign => " ??= ",
        }
    }

    // ── Expressions ───────────────────────────────────────────────────────────

    fn print_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::StrLit(s) => self.print_str_lit(s),
            Expr::TemplateLit(parts) => self.print_template_lit(parts),
            Expr::IntLit(n) => self.push(&n.to_string()),
            Expr::FloatLit(n) => {
                let s = format(n);
                self.push(&s);
            }
            Expr::BoolLit(true) => self.push("true"),
            Expr::BoolLit(false) => self.push("false"),
            Expr::Null => self.push("null"),
            Expr::ObjectLit(fields) => {
                self.print_object_lit(fields);
            }
            Expr::ArrayLit(elements) => {
                self.print_array_lit(elements);
            }
            Expr::Ident(name) => self.push(name),
            Expr::FieldAccess { object, field } => {
                self.print_expr(object);
                self.push(".");
                self.push(field);
            }
            Expr::IndexAccess { object, index } => {
                self.print_expr(object);
                self.push("[");
                self.print_expr(index);
                self.push("]");
            }
            Expr::BinOp { op, left, right } => {
                self.print_binop(op, left, right);
            }
            Expr::Not(inner) => {
                self.push("!");
                self.print_expr(inner);
            }
            Expr::Neg(inner) => {
                self.push("-");
                self.print_expr(inner);
            }
            Expr::PrefixIncr(inner) => {
                self.push("++");
                self.print_expr(inner);
            }
            Expr::PrefixDecr(inner) => {
                self.push("--");
                self.print_expr(inner);
            }
            Expr::PostfixIncr(inner) => {
                self.print_expr(inner);
                self.push("++");
            }
            Expr::PostfixDecr(inner) => {
                self.print_expr(inner);
                self.push("--");
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.print_expr(cond);
                self.push(" ? ");
                self.print_expr(then_expr);
                self.push(" : ");
                self.print_expr(else_expr);
            }
            Expr::Borrow { mutable, name } => {
                if *mutable {
                    self.push("&mut ");
                } else {
                    self.push("&");
                }
                self.push(name);
            }
            Expr::Unwrap(inner) => {
                self.print_expr(inner);
                self.push("!");
            }
            Expr::OptionalMethodCall {
                object,
                method,
                args,
            } => {
                self.print_expr(object);
                self.push("?.");
                self.push(method);
                self.push("(");
                self.print_expr_list(args);
                self.push(")");
            }
            Expr::MethodCall {
                object,
                method,
                args,
            } => {
                self.print_expr(object);
                self.push(".");
                self.push(method);
                self.push("(");
                self.print_expr_list(args);
                self.push(")");
            }
            Expr::FnCall {
                callee,
                type_args,
                args,
            } => {
                self.push(callee);
                if !type_args.is_empty() {
                    self.push("<");
                    let mut first = true;
                    for ta in type_args {
                        if !first {
                            self.push(", ");
                        }
                        first = false;
                        self.print_type(ta);
                    }
                    self.push(">");
                }
                self.push("(");
                self.print_expr_list(args);
                self.push(")");
            }
            Expr::ArrowFn {
                type_params,
                params,
                ret_type,
                body,
            } => {
                self.print_type_params(type_params);
                self.push("(");
                self.print_params(params);
                self.push("): ");
                self.print_type(ret_type);
                self.push(" =>");
                self.push_space();
                if body.is_empty() {
                    self.push("{}");
                } else {
                    self.push("{");
                    self.print_body(body);
                    self.newline();
                    self.push("}");
                }
            }
            Expr::If {
                cond,
                then_block,
                else_block,
            } => {
                self.push("if (");
                self.print_expr(cond);
                self.push(")");
                self.push_space();
                self.push("{");
                self.print_body(then_block);
                self.newline();
                self.push("}");
                if let Some(else_body) = else_block {
                    if else_body.len() == 1 {
                        if let Stmt::Expr(inner_if) = &else_body[0] {
                            self.push(" else ");
                            self.print_expr(inner_if);
                            return;
                        }
                    }
                    self.push(" else {");
                    self.print_body(else_body);
                    self.newline();
                    self.push("}");
                }
            }
        }
    }

    fn print_str_lit(&mut self, s: &str) {
        let quote = match self.config.quote_style {
            crate::config::QuoteStyle::Single => '\'',
            crate::config::QuoteStyle::Double => '"',
        };
        self.push(&encode_string(s, quote));
    }

    fn print_template_lit(&mut self, parts: &[TemplatePart]) {
        self.push("`");
        for part in parts {
            match part {
                TemplatePart::Text(t) => self.push(t),
                TemplatePart::Expr(e) => {
                    self.push("${");
                    self.print_expr(e);
                    self.push("}");
                }
            }
        }
        self.push("`");
    }

    fn print_expr_list(&mut self, args: &[Expr]) {
        let mut first = true;
        for arg in args {
            if !first {
                self.push(", ");
            }
            first = false;
            self.print_expr(arg);
        }
    }

    fn print_binop(&mut self, op: &BinOp, left: &Expr, right: &Expr) {
        let prec = binop_precedence(op);
        let left_paren = needs_parens_left(left, prec);
        let right_paren = needs_parens_right(right, prec, is_right_assoc(op));

        if left_paren {
            self.push("(");
        }
        self.print_expr(left);
        if left_paren {
            self.push(")");
        }

        self.push(" ");
        self.push(binop_str(op));
        self.push(" ");

        if right_paren {
            self.push("(");
        }
        self.print_expr(right);
        if right_paren {
            self.push(")");
        }
    }

    fn print_array_lit(&mut self, elements: &[Expr]) {
        self.push("[");
        if elements.is_empty() {
            self.push("]");
            return;
        }
        if self.should_expand_array(elements) {
            self.newline_indent();
            let mut first = true;
            for elem in elements {
                if !first {
                    self.push(",");
                    self.newline();
                }
                first = false;
                self.print_expr(elem);
            }
            if self.has_trailing_comma() {
                self.push(",");
            }
            self.newline_dedent();
            self.push("]");
        } else {
            self.push_space();
            let mut first = true;
            for elem in elements {
                if !first {
                    self.push(", ");
                }
                first = false;
                self.print_expr(elem);
            }
            self.push_space();
            self.push("]");
        }
    }

    fn print_object_lit(&mut self, fields: &[(String, Expr)]) {
        self.push("{");
        if fields.is_empty() {
            self.push(" }");
            return;
        }
        if self.should_expand_object(fields) {
            self.newline_indent();
            let mut first = true;
            for (key, val) in fields {
                if !first {
                    self.push(",");
                    self.newline();
                }
                first = false;
                self.push(key);
                self.push(": ");
                self.print_expr(val);
            }
            if self.has_trailing_comma() {
                self.push(",");
            }
            self.newline_dedent();
            self.push("}");
        } else {
            self.push_space();
            let mut first = true;
            for (key, val) in fields {
                if !first {
                    self.push(", ");
                }
                first = false;
                self.push(key);
                self.push(": ");
                self.print_expr(val);
            }
            self.push_space();
            self.push("}");
        }
    }

    fn has_trailing_comma(&self) -> bool {
        matches!(
            self.config.trailing_comma,
            crate::config::TrailingComma::Es5 | crate::config::TrailingComma::All
        )
    }

    fn should_expand_array(&self, elements: &[Expr]) -> bool {
        match self.config.array_expand {
            crate::config::LiteralExpand::ExpandAll => elements.len() > 1,
            crate::config::LiteralExpand::Simple => {
                elements.len() > 1 && elements.iter().any(|e| self.is_complex_expr(e))
            }
        }
    }

    fn should_expand_object(&self, fields: &[(String, Expr)]) -> bool {
        match self.config.object_expand {
            crate::config::LiteralExpand::ExpandAll => fields.len() > 1,
            crate::config::LiteralExpand::Simple => {
                fields.len() > 1 && fields.iter().any(|(_, v)| self.is_complex_expr(v))
            }
        }
    }

    fn is_complex_expr(&self, expr: &Expr) -> bool {
        matches!(
            expr,
            Expr::FnCall { .. }
                | Expr::MethodCall { .. }
                | Expr::ObjectLit(..)
                | Expr::ArrayLit(..)
                | Expr::TemplateLit(..)
                | Expr::BinOp { .. }
                | Expr::ArrowFn { .. }
                | Expr::If { .. }
                | Expr::OptionalMethodCall { .. }
                | Expr::Unwrap(..)
                | Expr::PrefixIncr(..)
                | Expr::PrefixDecr(..)
                | Expr::PostfixIncr(..)
                | Expr::PostfixDecr(..)
                | Expr::Not(..)
                | Expr::Neg(..)
                | Expr::Ternary { .. }
        )
    }
}

fn binop_str(op: &BinOp) -> &str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "===",
        BinOp::Neq => "!==",
        BinOp::Gt => ">",
        BinOp::Lt => "<",
        BinOp::Gte => ">=",
        BinOp::Lte => "<=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::NullCoalesce => "??",
    }
}

fn binop_precedence(op: &BinOp) -> u8 {
    match op {
        BinOp::NullCoalesce => 1,
        BinOp::Or => 2,
        BinOp::And => 3,
        BinOp::Eq | BinOp::Neq => 4,
        BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => 5,
        BinOp::Add | BinOp::Sub => 6,
        BinOp::Mul | BinOp::Div | BinOp::Mod => 7,
        BinOp::Pow => 8,
    }
}

fn is_right_assoc(op: &BinOp) -> bool {
    matches!(op, BinOp::Pow)
}

fn expr_precedence(expr: &Expr) -> Option<u8> {
    match expr {
        Expr::BinOp { op, .. } => Some(binop_precedence(op)),
        _ => None,
    }
}

fn needs_parens_left(expr: &Expr, parent_prec: u8) -> bool {
    match expr_precedence(expr) {
        Some(prec) => parent_prec >= prec,
        None => false,
    }
}

fn needs_parens_right(expr: &Expr, parent_prec: u8, right_assoc: bool) -> bool {
    match expr_precedence(expr) {
        Some(prec) => {
            if right_assoc {
                parent_prec > prec
            } else {
                parent_prec >= prec
            }
        }
        None => false,
    }
}

fn format(n: &f64) -> String {
    let s = format!("{n}");
    if !s.contains('.') {
        format!("{s}.0")
    } else {
        s
    }
}

fn encode_string(s: &str, quote: char) -> String {
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            '\\' => out.push_str("\\\\"),
            '\'' if quote == '\'' => out.push_str("\\'"),
            '"' if quote == '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push(quote);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use logos::Logos;
    use rsts_core::lexer::Token;

    fn fmt(source: &str) -> String {
        let config = Config::default();
        let tokens: Vec<_> = Token::lexer(source).filter_map(|r| r.ok()).collect();
        let mut parser = rsts_core::parser::Parser::new(tokens);
        let program = parser.parse_program().unwrap();
        let mut p = Printer::new(config);
        p.print_program(&program);
        p.into_string()
    }

    #[test]
    fn formats_fn_decl() {
        let result = fmt("const main=():void=>{return 1;};");
        assert_eq!(result, "const main = (): void => {\n    return 1;\n};\n");
    }

    #[test]
    fn formats_import_then_fn() {
        let result = fmt("import{x}from\"mod\";const main=():void=>{};");
        assert_eq!(
            result,
            "import { x } from \"mod\";\n\nconst main = (): void => {};\n"
        );
        let result2 = fmt("const main=():void=>{return 1;};");
        assert_eq!(result2, "const main = (): void => {\n    return 1;\n};\n");
    }

    #[test]
    fn formats_var_decl() {
        let result = fmt("const x:i32=42;");
        assert_eq!(result, "const x: i32 = 42;\n");
    }

    #[test]
    fn formats_if_else() {
        let result = fmt("const f=():void=>{if(true){return 1;}else{return 2;}};");
        assert!(result.contains("if (true) {"));
        assert!(result.contains("} else {"));
    }

    #[test]
    fn formats_while_loop() {
        let result = fmt("let i:i32=0;while(i<10){i+=1;}");
        assert!(result.contains("while ("));
    }

    fn fmt_with_config(source: &str, config: Config) -> String {
        let tokens: Vec<_> = Token::lexer(source).filter_map(|r| r.ok()).collect();
        let mut parser = rsts_core::parser::Parser::new(tokens);
        let program = parser.parse_program().unwrap();
        let mut p = Printer::new(config);
        p.print_program(&program);
        p.into_string()
    }

    #[test]
    fn default_none_blank_lines() {
        let config = Config::default();
        let result = fmt_with_config(
            "const a: i32 = 1;\nconst b: i32 = 2;\nconst c: i32 = 3;",
            config,
        );
        assert_eq!(
            result,
            "const a: i32 = 1;\nconst b: i32 = 2;\nconst c: i32 = 3;\n"
        );
    }

    #[test]
    fn off_blank_lines_with_imports() {
        let mut config = Config::default();
        config.blank_lines = crate::config::BlankLines::Off;
        let result = fmt_with_config(
            "import { x } from \"mod1\";\nimport { y } from \"mod2\";\nconst a: i32 = 1;",
            config,
        );
        assert_eq!(
            result,
            "import { x } from \"mod1\";\nimport { y } from \"mod2\";\nconst a: i32 = 1;\n"
        );
    }

    #[test]
    fn collapse_blank_lines() {
        let mut config = Config::default();
        config.blank_lines = crate::config::BlankLines::Collapse;
        let result = fmt_with_config(
            "import { x } from \"mod1\";\nimport { y } from \"mod2\";\nconst a: i32 = 1;",
            config,
        );
        assert_eq!(
            result,
            "import { x } from \"mod1\";\nimport { y } from \"mod2\";\n\nconst a: i32 = 1;\n"
        );
    }

    #[test]
    fn no_final_newline() {
        let mut config = Config::default();
        config.final_newline = false;
        let result = fmt_with_config("const x: i32 = 42;", config);
        assert_eq!(result, "const x: i32 = 42;");
    }

    #[test]
    fn no_final_newline_multiple_items() {
        let mut config = Config::default();
        config.final_newline = false;
        let result = fmt_with_config("const a: i32 = 1;\nconst b: i32 = 2;", config);
        assert_eq!(result, "const a: i32 = 1;\nconst b: i32 = 2;");
    }

    #[test]
    fn collapse_and_no_final() {
        let mut config = Config::default();
        config.blank_lines = crate::config::BlankLines::Collapse;
        config.final_newline = false;
        let result = fmt_with_config(
            "import { x } from \"mod\";\nconst a: i32 = 1;\nconst b: i32 = 2;",
            config,
        );
        assert_eq!(
            result,
            "import { x } from \"mod\";\n\nconst a: i32 = 1;\nconst b: i32 = 2;"
        );
    }
}
