//! Diagnostics: one error type for lex/parse/runtime failures, with a
//! rustc-style renderer (header, location, source line, caret underline).

use crate::span::Span;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lex,
    Parse,
    Runtime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LangzError {
    pub kind: ErrorKind,
    pub message: String,
    pub span: Span,
}

impl LangzError {
    pub fn lex(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Lex,
            message: message.into(),
            span,
        }
    }
    pub fn parse(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Parse,
            message: message.into(),
            span,
        }
    }
    pub fn runtime(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Runtime,
            message: message.into(),
            span,
        }
    }

    /// Renders the error against its source text:
    ///
    /// ```text
    /// oof 💀 expected `}` but found end of file
    ///   --> hello.lz:3:1
    ///    |
    ///  3 |
    ///    | ^
    /// ```
    pub fn render(&self, file: &str, src: &str) -> String {
        let line_no = self.span.line.max(1);
        let line_text = src.lines().nth(line_no - 1).unwrap_or("");
        let gutter = line_no.to_string();
        let pad = " ".repeat(gutter.len());
        let line_len = line_text.chars().count();
        let col0 = self.span.col.max(1) - 1;
        let width = self.span.end.saturating_sub(self.span.start).max(1);
        let width = width.min(line_len.saturating_sub(col0).max(1));

        let mut out = String::new();
        out.push_str(&format!("{self}\n"));
        out.push_str(&format!(
            "{pad}--> {file}:{}:{}\n",
            line_no,
            self.span.col.max(1)
        ));
        out.push_str(&format!("{pad} |\n"));
        out.push_str(&format!("{gutter} | {line_text}\n"));
        out.push_str(&format!(
            "{pad} | {}{}\n",
            " ".repeat(col0),
            "^".repeat(width)
        ));
        out
    }
}

impl fmt::Display for LangzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = match self.kind {
            ErrorKind::Lex | ErrorKind::Parse => "oof 💀",
            ErrorKind::Runtime => "bruh 💀",
        };
        write!(f, "{prefix} {}", self.message)
    }
}

impl std::error::Error for LangzError {}
