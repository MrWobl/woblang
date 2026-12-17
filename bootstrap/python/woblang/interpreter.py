from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Callable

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
from .errors import ReturnSignal, RuntimeErrorWob


@dataclass
class WobFunction:
    decl: FunctionStmt
    closure: "Environment"

    def arity(self) -> int:
        return len(self.decl.params)

    def __repr__(self) -> str:
        return f"<fn {self.decl.name}>"


class Environment:
    def __init__(self, parent: "Environment | None" = None):
        self.values: dict[str, Any] = {}
        self.parent = parent

    def define(self, name: str, value: Any) -> None:
        self.values[name] = value

    def get(self, name: str, line: int, col: int) -> Any:
        if name in self.values:
            return self.values[name]
        if self.parent is not None:
            return self.parent.get(name, line, col)
        raise RuntimeErrorWob(f"Undefined variable '{name}'", line, col)

    def assign(self, name: str, value: Any, line: int, col: int) -> None:
        if name in self.values:
            self.values[name] = value
            return
        if self.parent is not None:
            self.parent.assign(name, value, line, col)
            return
        raise RuntimeErrorWob(f"Undefined variable '{name}' (assign before declaration)", line, col)


class Interpreter:
    def __init__(self, input_fn: Callable[[str], str] | None = None, output_fn: Callable[[str], None] | None = None):
        self.globals = Environment()
        self.env = self.globals
        self.input_fn = input_fn or input
        self.output_fn = output_fn or print
        self._install_builtins()

    def _install_builtins(self) -> None:
        def _clock():
            import time
            return time.time()

        def _len(value):
            try:
                return len(value)
            except Exception:
                raise RuntimeErrorWob("len() expects a string or collection")

        def _str(value):
            return stringify(value)

        def _num(value):
            try:
                if isinstance(value, (int, float)):
                    return value
                if isinstance(value, str):
                    return float(value) if "." in value else int(value)
            except Exception:
                pass
            raise RuntimeErrorWob(f"Cannot convert to number: {value!r}")

        self.globals.define("clock", NativeFunction("clock", 0, lambda args: _clock()))
        self.globals.define("len", NativeFunction("len", 1, lambda args: _len(args[0])))
        self.globals.define("str", NativeFunction("str", 1, lambda args: _str(args[0])))
        self.globals.define("num", NativeFunction("num", 1, lambda args: _num(args[0])))

    def interpret(self, statements: list[Stmt]) -> None:
        for stmt in statements:
            self._execute(stmt)

    # --- statements ---

    def _execute(self, stmt: Stmt) -> None:
        if isinstance(stmt, ExpressionStmt):
            self._evaluate(stmt.expr)
        elif isinstance(stmt, PrintStmt):
            value = self._evaluate(stmt.expr)
            self.output_fn(stringify(value))
        elif isinstance(stmt, VarDeclStmt):
            value = self._evaluate(stmt.initializer)
            # v0.1: declaration/assignment to existing name in current scope behaves as set.
            # If name exists in any scope, assign there (simple ergonomics for REPL/scripts).
            if stmt.name in self.env.values:
                self.env.values[stmt.name] = value
            elif self._exists_in_parent(self.env.parent, stmt.name):
                self.env.assign(stmt.name, value, stmt.line, stmt.col)
            else:
                self.env.define(stmt.name, value)
        elif isinstance(stmt, BlockStmt):
            self._execute_block(stmt.statements, Environment(self.env))
        elif isinstance(stmt, IfStmt):
            if self._is_truthy(self._evaluate(stmt.condition)):
                self._execute_block(stmt.then_branch.statements, Environment(self.env))
            elif stmt.else_branch is not None:
                self._execute_block(stmt.else_branch.statements, Environment(self.env))
        elif isinstance(stmt, WhileStmt):
            while self._is_truthy(self._evaluate(stmt.condition)):
                self._execute_block(stmt.body.statements, Environment(self.env))
        elif isinstance(stmt, FunctionStmt):
            fn = WobFunction(stmt, self.env)
            self.env.define(stmt.name, fn)
        elif isinstance(stmt, ReturnStmt):
            value = self._evaluate(stmt.value) if stmt.value is not None else None
            raise ReturnSignal(value)
        else:
            raise RuntimeErrorWob(f"Unknown statement type: {type(stmt).__name__}")

    def _exists_in_parent(self, env: Environment | None, name: str) -> bool:
        while env is not None:
            if name in env.values:
                return True
            env = env.parent
        return False

    def _execute_block(self, statements: list[Stmt], env: Environment) -> None:
        previous = self.env
        try:
            self.env = env
            for stmt in statements:
                self._execute(stmt)
        finally:
            self.env = previous

    # --- expressions ---

    def _evaluate(self, expr: Expr) -> Any:
        if isinstance(expr, Literal):
            return expr.value
        if isinstance(expr, Variable):
            return self.env.get(expr.name, expr.line, expr.col)
        if isinstance(expr, Assign):
            value = self._evaluate(expr.value)
            # Assign creates in local scope? keep simple: assign existing or define in current scope
            if self._name_exists(self.env, expr.name):
                self.env.assign(expr.name, value, expr.line, expr.col)
            else:
                self.env.define(expr.name, value)
            return value
        if isinstance(expr, Unary):
            right = self._evaluate(expr.right)
            if expr.op == "-":
                self._check_number_operand(expr.op, right, expr.line, expr.col)
                return -right
            if expr.op == "!":
                return not self._is_truthy(right)
            raise RuntimeErrorWob(f"Unknown unary operator {expr.op}", expr.line, expr.col)
        if isinstance(expr, Logical):
            left = self._evaluate(expr.left)
            if expr.op == "or":
                if self._is_truthy(left):
                    return left
            else:  # and
                if not self._is_truthy(left):
                    return left
            return self._evaluate(expr.right)
        if isinstance(expr, Binary):
            return self._eval_binary(expr)
        if isinstance(expr, InputExpr):
            prompt = ""
            if expr.prompt is not None:
                prompt = stringify(self._evaluate(expr.prompt))
            try:
                return self.input_fn(prompt)
            except EOFError:
                return None
        if isinstance(expr, Call):
            callee = self._evaluate(expr.callee)
            args = [self._evaluate(a) for a in expr.args]
            return self._call(callee, args, expr.line, expr.col)

        raise RuntimeErrorWob(f"Unknown expression type: {type(expr).__name__}")

    def _name_exists(self, env: Environment | None, name: str) -> bool:
        while env is not None:
            if name in env.values:
                return True
            env = env.parent
        return False

    def _eval_binary(self, expr: Binary) -> Any:
        left = self._evaluate(expr.left)
        right = self._evaluate(expr.right)
        op = expr.op

        if op == "+":
            if isinstance(left, (int, float)) and isinstance(right, (int, float)):
                return left + right
            if isinstance(left, str) or isinstance(right, str):
                return stringify(left) + stringify(right)
            raise RuntimeErrorWob("Operands for '+' must be numbers or strings", expr.line, expr.col)
        if op == "-":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left - right
        if op == "*":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left * right
        if op == "/":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            if right == 0:
                raise RuntimeErrorWob("Division by zero", expr.line, expr.col)
            return left / right
        if op == "%":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            if right == 0:
                raise RuntimeErrorWob("Modulo by zero", expr.line, expr.col)
            return left % right
        if op == ">":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left > right
        if op == ">=":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left >= right
        if op == "<":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left < right
        if op == "<=":
            self._check_number_operands(op, left, right, expr.line, expr.col)
            return left <= right
        if op == "==":
            return left == right
        if op == "!=":
            return left != right

        raise RuntimeErrorWob(f"Unknown binary operator {op}", expr.line, expr.col)

    def _call(self, callee: Any, args: list[Any], line: int, col: int) -> Any:
        if isinstance(callee, WobFunction):
            if len(args) != callee.arity():
                raise RuntimeErrorWob(
                    f"Function '{callee.decl.name}' expected {callee.arity()} args but got {len(args)}",
                    line,
                    col,
                )
            env = Environment(callee.closure)
            for name, value in zip(callee.decl.params, args):
                env.define(name, value)
            try:
                self._execute_block(callee.decl.body.statements, env)
            except ReturnSignal as ret:
                return ret.value
            return None
        if isinstance(callee, NativeFunction):
            if callee.arity is not None and len(args) != callee.arity:
                raise RuntimeErrorWob(
                    f"Native function '{callee.name}' expected {callee.arity} args but got {len(args)}",
                    line,
                    col,
                )
            try:
                return callee.fn(args)
            except RuntimeErrorWob:
                raise
            except Exception as e:
                raise RuntimeErrorWob(f"Error in native function '{callee.name}': {e}", line, col)

        raise RuntimeErrorWob("Can only call functions", line, col)

    def _is_truthy(self, value: Any) -> bool:
        if value is None:
            return False
        if isinstance(value, bool):
            return value
        if isinstance(value, (int, float)):
            return value != 0
        if isinstance(value, str):
            return len(value) > 0
        return True

    def _check_number_operand(self, op: str, operand: Any, line: int, col: int) -> None:
        if not isinstance(operand, (int, float)) or isinstance(operand, bool):
            raise RuntimeErrorWob(f"Operand for '{op}' must be a number", line, col)

    def _check_number_operands(self, op: str, left: Any, right: Any, line: int, col: int) -> None:
        if (not isinstance(left, (int, float)) or isinstance(left, bool) or
            not isinstance(right, (int, float)) or isinstance(right, bool)):
            raise RuntimeErrorWob(f"Operands for '{op}' must be numbers", line, col)


@dataclass
class NativeFunction:
    name: str
    arity: int | None
    fn: Callable[[list[Any]], Any]

    def __repr__(self) -> str:
        return f"<native fn {self.name}>"


def stringify(value: Any) -> str:
    if value is None:
        return "nil"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, float):
        # Render integers like 1.0 as 1 for nicer output
        if value.is_integer():
            return str(int(value))
        return str(value)
    return str(value)
