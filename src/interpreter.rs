//! Tree-walking evaluator.

use crate::ast::*;
use crate::builtins;
use crate::env::{AssignError, Env, EnvRef};
use crate::error::LangzError;
use crate::span::Span;
use crate::value::{Closure, Value};
use std::io::Write;
use std::rc::Rc;

/// Max nested vibe calls before we bail with "stack too thicc".
pub const MAX_CALL_DEPTH: usize = 2000;

/// Non-error control flow out of a statement.
enum Flow {
    Normal,
    Break,
    Return(Value),
}

/// Source of input lines for `ask`. Returns `Ok(None)` at end of input.
pub type LineInput = Box<dyn FnMut() -> std::io::Result<Option<String>>>;

/// Reads one line from stdin, without the trailing newline. The stdin lock is
/// released on return, so the REPL can read lines too.
pub fn stdin_line() -> std::io::Result<Option<String>> {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line)? == 0 {
        return Ok(None);
    }
    Ok(Some(line.trim_end_matches(['\r', '\n']).to_string()))
}

pub struct Interpreter<W: Write> {
    globals: EnvRef,
    out: W,
    input: LineInput,
    depth: usize,
}

type RResult<T> = Result<T, LangzError>;

impl<W: Write> Interpreter<W> {
    /// Interpreter that reads `ask` input from stdin.
    pub fn new(out: W) -> Self {
        Self::with_input(out, Box::new(stdin_line))
    }

    /// Interpreter with a custom input source (tests, embedding).
    pub fn with_input(out: W, input: LineInput) -> Self {
        let globals = Env::global();
        builtins::install(&globals);
        Interpreter {
            globals,
            out,
            input,
            depth: 0,
        }
    }

    /// Consumes the interpreter and returns its output sink.
    pub fn into_output(self) -> W {
        self.out
    }

    /// Runs a program in the persistent global scope (the REPL relies on this).
    pub fn run(&mut self, program: &Program) -> RResult<()> {
        let globals = Rc::clone(&self.globals);
        for stmt in &program.stmts {
            // Break/return can't reach top level: the parser rejects them there.
            self.exec(stmt, &globals)?;
        }
        Ok(())
    }

    // ----- statements ----------------------------------------------------

