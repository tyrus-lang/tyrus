use crate::ast::*;
use crate::lexer::Token;
use logos::Logos;
use std::collections::HashSet;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    type_parameter_scopes: Vec<HashSet<String>>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            type_parameter_scopes: Vec::new(),
        }
    }

    pub fn position(&self) -> usize {
        self.pos.min(self.tokens.len().saturating_sub(1))
    }

    // ── Helpers ──────────────────────────────────────────────────────────────

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek2(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn advance(&mut self) -> Option<&Token> {
        let t = self.tokens.get(self.pos);
        self.pos += 1;
        t
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        match self.peek() {
            Some(t) if t == expected => {
                self.advance();
                Ok(())
            }
            Some(t) => Err(format!("Expected {expected:?}, found {t:?}")),
            None => Err(format!("Expected {expected:?}, found EOF")),
        }
    }

    fn skip_semicolon(&mut self) {
        if matches!(self.peek(), Some(Token::Semicolon)) {
            self.advance();
        }
    }

    // ── Type parsing ─────────────────────────────────────────────────────────

    fn parse_type(&mut self) -> Result<Type, String> {
        // (T1, T2) => Ret
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let mut params = Vec::new();
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                params.push(self.parse_type()?);
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(&Token::RParen)?;
            self.expect(&Token::Arrow)?;
            let ret = self.parse_type()?;
            return Ok(Type::Function {
                params,
                ret: Box::new(ret),
            });
        }

        // &mut T or &T
        if matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            if matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                let inner = self.parse_type()?;
                return Ok(Type::MutRef(Box::new(inner)));
            }
            let inner = self.parse_type()?;
            return Ok(Type::Ref(Box::new(inner)));
        }

        let mut base = if matches!(self.peek(), Some(Token::Ident(name)) if name == "Array") {
            self.advance();
            self.expect(&Token::Lt)?;
            let element = self.parse_type()?;
            self.expect(&Token::Gt)?;
            Type::Array(Box::new(element))
        } else {
            self.parse_base_type()?
        };

        while matches!(self.peek(), Some(Token::LBracket)) {
            self.advance();
            self.expect(&Token::RBracket)?;
            base = Type::Array(Box::new(base));
        }

        // T?
        if matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            base = Type::Optional(Box::new(base));
        }
        Ok(base)
    }

    fn parse_base_type(&mut self) -> Result<Type, String> {
        match self.advance() {
            Some(Token::TyI32) => Ok(Type::I32),
            Some(Token::TyI64) => Ok(Type::I64),
            Some(Token::TyF32) => Ok(Type::F32),
            Some(Token::TyF64) => Ok(Type::F64),
            Some(Token::TyBool) => Ok(Type::Bool),
            Some(Token::TyString) => Ok(Type::Str),
            Some(Token::TyVoid) => Ok(Type::Void),
            Some(Token::Ident(name)) => {
                let name = name.clone();
                if self
                    .type_parameter_scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.contains(&name))
                {
                    Ok(Type::Generic(name))
                } else {
                    Ok(Type::Named(name))
                }
            }
            Some(t) => Err(format!("Expected type, found {t:?}")),
            None => Err("Expected type, found EOF".to_string()),
        }
    }

    // ── Program ──────────────────────────────────────────────────────────────

    pub fn parse_program(&mut self) -> Result<Program, String> {
        let mut items = vec![];
        let mut imports = vec![];
        let mut exports = vec![];

        while self.peek().is_some() {
            if matches!(self.peek(), Some(Token::Import)) {
                imports.push(self.parse_import()?);
                continue;
            }
            let exported = if matches!(self.peek(), Some(Token::Export)) {
                self.advance();
                true
            } else {
                false
            };
            let item = self.parse_item()?;
            if exported {
                let name = match &item {
                    Item::InterfaceDecl { name, .. }
                    | Item::FnDecl { name, .. }
                    | Item::Stmt(Stmt::VarDecl { name, .. }) => name.clone(),
                    _ => {
                        return Err(
                            "`export` must be followed by a top-level declaration".to_string()
                        )
                    }
                };
                exports.push(name);
            }
            items.push(item);
        }

        Ok(Program {
            imports,
            exports,
            items,
        })
    }

    fn parse_import(&mut self) -> Result<ImportDecl, String> {
        self.expect(&Token::Import)?;
        self.expect(&Token::LBrace)?;
        let mut specifiers = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let imported = match self.advance() {
                Some(Token::Ident(name)) => name.clone(),
                other => return Err(format!("Expected imported name, found {other:?}")),
            };
            let local = if matches!(self.peek(), Some(Token::As)) {
                self.advance();
                match self.advance() {
                    Some(Token::Ident(name)) => name.clone(),
                    other => return Err(format!("Expected import alias, found {other:?}")),
                }
            } else {
                imported.clone()
            };
            specifiers.push(ImportSpecifier { imported, local });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBrace)?;
        self.expect(&Token::From)?;
        let source = match self.advance() {
            Some(Token::StringLit(source)) => source.clone(),
            other => return Err(format!("Expected module string, found {other:?}")),
        };
        self.skip_semicolon();
        Ok(ImportDecl { source, specifiers })
    }

    fn parse_item(&mut self) -> Result<Item, String> {
        if matches!(self.peek(), Some(Token::Interface)) {
            self.advance();
            let name = match self.advance() {
                Some(Token::Ident(name)) => name.clone(),
                other => return Err(format!("Expected interface name, found {other:?}")),
            };
            self.expect(&Token::LBrace)?;
            let mut fields = Vec::new();
            while !matches!(self.peek(), Some(Token::RBrace) | None) {
                let field_name = match self.advance() {
                    Some(Token::Ident(name)) => name.clone(),
                    other => return Err(format!("Expected field name, found {other:?}")),
                };
                self.expect(&Token::Colon)?;
                let ty = self.parse_type()?;
                self.skip_semicolon();
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                }
                fields.push(Field {
                    name: field_name,
                    ty,
                });
            }
            self.expect(&Token::RBrace)?;
            self.skip_semicolon();
            return Ok(Item::InterfaceDecl { name, fields });
        }
        // const name = (params): RetType => { body };   ← function declaration
        // const name: Type = expr;                      ← variable declaration
        // const [a, b] = expr;                          ← array destructure
        // const { x, y } = expr;                        ← object destructure
        if matches!(self.peek(), Some(Token::Const) | Some(Token::Let)) {
            let mutable = matches!(self.peek(), Some(Token::Let));
            self.advance();

            // Array destructure: const [a, b] = expr;
            if matches!(self.peek(), Some(Token::LBracket)) {
                return self.parse_array_destructure(mutable);
            }
            // Object destructure: const { x, y } = expr;
            if matches!(self.peek(), Some(Token::LBrace)) {
                return self.parse_object_destructure(mutable);
            }

            let name = match self.advance() {
                Some(Token::Ident(s)) => s.clone(),
                other => return Err(format!("Expected identifier, found {other:?}")),
            };

            // const name = (params): RetType => { ... }  — function
            if matches!(self.peek(), Some(Token::Eq))
                && matches!(self.peek2(), Some(Token::LParen) | Some(Token::Lt))
            {
                self.advance(); // consume =
                let (type_params, params, ret_type, body) = self.parse_arrow_fn_parts()?;
                self.skip_semicolon();
                return Ok(Item::FnDecl {
                    name,
                    type_params,
                    params,
                    ret_type,
                    body,
                });
            }

            // variable declaration
            let ty = if matches!(self.peek(), Some(Token::Colon)) {
                self.advance();
                self.parse_type()?
            } else {
                return Err("Type annotation required in rsts".to_string());
            };

            self.expect(&Token::Eq)?;
            let value = self.parse_expr()?;
            self.skip_semicolon();

            return Ok(Item::Stmt(Stmt::VarDecl {
                mutable,
                name,
                ty,
                value,
            }));
        }

        // Everything else is a statement
        let stmt = self.parse_stmt()?;
        Ok(Item::Stmt(stmt))
    }

    // ── Statements ───────────────────────────────────────────────────────────

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&Token::LBrace)?;
        let mut stmts = vec![];

        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let stmt = self.parse_stmt()?;
            stmts.push(stmt);
        }

        self.expect(&Token::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek() {
            Some(Token::Break) => {
                self.advance();
                self.skip_semicolon();
                Ok(Stmt::Break)
            }

            Some(Token::Continue) => {
                self.advance();
                self.skip_semicolon();
                Ok(Stmt::Continue)
            }

            Some(Token::While) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                let body = self.parse_block()?;
                Ok(Stmt::While { cond, body })
            }

            Some(Token::For) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let init = Box::new(self.parse_stmt()?);
                let cond = self.parse_expr()?;
                self.expect(&Token::Semicolon)?;
                let update = Box::new(self.parse_stmt()?);
                self.expect(&Token::RParen)?;
                let body = self.parse_block()?;

                if !matches!(init.as_ref(), Stmt::VarDecl { .. } | Stmt::Assign { .. }) {
                    return Err(
                        "for initializer must be a variable declaration or assignment".to_string(),
                    );
                }
                let is_update = matches!(
                    update.as_ref(),
                    Stmt::Assign { .. }
                        | Stmt::Expr(Expr::PrefixIncr(_))
                        | Stmt::Expr(Expr::PrefixDecr(_))
                        | Stmt::Expr(Expr::PostfixIncr(_))
                        | Stmt::Expr(Expr::PostfixDecr(_))
                );
                if !is_update {
                    return Err(
                        "for update must be an assignment or increment/decrement".to_string()
                    );
                }

                Ok(Stmt::For {
                    init,
                    cond,
                    update,
                    body,
                })
            }

            Some(Token::Const) | Some(Token::Let) => {
                let mutable = matches!(self.peek(), Some(Token::Let));
                self.advance();

                // Array destructure: const [a, b] = expr;
                if matches!(self.peek(), Some(Token::LBracket)) {
                    return self.parse_array_destructure_stmt(mutable);
                }
                // Object destructure: const { x, y } = expr;
                if matches!(self.peek(), Some(Token::LBrace)) {
                    return self.parse_object_destructure_stmt(mutable);
                }

                let name = match self.advance() {
                    Some(Token::Ident(s)) => s.clone(),
                    other => return Err(format!("Expected identifier, found {other:?}")),
                };

                // const name = (params): RetType => { ... }  — function
                if matches!(self.peek(), Some(Token::Eq))
                    && matches!(self.peek2(), Some(Token::LParen) | Some(Token::Lt))
                {
                    self.advance(); // consume =
                    let (type_params, params, ret_type, body) = self.parse_arrow_fn_parts()?;
                    self.skip_semicolon();
                    return Ok(Stmt::VarDecl {
                        mutable,
                        name,
                        ty: Type::Infer,
                        value: Expr::ArrowFn {
                            type_params,
                            params,
                            ret_type,
                            body,
                        },
                    });
                }

                let ty = if matches!(self.peek(), Some(Token::Colon)) {
                    self.advance();
                    self.parse_type()?
                } else {
                    return Err("Type annotation required in rsts".to_string());
                };

                self.expect(&Token::Eq)?;
                let value = self.parse_expr()?;
                self.skip_semicolon();

                Ok(Stmt::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                })
            }

            Some(Token::Return) => {
                self.advance();
                if matches!(
                    self.peek(),
                    Some(Token::Semicolon) | Some(Token::RBrace) | None
                ) {
                    self.skip_semicolon();
                    Ok(Stmt::Return(None))
                } else {
                    let expr = self.parse_expr()?;
                    self.skip_semicolon();
                    Ok(Stmt::Return(Some(expr)))
                }
            }

            Some(Token::Ident(_)) => {
                // Could be: assign (x = ...), compound assign (x += ...) or expr stmt
                let name = match self.advance() {
                    Some(Token::Ident(s)) => s.clone(),
                    _ => unreachable!(),
                };

                if matches!(self.peek(), Some(Token::LBracket)) {
                    let checkpoint = self.pos;
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    if matches!(self.peek(), Some(Token::Eq)) {
                        self.advance();
                        let value = self.parse_expr()?;
                        self.skip_semicolon();
                        return Ok(Stmt::IndexAssign { name, index, value });
                    }
                    self.pos = checkpoint;
                }

                let assign_op = match self.peek() {
                    Some(Token::Eq) => {
                        self.advance();
                        Some(AssignOp::Assign)
                    }
                    Some(Token::PlusEq) => {
                        self.advance();
                        Some(AssignOp::AddAssign)
                    }
                    Some(Token::MinusEq) => {
                        self.advance();
                        Some(AssignOp::SubAssign)
                    }
                    Some(Token::StarEq) => {
                        self.advance();
                        Some(AssignOp::MulAssign)
                    }
                    Some(Token::SlashEq) => {
                        self.advance();
                        Some(AssignOp::DivAssign)
                    }
                    Some(Token::PercentEq) => {
                        self.advance();
                        Some(AssignOp::ModAssign)
                    }
                    Some(Token::PowerEq) => {
                        self.advance();
                        Some(AssignOp::PowAssign)
                    }
                    Some(Token::AndEq) => {
                        self.advance();
                        Some(AssignOp::AndAssign)
                    }
                    Some(Token::OrEq) => {
                        self.advance();
                        Some(AssignOp::OrAssign)
                    }
                    Some(Token::AmpersandEq) => {
                        self.advance();
                        Some(AssignOp::BitAndAssign)
                    }
                    Some(Token::PipeEq) => {
                        self.advance();
                        Some(AssignOp::BitOrAssign)
                    }
                    Some(Token::CaretEq) => {
                        self.advance();
                        Some(AssignOp::BitXorAssign)
                    }
                    Some(Token::ShlEq) => {
                        self.advance();
                        Some(AssignOp::ShlAssign)
                    }
                    Some(Token::ShrEq) => {
                        self.advance();
                        Some(AssignOp::ShrAssign)
                    }
                    Some(Token::UShrEq) => {
                        self.advance();
                        Some(AssignOp::UShrAssign)
                    }
                    Some(Token::NullCoalesceEq) => {
                        self.advance();
                        Some(AssignOp::NullCoalesceAssign)
                    }
                    _ => None,
                };

                if let Some(op) = assign_op {
                    let value = self.parse_expr()?;
                    self.skip_semicolon();
                    return Ok(Stmt::Assign { name, op, value });
                }

                // It's an expression starting with an Ident. Continue parsing
                // calls/postfix operators from the already-consumed identifier.
                let expr = self.parse_expr_from_ident_stmt(name)?;
                self.skip_semicolon();
                Ok(Stmt::Expr(expr))
            }

            _ => {
                let expr = self.parse_expr()?;
                self.skip_semicolon();
                Ok(Stmt::Expr(expr))
            }
        }
    }

    // ── Expressions ──────────────────────────────────────────────────────────

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_null_coalesce()
    }

    fn parse_null_coalesce(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_ternary()?;

        while matches!(self.peek(), Some(Token::NullCoalesce)) {
            self.advance();
            let right = self.parse_ternary()?;
            left = Expr::BinOp {
                op: BinOp::NullCoalesce,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_ternary(&mut self) -> Result<Expr, String> {
        let expr = self.parse_or()?;
        if matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            let then_expr = self.parse_expr()?;
            self.expect(&Token::Colon)?;
            let else_expr = self.parse_ternary()?;
            return Ok(Expr::Ternary {
                cond: Box::new(expr),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;

        while matches!(self.peek(), Some(Token::Or)) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::BinOp {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitwise_or()?;

        while matches!(self.peek(), Some(Token::And)) {
            self.advance();
            let right = self.parse_bitwise_or()?;
            left = Expr::BinOp {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_bitwise_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitwise_xor()?;

        while matches!(self.peek(), Some(Token::Pipe)) {
            self.advance();
            let right = self.parse_bitwise_xor()?;
            left = Expr::BinOp {
                op: BinOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_bitwise_xor(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitwise_and()?;

        while matches!(self.peek(), Some(Token::Caret)) {
            self.advance();
            let right = self.parse_bitwise_and()?;
            left = Expr::BinOp {
                op: BinOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_bitwise_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_shift()?;

        while matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            let right = self.parse_shift()?;
            left = Expr::BinOp {
                op: BinOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_shift(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;

        loop {
            let op = match self.peek() {
                Some(Token::Shl) => BinOp::Shl,
                Some(Token::Shr) => BinOp::Shr,
                Some(Token::UShr) => BinOp::UShr,
                _ => break,
            };
            self.advance();
            let right = self.parse_equality()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_comparison()?;

        loop {
            let op = match self.peek() {
                Some(Token::EqEqEq) => BinOp::Eq,
                Some(Token::NotEqEq) => BinOp::Neq,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_addition()?;

        loop {
            let op = match self.peek() {
                Some(Token::Gt) => BinOp::Gt,
                Some(Token::Lt) => BinOp::Lt,
                Some(Token::Gte) => BinOp::Gte,
                Some(Token::Lte) => BinOp::Lte,
                _ => break,
            };
            self.advance();
            let right = self.parse_addition()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplication()?;

        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinOp::Add,
                Some(Token::Minus) => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplication()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_power()?;

        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinOp::Mul,
                Some(Token::Slash) => BinOp::Div,
                Some(Token::Percent) => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_power()?;
            left = Expr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    /// Exponentiation has higher precedence than multiplication and is
    /// right-associative: `2 ** 3 ** 2` means `2 ** (3 ** 2)`.
    fn parse_power(&mut self) -> Result<Expr, String> {
        let left = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Power)) {
            self.advance();
            let right = self.parse_power()?;
            return Ok(Expr::BinOp {
                op: BinOp::Pow,
                left: Box::new(left),
                right: Box::new(right),
            });
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::PrefixIncr(Box::new(expr)));
        }

        if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::PrefixDecr(Box::new(expr)));
        }

        if matches!(self.peek(), Some(Token::Bang)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(expr)));
        }

        if matches!(self.peek(), Some(Token::Minus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(expr)));
        }

        if matches!(self.peek(), Some(Token::Plus)) {
            self.advance();
            return self.parse_unary();
        }

        if matches!(self.peek(), Some(Token::Tilde)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::BitNot(Box::new(expr)));
        }

        // &mut name  or  &name
        if matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            let mutable = if matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                true
            } else {
                false
            };
            let name = match self.advance() {
                Some(Token::Ident(s)) => s.clone(),
                other => return Err(format!("Expected identifier after &, found {other:?}")),
            };
            return Ok(Expr::Borrow { mutable, name });
        }

        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;

        loop {
            match self.peek() {
                // expr.method(args)
                Some(Token::Dot) => {
                    self.advance();
                    let method = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => return Err(format!("Expected method name, found {other:?}")),
                    };
                    if matches!(self.peek(), Some(Token::LParen)) {
                        self.advance();
                        let args = self.parse_args()?;
                        expr = Expr::MethodCall {
                            object: Box::new(expr),
                            method,
                            args,
                        };
                    } else {
                        expr = Expr::FieldAccess {
                            object: Box::new(expr),
                            field: method,
                        };
                    }
                }
                // expr?.method(args)
                Some(Token::OptChain) => {
                    self.advance();
                    let method = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => {
                            return Err(format!("Expected method name after ?., found {other:?}"))
                        }
                    };
                    if matches!(self.peek(), Some(Token::LParen)) {
                        self.advance();
                        let args = self.parse_args()?;
                        expr = Expr::OptionalMethodCall {
                            object: Box::new(expr),
                            method,
                            args,
                        };
                    }
                }
                Some(Token::LBracket) => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    expr = Expr::IndexAccess {
                        object: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                // expr!  (unwrap nullable)
                Some(Token::Bang) => {
                    self.advance();
                    expr = Expr::Unwrap(Box::new(expr));
                }
                _ => break,
            }
        }

        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            expr = Expr::PostfixIncr(Box::new(expr));
        } else if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            expr = Expr::PostfixDecr(Box::new(expr));
        }

        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.peek().cloned() {
            Some(Token::StringLit(_)) => {
                if let Some(Token::StringLit(s)) = self.advance().cloned() {
                    Ok(Expr::StrLit(s))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TemplateLit(_)) => {
                if let Some(Token::TemplateLit(source)) = self.advance().cloned() {
                    self.parse_template_literal(&source)
                } else {
                    unreachable!()
                }
            }
            Some(Token::IntLit(_)) => {
                if let Some(Token::IntLit(n)) = self.advance().cloned() {
                    Ok(Expr::IntLit(n))
                } else {
                    unreachable!()
                }
            }
            Some(Token::FloatLit(_)) => {
                if let Some(Token::FloatLit(f)) = self.advance().cloned() {
                    Ok(Expr::FloatLit(f))
                } else {
                    unreachable!()
                }
            }
            Some(Token::True) => {
                self.advance();
                Ok(Expr::BoolLit(true))
            }
            Some(Token::False) => {
                self.advance();
                Ok(Expr::BoolLit(false))
            }
            Some(Token::Null) => {
                self.advance();
                Ok(Expr::Null)
            }

            Some(Token::LBrace) => {
                self.advance();
                let mut fields = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let name = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        other => return Err(format!("Expected object field, found {other:?}")),
                    };
                    self.expect(&Token::Colon)?;
                    let value = self.parse_expr()?;
                    fields.push((name, value));
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(Expr::ObjectLit(fields))
            }

            Some(Token::LBracket) => {
                self.advance();
                let mut values = Vec::new();
                while !matches!(self.peek(), Some(Token::RBracket) | None) {
                    values.push(self.parse_expr()?);
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(Expr::ArrayLit(values))
            }

            Some(Token::LParen) => {
                let start = self.pos;
                if let Ok((type_params, params, ret_type, body)) = self.parse_arrow_fn_parts() {
                    return Ok(Expr::ArrowFn {
                        type_params,
                        params,
                        ret_type,
                        body,
                    });
                }

                self.pos = start;
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }

            Some(Token::Ident(name)) => {
                let name = name.clone();
                self.advance();
                if matches!(self.peek(), Some(Token::Arrow)) {
                    self.advance();
                    let body = if matches!(self.peek(), Some(Token::LBrace)) {
                        self.parse_block()?
                    } else {
                        vec![Stmt::Return(Some(self.parse_expr()?))]
                    };
                    return Ok(Expr::ArrowFn {
                        type_params: Vec::new(),
                        params: vec![Param {
                            pattern: ParamPattern::Name(name),
                            ty: Type::Infer,
                            mutable: false,
                            optional: false,
                            default_value: None,
                            rest: false,
                        }],
                        ret_type: Type::Infer,
                        body,
                    });
                }
                self.parse_expr_from_ident(name)
            }

            Some(Token::If) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                let then_block = self.parse_block()?;

                let else_block = if matches!(self.peek(), Some(Token::Else)) {
                    self.advance();
                    if matches!(self.peek(), Some(Token::If)) {
                        Some(vec![Stmt::Expr(self.parse_expr()?)])
                    } else {
                        Some(self.parse_block()?)
                    }
                } else {
                    None
                };

                Ok(Expr::If {
                    cond: Box::new(cond),
                    then_block,
                    else_block,
                })
            }

            other => Err(format!("Unexpected token in expression: {other:?}")),
        }
    }

    fn parse_template_literal(&self, source: &str) -> Result<Expr, String> {
        let mut parts = Vec::new();
        let mut text_start = 0;
        let bytes = source.as_bytes();
        let mut i = 0;

        while i + 1 < bytes.len() {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] != b'$' || bytes[i + 1] != b'{' {
                i += 1;
                continue;
            }

            if text_start < i {
                parts.push(TemplatePart::Text(
                    source[text_start..i].replace("\\`", "`"),
                ));
            }

            let expr_start = i + 2;
            let mut depth = 1;
            i = expr_start;
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    b'\"' | b'\'' => {
                        let quote = bytes[i];
                        i += 1;
                        while i < bytes.len() && bytes[i] != quote {
                            i += if bytes[i] == b'\\' { 2 } else { 1 };
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            if depth != 0 {
                return Err("Unclosed interpolation in template literal".to_string());
            }

            let expression_source = &source[expr_start..i - 1];
            let tokens = Token::lexer(expression_source)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Invalid token in template interpolation".to_string())?;
            let mut parser = Parser::new(tokens);
            let expression = parser.parse_expr()?;
            if parser.peek().is_some() {
                return Err("Unexpected token in template interpolation".to_string());
            }
            parts.push(TemplatePart::Expr(expression));
            text_start = i;
        }

        if text_start < source.len() {
            parts.push(TemplatePart::Text(source[text_start..].replace("\\`", "`")));
        }
        Ok(Expr::TemplateLit(parts))
    }

    /// Continues parsing after we already consumed an Ident token.
    fn parse_expr_from_ident(&mut self, name: String) -> Result<Expr, String> {
        let checkpoint = self.pos;
        let type_args = if matches!(self.peek(), Some(Token::Lt)) {
            let parsed = (|| -> Result<Vec<Type>, String> {
                self.advance();
                let mut types = Vec::new();
                while !matches!(self.peek(), Some(Token::Gt) | None) {
                    types.push(self.parse_type()?);
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::Gt)?;
                if !matches!(self.peek(), Some(Token::LParen)) {
                    return Err("not a generic call".to_string());
                }
                Ok(types)
            })();
            match parsed {
                Ok(types) => types,
                Err(_) => {
                    self.pos = checkpoint;
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        // name(args)  — function call
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let args = self.parse_args()?;
            return Ok(Expr::FnCall {
                callee: name,
                type_args,
                args,
            });
        }

        Ok(Expr::Ident(name))
    }

    /// Parses the remainder of an expression statement whose first identifier
    /// was consumed while checking whether the statement was an assignment.
    fn parse_expr_from_ident_stmt(&mut self, name: String) -> Result<Expr, String> {
        let mut expr = self.parse_expr_from_ident(name)?;

        loop {
            match self.peek() {
                Some(Token::Dot) => {
                    self.advance();
                    let method = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => return Err(format!("Expected method name, found {other:?}")),
                    };
                    self.expect(&Token::LParen)?;
                    let args = self.parse_args()?;
                    expr = Expr::MethodCall {
                        object: Box::new(expr),
                        method,
                        args,
                    };
                }
                Some(Token::OptChain) => {
                    self.advance();
                    let method = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => {
                            return Err(format!("Expected method name after ?., found {other:?}"))
                        }
                    };
                    self.expect(&Token::LParen)?;
                    let args = self.parse_args()?;
                    expr = Expr::OptionalMethodCall {
                        object: Box::new(expr),
                        method,
                        args,
                    };
                }
                Some(Token::LBracket) => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    expr = Expr::IndexAccess {
                        object: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                Some(Token::Bang) => {
                    self.advance();
                    expr = Expr::Unwrap(Box::new(expr));
                }
                _ => break,
            }
        }

        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            expr = Expr::PostfixIncr(Box::new(expr));
        } else if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            expr = Expr::PostfixDecr(Box::new(expr));
        }

        Ok(expr)
    }

    fn parse_args(&mut self) -> Result<Vec<Expr>, String> {
        let mut args = vec![];

        while !matches!(self.peek(), Some(Token::RParen) | None) {
            args.push(self.parse_expr()?);
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            }
        }

        self.expect(&Token::RParen)?;
        Ok(args)
    }

    // ── Destructuring ─────────────────────────────────────────────────────────

    fn parse_array_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Item::Stmt(Stmt::ArrayDestructure {
            mutable,
            bindings,
            value,
        }))
    }

    fn parse_object_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Item::Stmt(Stmt::ObjectDestructure {
            mutable,
            bindings,
            value,
        }))
    }

    fn parse_array_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Stmt::ArrayDestructure {
            mutable,
            bindings,
            value,
        })
    }

    fn parse_object_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Stmt::ObjectDestructure {
            mutable,
            bindings,
            value,
        })
    }

    fn parse_array_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance(); // consume [
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBracket) | None) {
            let name = match self.advance() {
                Some(Token::Ident(s)) => s.clone(),
                other => return Err(format!("Expected binding name, found {other:?}")),
            };
            let ty = Type::Infer;
            bindings.push(DestructureBinding { name, mutable, ty });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(bindings)
    }

    fn parse_object_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance(); // consume {
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let name = match self.advance() {
                Some(Token::Ident(s)) => s.clone(),
                other => return Err(format!("Expected binding name, found {other:?}")),
            };
            let ty = Type::Infer;
            bindings.push(DestructureBinding { name, mutable, ty });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBrace)?;
        Ok(bindings)
    }

    // ── Arrow function ────────────────────────────────────────────────────────

    fn parse_arrow_fn_parts(
        &mut self,
    ) -> Result<(Vec<TypeParam>, Vec<Param>, Type, Vec<Stmt>), String> {
        let type_params = self.parse_type_params()?;
        self.type_parameter_scopes
            .push(type_params.iter().map(|param| param.name.clone()).collect());
        self.expect(&Token::LParen)?;
        let params = self.parse_params()?;
        self.expect(&Token::RParen)?;

        // : ReturnType
        let ret_type = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            if matches!(self.peek(), Some(Token::Arrow)) {
                Type::Infer
            } else {
                self.parse_type()?
            }
        } else {
            Type::Infer
        };

        self.expect(&Token::Arrow)?;

        // => expr  (single expression body)
        if !matches!(self.peek(), Some(Token::LBrace)) {
            let expr = self.parse_expr()?;
            self.type_parameter_scopes.pop();
            return Ok((
                type_params,
                params,
                ret_type,
                vec![Stmt::Return(Some(expr))],
            ));
        }

        // => { body }
        let body = self.parse_block()?;
        self.type_parameter_scopes.pop();
        Ok((type_params, params, ret_type, body))
    }

    fn parse_type_params(&mut self) -> Result<Vec<TypeParam>, String> {
        if !matches!(self.peek(), Some(Token::Lt)) {
            return Ok(Vec::new());
        }
        self.advance();
        let mut params = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt) | None) {
            let name = match self.advance() {
                Some(Token::Ident(name)) => name.clone(),
                other => return Err(format!("Expected type parameter, found {other:?}")),
            };
            let constraint = if matches!(self.peek(), Some(Token::Extends)) {
                self.advance();
                Some(self.parse_type()?)
            } else {
                None
            };
            params.push(TypeParam { name, constraint });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::Gt)?;
        Ok(params)
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, String> {
        let mut params = vec![];

        while !matches!(self.peek(), Some(Token::RParen) | None) {
            // ...name (rest parameter)
            let rest = if matches!(self.peek(), Some(Token::Ellipsis)) {
                self.advance();
                true
            } else {
                false
            };

            // mut name: Type  or  name: Type
            let mutable = if !rest && matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                true
            } else {
                false
            };

            // Parse the parameter pattern: {x, y}, [a, b], or a simple name
            let pattern = match self.peek() {
                Some(Token::LBrace) => {
                    self.advance();
                    let mut names = vec![];
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        match self.advance() {
                            Some(Token::Ident(s)) => names.push(s.clone()),
                            other => {
                                return Err(format!(
                                    "Expected identifier in destructure pattern, found {other:?}"
                                ))
                            }
                        }
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                    }
                    if !matches!(self.peek(), Some(Token::RBrace)) {
                        return Err("Expected `}}` after object destructure pattern".to_string());
                    }
                    self.advance(); // RBrace
                    ParamPattern::Object(names)
                }
                Some(Token::LBracket) => {
                    self.advance();
                    let mut names = vec![];
                    while !matches!(self.peek(), Some(Token::RBracket) | None) {
                        match self.advance() {
                            Some(Token::Ident(s)) => names.push(s.clone()),
                            other => {
                                return Err(format!(
                                    "Expected identifier in destructure pattern, found {other:?}"
                                ))
                            }
                        }
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                    }
                    if !matches!(self.peek(), Some(Token::RBracket)) {
                        return Err("Expected `]` after array destructure pattern".to_string());
                    }
                    self.advance(); // RBracket
                    ParamPattern::Array(names)
                }
                _ => {
                    let name = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => return Err(format!("Expected parameter name, found {other:?}")),
                    };
                    ParamPattern::Name(name)
                }
            };

            // name?: Type  (optional parameter — only for Name patterns)
            let optional = if let ParamPattern::Name(_) = &pattern {
                if matches!(self.peek(), Some(Token::Question)) {
                    self.advance();
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // pattern: Type
            let ty = if matches!(self.peek(), Some(Token::Colon)) {
                self.advance();
                if matches!(self.peek(), Some(Token::RParen) | Some(Token::Comma)) {
                    Type::Infer
                } else {
                    self.parse_type()?
                }
            } else {
                Type::Infer
            };

            // name: Type = expr  (default value — only for Name patterns)
            let default_value = if let ParamPattern::Name(_) = &pattern {
                if matches!(self.peek(), Some(Token::Eq)) {
                    self.advance();
                    Some(Box::new(self.parse_expr()?))
                } else {
                    None
                }
            } else {
                None
            };

            params.push(Param {
                pattern,
                ty,
                mutable,
                optional,
                default_value,
                rest,
            });

            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            }
        }

        // Validate: rest must be last, no duplicate rest
        let mut found_rest = false;
        for param in &params {
            if param.rest {
                if found_rest {
                    return Err("Only one rest parameter is allowed".to_string());
                }
                found_rest = true;
            }
        }
        if let Some(last) = params.last() {
            if params.iter().any(|p| p.rest) && !last.rest {
                return Err("Rest parameter must be last".to_string());
            }
        }

        Ok(params)
    }
}

#[cfg(test)]
#[path = "../tests/unit/parser.rs"]
mod tests;
