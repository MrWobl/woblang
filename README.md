# Woblang

**Woblang** — небольшой язык программирования с простым синтаксисом. Основная реализация — на **Rust**; Python-прототип остаётся только как референс в `bootstrap/python/`.

> Текущая версия: **v0.3** (включает синтаксис v0.2 + мягкие ошибки `?` / `?=`).

## Пример (v0.2)

```wbl
* комментарии начинаются со '*'

name = "Саша"
say "Привет, {name}!"

nums = [3, 1, 2]
nums << 4
say nums |> sort |> len

user = { name: name, age: 15 }
user.age = 16
say "{user.name}: {user.age}"

do fib(n) {
    if n < 2 { return n }
    return fib(n - 1) + fib(n - 2)
}

say fib(10)

use json >> parse
```

## Что изменилось в v0.2

| v0.1 (удалено) | v0.2 |
|----------------|------|
| `print x` | `say x` |
| `input "prompt"` | `read "prompt"` |
| `def f() { ... }` | `do f() { ... }` |
| `import json` | `use json` |
| `from json import parse` | `use json >> parse` |
| `push(nums, 3)` | `nums << 3` |
| `val = nums[-1]; pop(nums)` | `val = nums >>` |
| `str(x)` | `x as string` |
| `num(x)` | `x as num` |
| `# comment`, `// comment` | `* comment` |
| `"Hello, " + name` | `"Hello, {name}"` |

`print`, `input`, `def`, `import`, `#` и `//` больше не являются допустимым синтаксисом: лексер или парсер возвращает ошибку.

## Что нового в v0.3

```wbl
* мягкие ошибки: ? превращает runtime-ошибку в nil
port = read_port()? 
name ?= "Гость"      * значение по умолчанию, если name нет или nil

nums = [1, 2]
say nums[10]?        * nil
say ("nope" as num)? * nil
```

## Статус

🚧 **Фаза 3 (v0.3)** — основной runtime пишется на **Rust**.

Работает:

- лексер, парсер и AST-интерпретатор
- REPL с многострочным вводом блоков `{ ... }`
- запуск `.wbl` файлов из CLI, режимы `--check`, `--ast`, `--tokens`
- числа, строки, bool, nil, списки и словари
- интерполяция строк `"..., {expr}"`
- `say` / `read`, `do` / `return`, `if` / `else`, `while`, `for`, `break`, `continue`
- операторы `<<` (добавление в список), `>>` (извлечение из списка), `|>` (конвейер)
- `as string` / `as num`
- доступ к полям словаря `.key` и `["key"]`
- `use http`, `use json >> parse` как заглушки (привязки создаются, вызов — ошибка)
- мягкие ошибки: `expr?` возвращает `nil` при runtime-ошибке; `name ?= expr` задаёт значение по умолчанию, если переменной нет или она `nil`

Python-прототип сохранён в `bootstrap/python/` как референс для переноса логики.

## Документация

- [Документация языка (RU)](docs/LANGUAGE.md)
- [Краткая спецификация синтаксиса (EN)](docs/SYNTAX.md)

## План разработки

| Фаза | Версия | Цель |
|------|--------|------|
| 1 | v0.1 | Historical baseline (fully replaced by v0.2) |
| 2 | v0.2 | Current syntax: `say/read/do/use`, pipelines, dicts, casts, `*`-comments |
| 3 | v0.3 | Мягкие ошибки `?` и `?=` (текущая) |
| 4 | v0.4 | Аппаратные возможности ESP32 |
| 5 | v0.5 | AI/LLM-нативные функции |
| 6 | v1.0 | Модули, стандартная библиотека, `try`/`catch` |
| — | later | Байткод/C/LLVM-бэкенды и тулинг (LSP, formatter, debugger) |

## Запуск (Rust, основной вариант)

```bash
# запустить файл
cargo run -- examples/hello.wbl

# запустить REPL
cargo run

# проверить синтаксис без запуска
cargo run -- --check examples/hello.wbl

# показать AST (отладка парсера)
cargo run -- --ast examples/math.wbl

# показать токены (отладка лексера)
cargo run -- --tokens examples/math.wbl
```

Примеры:

```bash
cargo run -- examples/math.wbl
cargo run -- examples/fib.wbl
cargo run -- examples/fizzbuzz.wbl
cargo run -- examples/v02_features.wbl
```

Проверки:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Bootstrap-прототип (Python, reference)

```bash
python bootstrap/python/woblang.py
python bootstrap/python/woblang.py examples/hello.wbl
```

Этот прототип использовался для быстрого старта и как референс при переносе на Rust. Он не является основной реализацией и может отставать от v0.2.

## Структура проекта

```text
.
├── examples/              # Примеры программ на Woblang (.wbl)
├── src/                   # Основная реализация на Rust
│   ├── main.rs            # CLI + REPL
│   ├── lexer.rs           # Лексер v0.2
│   ├── parser.rs          # Парсер v0.2
│   ├── ast.rs             # AST-узлы v0.2
│   └── interpreter.rs     # Интерпретатор v0.2
├── tests/                 # Интеграционные тесты (CLI smoke)
├── bootstrap/
│   └── python/            # Python bootstrap-прототип (reference)
├── docs/                  # Документация языка
├── Cargo.toml
└── README.md
```

## Лицензия

TBD
