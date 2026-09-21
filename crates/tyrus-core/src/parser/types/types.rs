use super::*;

impl Parser {
    pub(super) fn parse_type(&mut self) -> Result<Type, String> {
        self.enter_recursion("type")?;
        let result = self.parse_type_flagged(true);
        self.depth -= 1;
        result
    }

    /// `allow_optional` is false only while parsing a conditional type's
    /// `extends` clause, where a trailing `?` opens the conditional's true branch
    /// instead of marking the bound type optional.
    pub(super) fn parse_type_flagged(&mut self, allow_optional: bool) -> Result<Type, String> {
        if matches!(self.peek(), Some(Token::Readonly)) {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(Type::Readonly(Box::new(inner)));
        }

        // keyof T, the union of a type's property-name literals.
        if matches!(self.peek(), Some(Token::Ident(name)) if name == "keyof") {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(Type::KeyOf(Box::new(inner)));
        }

        // infer R, an inference variable inside a conditional's extends clause.
        if matches!(self.peek(), Some(Token::Ident(name)) if name == "infer") {
            self.advance();
            let name = match self.advance() {
                Some(Token::Ident(variable)) => variable.clone(),
                other => {
                    return Err(format!(
                        "expected an inference variable name after `infer`, found {}",
                        found(&other)
                    ));
                }
            };
            return Ok(Type::InferVar(name));
        }

        // (T1, T2) => Ret, parameters may be named (`(x: i32) => i32`), matching
        // TypeScript; the names are documentary and only the types are kept.
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let mut params = Vec::new();
            // Whether anything in the parentheses could only belong to a
            // parameter list, a name or a rest marker. `(T)` without either is
            // ambiguous until the token after `)` decides it.
            let mut parameter_list_only = false;
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                // Optional rest marker: `(...args: i32[]) => void`.
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    self.advance();
                    parameter_list_only = true;
                }
                // Optional parameter name: `name:` or `name?:`. Requires the
                // colon so an optional type name like `(Foo?) => R` is not
                // mistaken for a named parameter.
                let named = matches!(self.peek(), Some(Token::Ident(_)))
                    && (matches!(self.peek2(), Some(Token::Colon))
                        || (matches!(self.peek2(), Some(Token::Question))
                            && matches!(self.tokens.get(self.pos + 2), Some(Token::Colon))));
                if named {
                    parameter_list_only = true;
                    self.advance(); // parameter name
                    if matches!(self.peek(), Some(Token::Question)) {
                        self.advance();
                    }
                    self.expect(&Token::Colon)?;
                }
                params.push(self.parse_type()?);
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(&Token::RParen)?;
            // No arrow after `)`: the parentheses were grouping a type, not
            // listing parameters. `((n: i32) => i32)[]` is the shape that
            // needs this, the grammar saw `)` followed by `[` and demanded the
            // arrow of a function type, so an array of function type could only
            // be written through an alias. One unnamed entry and no rest marker
            // is what makes the group unambiguous.
            if !matches!(self.peek(), Some(Token::Arrow))
                && params.len() == 1
                && !parameter_list_only
            {
                let mut grouped = params.pop().expect("length checked above");
                let mut array_depth = 0;
                while matches!(self.peek(), Some(Token::LBracket)) {
                    array_depth += 1;
                    if array_depth > MAX_RECURSION_DEPTH {
                        return Err("type is nested too deeply".to_string());
                    }
                    self.advance();
                    self.expect(&Token::RBracket)?;
                    grouped = Type::Array(Box::new(grouped));
                }
                if allow_optional && matches!(self.peek(), Some(Token::Question)) {
                    self.advance();
                    grouped = Type::Optional(Box::new(grouped));
                }
                return Ok(grouped);
            }
            self.expect(&Token::Arrow)?;
            let ret = self.parse_type()?;
            let function = Type::Function {
                params,
                ret: Box::new(ret),
            };
            // `(path: string) => string throws FsError`: what the function may
            // throw is part of its type, the way it is part of a declaration.
            if matches!(self.peek(), Some(Token::Throws)) {
                self.advance();
                let effects = match self.parse_type()? {
                    Type::Union(effects) => effects,
                    effect => vec![effect],
                };
                return Ok(Type::Throws {
                    function: Box::new(function),
                    effects,
                });
            }
            return Ok(function);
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

