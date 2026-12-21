//! Tokens and the single source-of-truth keyword table.

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals & identifiers
    Ident(String),
    Number(f64),
    Str(String),

    // Keywords
    Lowkey,
    Highkey,
    Vibe,
    Bet,
    Sus,
    Nah,
    Spam,
    Yeet,
    True,
    False,
    Ghost,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    BangEq,
    Eq,
    EqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,

    // Punctuation
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Semicolon,
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Single source of truth for word keywords. `no cap` (two words) is handled
/// specially by the lexer and maps to `TokenKind::True`.
pub const KEYWORDS: &[(&str, TokenKind)] = &[
    ("lowkey", TokenKind::Lowkey),
    ("highkey", TokenKind::Highkey),
    ("vibe", TokenKind::Vibe),
    ("bet", TokenKind::Bet),
    ("sus", TokenKind::Sus),
    ("nah", TokenKind::Nah),
    ("spam", TokenKind::Spam),
    ("yeet", TokenKind::Yeet),
    ("cap", TokenKind::False),
    ("ghost", TokenKind::Ghost),
];

/// Returns the keyword token for `word`, if it is a keyword.
pub fn keyword(word: &str) -> Option<TokenKind> {
    KEYWORDS
        .iter()
        .find(|(k, _)| *k == word)
        .map(|(_, kind)| kind.clone())
}

impl TokenKind {
    /// Human-readable description used in "expected X but found Y" messages.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Ident(name) => format!("identifier `{name}`"),
            TokenKind::Number(_) => "number".into(),
            TokenKind::Str(_) => "string".into(),
            TokenKind::Newline => "newline".into(),
            TokenKind::Eof => "end of file".into(),
            other => format!("`{}`", other.symbol()),
        }
    }

    fn symbol(&self) -> &'static str {
        match self {
            TokenKind::Lowkey => "lowkey",
            TokenKind::Highkey => "highkey",
            TokenKind::Vibe => "vibe",
            TokenKind::Bet => "bet",
            TokenKind::Sus => "sus",
            TokenKind::Nah => "nah",
            TokenKind::Spam => "spam",
            TokenKind::Yeet => "yeet",
            TokenKind::True => "no cap",
            TokenKind::False => "cap",
            TokenKind::Ghost => "ghost",
            TokenKind::Plus => "+",
            TokenKind::Minus => "-",
            TokenKind::Star => "*",
            TokenKind::Slash => "/",
            TokenKind::Percent => "%",
            TokenKind::Bang => "!",
            TokenKind::BangEq => "!=",
            TokenKind::Eq => "=",
            TokenKind::EqEq => "==",
            TokenKind::Lt => "<",
            TokenKind::LtEq => "<=",
            TokenKind::Gt => ">",
            TokenKind::GtEq => ">=",
            TokenKind::AndAnd => "&&",
            TokenKind::OrOr => "||",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::Comma => ",",
            TokenKind::Semicolon => ";",
            _ => "?",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_are_unique_and_identifier_like() {
        let mut seen = std::collections::HashSet::new();
        for (word, _) in KEYWORDS {
            assert!(seen.insert(*word), "duplicate keyword {word}");
            assert!(word.chars().all(|c| c.is_ascii_lowercase()));
        }
        // `no` is not a keyword on its own (it only forms `no cap`).
        assert!(keyword("no").is_none());
        assert!(
            keyword("slay").is_none(),
            "slay is a builtin, not a keyword"
        );
    }
}
