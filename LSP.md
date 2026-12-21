# LSP.md — `langz-lsp` (Language Server for langz) MVP

A **standalone** Language Server Protocol binary for `.lz` files, shipped
alongside the `langz` interpreter. It speaks LSP over stdio so any editor can
get live diagnostics, while the core language pipeline stays untouched.

> Status: **implemented (MVP).** The server lives in `src/bin/langz-lsp.rs` +
> `src/bin/langz_lsp/`; the interpreter/CLI is unchanged and treated as a fixed
> dependency. This document is kept as the design record; checkboxes below
> reflect landed work.

---

## 1. Goals & Non-Goals

### Goals (MVP)
- [x] Standalone binary `langz-lsp` (separate `[[bin]]`, own entry point).
- [x] Speak LSP over stdio: `initialize` / `initialized` / `shutdown` / `exit`.
- [x] Open/close/save documents: `textDocument/didOpen`, `didClose`, `didSave`.
- [x] Live diagnostics: `textDocument/publishDiagnostics` from the **lexer + parser**
      only (no execution), re-published on every `didChange`.
- [x] Reuse the existing pipeline verbatim: `langz::lexer::tokenize` and `langz::parse`.
- [x] Correct source mapping: `Span` (1-based line/col, char offsets) → LSP
      `Position`/`Range` (0-based line/UTF-16 character).
- [x] Golden tests for framing/JSON-RPC and diagnostics; one end-to-end stdio test.

### Non-Goals (explicitly out of MVP)
- Running the interpreter or surfacing runtime errors (LSP is static; §2).
- Hover, completion, go-to-definition, references, rename, formatting.
- Semantic tokens / syntax highlighting (editors can use a bundled TextMate grammar instead).
- Multi-error recovery: the lexer/parser stop at the first error, so MVP emits
  **one** diagnostic per document (see §8 backlog).
- Workspaces, multi-root, file watching, configuration handling.
- Incremental document sync (MVP uses **full** sync; see §3).
- DAP / debugging.

---

## 2. Protocol Scope (MVP methods)

| Method | Direction | MVP | Notes |
|--------|-----------|-----|-------|
| `initialize` | ⇐ | ✅ | Advertise capabilities: textDocumentSync (Full), diagnostics. |
| `initialized` | ⇐ | ✅ | No-op beyond bookkeeping. |
| `shutdown` | ⇐ | ✅ | Stop accepting work. |
| `exit` | ⇐ | ✅ | Exit code 0 if after `shutdown`, else 1. |
| `textDocument/didOpen` | ⇐ | ✅ | Store text, validate, publish diagnostics. |
| `textDocument/didChange` | ⇐ | ✅ | Full text replacement; re-validate; republish. |
| `textDocument/didSave` | ⇐ | ✅ | Re-validate (text may be provided inline). |
| `textDocument/didClose` | ⇐ | ✅ | Drop text; publish an empty diagnostic set to clear markers. |
| `textDocument/publishDiagnostics` | ⇒ | ✅ | Reuse `LangzError { kind, message, span }`. |
| `$/cancelRequest` | ⇐ | ➖ | Best-effort no-op in MVP (work is fast/synchronous). |

Server capability payload (MVP):

```json
{
  "capabilities": {
    "textDocumentSync": { "openClose": true, "change": 1, "save": true },
    "positionEncoding": "utf-16"
  },
  "serverInfo": { "name": "langz-lsp", "version": "0.1.0" }
}
```

---

## 3. Architecture

### Crate / file layout (proposed — nothing created yet)
Mirror the existing flat `src/` style; keep `lib.rs` and the interpreter untouched.

```
src/bin/langz-lsp.rs         # standalone binary entry point (main)
src/bin/langz_lsp/mod.rs     # module root
  ├─ json.rs                 # hand-rolled JSON parser/serializer (zero deps)
  ├─ connection.rs           # Content-Length framing over stdio
  ├─ server.rs               # JSON-RPC dispatch, document store, lifecycle
  ├─ documents.rs            # text store keyed by URI, versioning
  └─ convert.rs              # Span -> LSP Range/Position, UTF-16 mapping
```

Two placement options (decide in §4/§9):
- **A. Self-contained binary** — all LSP code lives under `src/bin/langz-lsp.rs`
  (+ a private `src/bin/langz_lsp/` module tree). Keeps `libz`'s public surface
  and "zero runtime deps" story clean; the interpreter crate gains no LSP types.
