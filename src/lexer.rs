#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals / identifiers
    Number(f64),
    String(String),
    Ident(String),

    // Keywords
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
        let c = self.advance();
        let tok = match c {
            ' ' | '\t' | '\r' => return Ok(None),
            '\n' => {
                let t = self.make_token(TokenKind::Newline);
                self.line += 1;
                self.col = 1;
                return Ok(Some(t));
            }
            '#' => {
                while !self.is_at_end() && self.peek() != '\n' {
                    self.advance();
                }
                return Ok(None);
            }
            '/' => {
                if self.match_char('/') {
                    while !self.is_at_end() && self.peek() != '\n' {
                        self.advance();
                    }
                    return Ok(None);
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
            '!' => {
                if self.match_char('=') {
                    self.make_token(TokenKind::BangEq)
                } else {
                    self.make_token(TokenKind::Bang)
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
                if self.match_char('=') {
                    self.make_token(TokenKind::LtEq)
                } else {
                    self.make_token(TokenKind::Lt)
                }
            }
            '>' => {
                if self.match_char('=') {
                    self.make_token(TokenKind::GtEq)
                } else {
                    self.make_token(TokenKind::Gt)
                }
            }
            '"' => return self.string().map(Some),
            c if c.is_ascii_digit() => return self.number().map(Some),
            c if is_ident_start(c) => return Ok(Some(self.identifier())),
            _ => {
                return Err(LexError {
                    message: format!("Unexpected character: {:?}", c),
                    line: self.line,
                    col: self.col.saturating_sub(1),
                });
            }
        };
        Ok(Some(tok))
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
            "def" => TokenKind::Def,
            "return" => TokenKind::Return,
            "print" => TokenKind::Print,
            "input" => TokenKind::Input,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "nil" => TokenKind::Nil,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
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
                self.line += 1;
                self.col = 1;
                value.push(ch);
                continue;
            }
            if ch == '\\' {
                if self.is_at_end() {
                    break;
                }
                let esc = self.advance();
                let mapped = match esc {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '"' => '"',
                    '\\' => '\\',
                    other => other,
                };
                value.push(mapped);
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
        self.col += 1;
        ch
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.is_at_end() || self.chars[self.current] != expected {
            return false;
        }
        self.current += 1;
        self.col += 1;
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
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
