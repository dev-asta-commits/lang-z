//! Built-in functions available in the global scope.

use crate::env::{Env, EnvRef};
use crate::error::LangzError;
use crate::interpreter::LineInput;
use crate::span::Span;
use crate::value::{Builtin, Value};
use std::io::Write;
use std::rc::Rc;

pub const BUILTINS: &[(&str, Builtin)] = &[
    ("yap", Builtin::Yap),
    ("len", Builtin::Len),
    ("ask", Builtin::Ask),
    ("num", Builtin::Num),
];

pub fn install(globals: &EnvRef) {
    for (name, b) in BUILTINS {
        Env::define(globals, name, Value::Builtin(*b), false);
    }
}

pub fn call(
    builtin: Builtin,
    args: &[Value],
    out: &mut dyn Write,
    input: &mut LineInput,
    span: Span,
) -> Result<Value, LangzError> {
    match builtin {
        Builtin::Yap => {
            let line: Vec<String> = args.iter().map(|v| v.to_string()).collect();
            writeln!(out, "{}", line.join(" "))
                .map_err(|e| LangzError::runtime(format!("couldn't write output: {e}"), span))?;
            Ok(Value::Ghost)
        }
        Builtin::Ask => {
            if args.len() > 1 {
                return Err(LangzError::runtime(
                    format!("`ask` expects 0 or 1 args but got {}", args.len()),
                    span,
                ));
            }
            if let Some(prompt) = args.first() {
                write!(out, "{prompt}")
                    .and_then(|_| out.flush())
                    .map_err(|e| {
                        LangzError::runtime(format!("couldn't write prompt: {e}"), span)
                    })?;
            }
            let line = input()
                .map_err(|e| LangzError::runtime(format!("couldn't read input: {e}"), span))?;
            Ok(match line {
                Some(text) => Value::Str(Rc::from(text.as_str())),
                None => Value::Ghost,
            })
        }
        Builtin::Num => {
            expect_arity("num", 1, args.len(), span)?;
            match &args[0] {
                Value::Number(n) => Ok(Value::Number(*n)),
                Value::Str(s) => match s.trim().parse::<f64>() {
                    Ok(n) if n.is_finite() => Ok(Value::Number(n)),
                    _ => Err(LangzError::runtime(
                        format!("can't turn \"{s}\" into a number"),
                        span,
                    )),
                },
                other => Err(LangzError::runtime(
                    format!("`num` wants a string, got {}", other.type_name()),
                    span,
                )),
            }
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
