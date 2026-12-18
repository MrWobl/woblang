# Woblang Syntax (v0.3)

This document describes the syntax implemented by the Rust interpreter in this repository.

> v0.2 was a full replacement for v0.1. v0.3 keeps the v0.2 syntax and adds soft errors.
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

## `use` (stubs)

```wbl
use http
use json >> parse
```

`use module` defines a module binding. `use module >> name` defines a function
binding. These are **stubs**: the bindings exist, but calling them fails with a
message such as `'json.parse' is a stub (not implemented in v0.2)`. There is no
real standard library yet.

## Built-in functions

| Function | Description |
|----------|-------------|
| `say(value)` | print a value and a newline (also available as a pipeline stage) |
| `read(prompt?)` | read a line from stdin |
| `clock()` | current Unix time in seconds |
| `len(x)` | length of a string, list or dict |
| `range(n)` | list `[0, 1, ..., n-1]` |
| `sort(list)` | new sorted copy of a list |
| `trim(str)` | new string with leading/trailing whitespace removed |
| `upper(str)` / `lower(str)` | case-converted copy of a string |

## Errors

Errors include a line and column:

```text
examples/bad.wbl: [line 3, col 9] Undefined variable 'x'
```

Lexer errors are raised for `#`, `//`, unexpected characters and unterminated
strings. Parser errors use messages such as `Expected ')' after arguments`.
Runtime errors include division by zero, type errors, index out of range and
calls to unimplemented `use` stubs.

Use `expr?` to convert a runtime error into `nil` when a soft fallback is desired.

## CLI

```bash
woblang <file.wbl>       # run a file
woblang --check <file>   # parse only
woblang --ast <file>     # print the AST
woblang --tokens <file>  # print tokens
woblang --version
woblang --help
```

Running `woblang` without arguments starts the REPL. It supports multi-line
blocks and prints the value of a single expression statement.

## Not in v0.3

- ESP32/hardware natives — planned for v0.4
- AI/LLM natives — planned for v0.5
- real modules, standard library, `try`/`catch` — planned for v1.0
- bytecode VM flags (`--vm`, `--disasm`), static typing
