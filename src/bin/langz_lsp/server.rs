//! JSON-RPC dispatch and the stdio message loop. Implements exactly the MVP
//! method set in LSP.md §2 — nothing more.

use std::io::{self, BufRead, Write};

use crate::lsp::connection::{read_message, write_message};
use crate::lsp::convert::to_diagnostic;
use crate::lsp::documents::DocumentStore;
use crate::lsp::json::Json;

/// Entry point for the real process: bind to stdin/stdout and run.
pub fn run_stdio() -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    run(&mut reader, &mut writer)
}

#[derive(Default)]
struct State {
    docs: DocumentStore,
    shutdown: bool,
}

enum Flow {
    Continue,
    Exit(i32),
}

/// Runs the message loop over arbitrary streams (so tests need no subprocess).
pub fn run<R: BufRead, W: Write>(reader: &mut R, writer: &mut W) -> i32 {
    let mut state = State::default();

    loop {
        let body = match read_message(reader) {
            Ok(Some(body)) => body,
            Ok(None) => break,
            Err(err) => {
                eprintln!("langz-lsp: read error: {err}");
                return 1;
            }
        };

        let message = match Json::parse(&body) {
            Ok(message) => message,
            Err(err) => {
                eprintln!("langz-lsp: invalid JSON: {err}");
                continue;
            }
        };

        match dispatch(&mut state, &message, writer) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Exit(code)) => return code,
            Err(err) => {
                eprintln!("langz-lsp: write error: {err}");
                return 1;
            }
        }
    }

    // Stream ended without `exit`: clean only if we already shut down.
    if state.shutdown {
        0
    } else {
        1
    }
}

fn dispatch<W: Write>(state: &mut State, message: &Json, writer: &mut W) -> io::Result<Flow> {
    let Some(method) = message.get("method").and_then(Json::as_str) else {
        // A response to a request we (never) sent — ignore.
        return Ok(Flow::Continue);
    };
    let params = message.get("params").cloned().unwrap_or(Json::Null);

    match message.get("id") {
        Some(id) => handle_request(state, method, id, writer)?,
        None => return handle_notification(state, method, &params, writer),
    }
    Ok(Flow::Continue)
}

fn handle_request<W: Write>(
    state: &mut State,
    method: &str,
    id: &Json,
    writer: &mut W,
) -> io::Result<()> {
    match method {
        "initialize" => {
            let result = Json::obj(vec![
                (
                    "capabilities",
                    Json::obj(vec![
                        (
                            "textDocumentSync",
                            Json::obj(vec![
                                ("openClose", Json::Bool(true)),
                                ("change", Json::num(1)), // 1 = Full
                                ("save", Json::Bool(true)),
                            ]),
                        ),
                        ("positionEncoding", Json::string("utf-16")),
                    ]),
                ),
                (
                    "serverInfo",
                    Json::obj(vec![
                        ("name", Json::string("langz-lsp")),
                        ("version", Json::string(env!("CARGO_PKG_VERSION"))),
                    ]),
                ),
            ]);
            respond_result(writer, id, result)
        }
        "shutdown" => {
            state.shutdown = true;
            respond_result(writer, id, Json::Null)
        }
        _ => respond_error(writer, id, -32601, &format!("method not found: {method}")),
    }
}

fn handle_notification<W: Write>(
    state: &mut State,
    method: &str,
    params: &Json,
    writer: &mut W,
) -> io::Result<Flow> {
    match method {
        "initialized" | "$/cancelRequest" => {}
        "exit" => {
            let code = if state.shutdown { 0 } else { 1 };
            return Ok(Flow::Exit(code));
        }
        "textDocument/didOpen" => {
            let Some(text_doc) = params.get("textDocument") else {
                return Ok(Flow::Continue);
            };
            let (Some(uri), Some(text)) = (
                text_doc.get("uri").and_then(Json::as_str),
                text_doc.get("text").and_then(Json::as_str),
            ) else {
                return Ok(Flow::Continue);
            };
            let version = text_doc.get("version").and_then(Json::as_i64);
            state.docs.open(uri, text.to_string(), version);
            publish_diagnostics(state, writer, uri)?;
        }
        "textDocument/didChange" => {
            let Some(text_doc) = params.get("textDocument") else {
                return Ok(Flow::Continue);
            };
            let uri = text_doc.get("uri").and_then(Json::as_str);
            let version = text_doc.get("version").and_then(Json::as_i64);
            // Full sync: the last content change carries the whole document.
            let text = params
                .get("contentChanges")
                .and_then(Json::as_arr)
                .and_then(|changes| changes.last())
                .and_then(|change| change.get("text"))
                .and_then(Json::as_str);
            if let (Some(uri), Some(text)) = (uri, text) {
                if state.docs.change(uri, text.to_string(), version) {
                    publish_diagnostics(state, writer, uri)?;
                }
            }
        }
        "textDocument/didSave" => {
            let uri = params
                .get("textDocument")
                .and_then(|doc| doc.get("uri"))
                .and_then(Json::as_str);
            let text = params
                .get("text")
                .and_then(Json::as_str)
                .map(str::to_string);
            if let Some(uri) = uri {
                if state.docs.save(uri, text) {
                    publish_diagnostics(state, writer, uri)?;
                }
            }
        }
        "textDocument/didClose" => {
            let uri = params
                .get("textDocument")
                .and_then(|doc| doc.get("uri"))
                .and_then(Json::as_str);
            if let Some(uri) = uri {
                state.docs.close(uri);
                // Clear any markers the editor is still showing.
                send_diagnostics(writer, uri, None, Vec::new())?;
            }
        }
        _ => {}
    }
    Ok(Flow::Continue)
}

