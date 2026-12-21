//! Interpreter semantics: one test per construct / rule.

use langz::{run_source, ErrorKind, LangzError};

/// Runs `src` and returns its stdout as a String, panicking on error.
fn output(src: &str) -> String {
    let mut buf = Vec::new();
    run_source(src, &mut buf).unwrap_or_else(|e| panic!("unexpected error: {e}"));
    String::from_utf8(buf).unwrap()
}

/// Runs `src` expecting a runtime error.
fn runtime_err(src: &str) -> LangzError {
    let mut buf = Vec::new();
    let err = run_source(src, &mut buf).expect_err("expected an error");
    assert_eq!(err.kind, ErrorKind::Runtime, "wrong kind: {err}");
    err
}

#[test]
fn print_joins_args_with_spaces() {
    assert_eq!(
        output("slay(1, \"two\", no cap, ghost)\n"),
        "1 two no cap ghost\n"
    );
}

#[test]
fn number_display_drops_trailing_zero() {
    assert_eq!(output("slay(2.0 * 3)\nslay(7 / 2)\n"), "6\n3.5\n");
}

#[test]
fn arithmetic_precedence_and_modulo() {
    assert_eq!(output("slay(1 + 2 * 3, 10 % 4, -2 * -3)\n"), "7 2 6\n");
}

#[test]
fn string_concat_and_len() {
    assert_eq!(
        output("slay(\"ab\" + \"cd\", len(\"héllo\"))\n"),
        "abcd 5\n"
    );
}

#[test]
fn comparisons_on_numbers_and_strings() {
    assert_eq!(
        output("slay(1 < 2, 2 <= 2, 3 > 4, \"a\" < \"b\")\n"),
        "no cap no cap cap no cap\n"
    );
}

#[test]
fn equality_across_types_is_false_not_error() {
    assert_eq!(
        output("slay(1 == \"1\", ghost == ghost, cap != no cap)\n"),
        "cap no cap no cap\n"
    );
}

#[test]
fn truthiness_only_cap_and_ghost_are_falsy() {
    let src = "sus 0 { slay(\"zero ok\") }\nsus \"\" { slay(\"empty ok\") }\nsus ghost { slay(\"no\") } nah { slay(\"ghost falsy\") }\nsus cap { slay(\"no\") } nah { slay(\"cap falsy\") }\n";
    assert_eq!(output(src), "zero ok\nempty ok\nghost falsy\ncap falsy\n");
}

#[test]
fn logical_ops_short_circuit() {
    // The right side would divide by zero if evaluated.
    let src = "slay(cap && 1 / 0 == 1, no cap || 1 / 0 == 1)\n";
    assert_eq!(output(src), "cap no cap\n");
}

#[test]
fn logical_ops_yield_bools() {
    // 0 is truthy in langz, so `0 || ghost` is true.
    assert_eq!(
        output("slay(1 && \"x\", 0 || ghost, cap && 1)\n"),
        "no cap no cap cap\n"
    );
}

#[test]
fn unary_not_and_negation() {
    assert_eq!(output("slay(!cap, !0, -(3 - 5))\n"), "no cap cap 2\n");
}

#[test]
fn lowkey_can_be_reassigned_and_defaults_to_ghost() {
    assert_eq!(output("lowkey x\nslay(x)\nx = 5\nslay(x)\n"), "ghost\n5\n");
}

#[test]
fn highkey_cannot_be_reassigned() {
    let err = runtime_err("highkey x = 1\nx = 2\n");
    assert_eq!(
        err.message,
        "can't reassign highkey `x`, use lowkey if it needs to change"
    );
    assert_eq!(err.span.line, 2);
}

#[test]
fn assign_to_undeclared_is_error() {
    let err = runtime_err("y = 2\n");
    assert_eq!(
        err.message,
        "undefined variable `y`, declare it with `lowkey` first"
    );
}

#[test]
fn undefined_variable_error_has_span() {
    let err = runtime_err("slay(nope)\n");
    assert_eq!(err.message, "undefined variable `nope`");
    assert_eq!((err.span.line, err.span.col), (1, 6));
}

#[test]
fn if_else_chain() {
    let src = "lowkey n = 2\nsus n == 1 { slay(\"one\") } nah sus n == 2 { slay(\"two\") } nah { slay(\"many\") }\n";
    assert_eq!(output(src), "two\n");
}

#[test]
fn while_with_break() {
    let src = "lowkey i = 0\nspam no cap {\n i = i + 1\n sus i == 3 {\n  yeet\n }\n}\nslay(i)\n";
    assert_eq!(output(src), "3\n");
}

