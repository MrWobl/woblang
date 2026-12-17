from __future__ import annotations

from .errors import LexerError
from .tokens import KEYWORDS, Token, TokenType


class Lexer:
    def __init__(self, source: str):
        self.source = source
        self.start = 0
        self.current = 0
        self.line = 1
        self.col = 1
        self.tokens: list[Token] = []

    def scan_tokens(self) -> list[Token]:
        while not self._is_at_end():
            self.start = self.current
            self._scan_token()

        self.tokens.append(Token(TokenType.EOF, "", None, self.line, self.col))
        return self.tokens

    def _scan_token(self) -> None:
        c = self._advance()

        if c in " \t\r":
            return
        if c == "#":
            while not self._is_at_end() and self._peek() != "\n":
                self._advance()
            return
        if c == "\n":
            self._add_token(TokenType.NEWLINE)
            self.line += 1
            self.col = 1
            return

        # One/two-char tokens
        if c == "+":
            self._add_token(TokenType.PLUS)
        elif c == "-":
            self._add_token(TokenType.MINUS)
        elif c == "*":
            self._add_token(TokenType.STAR)
        elif c == "/":
            self._add_token(TokenType.SLASH)
        elif c == "%":
            self._add_token(TokenType.PERCENT)
        elif c == "(":
            self._add_token(TokenType.LPAREN)
        elif c == ")":
            self._add_token(TokenType.RPAREN)
        elif c == "{":
            self._add_token(TokenType.LBRACE)
        elif c == "}":
            self._add_token(TokenType.RBRACE)
        elif c == ",":
            self._add_token(TokenType.COMMA)
        elif c == "!":
            self._add_token(TokenType.BANG_EQ if self._match("=") else TokenType.BANG)
        elif c == "=":
            self._add_token(TokenType.EQ_EQ if self._match("=") else TokenType.EQ)
        elif c == "<":
            self._add_token(TokenType.LT_EQ if self._match("=") else TokenType.LT)
        elif c == ">":
            self._add_token(TokenType.GT_EQ if self._match("=") else TokenType.GT)
        elif c == '"':
            self._string()
        elif c.isdigit():
            self._number()
        elif c.isalpha() or c == "_":
            self._identifier()
        else:
            raise LexerError(f"Unexpected character: {c!r}", self.line, self.col - 1)

    def _identifier(self) -> None:
        while self._peek().isalnum() or self._peek() == "_":
            self._advance()
        text = self.source[self.start:self.current]
        token_type = KEYWORDS.get(text, TokenType.IDENT)
        literal = None
        if token_type == TokenType.TRUE:
            literal = True
        elif token_type == TokenType.FALSE:
            literal = False
        elif token_type == TokenType.NIL:
            literal = None
        self._add_token(token_type, literal)

    def _number(self) -> None:
        while self._peek().isdigit():
            self._advance()

        # Decimal part
        if self._peek() == "." and self._peek_next().isdigit():
            self._advance()  # consume '.'
            while self._peek().isdigit():
                self._advance()

        text = self.source[self.start:self.current]
        literal = float(text) if "." in text else int(text)
        self._add_token(TokenType.NUMBER, literal)

    def _string(self) -> None:
        start_line = self.line
        start_col = self.col - 1
        value_chars: list[str] = []
        while not self._is_at_end() and self._peek() != '"':
            ch = self._advance()
            if ch == "\n":
                self.line += 1
                self.col = 1
                value_chars.append(ch)
                continue
            if ch == "\\":
                if self._is_at_end():
                    break
                esc = self._advance()
                escapes = {
                    "n": "\n",
                    "t": "\t",
                    "r": "\r",
                    '"': '"',
                    "\\": "\\",
                }
                value_chars.append(escapes.get(esc, esc))
            else:
                value_chars.append(ch)

        if self._is_at_end():
            raise LexerError("Unterminated string", start_line, start_col)

        self._advance()  # closing quote
        self._add_token(TokenType.STRING, "".join(value_chars))

    def _match(self, expected: str) -> bool:
        if self._is_at_end():
            return False
        if self.source[self.current] != expected:
            return False
        self.current += 1
        self.col += 1
        return True

    def _peek(self) -> str:
        if self._is_at_end():
            return "\0"
        return self.source[self.current]

    def _peek_next(self) -> str:
        if self.current + 1 >= len(self.source):
            return "\0"
        return self.source[self.current + 1]

    def _advance(self) -> str:
        ch = self.source[self.current]
        self.current += 1
        self.col += 1
        return ch

    def _is_at_end(self) -> bool:
        return self.current >= len(self.source)

    def _add_token(self, token_type: TokenType, literal: object = None) -> None:
        text = self.source[self.start:self.current]
        # Approximate token start column
        token_col = max(1, self.col - (self.current - self.start))
        self.tokens.append(Token(token_type, text, literal, self.line, token_col))
