# Woblang Syntax (v0.1)

This document describes the currently implemented syntax in the Rust implementation.

## Values

- Numbers: `10`, `3.14`
- Strings: `"hello"`, `"привет"`
- Booleans: `true`, `false`
- Nil: `nil`
- Lists: `[1, 2, 3]`

## Comments

```wbl
# This is a comment
// This is also a comment
x = 1 // inline comment
```

## Variables

```wbl
x = 10
name = "Woblang"
x = x + 1
```

## Expressions

- Arithmetic: `+ - * / %`
- Comparison: `== != < <= > >=`
- Logic: `and or !`
- Grouping: `( ... )`
- String concatenation with `+` (when one side is a string)
- List/string indexing: `items[0]`, `name[1]`, `items[-1]`

## Print

```wbl
print "Hello"
print 2 + 3 * 4
```

## Conditions

```wbl
if x > 5 {
    print "big"
} else {
    print "small"
}
```

`else if` is also supported:

```wbl
if x == 1 {
    print 1
} else if x == 2 {
    print 2
} else {
    print "other"
}
```

## While loop

```wbl
i = 0
while i < 10 {
    print i
    i = i + 1
}
```

### `break` and `continue`

```wbl
i = 0
while i < 10 {
    i = i + 1
    if i == 3 { continue }
    if i == 6 { break }
    print i
}
```

## For loop

```wbl
for n in [1, 2, 3] {
    print n
}

for ch in "hi" {
    print ch
}
```

## Functions

```wbl
def add(a, b) {
    return a + b
}

print add(2, 3)
```

Functions can be recursive:

```wbl
def fib(n) {
    if n < 2 { return n }
    return fib(n - 1) + fib(n - 2)
}
```

## Lists

```wbl
nums = [1, 2, 3]
push(nums, 4)
print nums[0]
nums[1] = 99
print len(nums)
```

## Input

```wbl
name = input "Как тебя зовут? "
print "Привет, " + name
```

## Built-in functions

- `clock()` — current Unix time (seconds)
- `len(x)` — string/list length
- `str(value)` — convert to string
- `num(value)` — convert to number
- `push(list, value)` — append to list
- `range(n)` — `[0, 1, ..., n-1]`

## Notes / limitations (v0.1)

- No dict/map/object literals yet
- No imports/modules yet
- No static type system yet
- REPL prints expression values automatically
- Bytecode VM (`--vm`, `--disasm`) is experimental and currently supports a subset (no user-defined functions/calls/lists/for/input yet)
