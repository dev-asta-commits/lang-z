//! `ask` and `num`: reading user input and converting it.

use langz::{parse, Interpreter, LangzError};
use std::collections::VecDeque;

/// Runs `src` with the given input lines queued for `ask`; returns stdout.
fn run_with_input(src: &str, lines: &[&str]) -> Result<String, LangzError> {
    let mut queue: VecDeque<String> = lines.iter().map(|s| s.to_string()).collect();
    let input = Box::new(move || Ok(queue.pop_front()));
    let mut interp = Interpreter::with_input(Vec::new(), input);
    interp.run(&parse(src)?)?;
    Ok(String::from_utf8(interp.into_output()).unwrap())
}

#[test]
fn ask_reads_a_line_as_string() {
    let out = run_with_input("lowkey name = ask()\nyap(\"hi \" + name)\n", &["Asta"]).unwrap();
    assert_eq!(out, "hi Asta\n");
}

#[test]
fn ask_prints_prompt_without_newline() {
    let out = run_with_input("lowkey n = ask(\"age? \")\nyap(n)\n", &["42"]).unwrap();
    assert_eq!(out, "age? 42\n");
}

#[test]
fn ask_returns_ghost_at_end_of_input() {
    let out = run_with_input("yap(ask())\n", &[]).unwrap();
    assert_eq!(out, "ghost\n");
}

#[test]
fn ask_then_num_does_arithmetic() {
    let src = "lowkey a = num(ask(\"a? \"))\nlowkey b = num(ask(\"b? \"))\nyap(a + b)\n";
    assert_eq!(run_with_input(src, &["2", " 3.5 "]).unwrap(), "a? b? 5.5\n");
}

#[test]
fn num_accepts_numbers_and_rejects_junk() {
    assert_eq!(run_with_input("yap(num(7))\n", &[]).unwrap(), "7\n");
    let err = run_with_input("num(\"abc\")\n", &[]).unwrap_err();
    assert_eq!(err.message, "can't turn \"abc\" into a number");
    assert_eq!(err.span.col, 1);
}

#[test]
fn num_rejects_non_finite_and_wrong_types() {
    assert!(run_with_input("num(\"inf\")\n", &[]).is_err());
    assert!(run_with_input("num(\"NaN\")\n", &[]).is_err());
    let err = run_with_input("num(no cap)\n", &[]).unwrap_err();
    assert_eq!(err.message, "`num` wants a string, got bool");
}

#[test]
fn ask_arity_error() {
    let err = run_with_input("ask(1, 2)\n", &[]).unwrap_err();
    assert_eq!(err.message, "`ask` expects 0 or 1 args but got 2");
}

#[test]
fn ask_in_loop_until_done() {
    let src = "lowkey total = 0\nlowkey line = ask()\nspam line != \"done\" {\n total = total + num(line)\n line = ask()\n}\nyap(total)\n";
    assert_eq!(
        run_with_input(src, &["1", "2", "3", "done"]).unwrap(),
        "6\n"
    );
}
