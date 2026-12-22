use super::*;

impl Parser {
    pub(super) fn parse_pipe(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_null_coalesce()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::PipeOperator)) {
            self.advance();
            let right = self.parse_postfix()?;
            self.link_chain(&mut links)?;
            left = ExprKind::Pipeline {
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_null_coalesce(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_or()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::NullCoalesce)) {
            self.advance();
            let right = self.parse_or()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::NullCoalesce,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    /// Reads a ternary's first branch. A `?` inside it that looked ahead, saw an
    /// expression and then `:`, decided to open a ternary of its own; in
    /// `c ? load()? - x : y` that `:` belongs to the outer ternary, and taking
    /// it leaves the outer one without its `:`. When that happens, the last such
    /// decision inside the branch becomes a try and the branch is read again,
    /// until the branch ends at a `:` or no decision is left to revisit.
    pub(super) fn parse_ternary_branch(&mut self) -> Result<Expr, String> {
        let branch_start = self.pos;
        let mark = self.mark();
        let depth = self.depth;
        loop {
            let branch = self.parse_expr()?;
            if matches!(self.peek(), Some(Token::Colon)) {
                return Ok(branch);
            }
            let revisit = self
                .question_decisions
                .range(branch_start..self.pos)
                .rev()
                .find(|(_, is_try)| !**is_try)
                .map(|(position, _)| *position);
            let Some(question) = revisit else {
                return Ok(branch);
            };
            self.question_decisions.insert(question, true);
            self.reset(mark.clone());
            self.depth = depth;
        }
    }

    pub(super) fn parse_ternary(&mut self) -> Result<Expr, String> {
        self.parse_ternary_chain(&mut 0)
    }

    pub(super) fn parse_ternary_chain(&mut self, links: &mut usize) -> Result<Expr, String> {
        let __start = self.start_span();
        let expr = self.parse_pipe()?;
        if matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            let then_expr = self.parse_ternary_branch()?;
            self.expect(&Token::Colon)?;
            self.link_chain(links)?;
            let else_expr = self.parse_ternary_chain(links)?;
            return Ok(ExprKind::Ternary {
                cond: Box::new(expr),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            }
            .spanned(self.finish_span(__start)));
        }
        Ok(expr)
    }

    pub(super) fn parse_or(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_and()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::Or)) {
            self.advance();
            let right = self.parse_and()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_and(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_or()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::And)) {
            self.advance();
            let right = self.parse_bitwise_or()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_bitwise_or(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_xor()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::Pipe)) {
            self.advance();
            let right = self.parse_bitwise_xor()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_bitwise_xor(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_and()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::Caret)) {
            self.advance();
            let right = self.parse_bitwise_and()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_bitwise_and(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_equality()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            let right = self.parse_equality()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_shift(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_addition()?;
        let mut links = 0usize;

        loop {
            let op = match self.peek() {
                Some(Token::Shl) => BinOp::Shl,
                Some(Token::Shr) => BinOp::Shr,
                Some(Token::UShr) => BinOp::UShr,
                _ => break,
            };
            self.advance();
            let right = self.parse_addition()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_equality(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_comparison()?;
        let mut links = 0usize;

        while matches!(self.peek(), Some(Token::NotEqEq)) {
            self.advance();
            let right = self.parse_comparison()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op: BinOp::Neq,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_comparison(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_chained_comparison()?;
        let mut links = 0usize;

        loop {
            let negate =
                matches!(self.peek(), Some(Token::Bang)) && matches!(self.peek2(), Some(Token::In));
            if negate {
                self.advance();
            } else if !matches!(self.peek(), Some(Token::In)) {
                break;
            }
            self.advance();
            let right = self.parse_chained_comparison()?;
            let in_expr = ExprKind::In {
                key: Box::new(left),
                object: Box::new(right),
            }
            .spanned(self.finish_span(__start));
            self.link_chain(&mut links)?;
            left = if negate {
                ExprKind::Not(Box::new(in_expr)).spanned(self.finish_span(__start))
            } else {
                in_expr
            };
        }

        loop {
            let negate =
                matches!(self.peek(), Some(Token::Bang)) && matches!(self.peek2(), Some(Token::Is));
            if negate {
                self.advance();
            } else if !matches!(self.peek(), Some(Token::Is)) {
                break;
            }
            self.advance();
            let ty = self.parse_type()?;
            let is_expr = ExprKind::Is {
                expr: Box::new(left),
                ty,
            }
            .spanned(self.finish_span(__start));
            self.link_chain(&mut links)?;
            left = if negate {
                ExprKind::Not(Box::new(is_expr)).spanned(self.finish_span(__start))
            } else {
                is_expr
            };
        }

        Ok(left)
    }

    pub(super) fn parse_chained_comparison(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut terms = vec![self.parse_range()?];
        let mut ops = Vec::new();

        loop {
            let op = match self.peek() {
                Some(Token::Gt) => BinOp::Gt,
                Some(Token::Lt) => BinOp::Lt,
                Some(Token::Gte) => BinOp::Gte,
                Some(Token::Lte) => BinOp::Lte,
                Some(Token::EqEqEq) => BinOp::Eq,
                _ => break,
            };
            self.advance();
            terms.push(self.parse_range()?);
            ops.push(op);
        }
        if let Some((written, strict)) = self.loose_equality() {
            return Err(self.stash_loose_equality_error(written, strict));
        }

        match ops.len() {
            0 => Ok(terms.pop().expect("at least one term was parsed")),
            1 => {
                let op = ops.pop().expect("checked len == 1");
                let right = terms.pop().expect("two terms for one op");
                let left = terms.pop().expect("two terms for one op");
                Ok(ExprKind::BinOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                }
                .spanned(self.finish_span(__start)))
            }
            _ => Ok(ExprKind::ChainedComparison { terms, ops }.spanned(self.finish_span(__start))),
        }
    }

    pub(super) fn parse_range(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let start = self.parse_shift()?;

        let inclusive = match self.peek() {
            Some(Token::DotDot) => false,
            Some(Token::DotDotEq) => true,
            _ => return Ok(start),
        };
        self.advance();
        let end = self.parse_shift()?;

        Ok(ExprKind::Range {
            start: Box::new(start),
            end: Box::new(end),
            inclusive,
        }
        .spanned(self.finish_span(__start)))
    }

    pub(super) fn parse_addition(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_multiplication()?;
        let mut links = 0usize;

        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinOp::Add,
                Some(Token::Minus) => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplication()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_power()?;
        let mut links = 0usize;

        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinOp::Mul,
                Some(Token::Slash) => BinOp::Div,
                Some(Token::Percent) => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_power()?;
            self.link_chain(&mut links)?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    pub(super) fn parse_power(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let left = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Power)) {
            self.advance();
            let right = self.parse_power()?;
            return Ok(ExprKind::BinOp {
                op: BinOp::Pow,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start)));
        }
        Ok(left)
    }
}
