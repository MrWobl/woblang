use std::env;
use std::fs;
use std::io::{self, Write};
use std::process;

use colored::Colorize;

use crate::ast;
use crate::interpreter::{self, Interpreter};
use crate::lexer::{Lexer, TokenKind, comment_lines, is_builtin_name};
use crate::parser::Parser;

pub fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() == 1 {
        run_repl();
        return;
    }

    match args[1].as_str() {
        "--help" | "-h" | "help" => print_help(),
        "--version" | "-v" | "version" => println!(
            "{}",
            format!("woblang {}", env!("CARGO_PKG_VERSION")).green()
        ),
        "run" => {
            if args.len() < 3 {
                eprintln!("{}", "Usage: wo run <file.wbl> [args...]".yellow());
                process::exit(2);
            }
            if let Err(code) = run_file(&args[2], &args[3..]) {
                process::exit(code);
            }
        }
        "--tokens" | "--lex" | "tokens" | "lex" => {
            if args.len() < 3 {
                eprintln!("{}", "Usage: wo tokens <file.wbl>".yellow());
                process::exit(2);
            }
            if let Err(code) = run_tokens_file(&args[2]) {
                process::exit(code);
            }
        }
        "--check" | "check" => {
            if args.len() < 3 {
                eprintln!("{}", "Usage: wo check <file.wbl>".yellow());
                process::exit(2);
            }
            if let Err(code) = check_file(&args[2]) {
                process::exit(code);
            }
        }
        "--ast" | "ast" => {
            if args.len() < 3 {
                eprintln!("{}", "Usage: wo ast <file.wbl>".yellow());
                process::exit(2);
            }
            if let Err(code) = dump_ast_file(&args[2]) {
                process::exit(code);
            }
        }
        path => {
            if let Err(code) = run_file(path, &args[2..]) {
                process::exit(code);
            }
        }
    }
}

fn print_help() {
    println!(
        "{}",
        format!("Woblang {} (Rust, v1.0)", env!("CARGO_PKG_VERSION"))
            .green()
            .bold()
    );
    println!();
    println!("Usage:");
    println!("  wo                      Start REPL");
    println!("  wo run <file.wbl> [args]  Run a Woblang script");
    println!("  wo <file.wbl> [args]      Run a Woblang script (shorthand)");
    println!("  wo check <file.wbl>       Parse/check a file without running it");
    println!("  wo ast <file.wbl>         Print AST for a file");
    println!("  wo tokens <file.wbl>      Print tokens for a file");
    println!("  wo version                Show version");
    println!("  wo help                   Show this help");
    println!();
    println!("Note: 'woblang' is the same command as 'wo'.");
}

fn print_error(msg: impl std::fmt::Display) {
    eprintln!("{} {}", "error:".red().bold(), msg);
}

fn run_file(path: &str, script_args: &[String]) -> Result<(), i32> {
    let source = fs::read_to_string(path).map_err(|e| {
        print_error(format!("Failed to read {}: {}", path, e));
        1
    })?;

    let tokens = Lexer::new(&source).tokenize().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;

    let mut parser = Parser::new(tokens);
    let program = parser.parse().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;

    let script_dir = std::path::Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf());
    let mut interp = Interpreter::with_script_context(script_args.to_vec(), script_dir);
    interp.interpret(&program).map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;

    Ok(())
}

fn run_tokens_file(path: &str) -> Result<(), i32> {
    let source = fs::read_to_string(path).map_err(|e| {
        print_error(format!("Failed to read {}: {}", path, e));
        1
    })?;
    let tokens = Lexer::new(&source).tokenize().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;
    let mut rows: Vec<(usize, usize, String)> = Vec::new();
    for (line, text) in comment_lines(&source) {
        rows.push((
            line,
            1,
            format!(
                "{:>3}:{:<3} {:<12} {}",
                line,
                1,
                "COMMENT".bright_black(),
                format!("{:?}", text).bright_black()
            ),
        ));
    }
    for t in tokens {
        let name = token_name(&t.kind);
        let colored_name = match &t.kind {
            TokenKind::String(_) => name.green(),
            TokenKind::Number(_) => name.yellow(),
            TokenKind::Ident(builtin) if is_builtin_name(builtin) => name.cyan(),
            TokenKind::If
            | TokenKind::Else
            | TokenKind::While
            | TokenKind::Do
            | TokenKind::Return
            | TokenKind::Say
            | TokenKind::Read
            | TokenKind::Use
            | TokenKind::True
            | TokenKind::False
            | TokenKind::Nil
            | TokenKind::And
            | TokenKind::Or
            | TokenKind::Break
            | TokenKind::Continue
            | TokenKind::For
            | TokenKind::In
            | TokenKind::As => name.blue().bold(),
            _ => name.normal(),
        };
        let lex = match &t.kind {
            TokenKind::String(_) => format!("{:?}", t.lexeme).green(),
            TokenKind::Number(_) => format!("{:?}", t.lexeme).yellow(),
            TokenKind::Ident(builtin) if is_builtin_name(builtin) => {
                format!("{:?}", t.lexeme).cyan()
            }
            _ => format!("{:?}", t.lexeme).normal(),
        };
        rows.push((
            t.line,
            t.col,
            format!("{:>3}:{:<3} {:<12} {}", t.line, t.col, colored_name, lex),
        ));
    }
    rows.sort_by_key(|(line, col, _)| (*line, *col));
    for (_, _, row) in rows {
        println!("{}", row);
    }
    Ok(())
}

