# Woblang

**Woblang** — быстрый язык программирования с простым синтаксисом и владением памятью.

> Цель проекта: сделать язык, на котором легко писать скрипты, удобно учиться и приятно строить реальные инструменты — от маленьких утилит до производительных нативных программ.

## Идеи языка

- Простой и читаемый синтаксис
- Быстрый старт: интерпретатор + REPL
- Путь к производительности: байткод → C-транспиляция → LLVM
- Владение памятью и низкоуровневый контроль (в будущих версиях)
- Удобный тулинг: пакетный менеджер, LSP, форматтер, тесты

## Пример (цель синтаксиса v0.1)

```wbl
# Переменные
x = 10
name = "Саша"

# Условия
if x > 5 {
    print "большой"
} else {
    print "маленький"
}

# Циклы
i = 0
while i < 10 {
    print i
    i = i + 1
}

# Функции
def fib(n) {
    if n < 2 { return n }
    return fib(n - 1) + fib(n - 2)
}

print fib(10)
```

## Статус

🚧 **Фаза 1 (v0.1) в процессе** — основной runtime пишется на **Rust**.

Уже работает:
- Лексер (токенизация)
- Парсер (AST)
- Интерпретатор (выполнение AST)
- REPL (многострочный ввод по `{ ... }`)
- Запуск `.wbl` файлов из CLI
- Конструкции: числа/строки/bool/nil, `if/else`, `while`, `for`, `break/continue`, `def/return`, `print`, `input`
- Функции и рекурсия
- Списки `[1, 2, 3]`, индексация строк/списков, присваивание по индексу
- Встроенные функции: `clock`, `len`, `str`, `num`, `push`, `range`

Python-прототип сохранён в `bootstrap/python/` как референс для переноса логики.

## Документация

- [Документация языка (RU)](docs/LANGUAGE.md)
- [Краткая спецификация синтаксиса](docs/SYNTAX.md)

## План разработки

| Фаза | Версия | Цель |
|------|--------|------|
| 0 | — | Подготовка окружения и репозитория |
| 1 | v0.1 | Интерпретатор, REPL, базовый синтаксис |
| 2 | v0.3 | Байткод-VM и ускорение |
| 3 | v0.5 | Транспиляция в C и нативные бинарники |
| 4 | v0.7 | Стандартная библиотека |
| 5 | v1.0 | Менеджер пакетов |
| 6 | v1.5 | FFI (вызов C-библиотек) |
| 7 | v2.0 | LLVM/Cranelift backend |
| 8 | v2.5 | Тулинг (LSP, formatter, debugger) |

## Запуск (Rust, основной)

```bash
# Запустить файл
cargo run -- examples/hello.wbl

# Запустить REPL
cargo run

# Проверить синтаксис без запуска
cargo run -- --check examples/hello.wbl

# Показать AST (отладка парсера)
cargo run -- --ast examples/math.wbl

# Показать токены (отладка лексера)
cargo run -- --tokens examples/math.wbl
```

Примеры:

```bash
cargo run -- examples/math.wbl
cargo run -- examples/fib.wbl
cargo run -- examples/fizzbuzz.wbl
```

## Bootstrap-прототип (Python, reference)

```bash
python bootstrap/python/woblang.py
python bootstrap/python/woblang.py examples/hello.wbl
```

Этот прототип использовался для быстрого старта и как референс при переносе на Rust.

## Структура проекта

```text
.
├── examples/              # Примеры программ на Woblang (.wbl)
├── src/                   # Основная реализация на Rust
│   ├── main.rs            # CLI + REPL
│   ├── lexer.rs           # Лексер
│   ├── parser.rs          # Парсер
│   ├── ast.rs             # AST-узлы
│   └── interpreter.rs     # Интерпретатор
├── tests/                 # Интеграционные тесты (CLI smoke)
├── bootstrap/
│   └── python/            # Python bootstrap-прототип (reference)
├── Cargo.toml
└── README.md
```

## Лицензия

TBD
