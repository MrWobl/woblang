use crate::ast::{BinaryOp, Expr, Literal, LogicalOp, Stmt, UnaryOp};
use crate::lexer::{Token, TokenKind};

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
        if self.match_kind(&[TokenKindDiscriminant::Def]) {
            return self.function_decl();
        }
        self.statement()
    }

    fn function_decl(&mut self) -> Result<Stmt, ParseError> {
        let name_tok = self.consume_ident("Expected function name after 'def'")?;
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
        if self.match_kind(&[TokenKindDiscriminant::Print]) {
            return self.print_statement();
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
        if self.match_kind(&[TokenKindDiscriminant::LBrace]) {
            let t = self.previous().clone();
            return Err(self.err("Unexpected block", t.line, t.col));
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

    fn print_statement(&mut self) -> Result<Stmt, ParseError> {
        let kw = self.previous().clone();
        let expr = self.expression()?;
        self.consume_statement_end()?;
        Ok(Stmt::Print {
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
        let expr = self.or()?;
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
                _ => return Err(self.err("Invalid assignment target", eq.line, eq.col)),
            }
        }
        Ok(expr)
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
        let mut expr = self.unary()?;
        while self.match_kind(&[
            TokenKindDiscriminant::Star,
            TokenKindDiscriminant::Slash,
            TokenKindDiscriminant::Percent,
        ]) {
            let op_tok = self.previous().clone();
            let right = self.unary()?;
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
                Ok(Expr::Literal(Literal::String(s)))
            }
            TokenKind::Input => {
                self.advance();
                let mut prompt = None;
                if self.can_start_expression()
                    && !self.check(TokenKindDiscriminant::Newline)
                    && !self.check(TokenKindDiscriminant::RBrace)
                {
                    prompt = Some(Box::new(self.expression()?));
                }
                Ok(Expr::Input {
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
            _ => Err(self.err(
                &format!("Expected expression, got {:?}", t.kind),
                t.line,
                t.col,
            )),
        }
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
                | TokenKind::Input
                | TokenKind::LBracket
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

fn name_tok_ident(token: &Token) -> String {
    match &token.kind {
        TokenKind::Ident(s) => s.clone(),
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
    Def,
    Return,
    Print,
    Input,
    True,
    False,
    Nil,
    And,
    Or,
    Break,
    Continue,
    For,
    In,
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
        TokenKind::Def => TokenKindDiscriminant::Def,
        TokenKind::Return => TokenKindDiscriminant::Return,
        TokenKind::Print => TokenKindDiscriminant::Print,
        TokenKind::Input => TokenKindDiscriminant::Input,
        TokenKind::True => TokenKindDiscriminant::True,
        TokenKind::False => TokenKindDiscriminant::False,
        TokenKind::Nil => TokenKindDiscriminant::Nil,
        TokenKind::And => TokenKindDiscriminant::And,
        TokenKind::Or => TokenKindDiscriminant::Or,
        TokenKind::Break => TokenKindDiscriminant::Break,
        TokenKind::Continue => TokenKindDiscriminant::Continue,
        TokenKind::For => TokenKindDiscriminant::For,
        TokenKind::In => TokenKindDiscriminant::In,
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