- **B. Library module** — expose `langz::lsp` behind a non-default feature
  (`lsp`), and make the binary a thin wrapper. Easier to unit-test, but adds an
  optional dependency to the core crate.

**Decision: A** (taken) — it isolates the LSP entirely and honors the project's
"core stays dependency-minimal" value (docs/decisions.md). Unit tests live inside
the binary target; the end-to-end test drives the built binary as a subprocess.

### Data flow
```
didOpen/didChange/didSave
        │  full text
        ▼
   DocumentStore ──► tokenize(src) ──► parse(src)
        │                                   │
        │                          Err(LangzError)? no ─► publishDiagnostics [] 
        │                                   │ yes
        │                                   ▼
        └───────────────────► convert::to_diagnostic(err, src) ─► publishDiagnostics [d]
```

### Reuse of existing diagnostics
`LangzError` already carries everything the LSP needs — no re-parsing of rendered
text and **no change to `error.rs`**:

```rust
pub struct LangzError { pub kind: ErrorKind, pub message: String, pub span: Span }
pub enum ErrorKind { Lex, Parse, Runtime }
```

- `kind` → LSP `DiagnosticSeverity::ERROR` (all of them, MVP).
- `message` → `Diagnostic.message` (the plain `{}` text; **not** `render()`, which
  is terminal-formatted with carets).
