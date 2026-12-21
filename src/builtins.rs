//! Built-in functions available in the global scope.

use crate::env::{Env, EnvRef};
use crate::error::LangzError;
use crate::span::Span;
use crate::value::{Builtin, Value};
use std::io::Write;

pub const BUILTINS: &[(&str, Builtin)] = &[("slay", Builtin::Slay), ("len", Builtin::Len)];

pub fn install(globals: &EnvRef) {
    for (name, b) in BUILTINS {
        Env::define(globals, name, Value::Builtin(*b), false);
    }
}

pub fn call(
    builtin: Builtin,
    args: &[Value],
    out: &mut dyn Write,
    span: Span,
) -> Result<Value, LangzError> {
    match builtin {
        Builtin::Slay => {
            let line: Vec<String> = args.iter().map(|v| v.to_string()).collect();
            writeln!(out, "{}", line.join(" "))
                .map_err(|e| LangzError::runtime(format!("couldn't write output: {e}"), span))?;
            Ok(Value::Ghost)
        }
        Builtin::Len => {
            expect_arity("len", 1, args.len(), span)?;
            match &args[0] {
                Value::Str(s) => Ok(Value::Number(s.chars().count() as f64)),
                other => Err(LangzError::runtime(
                    format!("`len` wants a string, got {}", other.type_name()),
                    span,
                )),
            }
        }
    }
}

pub fn expect_arity(name: &str, want: usize, got: usize, span: Span) -> Result<(), LangzError> {
    if want == got {
        Ok(())
    } else {
        Err(LangzError::runtime(
            format!(
                "`{name}` expects {want} arg{} but got {got}",
                if want == 1 { "" } else { "s" }
            ),
            span,
        ))
    }
}
