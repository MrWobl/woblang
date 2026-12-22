# Woblang

**Woblang** — небольшой язык программирования с простым синтаксисом. Основная реализация — на **Rust**; Python-прототип остаётся только как референс в `bootstrap/python/`.

> Текущая версия: **v1.0** (модули, стандартная библиотека, `try`/`catch`, расширенные builtins).

Установка: [INSTALL.md](INSTALL.md). Готовые бинарники — в Releases (Rust не нужен). Сборка из исходников: `cargo build --release`.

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

## Что нового в v1.0

```wbl
* файловые модули
use "v1_lib.wbl"
say v1_lib.square(5)
use "v1_lib.wbl" as m
use "v1_lib.wbl" >> square

* пространства имён стандартной библиотеки
use math
say math.pow(2, 8)
say string.upper("wob")
say list.reverse([1, 2, 3])

* обработка ошибок
try {
    throw "something broke"
} catch e {
    say "caught: " + e
}
```

Добавлено: `try` / `catch` / `throw`, импорт `.wbl`-файлов через `use "..."`, модули `math` / `string` / `list` / `dict` / `fs` / `sys` / `time`, а также `index_of`, `slice`, `has`, `delete`, `get`, `append_file`, `file_exists`, `remove_file`, `list_dir` и аргументы скрипта через `wo run script.wbl arg1 arg2` (`args()`).

## Что нового в v0.5

```wbl
* ESP32-симуляция (без железа)
use esp32
esp32.pin_mode(2, "output")
esp32.digital_write(2, 1)
say esp32.digital_read(2)
say esp32.millis()

* AI/LLM (настраиваемый endpoint/model/key)
answer = ai_chat("ping", { "endpoint": "http://localhost:11434/api/chat", "model": "local-model" })?
say answer
```

Добавлено: `pin_mode`, `digital_write`, `digital_read`, `analog_read`, `analog_write`, `millis`, `ai_chat` (и модули `use esp32` / `use ai`).

## Что нового в v0.4

```wbl
* random, файлы, математика, строки, JSON и функциональные helpers
do double(x) { return x * 2 }
start = now()

roll = random(1, 6)
write_file("save.json", json.stringify({ name: "Саша", hp: 100 }))
save = json.parse(read_file("save.json"))
say "{save.name}: {save.hp}"

say "a,b,c" |> split(",")
say [1, 2, 3] |> map(double)

sleep(16)
dt = delta_time()
say now() - start
```

## Статус

✅ **Фаза 6 (v1.0)** — модули, стандартная библиотека, `try`/`catch` на **Rust**.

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
- `use http` как заглушка; `json.stringify` / `json.parse` и `use json >> parse` работают
- импорт файловых модулей `use "lib.wbl"` (`as alias`, `>> symbol`) и пространства имён `math` / `string` / `list` / `dict` / `fs` / `sys` / `time`
- `try` / `catch [name]` / `throw` для обработки ошибок (мягкие ошибки `?` / `?=` сохранены)
- мягкие ошибки: `expr?` возвращает `nil` при runtime-ошибке; `name ?= expr` задаёт значение по умолчанию, если переменной нет или она `nil`
- встроенные функции: `random`, `read_file` / `write_file`, `sleep`, `abs` / `min` / `max` / `floor` / `ceil` / `sqrt` / `round` / `pow` / `clamp`, `split` / `join` / `replace` / `contains` / `starts_with` / `ends_with` / `reverse` / `sum`, `type` / `keys` / `values`, `map` / `filter` / `reduce`, `args` / `env` / `exit` / `assert`, `delta_time` / `now`
- цветной CLI-вывод (ошибки, токены, `--check`, `--version`)

Python-прототип сохранён в `bootstrap/python/` как референс для переноса логики.

## Документация

- [Документация языка (RU)](docs/LANGUAGE.md)
- [Краткая спецификация синтаксиса (EN)](docs/SYNTAX.md)

## План разработки

| Фаза | Версия | Цель |
|------|--------|------|
| 1 | v0.1 | Historical baseline (fully replaced by v0.2) |
| 2 | v0.2 | Current syntax: `say/read/do/use`, pipelines, dicts, casts, `*`-comments |
| 3 | v0.3 | Мягкие ошибки `?` и `?=` |
| 4 | v0.4 | Game-ready builtins, цветной CLI, VS Code-подсветка, release-скрипты |
| 5 | v0.5 | ESP32-симуляция + AI/LLM-нативы |
| 6 | v1.0 | Модули, стандартная библиотека, `try`/`catch` (текущая) |
| — | later | Байткод/C/LLVM-бэкенды и тулинг (LSP, formatter, debugger) |

