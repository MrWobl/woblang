class WoblangError(Exception):
    def __init__(self, message: str, line: int | None = None, col: int | None = None):
        self.message = message
        self.line = line
        self.col = col
        super().__init__(self.format())

    def format(self) -> str:
        if self.line is not None and self.col is not None:
            return f"[line {self.line}, col {self.col}] {self.message}"
        if self.line is not None:
            return f"[line {self.line}] {self.message}"
        return self.message


class LexerError(WoblangError):
    pass


class ParseError(WoblangError):
    pass


class RuntimeErrorWob(WoblangError):
    pass


class ReturnSignal(Exception):
    def __init__(self, value):
        self.value = value