fn publish_diagnostics<W: Write>(state: &State, writer: &mut W, uri: &str) -> io::Result<()> {
    let Some(doc) = state.docs.get(uri) else {
        return Ok(());
    };
    let diagnostics = diagnostics_for(&doc.text);
    send_diagnostics(writer, uri, doc.version, diagnostics)
}

/// One diagnostic per document: the parser stops at the first error (LSP.md §1).
fn diagnostics_for(src: &str) -> Vec<Json> {
    match langz::parse(src) {
        Ok(_) => Vec::new(),
        Err(err) => vec![to_diagnostic(&err, src)],
    }
}

fn send_diagnostics<W: Write>(
    writer: &mut W,
    uri: &str,
    version: Option<i64>,
    diagnostics: Vec<Json>,
) -> io::Result<()> {
    let mut params = vec![("uri", Json::string(uri))];
    if let Some(version) = version {
        params.push(("version", Json::num(version)));
    }
    params.push(("diagnostics", Json::Arr(diagnostics)));
    send_notification(writer, "textDocument/publishDiagnostics", Json::obj(params))
}

fn respond_result<W: Write>(writer: &mut W, id: &Json, result: Json) -> io::Result<()> {
    let message = Json::obj(vec![
        ("jsonrpc", Json::string("2.0")),
        ("id", id.clone()),
        ("result", result),
    ]);
    write_message(writer, &message.stringify())
}

fn respond_error<W: Write>(writer: &mut W, id: &Json, code: i64, message: &str) -> io::Result<()> {
    let message = Json::obj(vec![
        ("jsonrpc", Json::string("2.0")),
        ("id", id.clone()),
        (
            "error",
            Json::obj(vec![
                ("code", Json::num(code)),
                ("message", Json::string(message)),
            ]),
        ),
    ]);
    write_message(writer, &message.stringify())
}

