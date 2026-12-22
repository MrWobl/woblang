# Woblang Syntax (v1.0)

This document describes the syntax implemented by the Rust interpreter in this repository.

> v0.2 replaced v0.1. v0.3 added soft errors. v0.4 added game-ready builtins and tooling.
> v0.5 adds ESP32 simulation and AI/LLM natives.
> v1.0 adds file modules, standard library namespaces and `try`/`catch`/`throw`.
> The old v0.1 forms (`print`, `input`, `def`, `import`, `push(...)`, `str(...)`, `num(...)`,
> `#` and `//` comments) are not valid syntax.

## Quick example

```wbl
* comments start with '*'

name = "Саша"
say "Привет, {name}!"

nums = [3, 1, 2]
nums << 4
say nums |> sort |> len

user = { name: name, age: 15 }
user.age = 16
say "{user.name}: {user.age}"

last = nums >>
n = "42" as num
s = n as string

port ?= 8080
bad = ("nope" as num)?
say bad

use http
use json >> parse
```

## Values

| Type | Example | Notes |
|------|---------|-------|
| number | `10`, `3.14`, `-2` | double-precision number |
| string | `"hello"`, `"Привет, {name}"` | double quotes; supports interpolation |
| bool | `true`, `false` | |
| nil | `nil` | absence of a value |
| list | `[1, 2, 3]`, `[]` | ordered, mutable |
| dict | `{ name: "Саша", age: 15 }`, `{}` | mutable map with string keys |
| function | `do add(a, b) { ... }` | user-defined or native |

Values are dynamically typed. `say` prints a human-readable representation.

## Comments

```wbl
* a line comment

x = 1 * комментарий после строки

*
a block comment
opens and closes with a lone '*' line
*
```

- A `*` at the beginning of a line starts a comment.
- A line containing only `*` opens or closes a block comment.
- An inline `* текст` after code is treated as a comment when the text contains
  non-ASCII characters. `a * b` remains multiplication.
- `#` and `//` are lexer errors: use `*`.

## Variables

```wbl
x = 10
name = "Woblang"
x = x + 1
```

Assignment creates a variable if it does not exist yet, otherwise it updates it.

### Default assignment (`?=`)

```wbl
port ?= 8080
port ?= 3000
say port   * 8080

name = nil
name ?= "guest"
say name   * guest
```

`name ?= expr` evaluates and assigns `expr` only when `name` is undefined or its
current value is `nil`.

## Expressions

- Arithmetic: `+ - * / %`
- Comparison: `== != < <= > >=`
- Logic: `and`, `or`, `!`
- Grouping: `( ... )`
- String concatenation: `"a" + b` (interpolation is usually clearer)
- Indexing: `items[0]`, `items[-1]`, `"hi"[1]`, `user["name"]`
- Member access: `user.name`

### Soft errors (`?`)

```wbl
say ("42" as num)?    * 42
say ("nope" as num)?  * nil
say [1, 2][10]?       * nil
say (1 / 0)?          * nil
```

`expr?` evaluates `expr`. If evaluation produces a runtime error, the result is
`nil` instead of stopping the program. Control-flow signals (`return`, `break`,
`continue`) are not swallowed.

### String interpolation

```wbl
name = "Мир"
say "Привет, {name}!"
say "sum = {1 + 2}"
say "literal \{name\}"
```

An expression inside `{ ... }` is evaluated and converted to a string. Use `\{`
and `\}` for literal braces. A string without interpolations is just a normal
string literal.

### Casts

```wbl
n = "42" as num
s = n as string
```

- `as string` converts any value to its printable string form.
- `as num` parses numbers and numeric strings; `true → 1`, `false → 0`, `nil → 0`.

## Input and output

```wbl
say "Hello"
say 2 + 3 * 4

name = read "Как тебя зовут? "
say "Привет, {name}!"
```

`read` returns a string with the trailing newline removed. At end of input it
returns `nil`.

## Conditions

```wbl
if x > 5 {
    say "big"
} else {
    say "small"
}
```

`else if` chains are supported:

```wbl
if x == 1 {
    say 1
} else if x == 2 {
    say 2
} else {
    say "other"
}
```

## Loops

```wbl
i = 0
while i < 10 {
    i = i + 1
    if i == 3 { continue }
    if i == 6 { break }
    say i
}
```

