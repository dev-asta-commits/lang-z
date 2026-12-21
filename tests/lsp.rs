//! End-to-end test: drive the real `langz-lsp` binary over stdio with a
//! scripted JSON-RPC transcript and inspect the framed replies.

use std::io::Write;
use std::process::{Command, Stdio};

fn frame(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

/// Runs the transcript through the binary and returns `(exit_code, stdout)`.
fn run_session(messages: &[String]) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_langz-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to launch langz-lsp");

    {
        let stdin = child.stdin.as_mut().expect("stdin piped");
        for message in messages {
            stdin.write_all(&frame(message)).expect("write message");
        }
    }
    // Drop stdin so the server sees EOF if it does not exit on its own.
    drop(child.stdin.take());

    let output = child.wait_with_output().expect("wait for langz-lsp");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;
const SHUTDOWN: &str = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}"#;
const EXIT: &str = r#"{"jsonrpc":"2.0","method":"exit","params":null}"#;

#[test]
fn completes_lifecycle_and_reports_capabilities() {
    let (code, stdout) = run_session(&[
        INITIALIZE.to_string(),
        INITIALIZED.to_string(),
        SHUTDOWN.to_string(),
        EXIT.to_string(),
    ]);
    assert_eq!(code, 0, "clean shutdown should exit 0");
    assert!(
        stdout.contains(r#""name":"langz-lsp""#),
        "missing serverInfo: {stdout}"
    );
    assert!(
        stdout.contains(r#""change":1"#),
        "should advertise full sync: {stdout}"
    );
    assert!(
        stdout.contains(r#""positionEncoding":"utf-16""#),
        "missing position encoding: {stdout}"
    );
}

#[test]
fn invalid_document_publishes_a_located_diagnostic() {
    let did_open = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///bad.lz","languageId":"langz","version":1,"text":"lowkey = 1\n"}}}"#;
    let (_, stdout) = run_session(&[
        INITIALIZE.to_string(),
        did_open.to_string(),
        EXIT.to_string(),
    ]);
    assert!(
        stdout.contains(r#""method":"textDocument/publishDiagnostics""#),
        "missing diagnostics notification: {stdout}"
    );
    assert!(
        stdout.contains(r#""source":"langz""#),
        "missing diagnostic source: {stdout}"
    );
    assert!(
        stdout.contains(r#""severity":1"#),
        "diagnostic should be an error: {stdout}"
    );
}

#[test]
fn valid_document_publishes_empty_diagnostics() {
    let did_open = r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///ok.lz","languageId":"langz","version":1,"text":"lowkey x = 1\nyap(x)\n"}}}"#;
    let (_, stdout) = run_session(&[
        INITIALIZE.to_string(),
        did_open.to_string(),
        EXIT.to_string(),
    ]);
    assert!(
        stdout.contains(r#""diagnostics":[]"#),
        "valid file should publish no diagnostics: {stdout}"
    );
}