fn send_notification<W: Write>(writer: &mut W, method: &str, params: Json) -> io::Result<()> {
    let message = Json::obj(vec![
        ("jsonrpc", Json::string("2.0")),
        ("method", Json::string(method)),
        ("params", params),
    ]);
    write_message(writer, &message.stringify())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a transcript of messages through the server and returns the decoded
    /// replies. The final `exit` code is returned alongside.
    fn transcript(messages: &[Json]) -> (Vec<Json>, i32) {
        let mut input = Vec::new();
        for message in messages {
            write_message(&mut input, &message.stringify()).unwrap();
        }
        let mut reader = io::Cursor::new(input);
        let mut output = Vec::new();
        let code = run(&mut reader, &mut output);

        let mut replies = Vec::new();
        let mut cursor = io::Cursor::new(output);
        while let Some(body) = read_message(&mut cursor).unwrap() {
            replies.push(Json::parse(&body).unwrap());
        }
        (replies, code)
    }

    fn request(id: i64, method: &str, params: Json) -> Json {
        Json::obj(vec![
            ("jsonrpc", Json::string("2.0")),
            ("id", Json::num(id)),
            ("method", Json::string(method)),
            ("params", params),
        ])
    }

    fn notification(method: &str, params: Json) -> Json {
        Json::obj(vec![
            ("jsonrpc", Json::string("2.0")),
            ("method", Json::string(method)),
            ("params", params),
        ])
    }

    fn did_open(uri: &str, text: &str) -> Json {
        notification(
            "textDocument/didOpen",
            Json::obj(vec![(
                "textDocument",
                Json::obj(vec![
                    ("uri", Json::string(uri)),
                    ("languageId", Json::string("langz")),
                    ("version", Json::num(1)),
                    ("text", Json::string(text)),
                ]),
            )]),
        )
    }

    fn did_change(uri: &str, version: i64, text: &str) -> Json {
        notification(
            "textDocument/didChange",
            Json::obj(vec![
                (
                    "textDocument",
                    Json::obj(vec![
                        ("uri", Json::string(uri)),
                        ("version", Json::num(version)),
                    ]),
                ),
                (
                    "contentChanges",
                    Json::Arr(vec![Json::obj(vec![("text", Json::string(text))])]),
                ),
            ]),
        )
    }

    fn did_close(uri: &str) -> Json {
        notification(
            "textDocument/didClose",
            Json::obj(vec![(
                "textDocument",
                Json::obj(vec![("uri", Json::string(uri))]),
            )]),
        )
    }

    fn diagnostics_in(reply: &Json) -> &[Json] {
        reply
            .get("params")
            .and_then(|p| p.get("diagnostics"))
            .and_then(Json::as_arr)
            .expect("expected a publishDiagnostics notification")
    }

    #[test]
    fn initialize_advertises_capabilities() {
        let (replies, code) = transcript(&[
            request(1, "initialize", Json::obj(vec![])),
            notification("initialized", Json::obj(vec![])),
            request(2, "shutdown", Json::Null),
            notification("exit", Json::Null),
        ]);
        assert_eq!(code, 0);

        let init = replies
            .iter()
            .find(|r| r.get("id").and_then(Json::as_i64) == Some(1))
            .unwrap();
        let caps = init.get("result").unwrap().get("capabilities").unwrap();
        assert_eq!(
            caps.get("positionEncoding").and_then(Json::as_str),
            Some("utf-16")
        );
        assert_eq!(
            caps.get("textDocumentSync")
                .and_then(|s| s.get("change"))
                .and_then(Json::as_i64),
            Some(1)
        );
        assert_eq!(
            init.get("result")
                .unwrap()
                .get("serverInfo")
                .unwrap()
                .get("name")
                .and_then(Json::as_str),
            Some("langz-lsp")
        );
    }

    #[test]
    fn exit_without_shutdown_is_code_1() {
        let (_replies, code) = transcript(&[notification("exit", Json::Null)]);
        assert_eq!(code, 1);
    }

    #[test]
    fn unknown_request_gets_method_not_found() {
        let (replies, _) = transcript(&[
            request(9, "textDocument/hover", Json::obj(vec![])),
            notification("exit", Json::Null),
        ]);
        let error = replies[0].get("error").unwrap();
        assert_eq!(error.get("code").and_then(Json::as_i64), Some(-32601));
    }

    #[test]
    fn did_open_valid_file_has_no_diagnostics() {
        let (replies, _) = transcript(&[
            did_open("file:///ok.lz", "lowkey x = 1\nyap(x)\n"),
            did_close("file:///ok.lz"),
            notification("exit", Json::Null),
        ]);
        assert!(diagnostics_in(&replies[0]).is_empty());
    }

    #[test]
    fn did_open_invalid_file_reports_location() {
        // `lowkey = 1` is a parse error: the parser points at the `=`.
        let (replies, _) = transcript(&[
            did_open("file:///bad.lz", "lowkey = 1\n"),
            notification("exit", Json::Null),
        ]);
        let diags = diagnostics_in(&replies[0]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].get("source").and_then(Json::as_str), Some("langz"));
        let range = diags[0].get("range").unwrap();
        // `=` is at line 0, character offset 7.
        assert_eq!(
            range
                .get("start")
                .and_then(|s| s.get("line"))
                .and_then(Json::as_i64),
            Some(0)
        );
        assert_eq!(
            range
                .get("start")
                .and_then(|s| s.get("character"))
                .and_then(Json::as_i64),
            Some(7)
        );
    }

    #[test]
    fn did_change_republishes_and_clears() {
        let (replies, _) = transcript(&[
            did_open("file:///a.lz", "lowkey = 1\n"),
            did_change("file:///a.lz", 2, "lowkey x = 1\n"),
            did_change("file:///a.lz", 3, "lowkey x = = 1\n"),
            notification("exit", Json::Null),
        ]);
        assert_eq!(diagnostics_in(&replies[0]).len(), 1);
        assert_eq!(
            replies[1]
                .get("params")
                .and_then(|p| p.get("version"))
                .and_then(Json::as_i64),
            Some(2)
        );
        assert!(diagnostics_in(&replies[1]).is_empty());
        assert_eq!(diagnostics_in(&replies[2]).len(), 1);
    }

    #[test]
    fn did_close_clears_diagnostics() {
        let (replies, _) = transcript(&[
            did_open("file:///a.lz", "lowkey = 1\n"),
            did_close("file:///a.lz"),
            notification("exit", Json::Null),
        ]);
        let close_reply = &replies[1];
        assert!(diagnostics_in(close_reply).is_empty());
    }
}
