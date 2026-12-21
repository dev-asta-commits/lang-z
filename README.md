# langz 💅

A small, interpreted, Gen-Z-flavored programming language written in Rust.
Keywords are slang; the semantics are conventional so it stays easy to learn.
No runtime dependencies.

## Install & build

Requires a recent stable Rust toolchain.

```sh
git clone <this repo> lang-z && cd lang-z
cargo build --release
# binary at target/release/langz
```

## Run

```sh
cargo run -- run examples/fib.lz     # run a program
cargo run -- check examples/fib.lz   # parse only
cargo run -- lex examples/fib.lz     # dump tokens (debugging)
cargo run -- repl                    # interactive prompt, :quit to exit
cargo run -- --help
```

Tests and lint:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Language tour

| Slang     | Means            |
|-----------|------------------|
| `lowkey`  | mutable variable |
| `highkey` | constant         |
| `vibe`    | function         |
| `bet`     | return           |
| `sus`/`nah` | if / else      |
| `spam`    | while            |
| `yeet`    | break            |
| `no cap` / `cap` | true / false |
| `ghost`   | nil              |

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

`yap(...)` prints its arguments separated by spaces. `len(s)` returns the length of a string.
`ask(prompt?)` reads a line of user input (`ghost` at end of input); `num(x)` turns text into a number.

```langz
lowkey age = num(ask("how old? "))
yap("in 10 years you'll be", age + 10)
```

Full grammar: [docs/grammar.md](docs/grammar.md). Design choices: [docs/decisions.md](docs/decisions.md).
Editor integration: [LSP.md](LSP.md).

## Errors

Errors show the location and the offending source line:

```
bruh 💀 undefined variable `nope`
 --> hello.lz:2:6
  |
2 | yap(nope)
  |      ^^^^
```

Lex and parse errors start with `oof 💀`; runtime errors start with `bruh 💀`.

## Editor setup (LSP)

`langz-lsp` is a standalone language server for `.lz` files: it speaks LSP over
stdio and shows live **lex/parse** diagnostics (no execution). `cargo build
--release` produces it at `target/release/langz-lsp`; it is a separate binary
so the interpreter keeps zero runtime dependencies (see [LSP.md](LSP.md) §4).

Point any LSP client at the binary for language id `langz` with `.lz` files.
For example, in Neovim's `init.lua`:

```lua
vim.filetype.add({ extension = { lz = "langz" } })
vim.lsp.start({
  cmd = { "/path/to/lang-z/target/release/langz-lsp" },
  root_dir = vim.fn.getcwd(),
})
```

Server capability summary: full document sync, UTF-16 positions, one
diagnostic per document (the parser stops at the first error).