    fn exec_block(&mut self, stmts: &[Stmt], env: &EnvRef) -> RResult<Flow> {
        for stmt in stmts {
            match self.exec(stmt, env)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_scoped(&mut self, stmts: &[Stmt], parent: &EnvRef) -> RResult<Flow> {
        let scope = Env::child(parent);
        self.exec_block(stmts, &scope)
    }

    fn exec(&mut self, stmt: &Stmt, env: &EnvRef) -> RResult<Flow> {
        match &stmt.kind {
            StmtKind::Let {
                mutable,
                name,
                init,
            } => {
                let value = match init {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Ghost,
                };
                Env::define(env, name, value, *mutable);
                Ok(Flow::Normal)
            }
            StmtKind::FuncDecl(def) => {
                let closure = Closure {
                    def: Rc::clone(def),
                    env: Rc::clone(env),
                };
                Env::define(env, &def.name, Value::Func(Rc::new(closure)), false);
                Ok(Flow::Normal)
            }
            StmtKind::Return(value) => {
                let v = match value {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Ghost,
                };
                Ok(Flow::Return(v))
            }
            StmtKind::Break => Ok(Flow::Break),
            StmtKind::If {
                cond,
                then_block,
                else_block,
            } => {
                if self.eval(cond, env)?.is_truthy() {
                    self.exec_scoped(then_block, env)
                } else if let Some(else_block) = else_block {
                    self.exec_scoped(else_block, env)
                } else {
                    Ok(Flow::Normal)
                }
            }
            StmtKind::While { cond, body } => {
                while self.eval(cond, env)?.is_truthy() {
                    match self.exec_scoped(body, env)? {
                        Flow::Normal => {}
                        Flow::Break => break,
                        ret @ Flow::Return(_) => return Ok(ret),
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::Block(stmts) => self.exec_scoped(stmts, env),
            StmtKind::Expr(e) => {
                self.eval(e, env)?;
                Ok(Flow::Normal)
            }
        }
    }

    // ----- expressions ---------------------------------------------------

    fn eval(&mut self, expr: &Expr, env: &EnvRef) -> RResult<Value> {
        let span = expr.span;
        match &expr.kind {
            ExprKind::Literal(lit) => Ok(match lit {
                Literal::Number(n) => Value::Number(*n),
                Literal::Str(s) => Value::Str(Rc::from(s.as_str())),
                Literal::Bool(b) => Value::Bool(*b),
                Literal::Ghost => Value::Ghost,
            }),
            ExprKind::Ident(name) => Env::get(env, name)
                .ok_or_else(|| LangzError::runtime(format!("undefined variable `{name}`"), span)),
            ExprKind::Grouping(inner) => self.eval(inner, env),
            ExprKind::Unary { op, rhs } => {
                let v = self.eval(rhs, env)?;
                match op {
                    UnaryOp::Not => Ok(Value::Bool(!v.is_truthy())),
                    UnaryOp::Neg => match v {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        other => Err(LangzError::runtime(
                            format!("can't negate a {}", other.type_name()),
                            span,
                        )),
                    },
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.eval_binary(*op, lhs, rhs, env, span),
            ExprKind::Assign { name, value } => {
                let v = self.eval(value, env)?;
                match Env::assign(env, name, v.clone()) {
                    Ok(()) => Ok(v),
                    Err(AssignError::Undefined) => Err(LangzError::runtime(
                        format!("undefined variable `{name}`, declare it with `lowkey` first"),
                        span,
                    )),
                    Err(AssignError::Immutable) => Err(LangzError::runtime(
                        format!(
                            "can't reassign highkey `{name}`, use lowkey if it needs to change"
                        ),
                        span,
                    )),
                }
            }
            ExprKind::Call { callee, args } => {
                let f = self.eval(callee, env)?;
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg, env)?);
                }
                self.call(f, &values, span)
            }
        }
    }

    fn eval_binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        env: &EnvRef,
        span: Span,
    ) -> RResult<Value> {
        // Logical operators short-circuit and always yield a bool.
        if op == BinOp::And || op == BinOp::Or {
            let l = self.eval(lhs, env)?.is_truthy();
            let result = match op {
                BinOp::And => l && self.eval(rhs, env)?.is_truthy(),
                _ => l || self.eval(rhs, env)?.is_truthy(),
            };
            return Ok(Value::Bool(result));
        }

        let l = self.eval(lhs, env)?;
        let r = self.eval(rhs, env)?;
        match op {
            BinOp::Eq => Ok(Value::Bool(l.equals(&r))),
            BinOp::NotEq => Ok(Value::Bool(!l.equals(&r))),
            BinOp::Add => match (&l, &r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
                (Value::Str(a), Value::Str(b)) => {
                    let joined = format!("{a}{b}");
                    Ok(Value::Str(Rc::from(joined.as_str())))
                }
                _ => type_error("add", &l, &r, span),
            },
            BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                let (a, b) = match (&l, &r) {
                    (Value::Number(a), Value::Number(b)) => (*a, *b),
                    _ => return type_error(op_word(op), &l, &r, span),
                };
                match op {
                    BinOp::Sub => Ok(Value::Number(a - b)),
                    BinOp::Mul => Ok(Value::Number(a * b)),
                    _ if b == 0.0 => Err(LangzError::runtime("can't divide by zero, bestie", span)),
                    BinOp::Div => Ok(Value::Number(a / b)),
                    _ => Ok(Value::Number(a % b)),
                }
            }
            BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq => {
                let ord = match (&l, &r) {
                    (Value::Number(a), Value::Number(b)) => a.partial_cmp(b),
                    (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
                    _ => return type_error("compare", &l, &r, span),
                };
                use std::cmp::Ordering::*;
                let result = match (op, ord) {
                    (_, None) => false, // NaN compares false
                    (BinOp::Lt, Some(o)) => o == Less,
                    (BinOp::LtEq, Some(o)) => o != Greater,
                    (BinOp::Gt, Some(o)) => o == Greater,
                    (_, Some(o)) => o != Less,
                };
                Ok(Value::Bool(result))
            }
            BinOp::And | BinOp::Or => unreachable!("handled above"),
        }
    }

    fn call(&mut self, callee: Value, args: &[Value], span: Span) -> RResult<Value> {
        match callee {
            Value::Builtin(b) => builtins::call(b, args, &mut self.out, &mut self.input, span),
            Value::Func(closure) => {
                let def = Rc::clone(&closure.def);
                builtins::expect_arity(&def.name, def.params.len(), args.len(), span)?;
                if self.depth >= MAX_CALL_DEPTH {
                    return Err(LangzError::runtime(
                        "stack too thicc, too many nested vibes",
                        span,
                    ));
                }
                let call_env = Env::child(&closure.env);
                for (param, value) in def.params.iter().zip(args) {
                    Env::define(&call_env, param, value.clone(), true);
                }
                self.depth += 1;
                let flow = self.exec_block(&def.body, &call_env);
                self.depth -= 1;
                match flow? {
                    Flow::Return(v) => Ok(v),
                    _ => Ok(Value::Ghost),
                }
            }
            other => Err(LangzError::runtime(
                format!(
                    "can't call a {}, only vibes can be called",
                    other.type_name()
                ),
                span,
            )),
        }
    }
}

fn op_word(op: BinOp) -> &'static str {
    match op {
        BinOp::Sub => "subtract",
        BinOp::Mul => "multiply",
        BinOp::Div => "divide",
        _ => "take the modulo of",
    }
}

fn type_error<T>(verb: &str, l: &Value, r: &Value, span: Span) -> RResult<T> {
    Err(LangzError::runtime(
        format!("can't {verb} a {} and a {}", l.type_name(), r.type_name()),
        span,
    ))
}