fn check_file(path: &str) -> Result<(), i32> {
    let source = fs::read_to_string(path).map_err(|e| {
        print_error(format!("Failed to read {}: {}", path, e));
        1
    })?;
    let tokens = Lexer::new(&source).tokenize().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;
    let mut parser = Parser::new(tokens);
    parser.parse().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;
    println!("{} {}", "OK:".green().bold(), path);
    Ok(())
}

fn dump_ast_file(path: &str) -> Result<(), i32> {
    let source = fs::read_to_string(path).map_err(|e| {
        print_error(format!("Failed to read {}: {}", path, e));
        1
    })?;
    let tokens = Lexer::new(&source).tokenize().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse().map_err(|e| {
        print_error(format!("{}: {}", path, e));
        1
    })?;
    println!("{:#?}", program);
    Ok(())
}

fn token_name(kind: &TokenKind) -> &'static str {
    use TokenKind::*;
    match kind {
        Number(_) => "NUMBER",
        String(_) => "STRING",
        Ident(_) => "IDENT",
        If => "IF",
        Else => "ELSE",
        While => "WHILE",
        Do => "DO",
        Return => "RETURN",
        Say => "SAY",
        Read => "READ",
        Use => "USE",
        True => "TRUE",
        False => "FALSE",
        Nil => "NIL",
        And => "AND",
        Or => "OR",
        Break => "BREAK",
        Continue => "CONTINUE",
        For => "FOR",
        In => "IN",
        As => "AS",
        Try => "TRY",
        Catch => "CATCH",
        Throw => "THROW",
        Plus => "PLUS",
        Minus => "MINUS",
        Star => "STAR",
        Slash => "SLASH",
        Percent => "PERCENT",
        Bang => "BANG",
        Eq => "EQ",
        EqEq => "EQ_EQ",
        BangEq => "BANG_EQ",
        Lt => "LT",
        LtEq => "LT_EQ",
        Gt => "GT",
        GtEq => "GT_EQ",
        Pipe => "PIPE",
        LShift => "LSHIFT",
        RShift => "RSHIFT",
        Dot => "DOT",
        Colon => "COLON",
        Question => "QUESTION",
        QuestionEq => "QUESTION_EQ",
        LParen => "LPAREN",
        RParen => "RPAREN",
        LBrace => "LBRACE",
        RBrace => "RBRACE",
        Comma => "COMMA",
        LBracket => "LBRACKET",
        RBracket => "RBRACKET",
        Newline => "NEWLINE",
        Eof => "EOF",
    }
}

fn run_repl() {
    println!("Woblang {} (Rust REPL)", env!("CARGO_PKG_VERSION"));
    println!("Type 'exit' or Ctrl+C to quit.");
    let stdin = io::stdin();
    let mut interp = Interpreter::new();
    let mut buffer: Vec<String> = Vec::new();
    let mut open_braces: i32 = 0;

    loop {
        let prompt = if buffer.is_empty() { "wbl> " } else { "... " };
        print!("{}", prompt);
        if io::stdout().flush().is_err() {
            return;
        }

        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }

        if buffer.is_empty() {
            let trimmed = line.trim();
            if trimmed == "exit" || trimmed == "quit" {
                break;
            }
            if trimmed.is_empty() {
                continue;
            }
        }

        open_braces += line.chars().filter(|c| *c == '{').count() as i32;
        open_braces -= line.chars().filter(|c| *c == '}').count() as i32;
        buffer.push(line);

        if open_braces > 0 {
            continue;
        }

        let source = buffer.join("");
        buffer.clear();
        open_braces = 0;

        if source.trim().is_empty() {
            continue;
        }

        match Lexer::new(&source).tokenize() {
            Ok(tokens) => {
                let mut parser = Parser::new(tokens);
                match parser.parse() {
                    Ok(program) => {
                        // REPL convenience: print value of single expression statement
                        if program.len() == 1
                            && let ast::Stmt::Expr(expr) = &program[0]
                        {
                            match interp.eval_expr_public(expr) {
                                Ok(v) => {
                                    if !matches!(v, interpreter::Value::Nil) {
                                        println!("{}", v.stringify());
                                    }
                                }
                                Err(e) => print_error(e),
                            }
                            continue;
                        }
                        if let Err(e) = interp.interpret(&program) {
                            print_error(e);
                        }
                    }
                    Err(e) => print_error(e),
                }
            }
            Err(e) => print_error(e),
        }
    }
}
