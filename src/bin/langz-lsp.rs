//! `langz-lsp` — a standalone Language Server for `.lz` files.
//!
//! Speaks LSP over stdio and reuses the interpreter's lexer/parser for live
//! diagnostics without running the program (see LSP.md). stdout is reserved for
//! the protocol; diagnostics go to stderr only.

#[path = "langz_lsp/mod.rs"]
mod lsp;

fn main() {
    // Exit codes are part of the LSP lifecycle (LSP.md §2): 0 after `shutdown`,
    // otherwise 1.
    std::process::exit(lsp::run_stdio());
}