```wbl
for n in [1, 2, 3] {
    say n
}

for ch in "hi" {
    say ch
}

user = { a: 1, b: 2 }
for key in user {
    say key
}
```

`break` and `continue` work inside `while` and `for`.

## Functions

```wbl
do add(a, b) {
    return a + b
}

say add(2, 3)
```

Recursion is supported:

```wbl
do fib(n) {
    if n < 2 { return n }
    return fib(n - 1) + fib(n - 2)
}

say fib(10)
```

Functions capture the environment where they were declared.

## Lists

```wbl
nums = [1, 2, 3]
nums << 4          * append
say nums           * [1, 2, 3, 4]

say nums[0]        * 1
say nums[-1]       * 4

nums[1] = 99
say nums           * [1, 99, 3, 4]

last = nums >>     * pop: last == 4
say nums           * [1, 99, 3]
```

- `list << value` appends a value and evaluates to the list.
- `list >>` removes and returns the last element; it is an error on an empty list.
- Negative indices count from the end.

## Dicts

```wbl
user = { name: "Саша", age: 15 }

say user.name
say user["name"]

user.age = 16
user["city"] = "Москва"

say user
say len(user)
```

- Keys are identifiers or strings before `:`.
- `.key` and `["key"]` both read and write values.
- Iterating a dict yields its keys.
- `{}` is an empty dict. In interpolated strings, write `\{` / `\}` for literal braces.

## Pipeline

The `|>` operator passes the value on the left as the **first argument** to the
function or call on the right.

```wbl
nums = [3, 1, 2]
say nums |> sort |> len          * 3

"  hi  " |> trim |> upper |> say * HI

do double(x) { return x * 2 }
say 21 |> double                 * 42
```

A stage may be a function name, a call with extra arguments, `say`, or `read`.

## `use` (modules and stubs)

```wbl
use http            * stub binding
use json >> parse   * real json.parse binding
```

`use module` defines a module binding. `use module >> name` defines a function
binding. `http` is still a stub: the binding exists, but calling it fails.
`json` is real: `json.parse` and `json.stringify` are available both as
global dict members and through `use json` / `use json >> name`.
`esp32` and `ai` are real module bindings in v0.5 (simulation / configurable LLM client).

### v1.0 modules

```wbl
use math                    * namespace dict with math functions
say math.pow(2, 8)
use math >> sqrt            * bind a single function
say sqrt(16)

use "lib.wbl"               * load relative .wbl file as 'lib' dict
use "lib.wbl" as helper     * explicit alias
use "lib.wbl" >> square     * import one symbol
```

Standard library namespaces: `math`, `string`, `list`, `dict`, `fs`, `sys`, `time`.
Cyclic file imports are limited to a depth of 16.

### v1.0 error handling

```wbl
try {
    throw "something broke"
} catch e {
    say "caught: " + e
}
```

`catch` may omit the variable name. `try` catches runtime errors only; `return`,
`break` and `continue` propagate normally.

## JSON saves

```wbl
player = { name: "Саша", hp: 100 }
write_file("save.json", json.stringify(player))

data = json.parse(read_file("save.json"))
say data.name
say data.hp
```

Objects become dicts, arrays become lists, JSON `null` becomes `nil`, and numbers
become Woblang numbers. Functions/modules cannot be serialized.

## Built-in functions

