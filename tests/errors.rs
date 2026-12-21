//! Negative tests: every error category produces the expected message, and
//! rendered diagnostics point at the right place.

use langz::{parse, ErrorKind};

fn parse_msg(src: &str) -> String {
    parse(src).expect_err("expected a parse error").message
}

#[test]
fn lex_errors() {
    let err = langz::lexer::tokenize("lowkey x = @").unwrap_err();
    assert_eq!(err.kind, ErrorKind::Lex);
    assert_eq!(err.message, "unknown character `@`");
    assert_eq!(err.span.col, 12);
    assert!(langz::lexer::tokenize("\"abc")
        .unwrap_err()
        .message
        .starts_with("unterminated string"));
}

#[test]
fn parse_error_categories() {
    assert_eq!(
        parse_msg("lowkey = 1"),
        "expected a variable name but found `=`"
    );
    assert_eq!(
        parse_msg("vibe (x) {}"),
        "expected a function name after `vibe` but found `(`"
    );
    assert_eq!(
        parse_msg("vibe f(1) {}"),
        "expected a parameter name but found number"
    );
    assert_eq!(
        parse_msg("sus 1 { slay(1)"),
        "expected `}` but found end of file"
    );
    assert_eq!(
        parse_msg("slay(1 2)"),
        "expected `)` or `,` in argument list but found number"
    );
    assert_eq!(parse_msg("bet 1"), "can't `bet` outside a vibe");
    assert_eq!(parse_msg("yeet"), "`yeet` only works inside a `spam` loop");
}

#[test]
fn render_shows_location_and_caret() {
    let src = "lowkey x = 1\nlowkey y = (2 + \nslay(y)\n";
    let err = parse(src).unwrap_err();
    let rendered = err.render("bad.lz", src);
    assert!(rendered.starts_with("oof 💀 "), "{rendered}");
    assert!(rendered.contains("--> bad.lz:2:"), "{rendered}");
    assert!(rendered.contains("lowkey y = (2 + "), "{rendered}");
    assert!(rendered.lines().last().unwrap().contains('^'), "{rendered}");
}

#[test]
fn render_runtime_uses_bruh_prefix() {
    let mut out = Vec::new();
    let src = "slay(1 / 0)\n";
    let err = langz::run_source(src, &mut out).unwrap_err();
    let rendered = err.render("x.lz", src);
    assert!(rendered.starts_with("bruh 💀 can't divide by zero"));
    assert!(rendered.contains("^"));
}
