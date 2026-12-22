use super::*;

impl Parser {
    pub(super) fn parse_expr(&mut self) -> Result<Expr, String> {
        self.enter_recursion("expression")?;
        let result = self.parse_ternary();
        self.depth -= 1;
        result
    }

    pub(super) fn parse_unary(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::PrefixIncr(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::PrefixDecr(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Bang)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::Not(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Minus)) {
            if let Some(Token::IntOverflowLit(value)) = self.peek2() {
                if is_i128_min_magnitude(value) {
                    self.advance();
                    self.advance();
                    return Ok(ExprKind::IntLit(i128::MIN).spanned(self.finish_span(__start)));
                }
                self.advance();
                return Err(self.fail("integer literal does not fit in i128".to_string()));
            }
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::Neg(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Plus)) {
            self.advance();
            return self.parse_unary();
        }

        if matches!(self.peek(), Some(Token::Tilde)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::BitNot(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Await)) {
            let span = self.token_ranges.get(self.pos).cloned();
            self.advance();
            if !self.peek().is_some_and(Self::can_start_unary_expression) {
                return Err(self.stash_await_missing_expression_error(span));
            }
            self.await_operand = true;
            let expr = self.parse_unary();
            self.await_operand = false;
            let awaited = ExprKind::Await(Box::new(expr?)).spanned(self.finish_span(__start));
            return self.parse_postfix_chain(awaited, __start, false);
        }

        if matches!(self.peek(), Some(Token::Ident(name)) if name == "Set" || name == "Map")
            && matches!(self.peek2(), Some(Token::Lt | Token::LParen))
        {
            let stop_before_try = std::mem::take(&mut self.await_operand);
            let collection = self.parse_collection_constructor()?;
            return self.parse_postfix_chain(collection, __start, stop_before_try);
        }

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
                other => {
                    return Err(format!(
                        "Expected identifier after &, found {}",
                        found(&other)
                    ));
                }
            };
            let place = if matches!(self.peek(), Some(Token::Dot | Token::LBracket)) {
                let base = ExprKind::Ident(name.clone()).spanned(self.finish_span(__start));
                Some(Box::new(self.parse_postfix_from(base)?))
            } else {
                None
            };
            return Ok(ExprKind::Borrow {
                mutable,
                name,
                place,
            }
            .spanned(self.finish_span(__start)));
        }

        self.parse_postfix()
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn parse_primary(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        match self.peek().cloned() {
            Some(Token::StringLit(_)) => {
                if let Some(Token::StringLit(s)) = self.advance().cloned() {
                    Ok(ExprKind::StrLit(s).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::RegexLit(_)) => {
                if let Some(Token::RegexLit(literal)) = self.advance().cloned() {
                    Ok(ExprKind::RegexLit {
                        pattern: literal.pattern,
                        flags: literal.flags,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TemplateLit(_)) => {
                if let Some(Token::TemplateLit(source)) = self.advance().cloned() {
                    let parts = self.parse_template_literal(&source, self.previous_span())?;
                    Ok(ExprKind::TemplateLit(parts).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::IntLit(_)) => {
                if let Some(Token::IntLit(n)) = self.advance().cloned() {
                    Ok(ExprKind::IntLit(n).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedIntLit(_)) => {
                if let Some(Token::TypedIntLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::IntLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedUIntLit(_)) => {
                if let Some(Token::TypedUIntLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::UIntLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::IntOverflowLit(_)) => {
                let Some(Token::IntOverflowLit(raw)) = self.peek().cloned() else {
                    unreachable!();
                };
                match raw.parse::<u128>() {
                    Ok(value) => {
                        self.advance();
                        Ok(ExprKind::UIntLit(value).spanned(self.finish_span(__start)))
                    }
                    Err(_) => Err(self.fail("integer literal does not fit in u128".to_string())),
                }
            }
            Some(Token::FloatLit(_)) => {
                if let Some(Token::FloatLit(f)) = self.advance().cloned() {
                    Ok(ExprKind::FloatLit(f).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::SpecialFloatLit(_)) => {
                if let Some(Token::SpecialFloatLit(f)) = self.advance().cloned() {
                    Ok(ExprKind::FloatLit(f).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::DecimalLit(_)) => {
                if let Some(Token::DecimalLit(value)) = self.advance().cloned() {
                    Ok(ExprKind::DecimalLit(value).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedFloatLit(_)) => {
                if let Some(Token::TypedFloatLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::FloatLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::FloatOverflowLit) => {
                let literal = self.token_ranges.get(self.pos).cloned();
                Err(self.inexact_float(literal))
            }
            Some(Token::True) => {
                self.advance();
                Ok(ExprKind::BoolLit(true).spanned(self.finish_span(__start)))
            }
            Some(Token::False) => {
                self.advance();
                Ok(ExprKind::BoolLit(false).spanned(self.finish_span(__start)))
            }
            Some(Token::Null) => {
                self.advance();
                Ok(ExprKind::Null.spanned(self.finish_span(__start)))
            }
            Some(Token::None) => {
                self.advance();
                Ok(ExprKind::None.spanned(self.finish_span(__start)))
            }
            Some(Token::Percent) => {
                self.advance();
                Ok(ExprKind::Topic.spanned(self.finish_span(__start)))
            }

            Some(Token::Typeof) => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(ExprKind::Typeof(Box::new(expr)).spanned(self.finish_span(__start)))
            }

            Some(Token::Comptime) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(ExprKind::Comptime(Box::new(expr)).spanned(self.finish_span(__start)))
            }

            Some(Token::Function | Token::Async) => {
                let is_async = matches!(self.peek(), Some(Token::Async));
                if matches!(self.peek(), Some(Token::Async)) {
                    self.advance();
                }
                if matches!(self.peek(), Some(Token::Function)) {
                    self.advance();
                    if matches!(self.peek(), Some(Token::Ident(_))) {
                        self.advance();
                    }
                    let (type_params, params, ret_type, throws, body) =
                        self.parse_fn_body_parts()?;
                    return Ok(ExprKind::ArrowFn {
                        is_async,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }
                let (type_params, params, ret_type, throws, body) = self.parse_arrow_fn_parts()?;
                Ok(ExprKind::ArrowFn {
                    is_async,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                }
                .spanned(self.finish_span(__start)))
            }

            Some(Token::LBrace) => {
                self.advance();
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    self.advance();
                    let base = self.parse_expr()?;
                    let mut fields = Vec::new();
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        let field_start = self.start_span();
                        let is_ident = matches!(self.peek(), Some(Token::Ident(_)));
                        let name = match self.advance() {
                            Some(Token::Ident(name)) => name.clone(),
                            Some(Token::IntLit(value)) => value.to_string(),
                            Some(token) if keyword_as_name(token).is_some() => {
                                keyword_as_name(token).unwrap().to_string()
                            }
                            other => {
                                return Err(format!(
                                    "Expected object field, found {}",
                                    found(&other)
                                ));
                            }
                        };
                        let value = if matches!(self.peek(), Some(Token::Colon)) {
                            self.advance();
                            if matches!(self.peek(), Some(Token::TyVoid)) {
                                self.advance();
                                self.spanned(ExprKind::Ident("void".to_string()), field_start)
                            } else {
                                self.parse_expr()?
                            }
                        } else if is_ident {
                            self.spanned(ExprKind::Ident(name.clone()), field_start)
                        } else {
                            return Err(format!(
                                "error: field `{name}` has no shorthand form; write `{name}: value`"
                            ));
                        };
                        fields.push((name, value));
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&Token::RBrace)?;
                    return Ok(ExprKind::ObjectUpdate {
                        base: Box::new(base),
                        fields,
                    }
                    .spanned(self.finish_span(__start)));
                }
                let mut fields = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let field_start = self.start_span();
                    let is_ident = matches!(self.peek(), Some(Token::Ident(_)));
                    let name = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        Some(Token::IntLit(value)) => value.to_string(),
                        Some(token) if keyword_as_name(token).is_some() => {
                            keyword_as_name(token).unwrap().to_string()
                        }
                        other => {
                            return Err(format!("Expected object field, found {}", found(&other)));
                        }
                    };
                    let value = if matches!(self.peek(), Some(Token::Colon)) {
                        self.advance();
                        if matches!(self.peek(), Some(Token::TyVoid)) {
                            self.advance();
                            self.spanned(ExprKind::Ident("void".to_string()), field_start)
                        } else {
                            self.parse_expr()?
                        }
                    } else if is_ident {
                        self.spanned(ExprKind::Ident(name.clone()), field_start)
                    } else {
                        return Err(format!(
                            "error: field `{name}` has no shorthand form; write `{name}: value`"
                        ));
                    };
                    fields.push((name, value));
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(ExprKind::ObjectLit(fields).spanned(self.finish_span(__start)))
            }

            Some(Token::LBracket) => {
                self.advance();
                if matches!(self.peek(), Some(Token::RBracket)) {
                    self.advance();
                    return Ok(ExprKind::ArrayLit(Vec::new()).spanned(self.finish_span(__start)));
                }
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    let mut values = Vec::new();
                    while !matches!(self.peek(), Some(Token::RBracket) | None) {
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                        if matches!(self.peek(), Some(Token::RBracket)) {
                            break;
                        }
                        if matches!(self.peek(), Some(Token::Ellipsis)) {
                            let spread_start = self.start_span();
                            self.advance();
                            let spread_expr = self.parse_expr()?;
                            values.push(
                                self.spanned(ExprKind::Spread(Box::new(spread_expr)), spread_start),
                            );
                        } else {
                            values.push(self.parse_expr()?);
                        }
                    }
                    self.expect(&Token::RBracket)?;
                    return Ok(ExprKind::ArrayLit(values).spanned(self.finish_span(__start)));
                }
                let first_element = self.parse_expr()?;
                if matches!(self.peek(), Some(Token::Semicolon)) {
                    self.advance();
                    let count = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    return Ok(ExprKind::ArrayRepeat {
                        value: Box::new(first_element),
                        count: Box::new(count),
                    }
                    .spanned(self.finish_span(__start)));
                }
                let mut values = vec![first_element];
                while !matches!(self.peek(), Some(Token::RBracket) | None) {
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                    if matches!(self.peek(), Some(Token::RBracket)) {
                        break;
                    }
                    if matches!(self.peek(), Some(Token::Ellipsis)) {
                        let spread_start = self.start_span();
                        self.advance();
                        let spread_expr = self.parse_expr()?;
                        values.push(
                            self.spanned(ExprKind::Spread(Box::new(spread_expr)), spread_start),
                        );
                    } else {
                        values.push(self.parse_expr()?);
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(ExprKind::ArrayLit(values).spanned(self.finish_span(__start)))
            }

            Some(Token::LParen) => {
                let mark = self.mark();
                if let Ok((type_params, params, ret_type, throws, body)) =
                    self.parse_arrow_fn_parts()
                {
                    return Ok(ExprKind::ArrowFn {
                        is_async: false,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }

                self.reset(mark);
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }

            Some(Token::Ident(name)) => {
                let name = name.clone();
                let span = self.token_ranges.get(self.pos).cloned();
                let param_span = self.current_span();
                self.advance();
                if crate::keywords::is_reserved_future(&name) {
                    return Err(self.stash_reserved_error(
                        &name,
                        crate::keywords::ReservedKind::Future,
                        span,
                    ));
                }
                if matches!(self.peek(), Some(Token::Arrow)) {
                    if crate::keywords::is_ambient_builtin(&name) {
                        return Err(self.stash_reserved_error(
                            &name,
                            crate::keywords::ReservedKind::Builtin,
                            span,
                        ));
                    }
                    self.advance();
                    let body = if matches!(self.peek(), Some(Token::LBrace)) {
                        self.parse_block()?
                    } else {
                        let value = self.parse_expr()?;
                        let span = value.span;
                        vec![StmtKind::Return(Some(value)).spanned(span)]
                    };
                    return Ok(ExprKind::ArrowFn {
                        is_async: false,
                        type_params: Vec::new(),
                        params: vec![Param {
                            decorators: Vec::new(),
                            pattern: ParamPattern::Name(name),
                            ty: Type::Infer,
                            mutable: false,
                            optional: false,
                            default_value: None,
                            rest: false,
                            span: param_span,
                        }],
                        ret_type: Type::Infer,
                        throws: Vec::new(),
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }
                self.parse_expr_from_ident(name)
            }
            Some(
                Token::TyI8
                | Token::TyI16
                | Token::TyI32
                | Token::TyI64
                | Token::TyI128
                | Token::TyIsize
                | Token::TyU8
                | Token::TyU16
                | Token::TyU32
                | Token::TyU64
                | Token::TyU128
                | Token::TyUsize
                | Token::TyF32
                | Token::TyF64
                | Token::TyF128
                | Token::TyDecimal,
            ) => {
                let name = match self.advance() {
                    Some(Token::TyI8) => "i8",
                    Some(Token::TyI16) => "i16",
                    Some(Token::TyI32) => "i32",
                    Some(Token::TyI64) => "i64",
                    Some(Token::TyI128) => "i128",
                    Some(Token::TyIsize) => "isize",
                    Some(Token::TyU8) => "u8",
                    Some(Token::TyU16) => "u16",
                    Some(Token::TyU32) => "u32",
                    Some(Token::TyU64) => "u64",
                    Some(Token::TyU128) => "u128",
                    Some(Token::TyUsize) => "usize",
                    Some(Token::TyF32) => "f32",
                    Some(Token::TyF64) => "f64",
                    Some(Token::TyF128) => "f128",
                    Some(Token::TyDecimal) => "decimal",
                    _ => unreachable!(),
                };
                self.parse_expr_from_ident(name.to_string())
            }

            Some(Token::TyString | Token::TyBool) => {
                let name = match self.advance() {
                    Some(Token::TyString) => "string",
                    Some(Token::TyBool) => "boolean",
                    _ => unreachable!(),
                };
                self.parse_expr_from_ident(name.to_string())
            }

            Some(Token::If) => self.parse_if(&mut 0),

            Some(Token::Loop) => {
                self.advance();
                let body = self.parse_block()?;
                Ok(ExprKind::Loop { body }.spanned(self.finish_span(__start)))
            }

            Some(Token::Lt) => {
                if matches!(self.peek2(), Some(Token::Gt)) {
                    return self.parse_jsx_fragment();
                }
                let mark = self.mark();
                match self.parse_jsx_element() {
                    Ok(elem) => Ok(elem),
                    Err(jsx_err) => {
                        self.reset(mark.clone());
                        if self.arrow_signature_at(self.pos)
                            && let Ok((type_params, params, ret_type, throws, body)) =
                                self.parse_arrow_fn_parts()
                        {
                            return Ok(ExprKind::ArrowFn {
                                is_async: false,
                                type_params,
                                params,
                                ret_type,
                                throws,
                                body,
                            }
                            .spanned(self.finish_span(__start)));
                        }
                        self.reset(mark);
                        Err(jsx_err)
                    }
                }
            }

            other => {
                let message = if matches!(other, Some(Token::Match)) {
                    "`match` gives a value only to a declaration, as in `const value = match subject { ... };`".to_string()
                } else {
                    format!("Expected an expression, found {}", found(&other))
                };
                Err(self.fail(message))
            }
        }
    }

    /// An `if` with every `else if` that follows it. The branches of a chain
    /// are side by side, so a long one is not a deep one.
    fn parse_if(&mut self, links: &mut usize) -> Result<Expr, String> {
        let start = self.start_span();
        self.expect(&Token::If)?;
        self.expect(&Token::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&Token::RParen)?;
        let then_block = self.parse_block()?;
        let else_block = if matches!(self.peek(), Some(Token::Else)) {
            self.advance();
            if matches!(self.peek(), Some(Token::If)) {
                self.link_chain(links)?;
                let value = self.parse_if(links)?;
                let span = value.span;
                Some(vec![StmtKind::Expr(value).spanned(span)])
            } else {
                Some(self.parse_block()?)
            }
        } else {
            None
        };
        Ok(ExprKind::If {
            cond: Box::new(cond),
            then_block,
            else_block,
        }
        .spanned(self.finish_span(start)))
    }

    pub(super) fn parse_jsx_element(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        self.expect(&Token::Lt)?;

        let tag = match self.peek() {
            Some(Token::Ident(name)) => {
                let name = name.clone();
                self.advance();
                name
            }
            Some(token) if keyword_as_name(token).is_some() => {
                let name = keyword_as_name(token).unwrap().to_string();
                self.advance();
                name
            }
            other => return Err(format!("Expected JSX tag name, found {}", found(&other))),
        };

        let mut attributes = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt | Token::Slash) | None) {
            let attr_start = self.start_span();
            let mut attr_name = match self.peek() {
                Some(Token::Ident(name)) => {
                    let name = name.clone();
                    self.advance();
                    name
                }
                Some(token) if keyword_as_name(token).is_some() => {
                    let name = keyword_as_name(token).unwrap().to_string();
                    self.advance();
                    name
                }
                other => return Err(format!("Expected attribute name, found {}", found(&other))),
            };

            while matches!(self.peek(), Some(Token::Minus | Token::Colon)) {
                let sep = if matches!(self.peek(), Some(Token::Colon)) {
                    ':'
                } else {
                    '-'
                };
                self.advance();
                let next_name = match self.peek() {
                    Some(Token::Ident(part)) => {
                        let part = part.clone();
                        self.advance();
                        Some(part)
                    }
                    Some(token) if keyword_as_name(token).is_some() => {
                        let part = keyword_as_name(token).unwrap().to_string();
                        self.advance();
                        Some(part)
                    }
                    _ => None,
                };
                if let Some(part) = next_name {
                    attr_name.push(sep);
                    attr_name.push_str(&part);
                } else {
                    break;
                }
            }

            let value = if matches!(self.peek(), Some(Token::Eq)) {
                self.advance();
                if let Some(Token::StringLit(s)) = self.peek() {
                    let s = s.clone();
                    self.advance();
                    Some(JsxAttributeValue::Str(decode_jsx_entities(&s, true)))
                } else if matches!(self.peek(), Some(Token::LBrace)) {
                    self.advance();
                    let expr = self.parse_expr()?;
                    self.expect(&Token::RBrace)?;
                    Some(JsxAttributeValue::Expr(expr))
                } else {
                    return Err(
                        "Expected string literal or `{expr}` for JSX attribute value".to_string(),
                    );
                }
            } else {
                None
            };

            attributes.push(JsxAttribute {
                name: attr_name,
                value,
                span: self.finish_span(attr_start),
            });
        }

        if matches!(self.peek(), Some(Token::Slash)) {
            self.advance();
            self.expect(&Token::Gt)?;
            let span = self.finish_span(__start);
            return Ok(ExprKind::JsxElement(Box::new(JsxElement {
                tag,
                attributes,
                children: Vec::new(),
                span,
            }))
            .spanned(span));
        }

        self.expect(&Token::Gt)?;

        let mut children = Vec::new();
        loop {
            if matches!(self.peek(), Some(Token::Lt)) && matches!(self.peek2(), Some(Token::Slash))
            {
                self.advance();
                self.advance();
                let closing_tag = match self.peek() {
                    Some(Token::Ident(name)) => {
                        let name = name.clone();
                        self.advance();
                        name
                    }
                    Some(token) if keyword_as_name(token).is_some() => {
                        let name = keyword_as_name(token).unwrap().to_string();
                        self.advance();
                        name
                    }
                    other => {
                        return Err(format!(
                            "Expected closing tag name, found {}",
                            found(&other)
                        ));
                    }
                };
                if closing_tag != tag {
                    return Err(format!(
                        "Expected closing tag `</{tag}>`, found `</{closing_tag}>`"
                    ));
                }
                self.expect(&Token::Gt)?;
                break;
            }

            if matches!(self.peek(), Some(Token::Lt)) {
                if matches!(self.peek2(), Some(Token::Gt)) {
                    let fragment = self.parse_jsx_fragment()?;
                    if let ExprKind::JsxFragment(frag) = fragment.kind {
                        children.push(JsxChild::Fragment(frag));
                    }
                } else {
                    let child_elem = self.parse_jsx_element()?;
                    if let ExprKind::JsxElement(elem) = child_elem.kind {
                        children.push(JsxChild::Element(elem));
                    }
                }
                continue;
            }

            if matches!(self.peek(), Some(Token::LBrace)) {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&Token::RBrace)?;
                children.push(JsxChild::Expr(expr));
                continue;
            }

            if self.peek().is_none() {
                return Err(format!("Unclosed JSX tag `<{tag}>` at end of file"));
            }

            children.push(self.parse_jsx_text());
        }

        // What a component receives is a value, and the spaces around it are
        // not part of it.
        if tag.starts_with(char::is_uppercase) {
            let blank = |child: Option<&JsxChild>| matches!(child, Some(JsxChild::Text(text)) if text == " ");
            if blank(children.last()) {
                children.pop();
            }
            if blank(children.first()) {
                children.remove(0);
            }
        }

        let span = self.finish_span(__start);
        Ok(ExprKind::JsxElement(Box::new(JsxElement {
            tag,
            attributes,
            children,
            span,
        }))
        .spanned(span))
    }

    /// The text of an element up to its next child. Any run of white space in it
    /// counts as one space.
    fn parse_jsx_text(&mut self) -> JsxChild {
        let mut text = String::new();
        while !matches!(self.peek(), Some(Token::Lt | Token::LBrace) | None) {
            let index = self.pos;
            if let Some(Token::Unrecognized(raw)) = self.advance() {
                let words = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                let space = |edge: bool| if edge { " " } else { "" };
                text.push_str(space(raw.starts_with(char::is_whitespace)));
                text.push_str(&words);
                text.push_str(space(
                    !words.is_empty() && raw.ends_with(char::is_whitespace),
                ));
                self.jsx_text_tokens.insert(index);
            }
        }
        JsxChild::Text(decode_jsx_entities(&text, false))
    }

    pub(super) fn parse_jsx_fragment(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        self.expect(&Token::Lt)?;
        self.expect(&Token::Gt)?;

        let mut children = Vec::new();
        loop {
            if matches!(self.peek(), Some(Token::Lt)) && matches!(self.peek2(), Some(Token::Slash))
            {
                let mark = self.mark();
                self.advance();
                self.advance();
                if matches!(self.peek(), Some(Token::Gt)) {
                    self.advance();
                    break;
                }
                self.reset(mark);
            }

            if matches!(self.peek(), Some(Token::Lt)) {
                if matches!(self.peek2(), Some(Token::Gt)) {
                    let fragment = self.parse_jsx_fragment()?;
                    if let ExprKind::JsxFragment(frag) = fragment.kind {
                        children.push(JsxChild::Fragment(frag));
                    }
                } else {
                    let child_elem = self.parse_jsx_element()?;
                    if let ExprKind::JsxElement(elem) = child_elem.kind {
                        children.push(JsxChild::Element(elem));
                    }
                }
                continue;
            }

            if matches!(self.peek(), Some(Token::LBrace)) {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&Token::RBrace)?;
                children.push(JsxChild::Expr(expr));
                continue;
            }

            if self.peek().is_none() {
                return Err("Unclosed JSX fragment `<>` at end of file".to_string());
            }

            children.push(self.parse_jsx_text());
        }

        let span = self.finish_span(__start);
        Ok(ExprKind::JsxFragment(Box::new(JsxFragment { children, span })).spanned(span))
    }

    fn inexact_float(&mut self, literal: Option<std::ops::Range<usize>>) -> String {
        self.stash_plain("float literal does not fit in f64".to_string(), literal)
    }

    /// `literal` is the span of the whole token, so that what is inside an
    /// interpolation keeps its place in the file.
    pub(super) fn parse_template_literal(
        &mut self,
        source: &str,
        literal: Span,
    ) -> Result<Vec<TemplatePart>, String> {
        let content = source;
        let content_start = (!literal.is_dummy()
            && literal.to_range().len() == source.len() + "``".len())
        .then(|| literal.to_range().start + "`".len());
        let mut parts = Vec::new();
        let whole = || (!literal.is_dummy()).then(|| literal.to_range());
        let pieces =
            split_template_literal(source).map_err(|message| self.stash_plain(message, whole()))?;
        for piece in pieces {
            match piece {
                TemplatePiece::Text(text) => parts.push(TemplatePart::Text(
                    crate::lexer::decode_string_content(text),
                )),
                TemplatePiece::Interpolation(source) => {
                    let (expression_source, format_spec) = Self::split_template_format_spec(source);
                    // The interpolation is a slice of `content`.
                    let offset = content_start.map(|start| {
                        start + expression_source.as_ptr().addr() - content.as_ptr().addr()
                    });
                    let lexed = crate::lexer::lex_spanned(expression_source).map_err(|error| {
                        let range = offset
                            .map(|offset| error.range.start + offset..error.range.end + offset);
                        self.stash_plain(
                            "Invalid token in template interpolation".to_string(),
                            range.or_else(whole),
                        )
                    })?;
                    let (tokens, mut ranges): (Vec<_>, Vec<_>) = lexed.into_iter().unzip();
                    let mut parser = if let Some(offset) = offset {
                        for range in &mut ranges {
                            *range = range.start + offset..range.end + offset;
                        }
                        Parser::new_with_ranges(tokens, ranges)
                    } else {
                        Parser::new(tokens)
                    };
                    parser.depth = self.depth;
                    let parsed = parser.parse_expr().and_then(|expression| {
                        if parser.peek().is_none() {
                            return Ok(expression);
                        }
                        let unread = parser.token_ranges.get(parser.pos).cloned();
                        Err(parser.stash_plain(
                            "Unexpected token in template interpolation".to_string(),
                            unread,
                        ))
                    });
                    let expression = match parsed {
                        Ok(expression) => expression,
                        Err(message) => {
                            let mut error = parser.failure(message);
                            error.at_end_of_input = false;
                            error.message = error
                                .message
                                .replace("found end of file", "found the end of the interpolation");
                            if error.span.is_none() {
                                error.span = parser
                                    .token_ranges
                                    .get(
                                        parser.pos.min(parser.token_ranges.len().saturating_sub(1)),
                                    )
                                    .cloned()
                                    .or_else(whole);
                            }
                            let message = error.message.clone();
                            self.pending_error.get_or_insert(error);
                            return Err(message);
                        }
                    };
                    parts.push(TemplatePart::Expr(expression, format_spec));
                }
            }
        }
        Ok(parts)
    }

    pub(super) fn parse_expr_from_ident(&mut self, name: String) -> Result<Expr, String> {
        let __start = self.previous_span();
        let mark = self.mark();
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
                    self.reset(mark);
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let args = self.parse_args()?;
            return Ok(ExprKind::FnCall {
                callee: name,
                type_args,
                args,
            }
            .spanned(self.finish_span(__start)));
        }

        Ok(ExprKind::Ident(name).spanned(self.finish_span(__start)))
    }

    pub(super) fn parse_array_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.expect_semicolon("destructuring declaration")?;
        Ok(Item::Stmt(
            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            }
            .spanned(self.finish_span(__stmt_start)),
        ))
    }

    pub(super) fn parse_object_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.expect_semicolon("destructuring declaration")?;
        Ok(Item::Stmt(
            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            }
            .spanned(self.finish_span(__stmt_start)),
        ))
    }

    pub(super) fn parse_array_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.expect_semicolon("destructuring declaration")?;
        Ok(StmtKind::ArrayDestructure {
            mutable,
            bindings,
            value,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    pub(super) fn parse_object_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.expect_semicolon("destructuring declaration")?;
        Ok(StmtKind::ObjectDestructure {
            mutable,
            bindings,
            value,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    pub(super) fn parse_array_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance();
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBracket) | None) {
            let (name, discarded) = if matches!(self.peek(), Some(Token::Ident(s)) if s == "_") {
                self.advance();
                (format!("__tyrus_discard_{}", self.pos), true)
            } else {
                (self.expect_binding_ident(BindingKind::Variable)?, false)
            };
            let ty = Type::Infer;
            bindings.push(DestructureBinding {
                name,
                mutable,
                ty,
                discarded,
            });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(bindings)
    }

    pub(super) fn parse_object_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance();
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let name = self.expect_binding_ident(BindingKind::Variable)?;
            let ty = Type::Infer;
            bindings.push(DestructureBinding {
                name,
                mutable,
                ty,
                discarded: false,
            });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBrace)?;
        Ok(bindings)
    }

    // `(): (() => void) => body`: read as a function type, the parenthesized return type would
    // take the arrow's own `=>` and parse the body as an object type. When that leaves no `=>`
    // for the arrow, the parentheses only group the return type.
    fn parse_arrow_return_type(&mut self) -> Result<Type, String> {
        let start = self.pos;
        let pending_error = self.pending_error.clone();
        let first = self.parse_type();
        let arrow_follows = matches!(self.peek(), Some(Token::Arrow | Token::Throws));
        if (first.is_ok() && arrow_follows)
            || !matches!(self.tokens.get(start), Some(Token::LParen))
        {
            return first;
        }
        self.pos = start;
        self.pending_error = pending_error;
        self.group_parenthesized_type = true;
        let grouped = self.parse_type();
        self.group_parenthesized_type = false;
        match grouped {
            Ok(ty) if matches!(self.peek(), Some(Token::Arrow | Token::Throws)) => Ok(ty),
            _ => first,
        }
    }

    pub(super) fn parse_arrow_fn_parts(&mut self) -> Result<ParsedFunctionParts, String> {
        let __stmt_start = self.start_span();
        let type_params = self.parse_type_params()?;
        self.type_parameter_scopes
            .push(type_params.iter().map(|param| param.name.clone()).collect());
        self.expect(&Token::LParen)?;
        let params = self.parse_params()?;
        self.expect(&Token::RParen)?;

        let ret_type = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            if matches!(self.peek(), Some(Token::Arrow)) {
                Type::Infer
            } else {
                self.parse_arrow_return_type()?
            }
        } else {
            Type::Infer
        };

        let throws = self.parse_throws_clause()?;

        self.expect(&Token::Arrow)?;

        if !matches!(self.peek(), Some(Token::LBrace)) {
            let expr = self.parse_expr()?;
            self.type_parameter_scopes.pop();
            return Ok((
                type_params,
                params,
                ret_type,
                throws,
                vec![StmtKind::Return(Some(expr)).spanned(self.finish_span(__stmt_start))],
            ));
        }

        let body = self.parse_block()?;
        self.type_parameter_scopes.pop();
        Ok((type_params, params, ret_type, throws, body))
    }

    pub(super) fn parse_literal_expr(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        match self.advance() {
            Some(Token::StringLit(s)) => {
                Ok(ExprKind::StrLit(s.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::RegexLit(literal)) => Ok(ExprKind::RegexLit {
                pattern: literal.pattern.clone(),
                flags: literal.flags.clone(),
            }
            .spanned(self.finish_span(__start))),
            Some(Token::IntLit(n)) => Ok(ExprKind::IntLit(*n).spanned(self.finish_span(__start))),
            Some(Token::IntOverflowLit(raw)) => raw
                .parse::<u128>()
                .map(|value| ExprKind::UIntLit(value).spanned(self.finish_span(__start)))
                .map_err(|_| "integer literal does not fit in u128".to_string()),
            Some(Token::FloatLit(f)) => {
                Ok(ExprKind::FloatLit(f.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::SpecialFloatLit(f)) => {
                Ok(ExprKind::FloatLit(f.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::FloatOverflowLit) => {
                let literal =
                    (!self.previous_span().is_dummy()).then(|| self.previous_span().to_range());
                Err(self.inexact_float(literal))
            }
            Some(Token::True) => Ok(ExprKind::BoolLit(true).spanned(self.finish_span(__start))),
            Some(Token::False) => Ok(ExprKind::BoolLit(false).spanned(self.finish_span(__start))),
            Some(Token::Null) => Ok(ExprKind::Null.spanned(self.finish_span(__start))),
            Some(Token::None) => Ok(ExprKind::None.spanned(self.finish_span(__start))),
            other => Err(format!("Expected literal, found {}", found(&other))),
        }
    }

    /// A literal in a pattern, where a number can be negative.
    pub(super) fn parse_pattern_literal(&mut self) -> Result<Expr, String> {
        let start = self.start_span();
        if !matches!(self.peek(), Some(Token::Minus)) {
            return self.parse_literal_expr();
        }
        self.advance();
        let number = self.parse_literal_expr()?;
        if !matches!(number.kind(), ExprKind::IntLit(_) | ExprKind::FloatLit(_)) {
            return Err("Expected a number after `-` in a pattern".to_string());
        }
        Ok(ExprKind::Neg(Box::new(number)).spanned(self.finish_span(start)))
    }
}

include!("../html_entities.rs");

fn decode_jsx_entities(text: &str, in_attribute: bool) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut remaining = text;
    while let Some(ampersand) = remaining.find('&') {
        decoded.push_str(&remaining[..ampersand]);
        remaining = &remaining[ampersand + 1..];
        if let Some((character, consumed)) = decode_numeric_html_entity(remaining) {
            decoded.push(character);
            remaining = &remaining[consumed..];
        } else if let Some((replacement, consumed)) =
            decode_named_html_entity(remaining, in_attribute)
        {
            decoded.push_str(replacement);
            remaining = &remaining[consumed..];
        } else {
            decoded.push('&');
        }
    }
    decoded.push_str(remaining);
    decoded
}

fn decode_named_html_entity(input: &str, in_attribute: bool) -> Option<(&'static str, usize)> {
    let mut matched = None;
    for length in 1..=input.len().min(MAX_HTML_ENTITY_NAME_LENGTH) {
        let Some(candidate) = input.get(..length) else {
            break;
        };
        if !candidate.is_ascii() {
            break;
        }
        if let Ok(index) = HTML_ENTITIES.binary_search_by(|(name, _)| name.cmp(&candidate)) {
            if in_attribute
                && !candidate.ends_with(';')
                && input
                    .as_bytes()
                    .get(length)
                    .is_some_and(|next| next.is_ascii_alphanumeric() || *next == b'=')
            {
                continue;
            }
            matched = Some((HTML_ENTITIES[index].1, length));
        }
    }
    matched
}

fn decode_numeric_html_entity(input: &str) -> Option<(char, usize)> {
    let numeric = input.strip_prefix('#')?;
    let (digits, radix, prefix_length) = if let Some(hex) = numeric
        .strip_prefix('x')
        .or_else(|| numeric.strip_prefix('X'))
    {
        (hex, 16_u32, 2)
    } else {
        (numeric, 10_u32, 1)
    };
    let mut value = Some(0_u32);
    let mut digit_count = 0;
    for byte in digits.bytes() {
        let digit = char::from(byte).to_digit(radix);
        let Some(digit) = digit else { break };
        value = value.and_then(|current| current.checked_mul(radix)?.checked_add(digit));
        digit_count += 1;
    }
    if digit_count == 0 {
        return None;
    }
    let mut consumed = prefix_length + digit_count;
    if digits.as_bytes().get(digit_count) == Some(&b';') {
        consumed += 1;
    }
    let code_point = value.unwrap_or(0xFFFD);
    let code_point = match code_point {
        0 | 0xD800..=0xDFFF | 0x110000.. => 0xFFFD,
        0x80..=0x9F => C1_HTML_REPLACEMENTS[(code_point - 0x80) as usize],
        _ => code_point,
    };
    Some((char::from_u32(code_point).unwrap_or('\u{fffd}'), consumed))
}

const C1_HTML_REPLACEMENTS: [u32; 32] = [
    0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039,
    0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC,
    0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178,
];

/// One piece of a template literal, exactly as it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplatePiece<'a> {
    Text(&'a str),
    /// What is between `${` and its `}`, format specifier included.
    Interpolation(&'a str),
}

/// Splits what is between the backticks of a template literal into its text
/// and its interpolations.
pub fn split_template_literal(source: &str) -> Result<Vec<TemplatePiece<'_>>, String> {
    let mut pieces = Vec::new();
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
            pieces.push(TemplatePiece::Text(&source[text_start..i]));
        }

        let expr_start = i + 2;
        let Some(end) = crate::lexer::interpolation_end(source, expr_start) else {
            return Err("Unclosed interpolation in template literal".to_string());
        };
        pieces.push(TemplatePiece::Interpolation(&source[expr_start..end]));
        i = end + 1;
        text_start = i;
    }

    if text_start < source.len() {
        pieces.push(TemplatePiece::Text(&source[text_start..]));
    }
    Ok(pieces)
}
