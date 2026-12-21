//! Recursive-descent statements + precedence-climbing expressions.
//! Precedence (low -> high): `=` (right) < `||` < `&&` < `== !=` < `< <= > >=`
//! < `+ -` < `* / %` < unary `- !` < call `()`.

use crate::ast::*;
use crate::error::LangzError;
use crate::lexer::tokenize;
use crate::span::Span;
use crate::token::{Token, TokenKind};
use std::rc::Rc;

pub fn parse(src: &str) -> Result<Program, LangzError> {
    let tokens = tokenize(src)?;
    Parser {
        tokens,
        pos: 0,
        loop_depth: 0,
        fn_depth: 0,
    }
    .program()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    loop_depth: usize,
    fn_depth: usize,
}

type PResult<T> = Result<T, LangzError>;

impl Parser {
    // ----- token helpers -------------------------------------------------

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn kind(&self) -> &TokenKind {
        &self.tokens[self.pos].kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.kind() == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn unexpected<T>(&self, expected: &str) -> PResult<T> {
        let tok = self.peek();
        Err(LangzError::parse(
            format!("expected {expected} but found {}", tok.kind.describe()),
            tok.span,
        ))
    }

    fn expect(&mut self, kind: TokenKind, expected: &str) -> PResult<Token> {
        if self.check(&kind) {
            Ok(self.advance())
        } else {
            self.unexpected(expected)
        }
    }

    fn expect_ident(&mut self, what: &str) -> PResult<(String, Span)> {
        match self.kind().clone() {
            TokenKind::Ident(name) => {
                let tok = self.advance();
                Ok((name, tok.span))
            }
            _ => self.unexpected(what),
        }
    }

    /// A simple statement must end with a newline or `;`. `}` and EOF also close it.
    fn end_simple_stmt(&mut self) -> PResult<()> {
        match self.kind() {
            TokenKind::Newline | TokenKind::Semicolon => {
                self.advance();
                Ok(())
            }
            TokenKind::RBrace | TokenKind::Eof => Ok(()),
            _ => self.unexpected("newline or `;`"),
        }
    }

    fn skip_terminators(&mut self) {
        while matches!(self.kind(), TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    // ----- statements ----------------------------------------------------

    fn program(mut self) -> PResult<Program> {
        let mut stmts = Vec::new();
        loop {
            self.skip_terminators();
            if self.check(&TokenKind::Eof) {
                break;
            }
            stmts.push(self.statement()?);
        }
        Ok(Program { stmts })
    }

    fn statement(&mut self) -> PResult<Stmt> {
        let start = self.peek().span;
        let kind = match self.kind() {
            TokenKind::Lowkey => {
                self.advance();
                self.let_stmt(true)?
            }
            TokenKind::Highkey => {
                self.advance();
                self.let_stmt(false)?
            }
            TokenKind::Vibe => self.func_decl()?,
            TokenKind::Bet => {
                self.advance();
                if self.fn_depth == 0 {
                    return Err(LangzError::parse("can't `bet` outside a vibe", start));
                }
                let value = if matches!(
                    self.kind(),
                    TokenKind::Newline | TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof
                ) {
                    None
                } else {
                    Some(self.expression()?)
                };
                self.end_simple_stmt()?;
                StmtKind::Return(value)
            }
            TokenKind::Yeet => {
                self.advance();
                if self.loop_depth == 0 {
                    return Err(LangzError::parse(
                        "`yeet` only works inside a `spam` loop",
                        start,
                    ));
                }
                self.end_simple_stmt()?;
                StmtKind::Break
            }
            TokenKind::Sus => {
                self.advance();
                self.if_stmt()?
            }
            TokenKind::Spam => {
                self.advance();
                let cond = self.expression()?;
                self.loop_depth += 1;
                let body = self.block();
                self.loop_depth -= 1;
                StmtKind::While { cond, body: body? }
            }
            TokenKind::LBrace => StmtKind::Block(self.block()?),
            _ => {
                let expr = self.expression()?;
                self.end_simple_stmt()?;
                StmtKind::Expr(expr)
            }
        };
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(Stmt {
            kind,
            span: Span::new(start.start, end.end, start.line, start.col),
        })
    }

    fn let_stmt(&mut self, mutable: bool) -> PResult<StmtKind> {
        let (name, _) = self.expect_ident("a variable name")?;
        let init = if mutable {
            if self.eat(&TokenKind::Eq) {
                Some(self.expression()?)
            } else {
                None
            }
        } else {
            self.expect(TokenKind::Eq, "`=` after highkey name")?;
            Some(self.expression()?)
        };
        self.end_simple_stmt()?;
        Ok(StmtKind::Let {
            mutable,
            name,
            init,
        })
    }

    fn func_decl(&mut self) -> PResult<StmtKind> {
        let vibe = self.advance();
        let (name, _) = self.expect_ident("a function name after `vibe`")?;
        self.expect(TokenKind::LParen, "`(` after function name")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let (param, _) = self.expect_ident("a parameter name")?;
                params.push(param);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen, "`)` after parameters")?;

        // A function body is a fresh context: `yeet` cannot escape it.
        let saved_loop = std::mem::replace(&mut self.loop_depth, 0);
        self.fn_depth += 1;
        let body = self.block();
        self.fn_depth -= 1;
        self.loop_depth = saved_loop;
        let body = body?;

        let span = Span::new(
            vibe.span.start,
            self.prev_end(),
            vibe.span.line,
            vibe.span.col,
        );
        Ok(StmtKind::FuncDecl(Rc::new(FuncDef {
            name,
            params,
            body,
            span,
        })))
    }

    fn if_stmt(&mut self) -> PResult<StmtKind> {
        let cond = self.expression()?;
        let then_block = self.block()?;
        let else_block = if self.eat(&TokenKind::Nah) {
            if self.check(&TokenKind::Sus) {
                let sus = self.advance();
                let nested = self.if_stmt()?;
                let span = Span::new(sus.span.start, self.prev_end(), sus.span.line, sus.span.col);
                Some(vec![Stmt { kind: nested, span }])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(StmtKind::If {
            cond,
            then_block,
            else_block,
        })
    }

    fn prev_end(&self) -> usize {
        self.tokens[self.pos.saturating_sub(1)].span.end
    }

    /// `{ stmts }` with its own terminator handling. Returns the inner statements.
    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(TokenKind::LBrace, "`{` to start a block")?;
        let mut stmts = Vec::new();
        loop {
            self.skip_terminators();
            match self.kind() {
                TokenKind::RBrace => {
                    self.advance();
                    return Ok(stmts);
                }
                TokenKind::Eof => return self.unexpected("`}`"),
                _ => stmts.push(self.statement()?),
            }
        }
    }

    // ----- expressions ---------------------------------------------------

    fn expression(&mut self) -> PResult<Expr> {
        let lhs = self.binary(1)?;
        if self.check(&TokenKind::Eq) {
            let eq = self.advance();
            let value = self.expression()?;
            return match lhs.kind {
                ExprKind::Ident(name) => {
                    let span =
                        Span::new(lhs.span.start, value.span.end, lhs.span.line, lhs.span.col);
                    Ok(Expr {
                        kind: ExprKind::Assign {
                            name,
                            value: Box::new(value),
                        },
                        span,
                    })
                }
                _ => Err(LangzError::parse(
                    "invalid assignment target, only variables can be assigned",
                    eq.span,
                )),
            };
        }
        Ok(lhs)
    }

    fn binary_op(kind: &TokenKind) -> Option<(BinOp, u8)> {
        Some(match kind {
            TokenKind::OrOr => (BinOp::Or, 1),
            TokenKind::AndAnd => (BinOp::And, 2),
            TokenKind::EqEq => (BinOp::Eq, 3),
            TokenKind::BangEq => (BinOp::NotEq, 3),
            TokenKind::Lt => (BinOp::Lt, 4),
            TokenKind::LtEq => (BinOp::LtEq, 4),
            TokenKind::Gt => (BinOp::Gt, 4),
            TokenKind::GtEq => (BinOp::GtEq, 4),
            TokenKind::Plus => (BinOp::Add, 5),
            TokenKind::Minus => (BinOp::Sub, 5),
            TokenKind::Star => (BinOp::Mul, 6),
            TokenKind::Slash => (BinOp::Div, 6),
            TokenKind::Percent => (BinOp::Mod, 6),
            _ => return None,
        })
    }

    /// Precedence climbing over left-associative binary operators.
    fn binary(&mut self, min_prec: u8) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        while let Some((op, prec)) = Self::binary_op(self.kind()) {
            if prec < min_prec {
                break;
            }
            self.advance();
            let rhs = self.binary(prec + 1)?;
            let span = Span::new(lhs.span.start, rhs.span.end, lhs.span.line, lhs.span.col);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let op = match self.kind() {
            TokenKind::Minus => UnaryOp::Neg,
            TokenKind::Bang => UnaryOp::Not,
            _ => return self.call(),
        };
        let tok = self.advance();
        let rhs = self.unary()?;
        let span = Span::new(tok.span.start, rhs.span.end, tok.span.line, tok.span.col);
        Ok(Expr {
            kind: ExprKind::Unary {
                op,
                rhs: Box::new(rhs),
            },
            span,
        })
    }

    fn call(&mut self) -> PResult<Expr> {
        let mut expr = self.primary()?;
        while self.check(&TokenKind::LParen) {
            self.advance();
            let args = self.arguments()?;
            let span = Span::new(
                expr.span.start,
                self.prev_end(),
                expr.span.line,
                expr.span.col,
            );
            expr = Expr {
                kind: ExprKind::Call {
                    callee: Box::new(expr),
                    args,
                },
                span,
            };
        }
        Ok(expr)
    }

    /// Arguments after `(`, through the closing `)`. Newlines are allowed inside.
    fn arguments(&mut self) -> PResult<Vec<Expr>> {
        let mut args = Vec::new();
        self.skip_newlines();
        if self.eat(&TokenKind::RParen) {
            return Ok(args);
        }
        loop {
            self.skip_newlines();
            args.push(self.expression()?);
            self.skip_newlines();
            if self.eat(&TokenKind::Comma) {
                continue;
            }
            self.expect(TokenKind::RParen, "`)` or `,` in argument list")?;
            return Ok(args);
        }
    }

    fn primary(&mut self) -> PResult<Expr> {
        let tok = self.peek().clone();
        let lit = |kind: ExprKind| Expr {
            kind,
            span: tok.span,
        };
        let expr = match &tok.kind {
            TokenKind::Number(n) => lit(ExprKind::Literal(Literal::Number(*n))),
            TokenKind::Str(s) => lit(ExprKind::Literal(Literal::Str(s.clone()))),
            TokenKind::True => lit(ExprKind::Literal(Literal::Bool(true))),
            TokenKind::False => lit(ExprKind::Literal(Literal::Bool(false))),
            TokenKind::Ghost => lit(ExprKind::Literal(Literal::Ghost)),
            TokenKind::Ident(name) => lit(ExprKind::Ident(name.clone())),
            TokenKind::LParen => {
                self.advance();
                self.skip_newlines();
                let inner = self.expression()?;
                self.skip_newlines();
                self.expect(TokenKind::RParen, "`)` to close the group")?;
                let span = Span::new(tok.span.start, self.prev_end(), tok.span.line, tok.span.col);
                return Ok(Expr {
                    kind: ExprKind::Grouping(Box::new(inner)),
                    span,
                });
            }
            _ => return self.unexpected("an expression"),
        };
        self.advance();
        Ok(expr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(src: &str) -> Program {
        parse(src).unwrap_or_else(|e| panic!("unexpected error: {e}"))
    }

    fn parse_err(src: &str) -> LangzError {
        parse(src).expect_err("expected a parse error")
    }

    /// Parses a single expression statement and returns its expression.
    fn expr_of(src: &str) -> Expr {
        match parse_ok(src).stmts.remove(0).kind {
            StmtKind::Expr(e) => e,
            other => panic!("not an expression statement: {other:?}"),
        }
    }

    /// Compact s-expression rendering for precedence assertions.
    fn sexpr(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Literal(Literal::Number(n)) => format!("{n}"),
            ExprKind::Ident(n) => n.clone(),
            ExprKind::Binary { op, lhs, rhs } => {
                format!("({:?} {} {})", op, sexpr(lhs), sexpr(rhs))
            }
            ExprKind::Unary { op, rhs } => format!("({:?} {})", op, sexpr(rhs)),
            ExprKind::Call { callee, args } => {
                let a: Vec<_> = args.iter().map(sexpr).collect();
                format!("(call {} {})", sexpr(callee), a.join(" "))
            }
            ExprKind::Assign { name, value } => format!("(= {name} {})", sexpr(value)),
            ExprKind::Grouping(inner) => format!("(group {})", sexpr(inner)),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn multiplication_binds_tighter_than_addition() {
        assert_eq!(sexpr(&expr_of("1 + 2 * 3")), "(Add 1 (Mul 2 3))");
    }

    #[test]
    fn subtraction_is_left_associative() {
        assert_eq!(sexpr(&expr_of("10 - 4 - 3")), "(Sub (Sub 10 4) 3)");
    }

    #[test]
    fn comparison_and_logic_precedence() {
        assert_eq!(
            sexpr(&expr_of("a < b && c == d || e")),
            "(Or (And (Lt a b) (Eq c d)) e)"
        );
    }

    #[test]
    fn unary_and_call_precedence() {
        assert_eq!(sexpr(&expr_of("-f(1)")), "(Neg (call f 1))");
        assert_eq!(sexpr(&expr_of("!a == b")), "(Eq (Not a) b)");
    }

    #[test]
    fn assignment_is_right_associative() {
        assert_eq!(sexpr(&expr_of("a = b = 3")), "(= a (= b 3))");
    }

    #[test]
    fn nested_calls_and_grouping() {
        assert_eq!(sexpr(&expr_of("f(g(1), 2)")), "(call f (call g 1) 2)");
        assert_eq!(sexpr(&expr_of("(1 + 2) * 3")), "(Mul (group (Add 1 2)) 3)");
    }

    #[test]
    fn let_bindings() {
        let p = parse_ok("lowkey x = 1\nhighkey y = 2\nlowkey z");
        assert!(
            matches!(&p.stmts[0].kind, StmtKind::Let { mutable: true, name, init: Some(_) } if name == "x")
        );
        assert!(
            matches!(&p.stmts[1].kind, StmtKind::Let { mutable: false, name, .. } if name == "y")
        );
        assert!(matches!(
            &p.stmts[2].kind,
            StmtKind::Let {
                mutable: true,
                init: None,
                ..
            }
        ));
    }

    #[test]
    fn highkey_requires_initializer() {
        let err = parse_err("highkey x\n");
        assert_eq!(
            err.message,
            "expected `=` after highkey name but found newline"
        );
    }

    #[test]
    fn if_else_if_chain() {
        let p = parse_ok("vibe f() {\n sus a { bet 1 } nah sus b { bet 2 } nah { bet 3 }\n}");
        let StmtKind::FuncDecl(def) = &p.stmts[0].kind else {
            panic!("expected vibe")
        };
        let p = Program {
            stmts: def.body.clone(),
        };
        match &p.stmts[0].kind {
            StmtKind::If {
                else_block: Some(else_block),
                ..
            } => {
                assert!(matches!(else_block[0].kind, StmtKind::If { .. }));
            }
            other => panic!("expected if, got {other:?}"),
        }
    }

    #[test]
    fn function_declaration() {
        let p = parse_ok("vibe add(a, b) {\n bet a + b\n}");
        match &p.stmts[0].kind {
            StmtKind::FuncDecl(def) => {
                assert_eq!(def.name, "add");
                assert_eq!(def.params, vec!["a", "b"]);
                assert_eq!(def.body.len(), 1);
            }
            other => panic!("expected func, got {other:?}"),
        }
    }

    #[test]
    fn bet_outside_vibe_is_error() {
        let err = parse_err("bet 1");
        assert_eq!(err.message, "can't `bet` outside a vibe");
    }

    #[test]
    fn yeet_outside_loop_is_error() {
        let err = parse_err("yeet");
        assert_eq!(err.message, "`yeet` only works inside a `spam` loop");
    }

    #[test]
    fn yeet_cannot_escape_function_body() {
        let err = parse_err("spam no cap {\n vibe f() {\n yeet\n }\n}");
        assert_eq!(err.message, "`yeet` only works inside a `spam` loop");
    }

    #[test]
    fn missing_closing_brace_is_located() {
        let err = parse_err("sus no cap {\n slay(1)\n");
        assert_eq!(err.message, "expected `}` but found end of file");
        assert!(err.span.start >= 21);
    }

    #[test]
    fn missing_terminator_is_error() {
        let err = parse_err("lowkey x = 1 2");
        assert_eq!(err.message, "expected newline or `;` but found number");
        assert_eq!(err.span.col, 14);
    }

    #[test]
    fn invalid_assignment_target() {
        let err = parse_err("1 = 2");
        assert_eq!(
            err.message,
            "invalid assignment target, only variables can be assigned"
        );
    }

    #[test]
    fn expression_expected_error() {
        let err = parse_err("lowkey x = )");
        assert_eq!(err.message, "expected an expression but found `)`");
    }

    #[test]
    fn newline_inside_parens_is_allowed_in_args() {
        let p = parse_ok("f(\n 1,\n 2\n)");
        assert_eq!(p.stmts.len(), 1);
    }

    #[test]
    fn semicolons_terminate_statements() {
        let p = parse_ok("lowkey a = 1; lowkey b = 2;");
        assert_eq!(p.stmts.len(), 2);
    }
}
