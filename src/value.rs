//! Runtime values.

use crate::ast::FuncDef;
use crate::env::EnvRef;
use std::fmt;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value {
    Number(f64),
    Str(Rc<str>),
    Bool(bool),
    Ghost,
    Func(Rc<Closure>),
    Builtin(Builtin),
}

/// A user function plus the environment it closed over.
pub struct Closure {
    pub def: Rc<FuncDef>,
    pub env: EnvRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    /// `yap(...)` — print args separated by spaces, followed by a newline.
    Yap,
    /// `len(s)` — number of characters in a string.
    Len,
    /// `ask(prompt?)` — read one line from input (string, or `ghost` at end of input).
    Ask,
    /// `num(x)` — convert a string (or number) to a number, or runtime error.
    Num,
}

impl Value {
    /// Truthiness: `cap` and `ghost` are falsy; everything else is truthy (including 0 and "").
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Bool(false) | Value::Ghost)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::Str(_) => "string",
            Value::Bool(_) => "bool",
            Value::Ghost => "ghost",
            Value::Func(_) | Value::Builtin(_) => "vibe",
        }
    }

    /// Equality never errors: values of different types are simply not equal.
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Ghost, Value::Ghost) => true,
            (Value::Func(a), Value::Func(b)) => Rc::ptr_eq(a, b),
            (Value::Builtin(a), Value::Builtin(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{n}"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Bool(true) => write!(f, "no cap"),
            Value::Bool(false) => write!(f, "cap"),
            Value::Ghost => write!(f, "ghost"),
            Value::Func(c) => write!(f, "<vibe {}>", c.def.name),
            Value::Builtin(b) => write!(f, "<builtin {b:?}>"),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Str(s) => write!(f, "{s:?}"),
            other => write!(f, "{other}"),
        }
    }
}
