//! Source text -> tokens. Newlines are significant (statement terminators)
//! and are emitted as `Newline` tokens, collapsed so there is at most one in a row.

use crate::error::LangzError;
use crate::span::Span;
use crate::token::{keyword, Token, TokenKind};

pub fn tokenize(src: &str) -> Result<Vec<Token>, LangzError> {
    Lexer::new(src).run()
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    tokens: Vec<Token>,
}

impl Lexer {
    fn new(src: &str) -> Self {
        Lexer {
            chars: src.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            tokens: Vec::new(),
        }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn push(&mut self, kind: TokenKind, span: Span) {
        self.tokens.push(Token { kind, span });
    }

    /// Span from (start, line, col) up to the current position.
    fn span_from(&self, start: usize, line: usize, col: usize) -> Span {
        Span::new(start, self.pos, line, col)
    }

    fn run(mut self) -> Result<Vec<Token>, LangzError> {
        while let Some(c) = self.peek(0) {
            let (start, line, col) = (self.pos, self.line, self.col);
            match c {
                ' ' | '\t' | '\r' => {
                    self.bump();
                }
                '\n' => {
                    self.bump();
                    let last_is_newline = matches!(
                        self.tokens.last(),
                        None | Some(Token {
                            kind: TokenKind::Newline,
                            ..
                        })
                    );
                    if !last_is_newline {
                        let span = self.span_from(start, line, col);
                        self.push(TokenKind::Newline, span);
                    }
                }
                '/' if self.peek(1) == Some('/') => {
                    while let Some(c) = self.peek(0) {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                '"' => self.string(start, line, col)?,
                c if c.is_ascii_digit() => self.number(start, line, col),
                c if c.is_ascii_alphabetic() || c == '_' => self.word(start, line, col),
                _ => self.symbol(start, line, col)?,
            }
        }
        let eof = Span::new(self.pos, self.pos, self.line, self.col);
        self.push(TokenKind::Eof, eof);
        Ok(self.tokens)
    }

    fn number(&mut self, start: usize, line: usize, col: usize) {
        while matches!(self.peek(0), Some(c) if c.is_ascii_digit()) {
            self.bump();
        }
        // A fractional part needs a digit right after the dot (so `1.` is not a float).
        if self.peek(0) == Some('.') && matches!(self.peek(1), Some(c) if c.is_ascii_digit()) {
            self.bump();
            while matches!(self.peek(0), Some(c) if c.is_ascii_digit()) {
                self.bump();
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        let value: f64 = text.parse().expect("lexer only collects valid float text");
        let span = self.span_from(start, line, col);
        self.push(TokenKind::Number(value), span);
    }

    fn word(&mut self, start: usize, line: usize, col: usize) {
        while matches!(self.peek(0), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
            self.bump();
        }
        let word: String = self.chars[start..self.pos].iter().collect();

        // `no cap` is the only multi-word keyword: `no` followed by spaces and `cap`.
        if word == "no" && self.followed_by_cap() {
            while matches!(self.peek(0), Some(' ' | '\t')) {
                self.bump();
            }
            for _ in 0..3 {
                self.bump();
            }
            let span = self.span_from(start, line, col);
            self.push(TokenKind::True, span);
            return;
        }

        let kind = keyword(&word).unwrap_or(TokenKind::Ident(word));
        let span = self.span_from(start, line, col);
        self.push(kind, span);
    }

    /// True if the upcoming chars are spaces/tabs, then `cap` as a whole word.
    fn followed_by_cap(&self) -> bool {
        let mut i = 0;
        while matches!(self.peek(i), Some(' ' | '\t')) {
            i += 1;
        }
        if i == 0 {
            return false;
        }
        let matches_cap = (0..3).all(|k| self.peek(i + k) == Some(['c', 'a', 'p'][k]));
        matches_cap && !matches!(self.peek(i + 3), Some(c) if c.is_ascii_alphanumeric() || c == '_')
    }

    fn string(&mut self, start: usize, line: usize, col: usize) -> Result<(), LangzError> {
        self.bump(); // opening quote
        let mut value = String::new();
        loop {
            match self.bump() {
                None => {
                    let span = self.span_from(start, line, col);
                    return Err(LangzError::lex(
                        "unterminated string, add the closing `\"`",
                        span,
                    ));
                }
                Some('"') => break,
                Some('\\') => {
                    let esc_line = self.line;
                    let esc_col = self.col;
                    let esc_start = self.pos - 1;
                    let escaped = match self.bump() {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some(other) => {
                            let span = Span::new(esc_start, self.pos, esc_line, esc_col - 1);
                            return Err(LangzError::lex(
                                format!("unknown escape `\\{other}` in string"),
                                span,
                            ));
                        }
                        None => {
                            let span = self.span_from(start, line, col);
                            return Err(LangzError::lex("unterminated string", span));
                        }
                    };
                    value.push(escaped);
                }
                Some(c) => value.push(c),
            }
        }
        let span = self.span_from(start, line, col);
        self.push(TokenKind::Str(value), span);
        Ok(())
    }

    fn symbol(&mut self, start: usize, line: usize, col: usize) -> Result<(), LangzError> {
        let c = self.bump().expect("symbol called at a char");
        let next_is_eq = self.peek(0) == Some('=');
        let kind = match c {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            ',' => TokenKind::Comma,
            ';' => TokenKind::Semicolon,
            '!' if next_is_eq => {
                self.bump();
                TokenKind::BangEq
            }
            '!' => TokenKind::Bang,
            '=' if next_is_eq => {
                self.bump();
                TokenKind::EqEq
            }
            '=' => TokenKind::Eq,
            '<' if next_is_eq => {
                self.bump();
                TokenKind::LtEq
            }
            '<' => TokenKind::Lt,
            '>' if next_is_eq => {
                self.bump();
                TokenKind::GtEq
            }
            '>' => TokenKind::Gt,
            '&' if self.peek(0) == Some('&') => {
                self.bump();
                TokenKind::AndAnd
            }
            '|' if self.peek(0) == Some('|') => {
                self.bump();
                TokenKind::OrOr
            }
            other => {
                let span = self.span_from(start, line, col);
                return Err(LangzError::lex(
                    format!("unknown character `{other}`"),
                    span,
                ));
            }
        };
        let span = self.span_from(start, line, col);
        self.push(kind, span);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        tokenize(src).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn numbers_and_idents() {
        assert_eq!(
            kinds("42 2.5 foo_1"),
            vec![
                TokenKind::Number(42.0),
                TokenKind::Number(2.5),
                TokenKind::Ident("foo_1".into()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn keywords_vs_identifiers() {
        assert_eq!(
            kinds("lowkey highkey vibe bet sus nah spam yeet cap ghost lowkeys"),
            vec![
                TokenKind::Lowkey,
                TokenKind::Highkey,
                TokenKind::Vibe,
                TokenKind::Bet,
                TokenKind::Sus,
                TokenKind::Nah,
                TokenKind::Spam,
                TokenKind::Yeet,
                TokenKind::False,
                TokenKind::Ghost,
                TokenKind::Ident("lowkeys".into()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn no_cap_is_true() {
        assert_eq!(kinds("no cap")[0], TokenKind::True);
        assert_eq!(kinds("no\tcap")[0], TokenKind::True);
        assert_eq!(kinds("no")[0], TokenKind::Ident("no".into()));
        assert_eq!(kinds("no capacity")[0], TokenKind::Ident("no".into()));
    }

    #[test]
    fn operators() {
        assert_eq!(
            kinds("== != <= >= && || = < > ! + - * / %")[..15],
            [
                TokenKind::EqEq,
                TokenKind::BangEq,
                TokenKind::LtEq,
                TokenKind::GtEq,
                TokenKind::AndAnd,
                TokenKind::OrOr,
                TokenKind::Eq,
                TokenKind::Lt,
                TokenKind::Gt,
                TokenKind::Bang,
                TokenKind::Plus,
                TokenKind::Minus,
                TokenKind::Star,
                TokenKind::Slash,
                TokenKind::Percent,
            ]
        );
    }

    #[test]
    fn string_escapes() {
        assert_eq!(
            kinds(r#""a\nb\"c\\d\te""#)[0],
            TokenKind::Str("a\nb\"c\\d\te".into())
        );
    }

    #[test]
    fn comments_and_newlines_collapse() {
        assert_eq!(
            kinds("a // note\n\n\nb"),
            vec![
                TokenKind::Ident("a".into()),
                TokenKind::Newline,
                TokenKind::Ident("b".into()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn spans_track_line_and_col() {
        let toks = tokenize("x\n  yy").unwrap();
        assert_eq!((toks[0].span.line, toks[0].span.col), (1, 1));
        assert_eq!((toks[2].span.line, toks[2].span.col), (2, 3));
        assert_eq!(toks[2].span.end - toks[2].span.start, 2);
    }

    #[test]
    fn unknown_char_is_located_error() {
        let err = tokenize("a\n  #").unwrap_err();
        assert_eq!(err.message, "unknown character `#`");
        assert_eq!((err.span.line, err.span.col), (2, 3));
    }

    #[test]
    fn unterminated_string_error() {
        let err = tokenize("slay(\"oops").unwrap_err();
        assert!(err.message.starts_with("unterminated string"));
        assert_eq!(err.span.col, 6);
    }

    #[test]
    fn bad_escape_error() {
        let err = tokenize(r#""\q""#).unwrap_err();
        assert_eq!(err.message, "unknown escape `\\q` in string");
    }
}
