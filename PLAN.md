# PLAN.md — `lang-z` (working name: **langz**) MVP

A small, interpreted, Gen‑Z‑flavored programming language implemented in Rust.
Keywords are slang; semantics are conventional so the MVP stays achievable.

> Status: MVP complete (M0–M7 shipped as v0.1.0). Post-MVP work is tracked in CHANGELOG.md
> under **Unreleased**.

---

## 1. Goals & Non-Goals

### Goals (MVP)
- [x] Run `.lz` source files from a CLI: `langz run hello.lz`
- [x] Simple REPL: `langz repl`
- [x] Core language: variables, numbers, strings, booleans, arithmetic, comparisons, `if`/`else`, `while`, functions with recursion, `print`
- [x] Helpful, slangy error messages with file/line/column and a source snippet
- [x] Test suite covering lexer, parser, interpreter, and end-to-end example programs
- [x] Documented grammar and keyword table in `docs/`

### Non-Goals (explicitly out of MVP)
- Static type checker / type inference (dynamic typing only)
- Bytecode VM, JIT, or LLVM backend
- Standard library beyond a handful of builtins
- Modules / package manager / imports
- Concurrency (`stan` etc. are future work)
- Editor plugins, LSP, formatter

---

## 2. Language Sketch (tentative — finalize in M1)

| Slang keyword | Meaning            | Conventional equivalent |
|---------------|--------------------|-------------------------|
| `lowkey`      | mutable variable   | `let mut`               |
| `highkey`     | immutable constant | `let`/`const`           |
| `vibe`        | function def       | `fn`                    |
| `bet`         | return             | `return`                |
| `sus`         | if                 | `if`                    |
| `nah`         | else               | `else`                  |
| `spam`        | while loop         | `while`                 |
| `yeet`        | break out of loop  | `break`                 |
| `yap`        | print              | `println!`              |
| `no cap`      | true               | `true`                  |
| `cap`         | false              | `false`                 |
| `ghost`       | nil / null         | `nil`                   |

Example program (target for M4 end-to-end):

```langz
vibe fib(n) {
    sus n < 2 {
        bet n
    }
    bet fib(n - 1) + fib(n - 2)
}

highkey limit = 10
lowkey i = 0
spam i < limit {
    yap(fib(i))
    i = i + 1
}
```

Open design questions (decide in M1, record in `docs/decisions.md`):
- [x] Statement terminators: newline-based vs. required `;`? (leaning: optional `;`, newline ends statement)
- [x] Block delimiters: braces `{}` (leaning yes) vs. indentation
- [x] String interpolation in MVP? (leaning: no; add post-MVP)
- [x] Integer vs. float: single `f64` number type for MVP? (leaning: yes)
- [x] Equality/truthiness rules: only `no cap` / `cap` truthy, or `ghost` falsy too? (leaning: `cap` and `ghost` falsy, everything else truthy)

---

## 3. Architecture

```
src/
  main.rs          CLI entry (clap): run / repl / check
  lib.rs           public crate API
  span.rs          Span { start, end, line, col }
  token.rs         Token, TokenKind, keyword table
  lexer.rs         source &str -> Vec<Token>
  ast.rs           Expr, Stmt, Program node types
  parser.rs        recursive descent + Pratt for expressions
  value.rs         Value enum (Number, Str, Bool, Ghost, Func, Builtin)
  env.rs           lexical environments (scope chain)
  interpreter.rs   tree-walking evaluator
  builtins.rs      yap, len (optional), etc.
  error.rs         langzError + pretty reporting (miette or ariadne)
tests/
  end_to_end.rs    runs examples/*.lz, compares stdout
examples/
  hello.lz
  fib.lz
  fizzbuzz.lz
docs/
  grammar.md
  decisions.md
```

Key crates (keep minimal):
- [ ] ~~`clap`~~ — not used: hand-written CLI match (zero-dep, see docs/decisions.md)
- [ ] ~~`thiserror`~~ — not used: manual `Display`/`Error` impl in `error.rs`
- [ ] ~~`miette` / `ariadne`~~ — not used: custom renderer in `error.rs` (see docs/decisions.md)
- [ ] ~~`insta`~~ — not used (optional; plain assertions instead)

