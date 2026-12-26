# Goblin — the standard

> **Draft.** `analysis/` is not annotated yet, so this is read out of the
> implemented grammar and ADR 0002 rather than out of the owner's markup. It
> records the decisions actually made while building the front end. The method
> in `standards/readme.md` still governs: when `analysis/` is annotated, this
> document is rewritten from it.

Goblin is the Anomalous shell, `.goblin`. Its surface is
[`exec-anomalous` ADR 0010](https://github.com/exec-software/exec-anomalous)'s,
adopted by `execute/docs/adr/0002`. The grammar actually accepted today is
`exec-nil-framework/goblin/docs/grammar.ebnf`.

## 1. Names

ASCII `snake_case`, matching `[a-z_][a-z0-9_]*`. Qualified names join with `.`:
`fs.list`, `records.sort`.

**A capital letter in a name is an error, not a style finding.** The lexer
refuses it and says why. A rule enforced by convention is a rule that holds
until somebody is in a hurry.

Unicode is permitted in string data and **never in an identifier**.

## 2. Arguments are named

```goblin
fs.list(at: root, include_hidden: false)
```

One exception, and it is the whole of it: **a call may take one positional
argument, and only when it is the only argument.** A validating constructor's
name already says what its single value means — `path("./src")`, not
`path(of: "./src")`. With two arguments a reader cannot tell them apart by
position, so every argument is named again.

A duplicate label is an error. Last-one-wins is how a careless edit silently
changes a call.

## 3. A string is inert

No `$name`, no `${expression}`, no backtick, no command substitution. A string
is never split on whitespace, expanded as a glob, read as an option, or parsed
a second time.

Composition is an ordinary typed call — `text.format(template: ..., values: ...)` —
because a formatter consumes data and cannot emit syntax. Code generation
builds AST nodes through a checked API; it does not concatenate source.

Escapes are exactly `\\`, `\"`, `\n`, `\r`, `\t`, `\u{hex}`, and `\0` only
inside a `b"..."` byte literal. **An unknown escape is an error, not a
pass-through**, because pass-through is how `\e` and `\x` become a dialect
nobody wrote down.

## 4. Authority is always spelled

Every system operation names the sigil bindings presented to it:

```goblin
invoke fs.list(at: path("./src")) with [workspace_read]?
```

**The `with` clause is never optional**, including when it is empty. "This
presents no authority" and "somebody forgot the clause" must not look the same
in source.

Observations use `invoke`. State changes separate `preview` from `commit`, and
a commit binds to the preview's digest. `requires` declares which bindings a
program expects and which rites it may present them to; it cannot request,
acquire, broaden or embed one.

## 5. No implicit anything

No truthiness — conditions take `bool` and nothing else. No automatic
conversion between text, paths, bytes, numbers, booleans, secrets and object
references. No word splitting, no globbing, no option parsing. No general
`eval` and no implicit executable fallback.

Fallible work returns a typed result and propagates with `?`.

## 6. Layout

`//` begins a line comment. A newline terminates a statement, except directly
before or after an infix operator still awaiting an operand — so a pipeline
written down the page continues across its breaks. Inside `()`, `[]` and `{}` a
newline is layout. `;` terminates explicitly. Trailing commas are accepted in
argument lists, lists and records.

Braces are K&R.

## 7. Diagnostics

Prose, in Matrix's register, not a C compiler's. A complaint teaches the rule
it is enforcing: *"identifiers are snake_case; "Path" has a capital in it"*.

**An unprintable byte is described, never echoed** — `byte 7`, not the byte. A
bidirectional override printed into an error message reorders the error
message, and a shell is exactly where that would be aimed.

## 8. The copyright

Every source file carries it, from
`standards/profiles/copyright.nildata`:

```
Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
```
