# langz grammar (MVP)

EBNF for the MVP subset. Matches `src/parser.rs`.

```ebnf
program     = { terminator | statement } ;
terminator  = NEWLINE | ";" ;

statement   = "lowkey" IDENT [ "=" expr ] end
            | "highkey" IDENT "=" expr end
            | "vibe" IDENT "(" [ IDENT { "," IDENT } ] ")" block
            | "bet" [ expr ] end
            | "yeet" end
            | "sus" expr block [ "nah" ( block | "sus" ... ) ]   (* else-if chains *)
            | "spam" expr block
            | block
            | expr end ;

end         = NEWLINE | ";" | <before "}"> | <EOF> ;   (* simple statements only *)
block       = "{" { terminator | statement } "}" ;

expr        = assignment ;
assignment  = binary [ "=" assignment ]          (* lhs must be IDENT *) ;
binary      = unary { binop unary }              (* precedence climbing, see below *) ;
unary       = ( "-" | "!" ) unary | call ;
call        = primary { "(" [ args ] ")" } ;
args        = expr { "," expr } ;                 (* newlines allowed inside parens *)
primary     = NUMBER | STRING | "no cap" | "cap" | "ghost" | IDENT
            | "(" expr ")" ;
```

## Precedence (low → high)

| Level | Operators            | Associativity |
|-------|----------------------|---------------|
| 1     | `=`                  | right         |
| 2     | `\|\|`               | left          |
| 3     | `&&`                 | left          |
| 4     | `==` `!=`            | left          |
| 5     | `<` `<=` `>` `>=`    | left          |
| 6     | `+` `-`              | left          |
| 7     | `*` `/` `%`          | left          |
| 8     | unary `-` `!`        | prefix        |
| 9     | call `f(...)`, group `(...)` | postfix / primary |

## Lexical rules

- Identifiers: `[A-Za-z_][A-Za-z0-9_]*`, ASCII only.
- Numbers: `42`, `3.14` (a fraction needs a digit after the dot). All numbers are `f64`.
- Strings: `"..."` with escapes `\n \t \" \\`. Strings may span lines.
- Comments: `//` to end of line.
- Newlines are tokens (statement terminators); consecutive newlines collapse.
- `no cap` is one token (two words, one or more spaces/tabs between). `no` alone is an identifier.

## Keyword table

| Slang      | Meaning            | Conventional   |
|------------|--------------------|----------------|
| `lowkey`   | mutable variable   | `let mut`      |
| `highkey`  | immutable variable | `let`          |
| `vibe`     | function           | `fn`           |
| `bet`      | return             | `return`       |
| `sus`      | if                 | `if`           |
| `nah`      | else               | `else`         |
| `spam`     | while loop         | `while`        |
| `yeet`     | break              | `break`        |
| `no cap`   | true               | `true`         |
| `cap`      | false              | `false`        |
| `ghost`    | nil                | `nil`          |

Builtins (identifiers, not keywords):
- `yap(...)` prints its args space-separated, then a newline.
- `len(s)` counts characters in a string.
- `ask()` / `ask(prompt)` prints the optional prompt (no newline), reads one line from stdin, returns it as a string without the newline; `ghost` at end of input.
- `num(x)` converts a string (trimmed) to a finite number; a number passes through; anything else is a runtime error.

## Static constraints (parse time)

- `bet` only inside a `vibe` body.
- `yeet` only inside a `spam` body (a `vibe` body resets this).
- Assignment target must be an identifier.
