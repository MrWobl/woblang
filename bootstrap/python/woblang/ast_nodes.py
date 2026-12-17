from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any


class Expr:
    pass


class Stmt:
    pass


@dataclass
class Literal(Expr):
    value: Any
    line: int
    col: int


@dataclass
class Variable(Expr):
    name: str
    line: int
    col: int


@dataclass
class Assign(Expr):
    name: str
    value: Expr
    line: int
    col: int


@dataclass
class Unary(Expr):
    op: str
    right: Expr
    line: int
    col: int


@dataclass
class Binary(Expr):
    left: Expr
    op: str
    right: Expr
    line: int
    col: int


@dataclass
class Logical(Expr):
    left: Expr
    op: str
    right: Expr
    line: int
    col: int


@dataclass
class Call(Expr):
    callee: Expr
    args: list[Expr]
    line: int
    col: int


@dataclass
class InputExpr(Expr):
    prompt: Expr | None
    line: int
    col: int


# Statements

@dataclass
class ExpressionStmt(Stmt):
    expr: Expr


@dataclass
class PrintStmt(Stmt):
    expr: Expr
    line: int
    col: int


@dataclass
class VarDeclStmt(Stmt):
    name: str
    initializer: Expr
    line: int
    col: int


@dataclass
class BlockStmt(Stmt):
    statements: list[Stmt] = field(default_factory=list)


@dataclass
class IfStmt(Stmt):
    condition: Expr
    then_branch: BlockStmt
    else_branch: BlockStmt | None
    line: int
    col: int


@dataclass
class WhileStmt(Stmt):
    condition: Expr
    body: BlockStmt
    line: int
    col: int


@dataclass
class FunctionStmt(Stmt):
    name: str
    params: list[str]
    body: BlockStmt
    line: int
    col: int


@dataclass
class ReturnStmt(Stmt):
    value: Expr | None
    line: int
    col: int