Pipeline: `source → Lexer → Tokens → Parser → AST → Interpreter → Output`

---

## 4. Milestones & Checklists

### M0 — Project Bootstrap
- [x] `cargo new lang-z --bin` (or `cargo init` in repo root) with lib + bin layout
- [x] Set edition 2021 (or 2024 if toolchain supports it)
- [x] Add `rustfmt.toml` and `clippy` config; run `cargo fmt --check` and `cargo clippy -D warnings` in CI-ish script
- [x] Add `.gitignore` (`target/`)
- [x] Add `README.md` with one-paragraph pitch and "how to run"
- [x] `cargo test` passes on empty scaffold
- [x] Create `examples/`, `docs/`, `tests/` directories

**Done when:** `cargo run -- --help` prints usage.

### M1 — Language Spec Lock-in
- [x] Write `docs/grammar.md` (EBNF for MVP subset)
- [x] Write `docs/decisions.md` resolving every open question in §2
- [x] Finalize keyword table (ensure no collisions, ASCII-only identifiers)
- [x] Define operator precedence table (see below)
- [x] Define runtime error categories (type error, undefined variable, wrong arity, division by zero)

Operator precedence (low → high, draft):
1. `=` (assignment, right-assoc)
2. `||`
3. `&&`
4. `==` `!=`
5. `<` `<=` `>` `>=`
6. `+` `-`
7. `*` `/` `%`
8. unary `-` `!`
9. call `()`, grouping `()`

**Done when:** grammar + decisions doc reviewed and no "TBD" remains for MVP syntax.

### M2 — Lexer
- [x] `Span` type with line/column tracking
- [x] `TokenKind` enum: identifiers, number literals (`42`, `3.14`), string literals (`"..."` with `\n`, `\"`, `\\` escapes), operators, punctuation, keywords, EOF
- [x] Keyword lookup table (single source of truth in `token.rs`)
- [x] Skip whitespace and `//` line comments
- [x] Emit `LexError` with span on unknown char or unterminated string
- [x] Unit tests: each token kind, keyword vs. identifier, escape sequences, error cases

**Done when:** lexer tests pass and `langz lex file.lz` (debug flag, optional) dumps tokens.

### M3 — AST & Parser
- [x] Define `Expr` enum: `Literal`, `Ident`, `Unary`, `Binary`, `Assign`, `Call`, `Grouping`
- [x] Define `Stmt` enum: `Let { mutable, name, init }`, `Expr`, `Block`, `If`, `While`, `Break`, `FuncDecl`, `Return`
- [x] Recursive-descent statement parser
- [x] Pratt parser for expressions honoring precedence table from M1
- [x] Parse errors with span + "expected X, found Y" message
- [ ] Error recovery: synchronize on statement boundaries so multiple errors can be reported (stretch within M3) — NOT DONE, parser stops at first error
- [x] Unit tests: precedence (`1 + 2 * 3`), associativity, nested calls, `sus`/`nah` chains, missing braces error

**Done when:** all examples in `examples/` parse; malformed input yields a located error.

### M4 — Tree-Walking Interpreter
- [x] `Value` enum: `Number(f64)`, `Str(String)`, `Bool(bool)`, `Ghost`, `Func(Rc<Closure>)`, `Builtin`
- [x] `Env` with scope chain (`Rc<RefCell<...>>` or arena); lexical scoping
- [x] Evaluate literals, arithmetic, comparisons, logical ops (short-circuit)
- [x] `highkey` bindings reject reassignment at runtime (or ideally at parse time) with a clear error
- [x] `sus`/`nah`, `spam` (while), `yeet` (break)
- [x] Function declaration, call, arity check, `bet` return via control-flow signal (not panic)
- [x] Recursion works (`fib` example)
- [x] Runtime errors carry span: undefined var, type mismatch, division by zero, wrong arity
- [x] Unit tests per construct

