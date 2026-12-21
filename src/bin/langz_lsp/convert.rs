//! `Span` (char offsets, 1-based line/col) → LSP `Range` (0-based line,
//! 0-based UTF-16 code unit). This is the single place columns are computed;
//! LSP.md §3/§7 warn that bytes/UTF-16 could otherwise sneak in.

use langz::span::Span;
use langz::LangzError;

use crate::lsp::json::Json;

/// Maps character offsets to line/UTF-16 positions for one document.
pub struct LineIndex {
    lines: Vec<Line>,
}

struct Line {
    /// Character offset at which this line starts.
    start: usize,
    /// The line's characters, excluding the terminating `\n`.
    chars: Vec<char>,
}

impl LineIndex {
    pub fn new(src: &str) -> Self {
        let mut lines = Vec::new();
        let mut current = Vec::new();
        let mut line_start = 0usize;
        let mut offset = 0usize;

        for c in src.chars() {
            if c == '\n' {
                lines.push(Line {
                    start: line_start,
                    chars: std::mem::take(&mut current),
                });
                offset += 1;
                line_start = offset;
            } else {
                current.push(c);
                offset += 1;
            }
        }
        lines.push(Line {
            start: line_start,
            chars: current,
        });

        LineIndex { lines }
    }

    /// Converts a character offset to `(line0, utf16_col0)`.
    fn position(&self, offset: usize) -> (usize, usize) {
        let mut index = 0;
        for (i, line) in self.lines.iter().enumerate() {
            if line.start <= offset {
                index = i;
            } else {
                break;
            }
        }
        let line = &self.lines[index];
        let mut chars_into_line = offset.saturating_sub(line.start);
        if chars_into_line > line.chars.len() {
            chars_into_line = line.chars.len();
        }
        let utf16: usize = line.chars[..chars_into_line]
            .iter()
            .map(|c| c.len_utf16())
            .sum();
        (index, utf16)
    }

    /// Builds an LSP `Range` object for `span`.
    pub fn range(&self, span: &Span) -> Json {
        let (start_line, start_char) = self.position(span.start);
        let (end_line, end_char) = self.position(span.end);
        Json::obj(vec![
            (
                "start",
                Json::obj(vec![
                    ("line", Json::num(start_line)),
                    ("character", Json::num(start_char)),
                ]),
            ),
            (
                "end",
                Json::obj(vec![
                    ("line", Json::num(end_line)),
                    ("character", Json::num(end_char)),
                ]),
            ),
        ])
    }
}

/// Builds the LSP `Diagnostic` object for an error, using the plain `message`
/// (not `render()`, which is terminal-formatted with carets).
pub fn to_diagnostic(err: &LangzError, src: &str) -> Json {
    let index = LineIndex::new(src);
    Json::obj(vec![
        ("range", index.range(&err.span)),
        ("severity", Json::num(1)), // 1 = Error
        ("source", Json::string("langz")),
        ("message", Json::string(err.message.clone())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(index: &LineIndex, offset: usize) -> (usize, usize) {
        index.position(offset)
    }

    #[test]
    fn ascii_positions_are_identity_on_line_and_col() {
        let index = LineIndex::new("abc\ndef");
        assert_eq!(pos(&index, 0), (0, 0));
        assert_eq!(pos(&index, 2), (0, 2));
        // offset 3 is the '\n' itself: end of line 0.
        assert_eq!(pos(&index, 3), (0, 3));
        assert_eq!(pos(&index, 4), (1, 0));
        assert_eq!(pos(&index, 6), (1, 2));
    }

    #[test]
    fn utf16_columns_for_non_ascii() {
        // "héllo 😀" — 'é' is 1 UTF-16 unit (2 bytes), '😀' is 2 UTF-16 units.
        let src = "héllo 😀x";
        let index = LineIndex::new(src);
        // char offsets: h=0 é=1 l=2 l=3 o=4 ' '=5 😀=6 x=7
        assert_eq!(pos(&index, 1), (0, 1));
        assert_eq!(pos(&index, 5), (0, 5));
        // Before the emoji: 6 UTF-16 units (h,é,l,l,o,space).
        assert_eq!(pos(&index, 6), (0, 6));
        // After the emoji: +2 UTF-16 units.
        assert_eq!(pos(&index, 7), (0, 8));
        assert_eq!(pos(&index, 8), (0, 9));
    }

    #[test]
    fn offsets_clamp_to_document_bounds() {
        let index = LineIndex::new("ab");
        assert_eq!(pos(&index, 99), (0, 2));
    }

    #[test]
    fn diagnostic_has_source_and_range() {
        let src = "lowkey = 1";
        let err = langz::parse(src).unwrap_err();
        let diag = to_diagnostic(&err, src);
        assert_eq!(diag.get("source").and_then(Json::as_str), Some("langz"));
        assert_eq!(diag.get("severity").and_then(Json::as_i64), Some(1));
        let range = diag.get("range").unwrap();
        assert_eq!(
            range
                .get("start")
                .and_then(|s| s.get("line"))
                .and_then(Json::as_i64),
            Some(0)
        );
    }
}
