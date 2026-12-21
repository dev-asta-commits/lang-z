# Decisions

Resolves every open question in PLAN.md §2 and records other choices. Syntax changes must be logged here.

## Syntax (PLAN.md §2 open questions)

- **Statement terminators:** newline ends a statement; `;` is optional and also allowed. Newlines inside `( )` argument lists are ignored. Binary operators do not continue across lines (`a` newline `+ b` is two statements).
- **Blocks:** braces `{}` only. No indentation sensitivity.
- **String interpolation:** not in MVP (post-MVP backlog).
- **Numbers:** single `f64` type for MVP. Integers are not separate.
- **Truthiness:** `cap` and `ghost` are falsy; everything else is truthy, including `0` and `""`. Rationale: keeps the rule simple; avoids the classic "0 is false" surprise in code that counts things.

## Keywords

- `yap` is a **builtin function**, not a keyword (PLAN.md §2 lists it as a keyword). Reason: the example program calls `yap(fib(i))`, which works as a plain call; a builtin keeps the keyword table small and lets it be used as a first-class value.
- `no cap` is a two-word token. A lone `no` stays an identifier, and `no capacity` is identifier `no` followed by `capacity`.
- Keyword table lives in `src/token.rs` (`KEYWORDS`). A unit test asserts uniqueness.

## Input

- `ask` and `num` are builtins, not new keywords. `ask` reads from stdin one line at a time (no lock is held between calls, so the REPL can read too).
- `Interpreter::with_input` takes an injectable line source; tests use it so they never touch real stdin.
- `num` is strict: trims whitespace, rejects `inf`/`NaN` and anything that isn't a number.

## Semantics

- Equality never errors. Values of different types are simply unequal (`1 == "1"` is `cap`).
- `+` works on two numbers or two strings. Other arithmetic requires numbers. `<` family works on two numbers or two strings.
- `&&` and `||` short-circuit and always return a bool.
- Division or modulo by zero is a runtime error.
- `lowkey x` with no initializer is `ghost`.
- Redefining a name in the same scope overwrites it (convenient in the REPL).
- Assigning to an undeclared name is an error. Use `lowkey` first.
- Reassigning a `highkey` is a **runtime** error (not parse time), because mutability is resolved against the scope chain at run time.
- Printing: `no cap` for true, `cap` for false, `ghost` for nil, numbers via Rust `f64` Display (`6`, `3.5`).
- Call depth limit: 2000 (`MAX_CALL_DEPTH`). Exceeding it gives "stack too thicc". Interpreter runs on a 256 MB thread stack so the limit is reached before the native stack overflows. Library callers on small-stack threads should run the interpreter on a thread with a large stack (see `tests/interpreter.rs`).

## Runtime error categories

1. Undefined variable (`undefined variable \`x\``) with span.
2. Type error (`can't add a number and a string`, `can't compare …`, `can't negate …`).
3. Wrong arity (`` `f` expects 2 args but got 1 ``).
4. Division by zero (`can't divide by zero, bestie`).
5. Immutable reassignment (`can't reassign highkey \`x\``).
6. Call non-function (`can't call a number, only vibes can be called`).
7. Stack depth (`stack too thicc`).

## Diagnostics

- No external crate. `miette` / `ariadne` were not added: the renderer is ~30 lines and the plan asks to keep dependencies minimal. Revisit if richer output (multi-span labels) is needed.
- Header is `oof 💀 …` for lex/parse errors and `bruh 💀 …` for runtime errors, followed by `file:line:col`, the source line, and a caret underline.

## Dependencies (plan §3 "keep minimal")

- **Zero runtime dependencies.** `clap` was replaced with a small hand-written argument match in `src/main.rs`. `thiserror` was replaced by a manual `Display`/`Error` impl in `src/error.rs`. `insta` was not added; tests use plain assertions.

## Architecture notes

- Environments are `Rc<RefCell<Env>>` scope chains (plan §6 choice). Closures keep their defining env alive, so a closure stored in the env it captures forms an `Rc` cycle that is leaked. Acceptable for an MVP interpreter run; revisit with a GC or arena if needed.
- Spans use character indices, not byte offsets, so columns stay correct after non-ASCII text.
- `Interpreter<W: Write>` owns its output sink. Tests capture into `Vec<u8>`; the REPL keeps one interpreter for persistent globals.

## Language server (`langz-lsp`)

LSP.md §4/§9 left several choices open; these are the decisions taken for the MVP.

- **Dependencies: hand-rolled, still zero runtime deps.** Rather than adding `lsp-server` + `lsp-types` + `serde_json`, the server owns a minimal JSON parser/serializer (`src/bin/langz_lsp/json.rs`) and the `Content-Length` framing (`connection.rs`). Reason: the project's core value is **zero runtime dependencies** (this file, top), and adding three crates to the package would leak them into the `langz` binary and library too. Cost is a few hundred lines of owned JSON, covered by unit tests. Revisit only if the server grows beyond JSON-RPC-lite.
- **Placement A — self-contained binary.** All LSP code lives under `src/bin/langz-lsp.rs` + `src/bin/langz_lsp/` (`mod.rs`, `json.rs`, `connection.rs`, `documents.rs`, `convert.rs`, `server.rs`). The `langz` library and interpreter are untouched and gain no LSP types. The binary is wired via an explicit `[[bin]] name = "langz-lsp"` in `Cargo.toml`.
- **Full document sync** (`change: 1`), not incremental. Simpler and correct for MVP; incremental sync is in the LSP.md §8 backlog.
- **Static only.** Diagnostics come from `langz::parse` (which runs `langz::lexer::tokenize` first); the interpreter is never run, so no runtime errors surface. One diagnostic per document because the parser stops at the first error.
- **Span → LSP mapping** is centralised in `src/bin/langz_lsp/convert.rs::LineIndex`, which builds a per-line char index and converts character offsets to 0-based line + 0-based **UTF-16** columns. This is the only place columns are computed; unit tests pin non-ASCII (`"héllo 😀"`, emoji = 2 UTF-16 units).
- **Protocol hygiene.** stdout is the protocol channel only; all logging goes to stderr. `exit` returns 0 after `shutdown` and 1 otherwise. Diagnostics carry the document version so a stale publish cannot overwrite a newer one.
- **No interpreter changes.** No edits to `src/lexer.rs`, `src/parser.rs`, `src/interpreter.rs`, `src/error.rs`, etc.
