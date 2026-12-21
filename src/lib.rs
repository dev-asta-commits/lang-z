//! langz — a small Gen-Z-flavored interpreted language.
//!
//! Pipeline: source -> lexer -> tokens -> parser -> AST -> interpreter -> output.

pub mod ast;
pub mod builtins;
pub mod env;
pub mod error;
pub mod interpreter;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod token;
pub mod value;

pub use error::{ErrorKind, LangzError};
pub use interpreter::Interpreter;
pub use parser::parse;

use std::io::Write;

/// Parses and runs `src`, writing program output to `out`.
pub fn run_source<W: Write>(src: &str, out: W) -> Result<(), LangzError> {
    let program = parse(src)?;
    Interpreter::new(out).run(&program)
}
