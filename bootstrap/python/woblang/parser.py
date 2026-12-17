from __future__ import annotations

from .ast_nodes import (
    Assign,
    Binary,
    BlockStmt,
    Call,
    Expr,
    ExpressionStmt,
    FunctionStmt,
    IfStmt,
    InputExpr,
    Literal,
    Logical,
    PrintStmt,
    ReturnStmt,
    Stmt,
    Unary,
    VarDeclStmt,
    Variable,
    WhileStmt,
)
from .errors import ParseError
from .tokens import Token, TokenType


class Parser:
    def __init__(self, tokens: list[Token]):
        self.tokens = tokens
        self.current = 0

    def parse(self) -> list[Stmt]:
        statements: list[Stmt] = []
        self._skip_newlines()
        while not self._is_at_end():
            stmt = self._declaration()
            if stmt is not None:
                statements.append(stmt)
            self._skip_newlines()
        return statements

    # --- declarations / statements ---

    def _declaration(self) -> Stmt | None:
        if self._match(TokenType.DEF):
            return self._function_decl()
        return self._statement()

    def _function_decl(self) -> FunctionStmt:
        name_tok = self._consume(TokenType.IDENT, "Expected function name after 'def'")
        self._consume(TokenType.LPAREN, "Expected '(' after function name")
        params: list[str] = []
        if not self._check(TokenType.RPAREN):
            params.append(self._consume(TokenType.IDENT, "Expected parameter name").lexeme)
            while self._match(TokenType.COMMA):
                params.append(self._consume(TokenType.IDENT, "Expected parameter name").lexeme)
        self._consume(TokenType.RPAREN, "Expected ')' after parameters")
        body = self._block_statement()
        return FunctionStmt(name_tok.lexeme, params, body, name_tok.line, name_tok.col)

    def _statement(self) -> Stmt:
        if self._match(TokenType.IF):
            return self._if_statement()
        if self._match(TokenType.WHILE):
            return self._while_statement()
        if self._match(TokenType.PRINT):
            return self._print_statement()
        if self._match(TokenType.RETURN):
            return self._return_statement()
        if self._match(TokenType.LBRACE):
            # Shouldn't usually happen here, but support block as statement
            # We consumed '{' already; backtrack by constructing block from here is messy.
            # Simpler: treat as error to keep grammar explicit.
            prev = self._previous()
            raise ParseError("Unexpected block", prev.line, prev.col)

        # Assignment or expression statement.
        # Lookahead: IDENT '=' ...
        if self._check(TokenType.IDENT) and self._check_next(TokenType.EQ):
            name_tok = self._advance()
            self._consume(TokenType.EQ, "Expected '=' after identifier")
            value = self._expression()
            self._consume_statement_end()
            return VarDeclStmt(name_tok.lexeme, value, name_tok.line, name_tok.col)

        expr = self._expression()
        self._consume_statement_end()
        return ExpressionStmt(expr)

    def _if_statement(self) -> IfStmt:
        kw = self._previous()
        condition = self._expression()
        then_branch = self._block_statement()
        else_branch = None
        self._skip_newlines()
        if self._match(TokenType.ELSE):
            if self._match(TokenType.IF):
                # else if -> wrap in block
                else_if = self._if_statement()
                else_branch = BlockStmt([else_if])
            else:
                else_branch = self._block_statement()
        return IfStmt(condition, then_branch, else_branch, kw.line, kw.col)

    def _while_statement(self) -> WhileStmt:
        kw = self._previous()
        condition = self._expression()
        body = self._block_statement()
        return WhileStmt(condition, body, kw.line, kw.col)

    def _print_statement(self) -> PrintStmt:
        kw = self._previous()
        expr = self._expression()
        self._consume_statement_end()
        return PrintStmt(expr, kw.line, kw.col)

    def _return_statement(self) -> ReturnStmt:
        kw = self._previous()
        value = None
        if not self._check(TokenType.NEWLINE) and not self._check(TokenType.RBRACE) and not self._is_at_end():
            # Allow `return` on its own line / before }
            value = self._expression()
        self._consume_statement_end()
        return ReturnStmt(value, kw.line, kw.col)

    def _block_statement(self) -> BlockStmt:
        self._skip_newlines()
        self._consume(TokenType.LBRACE, "Expected '{' to start block")
        statements: list[Stmt] = []
        self._skip_newlines()
        while not self._check(TokenType.RBRACE) and not self._is_at_end():
            statements.append(self._declaration())
            self._skip_newlines()
        self._consume(TokenType.RBRACE, "Expected '}' after block")
        return BlockStmt(statements)

    # --- expressions ---

    def _expression(self) -> Expr:
        return self._assignment()

    def _assignment(self) -> Expr:
        expr = self._or()
        if self._match(TokenType.EQ):
            eq = self._previous()
            value = self._assignment()
            if isinstance(expr, Variable):
                return Assign(expr.name, value, eq.line, eq.col)
            raise ParseError("Invalid assignment target", eq.line, eq.col)
        return expr

    def _or(self) -> Expr:
        expr = self._and()
        while self._match(TokenType.OR):
            op = self._previous()
            right = self._and()
            expr = Logical(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _and(self) -> Expr:
        expr = self._equality()
        while self._match(TokenType.AND):
            op = self._previous()
            right = self._equality()
            expr = Logical(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _equality(self) -> Expr:
        expr = self._comparison()
        while self._match(TokenType.EQ_EQ, TokenType.BANG_EQ):
            op = self._previous()
            right = self._comparison()
            expr = Binary(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _comparison(self) -> Expr:
        expr = self._term()
        while self._match(TokenType.GT, TokenType.GT_EQ, TokenType.LT, TokenType.LT_EQ):
            op = self._previous()
            right = self._term()
            expr = Binary(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _term(self) -> Expr:
        expr = self._factor()
        while self._match(TokenType.PLUS, TokenType.MINUS):
            op = self._previous()
            right = self._factor()
            expr = Binary(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _factor(self) -> Expr:
        expr = self._unary()
        while self._match(TokenType.STAR, TokenType.SLASH, TokenType.PERCENT):
            op = self._previous()
            right = self._unary()
            expr = Binary(expr, op.lexeme, right, op.line, op.col)
        return expr

    def _unary(self) -> Expr:
        if self._match(TokenType.BANG, TokenType.MINUS):
            op = self._previous()
            right = self._unary()
            return Unary(op.lexeme, right, op.line, op.col)
        return self._call()

    def _call(self) -> Expr:
        expr = self._primary()
        while True:
            if self._match(TokenType.LPAREN):
                expr = self._finish_call(expr)
            else:
                break
        return expr

    def _finish_call(self, callee: Expr) -> Expr:
        args: list[Expr] = []
        if not self._check(TokenType.RPAREN):
            args.append(self._expression())
            while self._match(TokenType.COMMA):
                args.append(self._expression())
        paren = self._consume(TokenType.RPAREN, "Expected ')' after arguments")
        return Call(callee, args, paren.line, paren.col)

    def _primary(self) -> Expr:
        if self._match(TokenType.FALSE):
            t = self._previous()
            return Literal(False, t.line, t.col)
        if self._match(TokenType.TRUE):
            t = self._previous()
            return Literal(True, t.line, t.col)
        if self._match(TokenType.NIL):
            t = self._previous()
            return Literal(None, t.line, t.col)
        if self._match(TokenType.NUMBER, TokenType.STRING):
            t = self._previous()
            return Literal(t.literal, t.line, t.col)
        if self._match(TokenType.INPUT):
            t = self._previous()
            prompt = None
            # input "prompt" (optional prompt expression)
            if not self._check(TokenType.NEWLINE) and not self._check(TokenType.RBRACE) and not self._is_at_end():
                # Avoid consuming tokens that clearly start next statement in ambiguous cases.
                # Accept prompt when next token can start an expression.
                if self._can_start_expression():
                    prompt = self._expression()
            return InputExpr(prompt, t.line, t.col)
        if self._match(TokenType.IDENT):
            t = self._previous()
            return Variable(t.lexeme, t.line, t.col)
        if self._match(TokenType.LPAREN):
            expr = self._expression()
            self._consume(TokenType.RPAREN, "Expected ')' after expression")
            return expr

        t = self._peek()
        raise ParseError(f"Expected expression, got {t.type.name}", t.line, t.col)

    # --- helpers ---

    def _can_start_expression(self) -> bool:
        return self._check(
            TokenType.NUMBER,
            TokenType.STRING,
            TokenType.IDENT,
            TokenType.LPAREN,
            TokenType.MINUS,
            TokenType.BANG,
            TokenType.TRUE,
            TokenType.FALSE,
            TokenType.NIL,
            TokenType.INPUT,
        )

    def _consume_statement_end(self) -> None:
        if self._match(TokenType.NEWLINE):
            self._skip_newlines()
            return
        if self._check(TokenType.RBRACE) or self._is_at_end():
            return
        t = self._peek()
        raise ParseError("Expected end of statement (newline or '}')", t.line, t.col)

    def _skip_newlines(self) -> None:
        while self._match(TokenType.NEWLINE):
            pass

    def _match(self, *types: TokenType) -> bool:
        for t in types:
            if self._check(t):
                self._advance()
                return True
        return False

    def _consume(self, token_type: TokenType, message: str) -> Token:
        if self._check(token_type):
            return self._advance()
        t = self._peek()
        raise ParseError(message, t.line, t.col)

    def _check(self, *types: TokenType) -> bool:
        if self._is_at_end() and TokenType.EOF not in types:
            # EOF should only match when explicitly asked
            pass
        for t in types:
            if self._peek().type == t:
                return True
        return False

    def _check_next(self, token_type: TokenType) -> bool:
        if self.current + 1 >= len(self.tokens):
            return False
        return self.tokens[self.current + 1].type == token_type

    def _advance(self) -> Token:
        if not self._is_at_end():
            self.current += 1
        return self._previous()

    def _is_at_end(self) -> bool:
        return self._peek().type == TokenType.EOF

    def _peek(self) -> Token:
        return self.tokens[self.current]

    def _previous(self) -> Token:
        return self.tokens[self.current - 1]
