//! LSP base-protocol framing over a byte stream: `Content-Length` headers
//! followed by a JSON-RPC body. Only stdout carries the protocol; all logging
//! goes to stderr (see docs/decisions.md).

use std::io::{self, BufRead, Write};

/// Reads one framed message body, or `None` at a clean end of stream.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<String>> {
    let mut content_length: Option<usize> = None;

    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            // EOF: nothing read for this message.
            return Ok(None);
        }
        // A blank line terminates the header block.
        if line == "\r\n" || line == "\n" {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if let Some(value) = trimmed.strip_prefix("Content-Length:") {
            content_length = value.trim().parse::<usize>().ok();
        }
        // Content-Type and any other headers are ignored.
    }

    let length = content_length.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length header")
    })?;

    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    String::from_utf8(body)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Writes one framed message body.
pub fn write_message<W: Write>(writer: &mut W, body: &str) -> io::Result<()> {
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_a_message() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, r#"{"ok":true}"#).unwrap();

        let mut cursor = io::Cursor::new(buffer);
        let body = read_message(&mut cursor).unwrap();
        assert_eq!(body.as_deref(), Some(r#"{"ok":true}"#));
        assert_eq!(read_message(&mut cursor).unwrap(), None);
    }

    #[test]
    fn tolerates_extra_headers_and_bad_length() {
        let raw = b"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: 2\r\n\r\n{}";
        let mut cursor = io::Cursor::new(raw.to_vec());
        assert_eq!(read_message(&mut cursor).unwrap().as_deref(), Some("{}"));

        let bad = b"Content-Length: nope\r\n\r\n";
        let mut cursor = io::Cursor::new(bad.to_vec());
        assert!(read_message(&mut cursor).is_err());
    }
}
