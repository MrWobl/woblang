#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals / identifiers
    Number(f64),
    String(String),
    Ident(String),

    // Keywords (v0.2)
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

    // Operators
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
    Pipe,   // |>
    LShift, // <<
    RShift, // >>
    Dot,
    Colon,
    Question,   // ?
    QuestionEq, // ?=

    // Punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    LBracket,
    RBracket,

    // Structure
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
    pub lexeme: String,
}

impl Token {
    pub fn new(kind: TokenKind, line: usize, col: usize, lexeme: impl Into<String>) -> Self {
        Self {
            kind,
            line,
            col,
            lexeme: lexeme.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LexError {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[line {}, col {}] {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for LexError {}

pub struct Lexer {
    chars: Vec<char>,
    start: usize,
    current: usize,
    line: usize,
    col: usize,
    at_line_start: bool,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        // Tolerate UTF-8 BOM (common on Windows editors/PowerShell output).
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        Self {
            chars: source.chars().collect(),
            start: 0,
            current: 0,
            line: 1,
            col: 1,
            at_line_start: true,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        while !self.is_at_end() {
            self.start = self.current;
            if let Some(tok) = self.scan_token()? {
                tokens.push(tok);
            }
        }
        tokens.push(Token::new(TokenKind::Eof, self.line, self.col, ""));
        Ok(tokens)
    }

    fn scan_token(&mut self) -> Result<Option<Token>, LexError> {
        let line_start = self.at_line_start;
        let tok_line = self.line;
        let tok_col = self.col;
        let c = self.advance();

        let tok = match c {
            ' ' | '\t' | '\r' => return Ok(None),
            '\n' => {
                return Ok(Some(Token::new(
                    TokenKind::Newline,
                    tok_line,
                    tok_col,
                    "\n",
                )));
            }
            '*' if line_start => return Ok(self.block_or_line_comment()),
            '*' if self.is_inline_comment_start() => {
                self.skip_to_line_end();
                return Ok(None);
            }
            '#' => {
                return Err(LexError {
                    message: "v0.2: '#' is not a comment; use '*'".to_string(),
                    line: tok_line,
                    col: tok_col,
                });
            }
            '/' => {
                if self.match_char('/') {
                    return Err(LexError {
                        message: "v0.2: '//' is not a comment; use '*'".to_string(),
                        line: tok_line,
                        col: tok_col,
                    });
                }
                self.make_token(TokenKind::Slash)
            }
            '+' => self.make_token(TokenKind::Plus),
            '-' => self.make_token(TokenKind::Minus),
            '*' => self.make_token(TokenKind::Star),
            '%' => self.make_token(TokenKind::Percent),
            '(' => self.make_token(TokenKind::LParen),
            ')' => self.make_token(TokenKind::RParen),
            '{' => self.make_token(TokenKind::LBrace),
            '}' => self.make_token(TokenKind::RBrace),
            ',' => self.make_token(TokenKind::Comma),
            '[' => self.make_token(TokenKind::LBracket),
            ']' => self.make_token(TokenKind::RBracket),
            '.' => self.make_token(TokenKind::Dot),
            ':' => self.make_token(TokenKind::Colon),
            '!' => {
                if self.match_char('=') {
                    self.make_token(TokenKind::BangEq)
                } else {
                    self.make_token(TokenKind::Bang)
                }
            }
            '?' => {
                if self.match_char('=') {
                    self.make_token(TokenKind::QuestionEq)
                } else {
                    self.make_token(TokenKind::Question)
                }
            }
            '=' => {
                if self.match_char('=') {
                    self.make_token(TokenKind::EqEq)
                } else {
                    self.make_token(TokenKind::Eq)
                }
            }
            '<' => {
                if self.match_char('<') {
                    self.make_token(TokenKind::LShift)
                } else if self.match_char('=') {
                    self.make_token(TokenKind::LtEq)
                } else {
                    self.make_token(TokenKind::Lt)
                }
            }
            '>' => {
                if self.match_char('>') {
                    self.make_token(TokenKind::RShift)
                } else if self.match_char('=') {
                    self.make_token(TokenKind::GtEq)
                } else {
                    self.make_token(TokenKind::Gt)
                }
            }
            '|' => {
                if self.match_char('>') {
                    self.make_token(TokenKind::Pipe)
                } else {
                    return Err(LexError {
                        message: "Expected '|>' (pipeline operator)".to_string(),
                        line: tok_line,
                        col: tok_col,
                    });
                }
            }
            '"' => return self.string().map(Some),
            c if c.is_ascii_digit() => return self.number().map(Some),
            c if is_ident_start(c) => return Ok(Some(self.identifier())),
            _ => {
                return Err(LexError {
                    message: format!("Unexpected character: {:?}", c),
                    line: tok_line,
                    col: tok_col,
                });
            }
        };
        Ok(Some(tok))
    }

    /// `*` at line start: a single-line comment, or a block comment when the
    /// `*` is alone on its line. A block ends at the next lone `*` line.
    fn block_or_line_comment(&mut self) -> Option<Token> {
        let mut j = self.current;
        while j < self.chars.len() && self.chars[j] != '\n' && self.chars[j].is_whitespace() {
            j += 1;
        }
        let lone_star = j >= self.chars.len() || self.chars[j] == '\n';

        if !lone_star {
            self.skip_to_line_end();
            return None;
        }

        // Consume the opening line (including its newline).
        self.skip_to_line_end();
        if !self.is_at_end() {
            self.advance(); // '\n'
        }

        loop {
            if self.is_at_end() {
                break;
            }
            while !self.is_at_end() && matches!(self.peek(), ' ' | '\t' | '\r') {
                self.advance();
            }
            if self.is_at_end() {
                break;
            }
            if self.peek() == '*' {
                self.advance();
                let mut k = self.current;
                while k < self.chars.len() && self.chars[k] != '\n' && self.chars[k].is_whitespace()
                {
                    k += 1;
                }
                if k >= self.chars.len() || self.chars[k] == '\n' {
                    self.skip_to_line_end();
                    if !self.is_at_end() {
                        self.advance();
                    }
                    break;
                }
            }
            self.skip_to_line_end();
            if !self.is_at_end() {
                self.advance();
            }
        }
        None
    }

    fn skip_to_line_end(&mut self) {
        while !self.is_at_end() && self.peek() != '\n' {
            self.advance();
        }
    }

    /// Inline `* text` is treated as a comment when the text after `* ` looks
    /// like prose (contains non-ASCII characters). `a * b` stays multiplication.
    fn is_inline_comment_start(&self) -> bool {
        if self.current >= self.chars.len() {
            return false;
        }
        if !self.chars[self.current].is_whitespace() {
            return false;
        }
        let rest: String = self.chars[self.current..].iter().collect();
        let end = rest.find('\n').unwrap_or(rest.len());
        !rest[..end].is_ascii()
    }

    fn identifier(&mut self) -> Token {
        while !self.is_at_end() && is_ident_continue(self.peek()) {
            self.advance();
        }
        let text: String = self.chars[self.start..self.current].iter().collect();
        let kind = match text.as_str() {
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "do" => TokenKind::Do,
            "return" => TokenKind::Return,
            "say" => TokenKind::Say,
            "read" => TokenKind::Read,
            "use" => TokenKind::Use,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "nil" => TokenKind::Nil,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "as" => TokenKind::As,
            "try" => TokenKind::Try,
            "catch" => TokenKind::Catch,
            "throw" => TokenKind::Throw,
            _ => TokenKind::Ident(text.clone()),
        };
        self.make_token(kind)
    }

    fn number(&mut self) -> Result<Token, LexError> {
        while !self.is_at_end() && self.peek().is_ascii_digit() {
            self.advance();
        }
        if !self.is_at_end() && self.peek() == '.' && self.peek_next().is_ascii_digit() {
            self.advance(); // '.'
            while !self.is_at_end() && self.peek().is_ascii_digit() {
                self.advance();
            }
        }
        let text: String = self.chars[self.start..self.current].iter().collect();
        let value: f64 = text.parse().map_err(|_| LexError {
            message: format!("Invalid number literal: {}", text),
            line: self.line,
            col: self.token_start_col(),
        })?;
        Ok(self.make_token(TokenKind::Number(value)))
    }

    fn string(&mut self) -> Result<Token, LexError> {
        let start_line = self.line;
        let start_col = self.col.saturating_sub(1);
        let mut value = String::new();
        while !self.is_at_end() && self.peek() != '"' {
            let ch = self.advance();
            if ch == '\n' {
                value.push(ch);
                continue;
            }
            if ch == '\\' {
                if self.is_at_end() {
                    break;
                }
                let esc = self.advance();
                match esc {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    '"' => value.push('"'),
                    '\\' => value.push('\\'),
                    // Keep escaped braces for the parser's template handling.
                    '{' | '}' => {
                        value.push('\\');
                        value.push(esc);
                    }
                    other => value.push(other),
                }
            } else {
                value.push(ch);
            }
        }

        if self.is_at_end() {
            return Err(LexError {
                message: "Unterminated string".to_string(),
                line: start_line,
                col: start_col,
            });
        }
        self.advance(); // closing "
        Ok(self.make_token(TokenKind::String(value)))
    }

    fn make_token(&self, kind: TokenKind) -> Token {
        let lexeme: String = self.chars[self.start..self.current].iter().collect();
        Token::new(kind, self.line, self.token_start_col(), lexeme)
    }

    fn token_start_col(&self) -> usize {
        let width = self.current.saturating_sub(self.start);
        self.col.saturating_sub(width).max(1)
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.chars.len()
    }

    fn advance(&mut self) -> char {
        let ch = self.chars[self.current];
        self.current += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
            self.at_line_start = true;
        } else {
            self.col += 1;
            if !ch.is_whitespace() {
                self.at_line_start = false;
            }
        }
        ch
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.is_at_end() || self.chars[self.current] != expected {
            return false;
        }
        self.advance();
        true
    }

    fn peek(&self) -> char {
        if self.is_at_end() {
            '\0'
        } else {
            self.chars[self.current]
        }
    }

    fn peek_next(&self) -> char {
        if self.current + 1 >= self.chars.len() {
            '\0'
        } else {
            self.chars[self.current + 1]
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Built-in function names (for tooling/highlighting only; they remain ordinary
/// identifiers in the grammar and can be shadowed by user variables).
pub fn is_builtin_name(name: &str) -> bool {
    matches!(
        name,
        "say"
            | "read"
            | "clock"
            | "len"
            | "range"
            | "sort"
            | "trim"
            | "upper"
            | "lower"
            | "abs"
            | "min"
            | "max"
            | "floor"
            | "ceil"
            | "sqrt"
            | "random"
            | "round"
            | "pow"
            | "clamp"
            | "split"
            | "join"
            | "replace"
            | "contains"
            | "starts_with"
            | "ends_with"
            | "reverse"
            | "sum"
            | "index_of"
            | "slice"
            | "has"
            | "delete"
            | "get"
            | "type"
            | "keys"
            | "values"
            | "read_file"
            | "write_file"
            | "append_file"
            | "file_exists"
            | "remove_file"
            | "list_dir"
            | "sleep"
            | "now"
            | "delta_time"
            | "args"
            | "env"
            | "exit"
            | "assert"
            | "json_parse"
            | "json_stringify"
            | "millis"
            | "pin_mode"
            | "digital_write"
            | "digital_read"
            | "analog_read"
            | "analog_write"
            | "ai_chat"
            | "json"
            | "esp32"
            | "ai"
            | "math"
            | "string"
            | "list"
            | "dict"
            | "fs"
            | "sys"
            | "time"
    )
}

/// Full-line `*` comments, exposed for `--tokens` coloring. Comments are not
/// emitted by the lexer as tokens, so they are printed separately by the CLI.
pub fn comment_lines(source: &str) -> Vec<(usize, &str)> {
    source
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            let trimmed = line.trim_start();
            trimmed.starts_with('*').then_some((idx + 1, trimmed))
        })
        .collect()
}
