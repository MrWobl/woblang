from __future__ import annotations

import sys
from pathlib import Path

from .errors import WoblangError
from .interpreter import Interpreter
from .lexer import Lexer
from .parser import Parser


def run_source(source: str, interpreter: Interpreter | None = None, filename: str = "<stdin>") -> Interpreter:
    interp = interpreter or Interpreter()
    try:
        tokens = Lexer(source).scan_tokens()
        statements = Parser(tokens).parse()
        interp.interpret(statements)
    except WoblangError as e:
        # Prefix filename for file runs; REPL passes <stdin>
        msg = e.format()
        if filename and filename != "<stdin>":
            print(f"{filename}: {msg}", file=sys.stderr)
        else:
            print(msg, file=sys.stderr)
    return interp


def run_file(path: str) -> int:
    p = Path(path)
    if not p.exists():
        print(f"File not found: {path}", file=sys.stderr)
        return 1
    source = p.read_text(encoding="utf-8")
    interp = Interpreter()
    try:
        tokens = Lexer(source).scan_tokens()
        statements = Parser(tokens).parse()
        interp.interpret(statements)
    except WoblangError as e:
        print(f"{p}: {e.format()}", file=sys.stderr)
        return 1
    return 0


def run_repl() -> None:
    print("Woblang v0.1 (bootstrap interpreter)")
    print("Type 'exit' or Ctrl+C to quit.")
    interp = Interpreter()
    buffer: list[str] = []
    open_braces = 0

    while True:
        try:
            prompt = "... " if buffer else "wbl> "
            line = input(prompt)
        except EOFError:
            print()
            break
        except KeyboardInterrupt:
            print("\nBye.")
            break

        if not buffer and line.strip() in {"exit", "quit"}:
            break

        # Multiline block support (simple brace counting)
        buffer.append(line)
        open_braces += line.count("{") - line.count("}")
        if open_braces > 0:
            continue

        source = "\n".join(buffer) + "\n"
        buffer = []
        open_braces = 0

        if not source.strip():
            continue

        # REPL convenience: allow bare expression to print its value.
        try:
            tokens = Lexer(source).scan_tokens()
            statements = Parser(tokens).parse()
            if len(statements) == 1 and statements[0].__class__.__name__ == "ExpressionStmt":
                # Evaluate and print non-nil values
                expr = statements[0].expr  # type: ignore[attr-defined]
                value = interp._evaluate(expr)  # REPL convenience
                if value is not None:
                    from .interpreter import stringify
                    print(stringify(value))
            else:
                interp.interpret(statements)
        except WoblangError as e:
            print(e.format(), file=sys.stderr)
        except Exception as e:
            print(f"Internal error: {e}", file=sys.stderr)
