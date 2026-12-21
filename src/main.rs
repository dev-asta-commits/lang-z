//! `langz` command-line entry point: `run`, `repl`, `check`, `lex`.

use langz::lexer::tokenize;
use langz::{parse, Interpreter, LangzError};
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

const USAGE: &str = "\
langz — a Gen-Z-flavored language 💅

USAGE:
    langz run <file.lz>     run a program
    langz check <file.lz>   parse only, report errors
    langz lex <file.lz>     dump tokens (debugging)
    langz repl              interactive prompt (`:quit` to exit)
    langz --help | --version

Exit codes: 0 success, 1 error.";

/// Big stack so deep (but legal) recursion does not overflow the Rust stack.
const STACK_SIZE: usize = 256 * 1024 * 1024;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || real_main(&args));
    match worker {
        Ok(handle) => match handle.join() {
            Ok(code) => ExitCode::from(code),
            Err(_) => ExitCode::from(1),
        },
        Err(e) => {
            eprintln!("couldn't start interpreter thread: {e}");
            ExitCode::from(1)
        }
    }
}

fn real_main(args: &[String]) -> u8 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help"] | ["-h"] | ["help"] => {
            println!("{USAGE}");
            0
        }
        ["--version"] | ["-V"] => {
            println!("langz {}", env!("CARGO_PKG_VERSION"));
            0
        }
        ["run", file] => with_source(file, |src| run_file(file, src)),
        ["check", file] => with_source(file, |src| check_file(file, src)),
        ["lex", file] => with_source(file, |src| lex_file(file, src)),
        ["repl"] => repl(),
        _ => {
            eprintln!("didn't get that, bestie\n\n{USAGE}");
            1
        }
    }
}

fn with_source(file: &str, f: impl FnOnce(&str) -> u8) -> u8 {
    match std::fs::read_to_string(file) {
        Ok(src) => f(&src),
        Err(e) => {
            eprintln!("oof 💀 couldn't read `{file}`: {e}");
            1
        }
    }
}

fn report(err: &LangzError, file: &str, src: &str) -> u8 {
    eprint!("{}", err.render(file, src));
    1
}

fn run_file(file: &str, src: &str) -> u8 {
    match langz::run_source(src, io::stdout().lock()) {
        Ok(()) => 0,
        Err(e) => report(&e, file, src),
    }
}

fn check_file(file: &str, src: &str) -> u8 {
    match parse(src) {
        Ok(_) => {
            println!("no cap, {file} parses fine");
            0
        }
        Err(e) => report(&e, file, src),
    }
}

fn lex_file(file: &str, src: &str) -> u8 {
    match tokenize(src) {
        Ok(tokens) => {
            for t in tokens {
                println!("{:>4}:{:<3} {:?}", t.span.line, t.span.col, t.kind);
            }
            0
        }
        Err(e) => report(&e, file, src),
    }
}

/// True when a parse error was caused by running out of input (so the REPL should keep reading).
fn needs_more_input(err: &LangzError, src: &str) -> bool {
    err.kind == langz::ErrorKind::Parse && err.span.start >= src.chars().count()
}

fn repl() -> u8 {
    println!("langz repl — type `:quit` to bounce 👋");
    let stdin = io::stdin();
    let mut lines = stdin.lock();
    let mut interp = Interpreter::new(io::stdout());
    let mut buffer = String::new();

    loop {
        let prompt = if buffer.is_empty() {
            "langz> "
        } else {
            "  ...> "
        };
        print!("{prompt}");
        let _ = io::stdout().flush();

        let mut line = String::new();
        match lines.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("oof 💀 couldn't read input: {e}");
                return 1;
            }
        }
        if buffer.is_empty() && matches!(line.trim(), ":quit" | ":q") {
            break;
        }
        buffer.push_str(&line);

        match parse(&buffer) {
            Ok(program) => {
                if let Err(e) = interp.run(&program) {
                    eprint!("{}", e.render("<repl>", &buffer));
                }
                buffer.clear();
            }
            Err(e) if needs_more_input(&e, &buffer) => continue,
            Err(e) => {
                eprint!("{}", e.render("<repl>", &buffer));
                buffer.clear();
            }
        }
    }
    0
}
