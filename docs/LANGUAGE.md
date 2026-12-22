# Документация языка Woblang (v0.5)

Woblang — небольшой скриптовый язык с читаемым синтаксисом. Основная реализация — **Rust-интерпретатор** (`cargo run -- ...`).

> Статус: **v0.5**. Включает синтаксис v0.2/v0.3/v0.4, мягкие ошибки `?` / `?=`, game-ready builtins, ESP32-симуляцию и AI/LLM-нативы.
> Старые конструкции v0.1 (`print`, `input`, `def`, `import`, `push(...)`, `str(...)`, `num(...)`, а также комментарии `#` и `//`) не являются допустимым синтаксисом.

## Содержание

- [Запуск](#запуск)
- [Быстрый старт](#быстрый-старт)
- [Значения и типы](#значения-и-типы)
- [Комментарии](#комментарии)
- [Переменные](#переменные)
- [Выражения](#выражения)
- [Мягкие ошибки](#мягкие-ошибки)
- [Ввод и вывод](#ввод-и-вывод)
- [Условия](#условия)
- [Циклы](#циклы)
- [Функции](#функции)
- [Списки](#списки)
- [Словари](#словари)
- [Конвейер `|>`](#конвейер-)
- [Подключения `use`](#подключения-use)
- [JSON-сохранения](#json-сохранения)
- [Встроенные функции](#встроенные-функции)
- [Ошибки](#ошибки)
- [CLI и REPL](#cli-и-repl)
- [Что не входит в v0.5](#что-не-входит-в-v05)
- [Примеры](#примеры)

---

## Запуск

### Rust (основной вариант)

```bash
cargo run -- examples/hello.wbl
cargo run                      # REPL
cargo run -- --check examples/hello.wbl
cargo run -- --ast examples/hello.wbl
cargo run -- --tokens examples/hello.wbl
```

### Python bootstrap (reference)

```bash
python bootstrap/python/woblang.py examples/hello.wbl
```

Python-версия сохранена только как референс.

---

## Быстрый старт

```wbl
* комментарий

name = "Саша"
say "Привет, {name}!"

nums = [3, 1, 2]
nums << 4
say nums |> sort |> len

user = { name: name, age: 15 }
user.age = 16
say "{user.name}: {user.age}"

port ?= 8080
bad = ("oops" as num)?
say bad

use json >> parse
```

---

## Значения и типы

| Тип | Пример | Описание |
|-----|--------|----------|
| `number` | `10`, `3.14`, `-2` | число |
| `string` | `"hello"`, `"Привет, {name}"` | строка, поддерживает интерполяцию |
| `bool` | `true`, `false` | логический тип |
| `nil` | `nil` | отсутствие значения |
| `list` | `[1, 2, 3]`, `[]` | изменяемый список |
| `dict` | `{ name: "Саша", age: 15 }`, `{}` | изменяемый словарь (строковые ключи) |
| `function` | `do add(a, b) { ... }` | пользовательская или встроенная функция |

Типизация динамическая.

---

## Комментарии

```wbl
* однострочный комментарий

x = 1 * комментарий после строки

*
многострочный
комментарий
*
```

- `*` в начале строки начинает комментарий.
- Строка, содержащая только `*`, открывает или закрывает блок комментария.
- Внутри строки `*` после кода считается комментарием, если дальше встречается не-ASCII текст (например, русский). `a * b` остаётся умножением.
- `#` и `//` — ошибки лексера.

---

## Переменные

```wbl
x = 10
name = "Woblang"
x = x + 1
```

Присваивание создаёт переменную, если её ещё нет, и обновляет существующую.

### Значение по умолчанию (`?=`)

```wbl
port ?= 8080
port ?= 3000
say port      * 8080

name = nil
name ?= "guest"
say name      * guest
```

`name ?= expr` вычисляет и присваивает `expr` только если `name` не определена
или её текущее значение — `nil`.

---

## Выражения

### Арифметика, сравнения, логика

```wbl
1 + 2
5 - 3
2 * 4
10 / 4
10 % 3

x == 10
x != 10
x < 10
x <= 10
x > 10
x >= 10

true and false
true or false
!true
```

`and` и `or` — с коротким замыканием. Группировка: `( ... )`.

### Интерполяция строк

```wbl
name = "Мир"
say "Привет, {name}!"
say "sum = {1 + 2}"
say "скобки: \{name\}"
```

Выражение внутри `{ ... }` вычисляется и преобразуется в строку. Для буквальных
скобок используйте `\{` и `\}`.

### Приведение типов

```wbl
n = "42" as num
s = n as string
say s
```

- `as string` — строковое представление значения.
- `as num` — число из числа/строки; `true → 1`, `false → 0`, `nil → 0`.

---

## Мягкие ошибки

### `expr?`

`?` перехватывает runtime-ошибку выражения и возвращает `nil`:

```wbl
say ("42" as num)?    * 42
say ("nope" as num)?  * nil
say [1, 2][10]?       * nil
say (10 / 0)?         * nil
```

`return`, `break` и `continue` не перехватываются.

### `name ?= expr`

Присваивает значение только если переменная не определена или равна `nil`:

```wbl
port ?= 8080
port ?= 3000
say port   * 8080

name = nil
name ?= "guest"
```

---

## Ввод и вывод

```wbl
say "Hello"
say 2 + 3 * 4

name = read "Как тебя зовут? "
say "Привет, {name}!"
```

`read` читает строку из stdin без завершающего перевода строки. При EOF возвращает `nil`.

---

## Условия

```wbl
if x > 5 {
    say "большой"
} else {
    say "маленький"
}
```

Поддерживается `else if`.

---

## Циклы

### `while`

```wbl
i = 0
while i < 5 {
    say i
    i = i + 1
}
```

### `for ... in ...`

```wbl
for n in [1, 2, 3] { say n }
for ch in "hi" { say ch }

user = { a: 1, b: 2 }
for key in user { say key }
```

### `break` / `continue`

Работают внутри `while` и `for`.

---

## Функции

```wbl
do add(a, b) {
    return a + b
}

say add(2, 3)
```

Рекурсия поддерживается. Функция захватывает окружение объявления.

---

## Списки

```wbl
nums = [1, 2, 3]
nums << 4           * добавить в конец
say nums[0]
say nums[-1]
nums[1] = 99
last = nums >>      * взять последний
```

- `list << value` добавляет значение и возвращает список.
- `list >>` удаляет и возвращает последний элемент (ошибка на пустом списке).
- Отрицательные индексы считаются с конца.

---

## Словари

```wbl
user = { name: "Саша", age: 15 }
say user.name
say user["name"]
user.age = 16
user["city"] = "Москва"
```

Ключи — идентификаторы или строки. Доступ: `.key` и `["key"]`. Итерация по словарю даёт ключи.

---

## Конвейер `|>`

`|>` передаёт значение слева первым аргументом функции справа.

```wbl
nums = [3, 1, 2]
say nums |> sort |> len
"  hi  " |> trim |> upper |> say

do double(x) { return x * 2 }
say 21 |> double
```

---

## Подключения `use`

```wbl
use http
use json >> parse
```

`use http` остаётся заглушкой. `json` в v0.5 реален: `use json` создаёт словарь с
`parse` и `stringify`, а `use json >> parse` привязывает функцию `parse`.

---

## Игровые утилиты

```wbl
roll = random(1, 6)
start = now()
x = 0
speed = 10

* ... игровой цикл ...
sleep(16)
dt = delta_time()
x = x + speed * dt

write_file("log.txt", "game started")
say "{roll}, {dt}, {now() - start} ms"
```

`now()` возвращает миллисекунды Unix-времени, `delta_time()` — секунды с
прошлого вызова (первый вызов даёт `0`), `sleep(ms)` приостанавливает выполнение.

---

## JSON-сохранения

```wbl
player = { name: "Саша", hp: 100 }
write_file("save.json", json.stringify(player))

data = json.parse(read_file("save.json"))
say data.name
say data.hp
```

Объекты превращаются в словари, массивы — в списки, `null` — в `nil`. Функции и
модули в JSON не сериализуются.

---

## Встроенные функции

| Функция | Описание |
|---------|----------|
| `say(value)` | вывести значение |
| `read(prompt?)` | прочитать строку из stdin |
| `clock()` | текущее Unix-время (секунды) |
| `now()` | текущее Unix-время (миллисекунды) |
| `delta_time()` | секунды с прошлого вызова (`0` при первом вызове) |
| `sleep(ms)` | пауза в миллисекундах |
| `len(x)` | длина строки/списка/словаря |
| `range(end)` / `range(start, end)` / `range(start, end, step)` | список чисел (шаг может быть отрицательным) |
| `sort(list)` | отсортированная копия списка |
| `reverse(list)` / `reverse(str)` | перевёрнутая копия списка или строки |
| `sum(list)` | сумма чисел списка |
| `trim(str)` | убрать пробелы по краям |
| `upper(str)` / `lower(str)` | регистр строки |
| `starts_with(str, prefix)` / `ends_with(str, suffix)` | проверка префикса / суффикса |
| `random(min, max)` | случайное число от `min` до `max` включительно |
| `abs(n)`, `min(a,b)`, `max(a,b)`, `floor(n)`, `ceil(n)`, `sqrt(n)` | математика |
| `round(n)`, `pow(a,b)`, `clamp(v,lo,hi)` | округление, степень, ограничение диапазона |
| `split(str, sep)` | список частей; пустой `sep` делит на символы |
| `join(list, sep)` | строка из значений списка через `sep` |
| `replace(str, from, to)` | заменить все вхождения `from` на `to` |
| `contains(str, sub)` / `contains(list, value)` | проверка вхождения |
| `args()` | аргументы скрипта из командной строки (список строк) |
| `env(name)` | значение переменной окружения или `nil` |
| `exit(code?)` | завершить процесс с кодом возврата |
| `assert(cond, message?)` | проверить условие, иначе runtime-ошибка |
| `type(value)` | `"number"`, `"string"`, `"bool"`, `"nil"`, `"list"`, `"dict"`, `"module"` или `"function"` |
| `keys(dict)` / `values(dict)` | список ключей / значений словаря |
| `read_file(path)` / `write_file(path, content)` | чтение/запись UTF-8-файла |
| `json.stringify(value)` | компактная JSON-строка (также `json_stringify(value)`) |
| `json.parse(str)` | разбор JSON в значения Woblang (также `json_parse(str)`) |
| `map(list, fn)` | новый список с применением `fn` к каждому элементу |
| `filter(list, fn)` | новый список из элементов, для которых `fn` истина |
| `reduce(list, fn, init)` | свёртка `fn(acc, item)` с начальным `init` |
| `pin_mode(pin, mode)` | ESP32-sim: режим пина (`"input"` / `"output"`) |
| `digital_write(pin, value)` / `digital_read(pin)` | ESP32-sim цифровой I/O |
| `analog_write(pin, value)` / `analog_read(pin)` | ESP32-sim аналоговый I/O |
| `millis()` | Миллисекунды с запуска программы (симуляция) |
| `ai_chat(prompt_or_messages, options?)` | Запрос к LLM (OpenAI-like/Ollama); endpoint/model/key/timeout настраиваются |

`split`, `join`, `replace`, `contains`, `map`, `filter` и `reduce` удобно
использовать с `|>`: конвейер передаёт значение первым аргументом.

```wbl
do double(x) { return x * 2 }
say [1, 2, 3] |> map(double)
say "a,b,c" |> split(",")
```

---

## Ошибки

Ошибки содержат строку и колонку:

```text
examples/bad.wbl: [line 3, col 9] Undefined variable 'x'
```

Runtime-ошибки можно перехватить через `expr?` (вернёт `nil`).

---

## CLI и REPL

```bash
woblang <file.wbl>
woblang --check <file>
woblang --ast <file>
woblang --tokens <file>
woblang --version
woblang --help
```

`woblang` без аргументов запускает REPL. Ошибки выводятся красным, предупреждения об использовании — жёлтым, успешные сообщения — зелёным; в `--tokens` ключевые слова, строки, числа, встроенные функции и комментарии выделяются цветом.

---

## Что нового в v0.5

- `esp32` (симуляция, без железа): `pin_mode`, `digital_write`, `digital_read`, `analog_read`, `analog_write`, `millis` (глобально и как `esp32.*`).
- `ai_chat(prompt_or_messages, options?)` / `ai.chat(...)`: запрос к LLM endpoint (OpenAI-compatible / Ollama). Настройка через dict (`endpoint`, `model`, `api_key`, `system`, `timeout_ms`) или env (`WOBLANG_AI_ENDPOINT`, `WOBLANG_AI_MODEL`, `WOBLANG_AI_API_KEY`).
- Ошибки сети/AI можно безопасно ловить через `?`.

---

## Что не входит в v0.5

- реальная прошивка/запуск на ESP32 железе (сейчас `esp32` — локальный симулятор)
- реальный модульный резолвер файлов, стандартная библиотека, `try`/`catch` — планируется в v1.0
- байткод-VM (`--vm`, `--disasm`), отладка статической типизации

---

## Примеры

- `hello.wbl`, `math.wbl`, `fib.wbl`, `factorial.wbl`
- `fizzbuzz.wbl`, `break_continue.wbl`, `lists.wbl`
- `comments.wbl`, `demo.wbl`, `scope.wbl`, `calculator.wbl`
- `v02_features.wbl` — обзор v0.2
- `v03_soft_errors.wbl` — мягкие ошибки v0.3
- `random_test.wbl`, `file_test.wbl`, `math_test.wbl`, `string_test.wbl`
- `util_test.wbl`, `json_test.wbl`, `functional_test.wbl`, `time_test.wbl` — примеры v0.4
- `esp32_test.wbl`, `ai_test.wbl`, `v05_esp32_ai.wbl` — примеры v0.5

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```