**Done when:** `examples/fib.lz` prints the correct first 10 Fibonacci numbers.

### M5 — CLI, Builtins & Diagnostics
- [x] `langz run <file.lz>` executes file; exit code 0 on success, 1 on error
- [x] `langz repl` with line-by-line eval; keeps environment across lines; `:quit` command
- [x] `langz check <file.lz>` parses + reports errors without running
- [x] Builtin `yap(...)` prints values (space-separated for multiple args)
- [x] Builtin `len(x)` for strings (optional but cheap)
- [x] Pretty error output: header line, `file:line:col`, source line, caret underline, slangy message
- [x] Choose and integrate `miette` or `ariadne` for diagnostics — decided: neither (custom renderer, see docs/decisions.md)

Error message tone (example): `oof 💀 expected "}" but found end of file` — keep messages clear first, slang second.

**Done when:** a deliberately broken file shows a located, readable error in terminal.

### M6 — Tests, Examples & Docs
- [x] `examples/hello.lz`, `examples/fib.lz`, `examples/fizzbuzz.lz`
- [x] `tests/end_to_end.rs` runs each example and compares stdout to `examples/*.expected`
- [x] Negative tests: each error category produces expected message
- [x] Coverage pass: every `Expr`/`Stmt` variant exercised by at least one test
- [x] `docs/grammar.md` matches the real parser (spot-check against code)
- [x] README: install, run, language tour (keyword table + 1 example)

**Done when:** `cargo test` is green and README quick-start works from a clean clone.

### M7 — MVP Release Prep
- [x] `cargo clippy -- -D warnings` clean
- [x] `cargo fmt --check` clean
- [x] Version `0.1.0` in `Cargo.toml`
- [x] CHANGELOG.md with MVP feature list
- [x] Tag `v0.1.0` (local tag; push when remote exists)
- [ ] Demo recording or GIF in README (optional) — skipped

**Done when:** MVP checklist in §5 is fully checked.

---

## 5. MVP Acceptance Checklist

- [x] Runs `hello.lz`, `fib.lz`, `fizzbuzz.lz` with correct output
- [x] Variables (`lowkey`, `highkey`), numbers, strings, booleans, `ghost`
- [x] Arithmetic, comparison, logical operators with correct precedence
- [x] `sus` / `nah`, `spam`, `yeet`
- [x] Functions (`vibe`), recursion, `bet` return
- [x] `yap` prints output
- [x] Located, readable errors for lex, parse, and runtime failures
- [x] REPL works with persistent environment
- [x] `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check` all pass
- [x] README + grammar doc exist and match implementation

---

## 6. Risks & Mitigations

- **Slang keywords collide with identifiers or are hard to read** → keep a single keyword table; lint for collisions in tests.
- **Scope creep (types, modules, concurrency)** → enforce Non-Goals; anything new goes to §7 backlog.
- **Closure/environment borrowing pain in Rust** → use `Rc<RefCell<Env>>` for MVP; optimize later only if needed.
- **Recursion depth overflow in tree-walker** → add a call-depth limit with a clean runtime error (e.g., "stack too thicc").
- **Slang becoming unreadable to newcomers** → every keyword documented in `docs/grammar.md` with its conventional equivalent.

---

## 7. Post-MVP Backlog (not in scope now)

- [ ] String interpolation
- [ ] Arrays / maps
- [ ] Static type checking (optional types)
- [ ] Modules and `yeet`-based imports (repurpose once `break` is renamed)
- [ ] Concurrency keyword (`stan` for spawn)
- [ ] Bytecode VM for speed
- [ ] LSP / VS Code syntax highlighting
- [ ] Standard library (string, math, io)

---

## 8. Working Agreements

- Each milestone ends with a green `cargo test` and a commit.
- Update checkboxes in this file as work lands.
- Record every syntax decision in `docs/decisions.md` — no silent changes to keywords.
- No application code before M0 is started.