| Function | Description |
|----------|-------------|
| `say(value)` | print a value and a newline (also available as a pipeline stage) |
| `read(prompt?)` | read a line from stdin |
| `clock()` | current Unix time in seconds |
| `now()` | current Unix time in milliseconds |
| `delta_time()` | seconds since the previous `delta_time()` call (`0` on first call) |
| `sleep(ms)` | pause for `ms` milliseconds |
| `len(x)` | length of a string, list or dict |
| `range(end)` / `range(start, end)` / `range(start, end, step)` | list of numbers (negative `step` counts down) |
| `sort(list)` | new sorted copy of a list |
| `reverse(list)` / `reverse(str)` | reversed copy of a list or string |
| `index_of(str, sub)` / `index_of(list, value)` | first index or `nil` |
| `slice(list_or_str, start, end?)` | slice (negative indices count from the end) |
| `sum(list)` | sum of numbers in a list |
| `trim(str)` | new string with leading/trailing whitespace removed |
| `upper(str)` / `lower(str)` | case-converted copy of a string |
| `starts_with(str, prefix)` / `ends_with(str, suffix)` | prefix / suffix check |
| `random(min, max)` | inclusive random number between `min` and `max` |
| `abs(n)`, `min(a,b)`, `max(a,b)`, `floor(n)`, `ceil(n)`, `sqrt(n)` | math helpers |
| `round(n)`, `pow(a,b)`, `clamp(v,lo,hi)` | round, power, clamp to range |
| `split(str, sep)` | list of parts; an empty `sep` splits into characters |
| `join(list, sep)` | string built from list values separated by `sep` |
| `replace(str, from, to)` | string with all `from` occurrences replaced |
| `contains(str, sub)` / `contains(list, value)` | membership test |
| `args()` | script arguments from the command line (list of strings) |
| `env(name)` | environment variable value or `nil` |
| `exit(code?)` | terminate the process with an exit code |
| `assert(cond, message?)` | raise a runtime error if `cond` is falsy |
| `type(value)` | `"number"`, `"string"`, `"bool"`, `"nil"`, `"list"`, `"dict"`, `"module"` or `"function"` |
| `keys(dict)` / `values(dict)` | list of dict keys / values |
| `has(dict, key)` / `has(list, value)` / `has(str, sub)` | membership test |
| `get(dict, key, default?)` | value by key or `default` (`nil`) |
| `delete(dict, key)` | remove key, returns `true`/`false` |
| `read_file(path)` / `write_file(path, content)` | read/write UTF-8 text files |
| `append_file(path, content)` | append to a text file |
| `file_exists(path)` / `remove_file(path)` / `list_dir(path)` | file checks, removal, directory listing |
| `json.stringify(value)` | compact JSON string (also `json_stringify(value)`) |
| `json.parse(str)` | parse JSON into Woblang values (also `json_parse(str)`) |
| `map(list, fn)` | new list with `fn` applied to each item |
| `filter(list, fn)` | new list with items for which `fn` is truthy |
| `reduce(list, fn, init)` | accumulate items with `fn(acc, item)` |
| `pin_mode(pin, mode)` | ESP32-sim: set pin mode (`"input"`/`"output"`) |
| `digital_write(pin, value)` / `digital_read(pin)` | ESP32-sim digital I/O |
| `analog_write(pin, value)` / `analog_read(pin)` | ESP32-sim analog I/O |
| `millis()` | milliseconds since program start |
| `ai_chat(prompt_or_messages, options?)` | LLM request (OpenAI-like/Ollama response); configurable endpoint/model/key/timeout |
`split`, `join`, `replace`, `contains`, `map`, `filter` and `reduce` work naturally
with `|>` because the piped value is passed as the first argument:

```wbl
say "a,b,c" |> split(",")
say [1, 2, 3] |> map(double)
say [1, 2, 3] |> reduce(add, 0)
```

## Errors

Errors include a line and column:

```text
examples/bad.wbl: [line 3, col 9] Undefined variable 'x'
```

Lexer errors are raised for `#`, `//`, unexpected characters and unterminated
strings. Parser errors use messages such as `Expected ')' after arguments`.
Runtime errors include division by zero, type errors, index out of range and
calls to unimplemented `use` stubs.

Use `expr?` to convert a runtime error into `nil` when a soft fallback is desired,
or `try { ... } catch [e] { ... }` to handle runtime errors explicitly.

## CLI

```bash
wo <file.wbl> [args...]          # or woblang <file.wbl> [args...]
wo run <file.wbl> [args...]
wo check <file.wbl>              # --check
wo ast <file.wbl>                # --ast
wo tokens <file.wbl>             # --tokens
wo version                       # --version
wo help                          # --help
```

Arguments after the script filename are exposed to the script via `args()`.
Running `wo` without arguments starts the REPL. It supports multi-line
blocks and prints the value of a single expression statement. CLI output is
colored: errors are red/bold, usage hints are yellow, success messages are green,
and `--tokens` colors keywords, strings, numbers, builtins and comments.

## Not in v1.0

- Real ESP32 hardware flashing/runtime binding (the current `esp32` module is a local simulator)
- `use http` remains a stub
- bytecode VM flags (`--vm`, `--disasm`), static typing, LSP/formatter