        let mut base = if matches!(self.peek(), Some(Token::LBrace)) {
            self.parse_inline_object_type()?
        } else if matches!(self.peek(), Some(Token::LBracket)) {
            self.parse_tuple_type()?
        } else if matches!(self.peek(), Some(Token::Ident(name)) if name == "Array") {
            self.advance();
            self.expect(&Token::Lt)?;
            let element = self.parse_type()?;
            self.expect_gt()?;
            Type::Array(Box::new(element))
        } else {
            self.parse_base_type()?
        };

        // `T[][]...` builds a nested type iteratively; cap the depth so an
        // adversarial `i32[]` repeated thousands of times cannot build a type
        // that overflows the stack when it is later dropped.
        let mut array_depth = 0;
        while matches!(self.peek(), Some(Token::LBracket)) {
            array_depth += 1;
            if array_depth > MAX_RECURSION_DEPTH {
                return Err("type is nested too deeply".to_string());
            }
            self.advance();
            self.expect(&Token::RBracket)?;
            base = Type::Array(Box::new(base));
        }

        // T?  (skipped in a conditional bound, where `?` is the separator)
        if allow_optional && matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            base = Type::Optional(Box::new(base));
        }

        // Union: A | B | C (without leading pipe)
        if matches!(self.peek(), Some(Token::Pipe)) {
            let mut variants = vec![base];
            while matches!(self.peek(), Some(Token::Pipe)) {
                self.advance();
                if !matches!(self.peek(), Some(Token::Pipe) | None)
                    && !matches!(self.peek(), Some(Token::RBrace) | Some(Token::Semicolon))
                {
                    let next = self.parse_type()?;
                    // Flatten nested unions (from recursive parse_type calls)
                    if let Type::Union(inner) = next {
                        variants.extend(inner);
                    } else {
                        variants.push(next);
                    }
                }
            }
            base = Type::Union(variants);
        }

        // Conditional type: `check extends bound ? then : otherwise`.
        if matches!(self.peek(), Some(Token::Extends)) {
            self.advance();
            let bound = self.parse_type_flagged(false)?;
            self.expect(&Token::Question)?;
            let then = self.parse_type()?;
            self.expect(&Token::Colon)?;
            let otherwise = self.parse_type()?;
            base = Type::Conditional {
                check: Box::new(base),
                bound: Box::new(bound),
                then: Box::new(then),
                otherwise: Box::new(otherwise),
            };
        }

        Ok(base)
    }

    /// Parses a `<T, U, ...>` type-argument list (the opening `<` included).
    pub(super) fn parse_type_arguments(&mut self) -> Result<Vec<Type>, String> {
        self.expect(&Token::Lt)?;
        let mut args = Vec::new();
        while !matches!(
            self.peek(),
            Some(Token::Gt) | Some(Token::Shr) | Some(Token::UShr) | None
        ) {
            args.push(self.parse_type()?);
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_gt()?;
        Ok(args)
    }

    pub(super) fn parse_tuple_type(&mut self) -> Result<Type, String> {
        self.expect(&Token::LBracket)?;
        let mut elements = Vec::new();
        while !matches!(self.peek(), Some(Token::RBracket) | None) {
            elements.push(self.parse_type()?);
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(Type::Tuple(elements))
    }

    pub(super) fn parse_type_params(&mut self) -> Result<Vec<TypeParam>, String> {
        if !matches!(self.peek(), Some(Token::Lt)) {
            return Ok(Vec::new());
        }
        self.advance();
        let mut params = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt) | None) {
            let name = self.expect_binding_ident(BindingKind::Type)?;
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
}
