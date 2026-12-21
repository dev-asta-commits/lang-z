//! Runs every `examples/*.lz` through the real binary and compares stdout to
//! the matching `examples/*.expected` file.

use std::path::Path;
use std::process::Command;

fn run_example(name: &str) -> (i32, String, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new(env!("CARGO_BIN_EXE_langz"))
        .arg("run")
        .arg(root.join("examples").join(format!("{name}.lz")))
        .output()
        .expect("failed to launch langz");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn check_example(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let expected = std::fs::read_to_string(root.join("examples").join(format!("{name}.expected")))
        .expect("missing .expected file");
    let (code, stdout, stderr) = run_example(name);
    assert_eq!(code, 0, "{name} failed: {stderr}");
    assert_eq!(stdout, expected, "stdout mismatch for {name}");
}

#[test]
fn hello_example() {
    check_example("hello");
}

#[test]
fn fib_example() {
    check_example("fib");
}

#[test]
fn fizzbuzz_example() {
    check_example("fizzbuzz");
}

#[test]
fn runtime_error_exits_one_with_diagnostic() {
    let dir = std::env::temp_dir().join(format!("langz-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("boom.lz");
    std::fs::write(&file, "yap(1)\nyap(nope)\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_langz"))
        .arg("run")
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "1\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("bruh 💀 undefined variable `nope`"),
        "{stderr}"
    );
    assert!(stderr.contains("boom.lz:2:5"), "{stderr}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn help_and_check() {
    let help = Command::new(env!("CARGO_BIN_EXE_langz"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("USAGE"));

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let check = Command::new(env!("CARGO_BIN_EXE_langz"))
        .arg("check")
        .arg(root.join("examples/fib.lz"))
        .output()
        .unwrap();
    assert!(check.status.success());
}

#[test]
fn run_reads_user_input_from_stdin() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = std::env::temp_dir().join(format!("langz-input-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("greet.lz");
    std::fs::write(&file, "lowkey n = num(ask(\"how old? \"))\nyap(n * 2)\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_langz"))
        .arg("run")
        .arg(&file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"21\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "how old? 42\n");
    std::fs::remove_dir_all(&dir).ok();
}
