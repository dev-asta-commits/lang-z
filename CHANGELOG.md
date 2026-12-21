# Changelog

## 0.1.0 — MVP

- CLI: `langz run <file>`, `langz check <file>`, `langz lex <file>`, `langz repl`, `--help`, `--version`.
- Lexer with line/column spans, comments, string escapes, `no cap` multi-word keyword.
- Recursive-descent parser with Pratt-style precedence; located "expected X but found Y" errors.
- Tree-walking interpreter: variables (`lowkey`/`highkey`), numbers, strings, booleans, `ghost`,
  arithmetic, comparisons, short-circuit logic, `sus`/`nah`, `spam`/`yeet`, `vibe`/`bet`
  with recursion and closures, call-depth limit.
- Builtins: `slay` (print), `len` (string length).
- Slangy diagnostics with file:line:col, source line and caret.
- Zero runtime dependencies.
- Examples: `hello`, `fib`, `fizzbuzz` with `.expected` outputs; end-to-end tests.
- Docs: `docs/grammar.md`, `docs/decisions.md`.
