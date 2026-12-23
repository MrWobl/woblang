use crate::ast::{BinaryOp, CastType, Expr, Literal, LogicalOp, Stmt, TemplatePart, UnaryOp};
use crate::lexer::{Lexer, Token, TokenKind};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[line {}, col {}] {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for ParseError {}

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, current: 0 }
    }

    pub fn parse(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut statements = Vec::new();
        self.skip_newlines();
        while !self.is_at_end() {
            statements.push(self.declaration()?);
            self.skip_newlines();
        }
        Ok(statements)
    }

    fn declaration(&mut self) -> Result<Stmt, ParseError> {
        if self.match_kind(&[TokenKindDiscriminant::Do]) {
            return self.function_decl();
        }
        if self.match_kind(&[TokenKindDiscriminant::Use]) {
            return self.use_statement();
        }
        self.statement()
    }

    fn function_decl(&mut self) -> Result<Stmt, ParseError> {
        let name_tok = self.consume_ident("Expected function name after 'do'")?;
        let (name, line, col) = (name_tok_ident(&name_tok), name_tok.line, name_tok.col);
        self.consume(
            TokenKindDiscriminant::LParen,
            "Expected '(' after function name",
        )?;
        let mut params = Vec::new();
        if !self.check(TokenKindDiscriminant::RParen) {
            let p = self.consume_ident("Expected parameter name")?;
            params.push(name_tok_ident(&p));
            while self.match_kind(&[TokenKindDiscriminant::Comma]) {
                let p = self.consume_ident("Expected parameter name")?;
                params.push(name_tok_ident(&p));
            }
        }
        self.consume(
            TokenKindDiscriminant::RParen,
            "Expected ')' after parameters",
        )?;
        let body = self.block_statement()?;
        Ok(Stmt::Function {
            name,
            params,
            body,
            line,
            col,
        })
    }

    fn use_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        if self.check(TokenKindDiscriminant::String) {
            let path_tok = self.advance().clone();
            let path = match &path_tok.kind {
                TokenKind::String(s) => s.clone(),
                _ => unreachable!(),
            };
            let mut alias = None;
            let mut selector = None;
            if self.match_kind(&[TokenKindDiscriminant::As]) {
                let name = self.consume_ident("Expected alias name after 'as'")?;
                alias = Some(name_tok_ident(&name));
            } else if self.match_kind(&[TokenKindDiscriminant::RShift]) {
                let func = self.consume_ident("Expected symbol name after '>>'")?;
                selector = Some(name_tok_ident(&func));
            }
            self.consume_statement_end()?;
            return Ok(Stmt::Import {
                path,
                alias,
                selector,
                line: kw.line,
                col: kw.col,
            });
        }
        let module_tok = self.consume_ident("Expected module name after 'use'")?;
        let module = name_tok_ident(&module_tok);
        let selector = if self.match_kind(&[TokenKindDiscriminant::RShift]) {
            let func = self.consume_ident("Expected function name after '>>'")?;
            Some(name_tok_ident(&func))
        } else {
            None
        };
        self.consume_statement_end()?;
        Ok(Stmt::Use {
            module,
            selector,
            line: kw.line,
            col: kw.col,
        })
    }

    fn statement(&mut self) -> Result<Stmt, ParseError> {
        if self.match_kind(&[TokenKindDiscriminant::If]) {
            return self.if_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::While]) {
            return self.while_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::For]) {
            return self.for_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Say]) {
            return self.say_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Return]) {
            return self.return_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Break]) {
            return self.break_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Continue]) {
            return self.continue_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Try]) {
            return self.try_statement();
        }
        if self.match_kind(&[TokenKindDiscriminant::Throw]) {
            return self.throw_statement();
        }
        // Default assignment: IDENT '?=' expr (assign only if nil/undefined)
        if self.check(TokenKindDiscriminant::Ident)
            && self.check_next(TokenKindDiscriminant::QuestionEq)
        {
            let name_tok = self.advance().clone();
            let name = name_tok_ident(&name_tok);
            let line = name_tok.line;
            let col = name_tok.col;
            self.consume(
                TokenKindDiscriminant::QuestionEq,
                "Expected '?=' after identifier",
            )?;
            let initializer = self.expression()?;
            self.consume_statement_end()?;
            return Ok(Stmt::DefaultAssign {
                name,
                initializer,
                line,
                col,
            });
        }
        // Assignment / var decl: IDENT '=' expr
        if self.check(TokenKindDiscriminant::Ident) && self.check_next(TokenKindDiscriminant::Eq) {
            let name_tok = self.advance().clone();
            let name = name_tok_ident(&name_tok);
            let line = name_tok.line;
            let col = name_tok.col;
            self.consume(TokenKindDiscriminant::Eq, "Expected '=' after identifier")?;
            let initializer = self.expression()?;
            self.consume_statement_end()?;
            return Ok(Stmt::VarDecl {
                name,
                initializer,
                line,
                col,
            });
        }

        let expr = self.expression()?;
        self.consume_statement_end()?;
        Ok(Stmt::Expr(expr))
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let condition = self.expression()?;
        let then_branch = self.block_statement()?;
        let mut else_branch = None;
        self.skip_newlines();
        if self.match_kind(&[TokenKindDiscriminant::Else]) {
            if self.match_kind(&[TokenKindDiscriminant::If]) {
                let nested = self.if_statement()?;
                else_branch = Some(vec![nested]);
            } else {
                else_branch = Some(self.block_statement()?);
            }
        }
        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
            line: kw.line,
            col: kw.col,
        })
    }

    fn while_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let condition = self.expression()?;
        let body = self.block_statement()?;
        Ok(Stmt::While {
            condition,
            body,
            line: kw.line,
            col: kw.col,
        })
    }

    fn for_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let name_tok = self.consume_ident("Expected loop variable name after 'for'")?;
        self.consume(TokenKindDiscriminant::In, "Expected 'in' in for loop")?;
        let iterable = self.expression()?;
        let body = self.block_statement()?;
        Ok(Stmt::For {
            name: name_tok_ident(&name_tok),
            iterable,
            body,
            line: kw.line,
            col: kw.col,
        })
    }

    fn say_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let expr = self.expression()?;
        self.consume_statement_end()?;
        Ok(Stmt::Say {
            expr,
            line: kw.line,
            col: kw.col,
        })
    }

    fn return_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let value = if self.check(TokenKindDiscriminant::Newline)
            || self.check(TokenKindDiscriminant::RBrace)
            || self.is_at_end()
        {
            None
        } else {
            Some(self.expression()?)
        };
        self.consume_statement_end()?;
        Ok(Stmt::Return {
            value,
            line: kw.line,
            col: kw.col,
        })
    }

    fn break_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        self.consume_statement_end()?;
        Ok(Stmt::Break {
            line: kw.line,
            col: kw.col,
        })
    }

    fn continue_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        self.consume_statement_end()?;
        Ok(Stmt::Continue {
            line: kw.line,
            col: kw.col,
        })
    }

    fn try_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let body = self.block_statement()?;
        self.skip_newlines();
        self.consume(
            TokenKindDiscriminant::Catch,
            "Expected 'catch' after 'try' block",
        )?;
        let catch_name = if self.check(TokenKindDiscriminant::Ident) {
            Some(name_tok_ident(self.advance()))
        } else {
            None
        };
        let catch_body = self.block_statement()?;
        Ok(Stmt::Try {
            body,
            catch_name,
            catch_body,
            line: kw.line,
            col: kw.col,
        })
    }

    fn throw_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let expr = self.expression()?;
        self.consume_statement_end()?;
        Ok(Stmt::Throw {
            expr,
            line: kw.line,
            col: kw.col,
        })
    }

    fn block_statement(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.skip_newlines();
        self.consume(TokenKindDiscriminant::LBrace, "Expected '{' to start block")?;
        let mut statements = Vec::new();
        self.skip_newlines();
        while !self.check(TokenKindDiscriminant::RBrace) && !self.is_at_end() {
            statements.push(self.declaration()?);
            self.skip_newlines();
        }
        self.consume(TokenKindDiscriminant::RBrace, "Expected '}' after block")?;
        Ok(statements)
    }

    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.assignment()
    }

    fn assignment(&mut self) -> Result<Expr, ParseError> {
        let expr = self.pipeline()?;
        if self.match_kind(&[TokenKindDiscriminant::Eq]) {
            let eq = self.previous().clone();
            let value = self.assignment()?;
            match expr {
                Expr::Variable { name, .. } => {
                    return Ok(Expr::Assign {
                        name,
                        value: Box::new(value),
                        line: eq.line,
                        col: eq.col,
                    });
                }
                Expr::Index {
                    object,
                    index,
                    line,
                    col,
                } => {
                    return Ok(Expr::IndexAssign {
                        object,
                        index,
                        value: Box::new(value),
                        line,
                        col,
                    });
                }
                Expr::Member {
                    object,
                    name,
                    line,
                    col,
                } => {
                    return Ok(Expr::MemberAssign {
                        object,
                        name,
                        value: Box::new(value),
                        line,
                        col,
                    });
                }
                _ => return Err(self.err("Invalid assignment target", eq.line, eq.col)),
            }
        }
        Ok(expr)
    }

    /// Pipeline `|>`, push `<<`, pop `>>`.
    fn pipeline(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.or()?;
        loop {
            if self.match_kind(&[TokenKindDiscriminant::Pipe]) {
                let stage = self.pipeline_stage()?;
                expr = apply_pipeline_stage(stage, expr);
            } else if self.match_kind(&[TokenKindDiscriminant::LShift]) {
                let op = self.previous().clone();
                let value = self.pipeline()?;
                expr = Expr::Push {
                    object: Box::new(expr),
                    value: Box::new(value),
                    line: op.line,
                    col: op.col,
                };
            } else if self.match_kind(&[TokenKindDiscriminant::RShift]) {
                let op = self.previous().clone();
                expr = Expr::Pop {
                    object: Box::new(expr),
                    line: op.line,
                    col: op.col,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn pipeline_stage(&mut self) -> Result<Expr, ParseError> {
        if self.match_kind(&[TokenKindDiscriminant::Say]) {
            let t = self.previous().clone();
            return Ok(Expr::Variable {
                name: "say".to_string(),
                line: t.line,
                col: t.col,
            });
        }
        if self.match_kind(&[TokenKindDiscriminant::Read]) {
            let t = self.previous().clone();
            return Ok(Expr::Variable {
                name: "read".to_string(),
                line: t.line,
                col: t.col,
            });
        }
        self.call()
    }

    fn or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.and()?;
        while self.match_kind(&[TokenKindDiscriminant::Or]) {
            let op = self.previous().clone();
            let right = self.and()?;
            expr = Expr::Logical {
                left: Box::new(expr),
                op: LogicalOp::Or,
                right: Box::new(right),
                line: op.line,
                col: op.col,
            };
        }
        Ok(expr)
    }

    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.equality()?;
        while self.match_kind(&[TokenKindDiscriminant::And]) {
            let op = self.previous().clone();
            let right = self.equality()?;
            expr = Expr::Logical {
                left: Box::new(expr),
                op: LogicalOp::And,
                right: Box::new(right),
                line: op.line,
                col: op.col,
            };
        }
        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.comparison()?;
        while self.match_kind(&[TokenKindDiscriminant::EqEq, TokenKindDiscriminant::BangEq]) {
            let op_tok = self.previous().clone();
            let right = self.comparison()?;
            let op = if matches!(op_tok.kind, TokenKind::EqEq) {
                BinaryOp::Eq
            } else {
                BinaryOp::Ne
            };
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                line: op_tok.line,
                col: op_tok.col,
            };
        }
        Ok(expr)
    }

    fn comparison(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.term()?;
        while self.match_kind(&[
            TokenKindDiscriminant::Gt,
            TokenKindDiscriminant::GtEq,
            TokenKindDiscriminant::Lt,
            TokenKindDiscriminant::LtEq,
        ]) {
            let op_tok = self.previous().clone();
            let right = self.term()?;
            let op = match op_tok.kind {
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::GtEq => BinaryOp::Ge,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::LtEq => BinaryOp::Le,
                _ => unreachable!(),
            };
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                line: op_tok.line,
                col: op_tok.col,
            };
        }
        Ok(expr)
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.factor()?;
        while self.match_kind(&[TokenKindDiscriminant::Plus, TokenKindDiscriminant::Minus]) {
            let op_tok = self.previous().clone();
            let right = self.factor()?;
            let op = if matches!(op_tok.kind, TokenKind::Plus) {
                BinaryOp::Add
            } else {
                BinaryOp::Sub
            };
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                line: op_tok.line,
                col: op_tok.col,
            };
        }
        Ok(expr)
    }

    fn factor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.cast()?;
        while self.match_kind(&[
            TokenKindDiscriminant::Star,
            TokenKindDiscriminant::Slash,
            TokenKindDiscriminant::Percent,
        ]) {
            let op_tok = self.previous().clone();
            let right = self.cast()?;
            let op = match op_tok.kind {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => unreachable!(),
            };
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                line: op_tok.line,
                col: op_tok.col,
            };
        }
        Ok(expr)
    }

    /// `x as string`, `x as num`.
    fn cast(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.unary()?;
        loop {
            if self.match_kind(&[TokenKindDiscriminant::As]) {
                let op = self.previous().clone();
                let name_tok = self.consume_ident("Expected 'string' or 'num' after 'as'")?;
                let target = match name_tok_ident(&name_tok).as_str() {
                    "string" => CastType::String,
                    "num" => CastType::Num,
                    other => {
                        return Err(self.err(
                            &format!("Unknown cast type '{}' (expected 'string' or 'num')", other),
                            name_tok.line,
                            name_tok.col,
                        ));
                    }
                };
                expr = Expr::Cast {
                    object: Box::new(expr),
                    target,
                    line: op.line,
                    col: op.col,
                };
            } else if self.match_kind(&[TokenKindDiscriminant::Question]) {
                let op = self.previous().clone();
                expr = Expr::Try {
                    expr: Box::new(expr),
                    line: op.line,
                    col: op.col,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.match_kind(&[TokenKindDiscriminant::Bang, TokenKindDiscriminant::Minus]) {
            let op_tok = self.previous().clone();
            let right = self.unary()?;
            let op = if matches!(op_tok.kind, TokenKind::Bang) {
                UnaryOp::Not
            } else {
                UnaryOp::Neg
            };
            return Ok(Expr::Unary {
                op,
                right: Box::new(right),
                line: op_tok.line,
                col: op_tok.col,
            });
        }
        self.call()
    }

    fn call(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary()?;
        loop {
            if self.match_kind(&[TokenKindDiscriminant::LParen]) {
                expr = self.finish_call(expr)?;
            } else if self.match_kind(&[TokenKindDiscriminant::LBracket]) {
                let index = self.expression()?;
                let bracket =
                    self.consume(TokenKindDiscriminant::RBracket, "Expected ']' after index")?;
                expr = Expr::Index {
                    object: Box::new(expr),
                    index: Box::new(index),
                    line: bracket.line,
                    col: bracket.col,
                };
            } else if self.match_kind(&[TokenKindDiscriminant::Dot]) {
                let name_tok = self.consume_ident("Expected member name after '.'")?;
                expr = Expr::Member {
                    object: Box::new(expr),
                    name: name_tok_ident(&name_tok),
                    line: name_tok.line,
                    col: name_tok.col,
                };
            } else if self.match_kind(&[TokenKindDiscriminant::Question]) {
                let op = self.previous().clone();
                expr = Expr::Try {
                    expr: Box::new(expr),
                    line: op.line,
                    col: op.col,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn finish_call(&mut self, callee: Expr) -> Result<Expr, ParseError> {
        let mut args = Vec::new();
        if !self.check(TokenKindDiscriminant::RParen) {
            args.push(self.expression()?);
            while self.match_kind(&[TokenKindDiscriminant::Comma]) {
                args.push(self.expression()?);
            }
        }
        let paren = self.consume(
            TokenKindDiscriminant::RParen,
            "Expected ')' after arguments",
        )?;
        Ok(Expr::Call {
            callee: Box::new(callee),
            args,
            line: paren.line,
            col: paren.col,
        })
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let t = self.peek().clone();
        match &t.kind {
            TokenKind::False => {
                self.advance();
                Ok(Expr::Literal(Literal::Bool(false)))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Literal(Literal::Bool(true)))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Expr::Literal(Literal::Nil))
            }
            TokenKind::Number(n) => {
                let n = *n;
                self.advance();
                Ok(Expr::Literal(Literal::Number(n)))
            }
            TokenKind::String(s) => {
                let s = s.clone();
                self.advance();
                self.string_expr(&s, t.line, t.col)
            }
            TokenKind::Read => {
                self.advance();
                let mut prompt = None;
                if self.can_start_expression()
                    && !self.check(TokenKindDiscriminant::Newline)
                    && !self.check(TokenKindDiscriminant::RBrace)
                {
                    // Parse only a unary/postfix prompt so casts/pipes apply to the read result.
                    prompt = Some(Box::new(self.unary()?));
                }
                Ok(Expr::Read {
                    prompt,
                    line: t.line,
                    col: t.col,
                })
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();
                Ok(Expr::Variable {
                    name,
                    line: t.line,
                    col: t.col,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.expression()?;
                self.consume(
                    TokenKindDiscriminant::RParen,
                    "Expected ')' after expression",
                )?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut elements = Vec::new();
                if !self.check(TokenKindDiscriminant::RBracket) {
                    elements.push(self.expression()?);
                    while self.match_kind(&[TokenKindDiscriminant::Comma]) {
                        if self.check(TokenKindDiscriminant::RBracket) {
                            break;
                        }
                        elements.push(self.expression()?);
                    }
                }
                self.consume(
                    TokenKindDiscriminant::RBracket,
                    "Expected ']' after list literal",
                )?;
                Ok(Expr::List {
                    elements,
                    line: t.line,
                    col: t.col,
                })
            }
            TokenKind::LBrace => self.dict_expr(&t),
            _ => Err(self.err(
                &format!("Expected expression, got {:?}", t.kind),
                t.line,
                t.col,
            )),
        }
    }

    fn dict_expr(&mut self, token: &Token) -> Result<Expr, ParseError> {
        self.advance(); // '{'
        let mut entries = Vec::new();
        if !self.check(TokenKindDiscriminant::RBrace) {
            loop {
                let key_tok = self.peek().clone();
                let key = match &key_tok.kind {
                    TokenKind::Ident(_) | TokenKind::String(_) => {
                        self.advance();
                        name_tok_ident(&key_tok)
                    }
                    _ => {
                        return Err(self.err(
                            "Expected dict key (identifier or string)",
                            key_tok.line,
                            key_tok.col,
                        ));
                    }
                };
                self.consume(TokenKindDiscriminant::Colon, "Expected ':' after dict key")?;
                let value = self.expression()?;
                entries.push((key, value));
                if !self.match_kind(&[TokenKindDiscriminant::Comma]) {
                    break;
                }
                if self.check(TokenKindDiscriminant::RBrace) {
                    break;
                }
            }
        }
        self.consume(
            TokenKindDiscriminant::RBrace,
            "Expected '}' after dict literal",
        )?;
        Ok(Expr::Dict {
            entries,
            line: token.line,
            col: token.col,
        })
    }

    /// Turns `"text {expr}"` into literal text plus embedded expressions.
    fn string_expr(&self, content: &str, line: usize, col: usize) -> Result<Expr, ParseError> {
        let chars: Vec<char> = content.chars().collect();
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if ch == '\\' && i + 1 < chars.len() && (chars[i + 1] == '{' || chars[i + 1] == '}') {
                text.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if ch == '{' {
                if !text.is_empty() {
                    parts.push(TemplatePart::Text(std::mem::take(&mut text)));
                }
                let start = i + 1;
                let mut depth = 1usize;
                let mut in_string = false;
                let mut escaped = false;
                let mut j = start;
                while j < chars.len() && depth > 0 {
                    let c = chars[j];
                    if in_string {
                        if escaped {
                            escaped = false;
                        } else if c == '\\' {
                            escaped = true;
                        } else if c == '"' {
                            in_string = false;
                        }
                    } else {
                        match c {
                            '"' => in_string = true,
                            '{' => depth += 1,
                            '}' => depth -= 1,
                            _ => {}
                        }
                    }
                    j += 1;
                }
                if depth != 0 {
                    return Err(self.err("Unterminated '{' in string interpolation", line, col));
                }
                let chunk: String = chars[start..j - 1].iter().collect();
                parts.push(TemplatePart::Expr(
                    self.parse_embedded_expr(&chunk, line, col)?,
                ));
                i = j;
                continue;
            }
            if ch == '}' {
                return Err(self.err(
                    "Unexpected '}' in string (use '\\}' for a literal brace)",
                    line,
                    col,
                ));
            }
            text.push(ch);
            i += 1;
        }
        if !text.is_empty() {
            parts.push(TemplatePart::Text(text));
        }

        if parts.iter().all(|p| matches!(p, TemplatePart::Text(_))) {
            let joined: String = parts
                .into_iter()
                .filter_map(|p| match p {
                    TemplatePart::Text(s) => Some(s),
                    TemplatePart::Expr(_) => None,
                })
                .collect();
            return Ok(Expr::Literal(Literal::String(joined)));
        }
        Ok(Expr::Template { parts, line, col })
    }

    fn parse_embedded_expr(
        &self,
        chunk: &str,
        line: usize,
        col: usize,
    ) -> Result<Expr, ParseError> {
        let tokens = Lexer::new(chunk).tokenize().map_err(|e| ParseError {
            message: e.message,
            line,
            col,
        })?;
        let mut parser = Parser::new(tokens);
        let stmts = parser.parse().map_err(|e| ParseError {
            message: e.message,
            line,
            col,
        })?;
        if let [Stmt::Expr(expr)] = stmts.as_slice() {
            return Ok(expr.clone());
        }
        Err(self.err("Invalid expression inside {...} in string", line, col))
    }

    fn can_start_expression(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Number(_)
                | TokenKind::String(_)
                | TokenKind::Ident(_)
                | TokenKind::LParen
                | TokenKind::Minus
                | TokenKind::Bang
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Nil
                | TokenKind::Read
                | TokenKind::LBracket
                | TokenKind::LBrace
        )
    }

    fn consume_statement_end(&mut self) -> Result<(), ParseError> {
        if self.match_kind(&[TokenKindDiscriminant::Newline]) {
            self.skip_newlines();
            return Ok(());
        }
        if self.check(TokenKindDiscriminant::RBrace) || self.is_at_end() {
            return Ok(());
        }
        let t = self.peek().clone();
        Err(self.err("Expected end of statement (newline or '}')", t.line, t.col))
    }

    fn skip_newlines(&mut self) {
        while self.match_kind(&[TokenKindDiscriminant::Newline]) {}
    }

    fn match_kind(&mut self, kinds: &[TokenKindDiscriminant]) -> bool {
        for k in kinds {
            if self.check(*k) {
                self.advance();
                return true;
            }
        }
        false
    }

    fn consume(&mut self, kind: TokenKindDiscriminant, message: &str) -> Result<Token, ParseError> {
        if self.check(kind) {
            return Ok(self.advance().clone());
        }
        let t = self.peek().clone();
        Err(self.err(message, t.line, t.col))
    }

    fn consume_ident(&mut self, message: &str) -> Result<Token, ParseError> {
        if self.check(TokenKindDiscriminant::Ident) {
            return Ok(self.advance().clone());
        }
        let t = self.peek().clone();
        Err(self.err(message, t.line, t.col))
    }

    fn check(&self, kind: TokenKindDiscriminant) -> bool {
        discriminant_of(&self.peek().kind) == kind
    }

    fn check_next(&self, kind: TokenKindDiscriminant) -> bool {
        if self.current + 1 >= self.tokens.len() {
            return false;
        }
        discriminant_of(&self.tokens[self.current + 1].kind) == kind
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.current - 1]
    }

    fn err(&self, message: &str, line: usize, col: usize) -> ParseError {
        ParseError {
            message: message.to_string(),
            line,
            col,
        }
    }
}

fn apply_pipeline_stage(stage: Expr, value: Expr) -> Expr {
    match stage {
        Expr::Call {
            callee,
            mut args,
            line,
            col,
        } => {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(value);
            all.append(&mut args);
            Expr::Call {
                callee,
                args: all,
                line,
                col,
            }
        }
        other => {
            let (line, col) = expr_pos(&other);
            Expr::Call {
                callee: Box::new(other),
                args: vec![value],
                line,
                col,
            }
        }
    }
}

fn expr_pos(expr: &Expr) -> (usize, usize) {
    match expr {
        Expr::Literal(_) => (0, 0),
        Expr::Variable { line, col, .. }
        | Expr::Assign { line, col, .. }
        | Expr::Template { line, col, .. }
        | Expr::Unary { line, col, .. }
        | Expr::Binary { line, col, .. }
        | Expr::Logical { line, col, .. }
        | Expr::Cast { line, col, .. }
        | Expr::Call { line, col, .. }
        | Expr::Read { line, col, .. }
        | Expr::List { line, col, .. }
        | Expr::Dict { line, col, .. }
        | Expr::Index { line, col, .. }
        | Expr::IndexAssign { line, col, .. }
        | Expr::Member { line, col, .. }
        | Expr::MemberAssign { line, col, .. }
        | Expr::Push { line, col, .. }
        | Expr::Pop { line, col, .. }
        | Expr::Try { line, col, .. } => (*line, *col),
    }
}

fn name_tok_ident(token: &Token) -> String {
    match &token.kind {
        TokenKind::Ident(s) => s.clone(),
        TokenKind::String(s) => s.clone(),
        _ => token.lexeme.clone(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKindDiscriminant {
    Number,
    String,
    Ident,
    If,
    Else,
    While,
    Do,
    Return,
    Say,
    Read,
    Use,
    True,
    False,
    Nil,
    And,
    Or,
    Break,
    Continue,
    For,
    In,
    As,
    Try,
    Catch,
    Throw,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Pipe,
    LShift,
    RShift,
    Dot,
    Colon,
    Question,
    QuestionEq,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    LBracket,
    RBracket,
    Newline,
    Eof,
}

fn discriminant_of(kind: &TokenKind) -> TokenKindDiscriminant {
    match kind {
        TokenKind::Number(_) => TokenKindDiscriminant::Number,
        TokenKind::String(_) => TokenKindDiscriminant::String,
        TokenKind::Ident(_) => TokenKindDiscriminant::Ident,
        TokenKind::If => TokenKindDiscriminant::If,
        TokenKind::Else => TokenKindDiscriminant::Else,
        TokenKind::While => TokenKindDiscriminant::While,
        TokenKind::Do => TokenKindDiscriminant::Do,
        TokenKind::Return => TokenKindDiscriminant::Return,
        TokenKind::Say => TokenKindDiscriminant::Say,
        TokenKind::Read => TokenKindDiscriminant::Read,
        TokenKind::Use => TokenKindDiscriminant::Use,
        TokenKind::True => TokenKindDiscriminant::True,
        TokenKind::False => TokenKindDiscriminant::False,
        TokenKind::Nil => TokenKindDiscriminant::Nil,
        TokenKind::And => TokenKindDiscriminant::And,
        TokenKind::Or => TokenKindDiscriminant::Or,
        TokenKind::Break => TokenKindDiscriminant::Break,
        TokenKind::Continue => TokenKindDiscriminant::Continue,
        TokenKind::For => TokenKindDiscriminant::For,
        TokenKind::In => TokenKindDiscriminant::In,
        TokenKind::As => TokenKindDiscriminant::As,
        TokenKind::Try => TokenKindDiscriminant::Try,
        TokenKind::Catch => TokenKindDiscriminant::Catch,
        TokenKind::Throw => TokenKindDiscriminant::Throw,
        TokenKind::Plus => TokenKindDiscriminant::Plus,
        TokenKind::Minus => TokenKindDiscriminant::Minus,
        TokenKind::Star => TokenKindDiscriminant::Star,
        TokenKind::Slash => TokenKindDiscriminant::Slash,
        TokenKind::Percent => TokenKindDiscriminant::Percent,
        TokenKind::Bang => TokenKindDiscriminant::Bang,
        TokenKind::Eq => TokenKindDiscriminant::Eq,
        TokenKind::EqEq => TokenKindDiscriminant::EqEq,
        TokenKind::BangEq => TokenKindDiscriminant::BangEq,
        TokenKind::Lt => TokenKindDiscriminant::Lt,
        TokenKind::LtEq => TokenKindDiscriminant::LtEq,
        TokenKind::Gt => TokenKindDiscriminant::Gt,
        TokenKind::GtEq => TokenKindDiscriminant::GtEq,
        TokenKind::Pipe => TokenKindDiscriminant::Pipe,
        TokenKind::LShift => TokenKindDiscriminant::LShift,
        TokenKind::RShift => TokenKindDiscriminant::RShift,
        TokenKind::Dot => TokenKindDiscriminant::Dot,
        TokenKind::Colon => TokenKindDiscriminant::Colon,
        TokenKind::Question => TokenKindDiscriminant::Question,
        TokenKind::QuestionEq => TokenKindDiscriminant::QuestionEq,
        TokenKind::LParen => TokenKindDiscriminant::LParen,
        TokenKind::RParen => TokenKindDiscriminant::RParen,
        TokenKind::LBrace => TokenKindDiscriminant::LBrace,
        TokenKind::RBrace => TokenKindDiscriminant::RBrace,
        TokenKind::Comma => TokenKindDiscriminant::Comma,
        TokenKind::LBracket => TokenKindDiscriminant::LBracket,
        TokenKind::RBracket => TokenKindDiscriminant::RBracket,
        TokenKind::Newline => TokenKindDiscriminant::Newline,
        TokenKind::Eof => TokenKindDiscriminant::Eof,
    }
}