- `span` → `Diagnostic.range` (see mapping below).
- `runtime` errors are never produced here (we don't execute), but the mapping is
  ready if a future "eval/lint on save" mode wants them.

### Span → LSP mapping (the fiddly part)
`Span` (src/span.rs) stores **character** indices with **1-based** `line`/`col`:

```rust
pub struct Span { pub start: usize, pub end: usize, pub line: usize, pub col: usize }
```

LSP `Position` is **0-based line** + **0-based UTF-16 code unit** character.
Because `Span` only stores line/col for the **start**, and absolute char offsets
for both ends, the mapping needs a small helper that:

1. Builds a line index for the document: for each line, the char offset at its
   start and its UTF-16 length.
2. Converts a char offset → `(line0, utf16_col0)`:
   - `line0 = span.line - 1` (clamped ≥ 0).
   - `col0 = span.col - 1` for the start; for the end, derive from `span.end`
     via the line index.
3. Named function in `convert.rs`: `fn range(span: &Span, index: &LineIndex) -> lsp::Range`.
4. Unit-test with non-ASCII (`"héllo 😀"`, note the emoji is **two** UTF-16 units)
   to lock in the UTF-16 rule. The lexer already tracks char (not byte) offsets,
   so columns survive non-ASCII — this mapping is the only place bytes/UTF-16
   could sneak in.

Diagnostic shape emitted:

```json
{
  "range": { "start": {"line": 1, "character": 4}, "end": {"line": 1, "character": 8} },
  "severity": 1,
  "source": "langz",
  "message": "undefined variable `nope`"
}
```

---

## 4. Dependencies (decision to confirm)

Core value: **zero runtime dependencies** (docs/decisions.md). A real LSP needs
JSON-RPC framing over stdio. Options:

| Option | Weight | Fit |
|--------|--------|-----|
| **Hand-rolled** JSON-RPC + a minimal LSP subset | 0 direct deps beyond `serde_json` (or a tiny hand JSON) | Purest; more code to own (framing, ids, Content-Length). |
| **`lsp-server` + `lsp-types`** (rust-analyzer) | small, synchronous, no async runtime | Pragmatic middle: framing + typed messages for free. |
| **`tower-lsp`** | pulls `tokio`/async | Rejected for MVP: an async runtime is disproportionate. |

**Recommendation:** `lsp-server` + `lsp-types` + `serde_json`, with the LSP
binary depending on them **only** (the interpreter keeps zero deps). Record the
final choice in `docs/decisions.md` when L0 starts — no silent dependency creep.

If the hand-rolled route is chosen, budget an extra milestone for `Content-Length`
framing and response-id correlation.

---

## 5. Milestones

### L0 — Scaffold & protocol handshake
- [x] Add `[[bin]] name = "langz-lsp"` to `Cargo.toml` (new target; interpreter untouched).
- [x] stdio message loop: `Content-Length` framing, request/notification dispatch.
- [x] `initialize`/`initialized`/`shutdown`/`exit` lifecycle with correct exit codes.
- [x] Log to **stderr only** (stdout is the protocol channel).

**Done when:** a client can connect, get capabilities, and shut down cleanly.

### L1 — Document store
- [x] `DocumentStore` keyed by URI; track text + version.
- [x] `didOpen`/`didChange` (full sync)/`didSave`/`didClose`.
- [x] On `didClose`, publish an empty diagnostic array to clear markers.
- [x] Unit tests for open→change→close lifecycle.

**Done when:** documents are tracked and version-gated correctly.

### L2 — Diagnostics
- [x] `convert::range(span, line_index)` (char offset → 0-based line/UTF-16 col).
- [x] `convert::to_diagnostic(&LangzError)` → LSP `Diagnostic` (`source: "langz"`, severity Error).
- [x] Validate on open + every change: `tokenize` then `parse`; empty array when clean.
- [x] Publish `textDocument/publishDiagnostics` with the document version.
- [x] Unit tests: lex error, parse error, clean file, non-ASCII columns.

**Done when:** a malformed `.lz` file shows a squiggle in the editor at the right place.

### L3 — Correctness hardening
- [x] Char-count vs UTF-16 divergence test (`"é"`, `"😀"`, combining marks).
- [x] Multi-line `Span` (ranges that cross a newline) render sensibly.
- [x] CRLF handling (lexer trims `\r`? verify against `stdin_line` behavior).
- [x] Rapid `didChange` flood: no out-of-order diagnostics (guard on version).

**Done when:** diagnostics stay accurate under real editing.

### L4 — Packaging, tests & docs
- [x] Golden test: feed a scripted JSON-RPC transcript over stdio, assert responses.
- [x] End-to-end test driving the built binary as a subprocess.
- [x] `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- [x] README section: "Editor setup" (how to point a client at `langz-lsp`).
- [x] `docs/decisions.md`: record the dependency choice, full-vs-incremental sync, and placement A vs B.
- [x] CHANGELOG entry under **Unreleased**.

**Done when:** `cargo test` is green and a fresh editor can be wired up from the README.

---

## 6. MVP Acceptance Checklist

- [x] `cargo build --release` produces both `langz` and `langz-lsp`.
- [x] Server completes the LSP lifecycle with a standard client.
- [x] Opening a valid file yields no diagnostics; an invalid one yields a located error.
- [x] Editing re-publishes diagnostics within the same edit round (full sync).
- [x] Non-ASCII source produces correct ranges (UTF-16 verified by test).
- [x] Interpreter crate's dependency set is unchanged (no deps leaked into the core).
- [x] `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check` all pass.
- [x] README + `docs/decisions.md` updated; no silent protocol/sync changes.

---

## 7. Risks & Mitigations

- **Wrong column math (UTF-16 vs chars vs bytes)** → single `LineIndex` helper, tests with emoji/accents; never compute columns anywhere else.
- **Only one diagnostic per file** (no error recovery in the parser) → acceptable for MVP; list multi-error recovery as the top backlog item; do not mutate the parser for the LSP.
- **Dependency creep into the core** → isolate all LSP code + deps in the binary (placement A); keep `docs/decisions.md` as the gate.
- **stdout pollution corrupting the protocol** → all logging to stderr; ban `println!` in server code via review/clippy lints.
- **didChange ordering races** → version-gate diagnostics; drop stale publishes.
- **Scope creep into hover/completion** → Non-Goals §1; anything new goes to §8.

---

## 8. Post-MVP Backlog

- [ ] Error recovery in the lexer/parser → multiple diagnostics per file (benefits CLI too).
- [ ] Incremental document sync (`change: 2`) + `LineIndex` reuse.
- [ ] `textDocument/documentSymbol` — outline from `parse` AST (top-level `vibe`s).
- [ ] `textDocument/hover` — show inferred type / builtin docs.
- [ ] `textDocument/completion` — keywords + builtins + in-scope identifiers.
- [ ] `textDocument/definition` — jump to `vibe` / `lowkey` declarations.
- [ ] `textDocument/documentHighlight` / `references`.
- [ ] Semantic tokens for richer highlighting.
- [ ] On-save lint that runs a static pass (still no execution) for unused `lowkey`s, etc.
- [ ] Bundled TextMate grammar + a minimal VS Code extension wrapper.

---

## 9. Working Agreements

- No changes to the interpreter/CLI (`src/lexer.rs`, `src/parser.rs`, `src/interpreter.rs`, …)
  as part of LSP work; if a shared need appears, add a **new** function and record it in `docs/decisions.md`.
- Each milestone ends with a green `cargo test` and a commit.
- Update checkboxes in this file as work lands (same convention as `PLAN.md`).
- Record every protocol/dependency decision in `docs/decisions.md` — no silent changes.
- All LSP dependencies live behind the standalone binary target, never in the core crate's default build.