#[test]
fn block_scope_shadows_and_restores() {
    let src = "lowkey x = 1\n{\n lowkey x = 2\n slay(x)\n}\nslay(x)\n";
    assert_eq!(output(src), "2\n1\n");
}

#[test]
fn assignment_inside_block_updates_outer_lowkey() {
    let src = "lowkey x = 1\nsus no cap {\n x = 9\n}\nslay(x)\n";
    assert_eq!(output(src), "9\n");
}

#[test]
fn functions_and_return() {
    let src = "vibe add(a, b) {\n bet a + b\n}\nslay(add(2, 3))\nvibe noop() {\n}\nslay(noop())\n";
    assert_eq!(output(src), "5\nghost\n");
}

#[test]
fn recursion_fib() {
    let src = "vibe fib(n) {\n sus n < 2 {\n  bet n\n }\n bet fib(n - 1) + fib(n - 2)\n}\nslay(fib(15))\n";
    assert_eq!(output(src), "610\n");
}

#[test]
fn return_from_inside_loop() {
    let src = "vibe find() {\n lowkey i = 0\n spam no cap {\n  sus i == 4 {\n   bet i\n  }\n  i = i + 1\n }\n}\nslay(find())\n";
    assert_eq!(output(src), "4\n");
}

#[test]
fn closures_capture_defining_scope() {
    let src = "vibe make(start) {\n lowkey count = start\n vibe next() {\n  count = count + 1\n  bet count\n }\n bet next\n}\nhighkey c = make(10)\nslay(c())\nslay(c())\n";
    assert_eq!(output(src), "11\n12\n");
}

#[test]
fn functions_are_values() {
    let src =
        "vibe twice(f, x) {\n bet f(f(x))\n}\nvibe inc(n) {\n bet n + 1\n}\nslay(twice(inc, 5))\n";
    assert_eq!(output(src), "7\n");
}

#[test]
fn function_can_call_later_defined_global() {
    let src = "vibe a() {\n bet b() + 1\n}\nvibe b() {\n bet 41\n}\nslay(a())\n";
    assert_eq!(output(src), "42\n");
}

#[test]
fn arity_mismatch_error() {
    let err = runtime_err("vibe f(a, b) {\n bet a\n}\nf(1)\n");
    assert_eq!(err.message, "`f` expects 2 args but got 1");
}

#[test]
fn calling_non_function_error() {
    let err = runtime_err("lowkey x = 3\nx()\n");
    assert_eq!(err.message, "can't call a number, only vibes can be called");
}

#[test]
fn division_by_zero_error() {
    let err = runtime_err("slay(1 / 0)\n");
    assert_eq!(err.message, "can't divide by zero, bestie");
    assert_eq!(err.span.col, 6);
}

#[test]
fn modulo_by_zero_error() {
    assert_eq!(
        runtime_err("slay(1 % 0)\n").message,
        "can't divide by zero, bestie"
    );
}

#[test]
fn type_mismatch_errors() {
    assert_eq!(
        runtime_err("slay(1 + \"a\")\n").message,
        "can't add a number and a string"
    );
    assert_eq!(
        runtime_err("slay(\"a\" - 1)\n").message,
        "can't subtract a string and a number"
    );
    assert_eq!(
        runtime_err("slay(-\"a\")\n").message,
        "can't negate a string"
    );
    assert_eq!(
        runtime_err("slay(\"a\" < 1)\n").message,
        "can't compare a string and a number"
    );
}

#[test]
fn len_type_error() {
    assert_eq!(
        runtime_err("slay(len(3))\n").message,
        "`len` wants a string, got number"
    );
}

#[test]
fn builtin_arity_error() {
    assert_eq!(
        runtime_err("len()\n").message,
        "`len` expects 1 arg but got 0"
    );
}

#[test]
fn stack_overflow_is_clean_error() {
    // Needs the same big stack the CLI uses; the default test thread (2 MB) is too small
    // for MAX_CALL_DEPTH frames of a tree-walker.
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            let err = runtime_err("vibe r(n) {\n bet r(n + 1)\n}\nr(0)\n");
            assert_eq!(err.message, "stack too thicc, too many nested vibes");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn repl_style_persistence_across_runs() {
    use langz::{parse, Interpreter};
    let mut interp = Interpreter::new(Vec::new());
    interp.run(&parse("lowkey x = 1\n").unwrap()).unwrap();
    interp.run(&parse("x = x + 41\n").unwrap()).unwrap();
    interp.run(&parse("slay(x)\n").unwrap()).unwrap();
}

#[test]
fn grouping_and_bare_block_are_exercised() {
    assert_eq!(output("slay((1 + 2) * 3)\n"), "9\n");
    assert_eq!(output("{\n lowkey inner = 7\n slay(inner)\n}\n"), "7\n");
}
