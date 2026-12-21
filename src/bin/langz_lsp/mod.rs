//! Implementation of the standalone `langz-lsp` language server.
//!
//! Kept entirely inside the binary target (placement **A** in LSP.md §3) so the
//! `langz` library and interpreter keep their **zero runtime dependency** story;
//! this module tree adds no dependency to the core crate.

pub mod connection;
pub mod convert;
pub mod documents;
pub mod json;
pub mod server;

pub use server::run_stdio;