## Запуск (Rust, основной вариант)

После сборки доступны две команды: `wo` (короткая) и `woblang` (полная). Они одинаковые.

```bash
# собрать
cargo build --release

# запустить скрипт
./target/release/wo run examples/hello.wbl
# или коротко:
./target/release/wo examples/hello.wbl

# REPL
./target/release/wo

# проверить синтаксис без запуска
./target/release/wo check examples/hello.wbl

# показать AST / токены (отладка)
./target/release/wo ast examples/math.wbl
./target/release/wo tokens examples/math.wbl
```

На Windows:

```powershell
.\target\release\wo.exe run .\examples\hello.wbl
```

После `install_windows.ps1` (или добавления `bin/` в PATH) можно просто:

```powershell
wo run .\script.wbl
wo .\script.wbl
```

Через Cargo (без отдельной сборки):

```bash
cargo run -- run examples/hello.wbl
```

Примеры:

```bash
wo run examples/math.wbl
wo run examples/fib.wbl
wo run examples/fizzbuzz.wbl
wo run examples/v02_features.wbl
wo run examples/v03_soft_errors.wbl
wo run examples/random_test.wbl
wo run examples/math_test.wbl
wo run examples/string_test.wbl
wo run examples/json_test.wbl
wo run examples/functional_test.wbl
wo run examples/time_test.wbl
```

Проверки:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Релиз и тулинг

```bash
cargo build --release
```

- Релизный профиль включёт `strip`, `opt-level = 3` и `lto` (см. `Cargo.toml`).
### Подсветка в VS Code

Расширение лежит прямо в репозитории: `package.json` (манифест), `language-configuration.json`
и `syntaxes/woblang.tmLanguage.json` (TextMate-грамматика для `.wbl`).

Установить локально (нужны Node.js/npx и VS Code CLI `code` в PATH):

```powershell
.\install_vscode.ps1          # Windows
```

```bash
bash install_vscode.sh         # Linux/macOS
```

Скрипт сам соберёт VSIX через `npx @vscode/vsce package` и выполнит
`code --install-extension`. После установки перезагрузите окно VS Code
(`Ctrl+Shift+P` → `Developer: Reload Window`). Проверить: `code --list-extensions`.

Ручной вариант: `npx --yes @vscode/vsce package` и
`code --install-extension woblang-language-1.0.0.vsix`.

- Windows: `install_windows.ps1` / `uninstall_windows.ps1` (запускать от администратора).
  Положите `woblang.ico` рядом со скриптом, чтобы назначить иконку `.wbl`.
- Unix: `bash install_unix.sh` установит бинарник в `~/.local/bin`.
- Ожидаемая структура архива описана в `release/LAYOUT.md`, краткая инструкция — `release/README.txt`.

## Bootstrap-прототип (Python, reference)

```bash
python bootstrap/python/woblang.py
python bootstrap/python/woblang.py examples/hello.wbl
```

Этот прототип использовался для быстрого старта и как референс при переносе на Rust. Он не является основной реализацией и может отставать от текущей версии.

## Структура проекта

```text
.
├── examples/              # Примеры программ на Woblang (.wbl)
├── src/                   # Основная реализация на Rust
│   ├── main.rs            # CLI + REPL
│   ├── lexer.rs           # Лексер (v0.2 + служебные helpers для CLI)
│   ├── parser.rs          # Парсер (v0.2/v0.3)
│   ├── ast.rs             # AST-узлы
│   └── interpreter.rs     # Интерпретатор + builtins v0.4/v0.5/v1.0
├── tests/                 # Интеграционные тесты (CLI smoke)
├── bootstrap/
│   └── python/            # Python bootstrap-прототип (reference)
├── docs/                  # Документация языка
├── syntaxes/              # TextMate-грамматика для VS Code
├── release/               # Шаблон релизного архива
├── install_windows.ps1    # Регистрация .wbl и PATH (Windows)
├── uninstall_windows.ps1  # Откат регистрации .wbl (Windows)
├── install_unix.sh        # Установка в ~/.local/bin (Linux/macOS)
├── package.json           # Манифест расширения VS Code
├── Cargo.toml
└── README.md
```

## Лицензия

TBD
