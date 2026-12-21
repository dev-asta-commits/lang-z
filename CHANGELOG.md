# Changelog

## Unreleased

- New standalone binary `langz-lsp`: a Language Server for `.lz` files over stdio.
  - Full document sync (`didOpen`/`didChange`/`didSave`/`didClose`) with version-gated diagnostics.
  - Live lex/parse diagnostics from the existing pipeline (no execution); centered ranges with correct
    0-based line / UTF-16 columns (`convert::LineIndex`).
  - Hand-written JSON + JSON-RPC framing, so the interpreter keeps **zero runtime dependencies**.
  - `initialize`/`shutdown`/`exit` lifecycle with correct exit codes; stdout reserved for the protocol.
- Renamed the print builtin `slay` → `yap`.
- Builtins `ask(prompt?)` (print an optional prompt, read one line from stdin, `ghost` at end of input)
  and `num(x)` (parse a string or number to a number). The interpreter takes an injectable line
  source so tests never touch real stdin.
- Example: `examples/calculator.lz` (interactive `ask`/`num` demo).
- Docs: README tour, `docs/grammar.md`, and `docs/decisions.md` cover the new builtins.

## 0.1.0 — MVP

- CLI: `langz run <file>`, `langz check <file>`, `langz lex <file>`, `langz repl`, `--help`, `--version`.
- Lexer with line/column spans, comments, string escapes, `no cap` multi-word keyword.
- Recursive-descent parser with Pratt-style precedence; located "expected X but found Y" errors.
- Tree-walking interpreter: variables (`lowkey`/`highkey`), numbers, strings, booleans, `ghost`,
  arithmetic, comparisons, short-circuit logic, `sus`/`nah`, `spam`/`yeet`, `vibe`/`bet`
  with recursion and closures, call-depth limit.
- Builtins: `yap` (print), `len` (string length).
- Slangy diagnostics with file:line:col, source line and caret.
- Zero runtime dependencies.
- Examples: `hello`, `fib`, `fizzbuzz` with `.expected` outputs; end-to-end tests.
- Docs: `docs/grammar.md`, `docs/decisions.md`.
