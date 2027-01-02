//! `vibe` — VibeScript CLI toolchain (T62).
//!
//! Subcommands:
//! - `vibe check <file>`    — parse + type-check, print diagnostics
//! - `vibe fmt <file>`      — format source using the pretty printer
//! - `vibe eval <file> [fn] [args]` — parse + evaluate, print result
//! - `vibe translate <file> <locale>` — translate keywords to a locale
//! - `vibe repl`            — simple read-eval-print loop
//!
//! This is a zero-dependency CLI — it uses only vibe's own
//! libraries. No external crates, no networking, no filesystem writes.
//!
//! Reference: `docs/vibescript-full-impl-PLAN.md` §8.13 T62.

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use vibe::session::SourceSession;
use vibe::{
    check_program, eval_function, load_program, parse_program, Budget, Diagnostic, Env, LocalHost,
    Value,
};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("vibe — VibeScript CLI toolchain");
        eprintln!();
        eprintln!("Usage:");
        eprintln!("  vibe check <file>           Parse + type-check, print diagnostics");
        eprintln!("  vibe fmt <file>             Format source (pretty printer)");
        eprintln!("  vibe eval <file> [fn] [args] Parse + evaluate, print result");
        eprintln!("  vibe translate <file> <locale>  Translate keywords to a locale");
        eprintln!("  vibe repl                   Read-eval-print loop");
        eprintln!();
        eprintln!("Locales: en (English/canonical), zh (Chinese)");
        return ExitCode::from(1);
    }

    let cmd = &args[1];
    match cmd.as_str() {
        "check" => cmd_check(&args[2..]),
        "fmt" => cmd_fmt(&args[2..]),
        "eval" => cmd_eval(&args[2..]),
        "translate" => cmd_translate(&args[2..]),
        "repl" => cmd_repl(),
        "--help" | "-h" | "help" => {
            eprintln!("vibe — VibeScript CLI toolchain");
            eprintln!();
            eprintln!("Commands: check, fmt, eval, translate, repl");
            ExitCode::from(0)
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            eprintln!("run 'vibe --help' for usage");
            ExitCode::from(1)
        }
    }
}

fn read_file(path: &str) -> Result<String, ExitCode> {
    match fs::read_to_string(Path::new(path)) {
        Ok(src) => Ok(src),
        Err(e) => {
            eprintln!("error: cannot read {path}: {e}");
            Err(ExitCode::from(2))
        }
    }
}

fn cmd_check(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: poet check <file>");
        return ExitCode::from(1);
    }
    let src = match read_file(&args[0]) {
        Ok(s) => s,
        Err(code) => return code,
    };

    match parse_program(&src) {
        Ok(program) => match check_program(&program) {
            Ok(_) => {
                println!("ok: {} ({} items)", args[0], program.items.len());
                ExitCode::from(0)
            }
            Err(diag) => {
                print_diagnostic(&diag, &src);
                ExitCode::from(3)
            }
        },
        Err(diag) => {
            print_diagnostic(&diag, &src);
            ExitCode::from(3)
        }
    }
}

fn cmd_fmt(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: vibe fmt <file>");
        return ExitCode::from(1);
    }
    let src = match read_file(&args[0]) {
        Ok(s) => s,
        Err(code) => return code,
    };

    // Parse to verify validity, then re-emit.
    match parse_program(&src) {
        Ok(program) => {
            let formatted = vibe::project_program(&program, &vibe::ProjectOptions::default());
            print!("{formatted}");
            ExitCode::from(0)
        }
        Err(diag) => {
            print_diagnostic(&diag, &src);
            ExitCode::from(3)
        }
    }
}

fn cmd_eval(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: vibe eval <file> [fn] [args...]");
        return ExitCode::from(1);
    }
    let src = match read_file(&args[0]) {
        Ok(s) => s,
        Err(code) => return code,
    };

    let program = match load_program(&src) {
        Ok(p) => p,
        Err(diag) => {
            print_diagnostic(&diag, &src);
            return ExitCode::from(3);
        }
    };

    let fn_name = args.get(1).map(|s| s.as_str()).unwrap_or("main");
    let fn_args: Vec<Value> = args
        .get(2..)
        .unwrap_or(&[])
        .iter()
        .map(|s| Value::String(s.clone()))
        .collect();

    let mut host = LocalHost::default();
    let mut env = Env::default();
    match eval_function(&program, fn_name, fn_args, &mut host, &mut env) {
        Ok(val) => {
            print_value(&val, &mut io::stdout());
            println!();
            ExitCode::from(0)
        }
        Err(diag) => {
            print_diagnostic(&diag, &src);
            ExitCode::from(4)
        }
    }
}

fn cmd_translate(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!("usage: vibe translate <file> <locale>");
        eprintln!("locales: en, zh, es, ja, ar, hi, fr, de");
        return ExitCode::from(1);
    }
    let src = match read_file(&args[0]) {
        Ok(s) => s,
        Err(code) => return code,
    };
    let locale = &args[1];

    let registry = vibe::locale::LocaleRegistry::with_all_locales();
    let target = match locale.as_str() {
        "en" => vibe::locale::Locale::EN,
        "zh" => vibe::locale::Locale::ZH,
        "es" => vibe::locale::Locale::ES,
        "ja" => vibe::locale::Locale::JA,
        "ar" => vibe::locale::Locale::AR,
        "hi" => vibe::locale::Locale::HI,
        "fr" => vibe::locale::Locale::FR,
        "de" => vibe::locale::Locale::DE,
        _ => {
            eprintln!("unknown locale: {locale} (supported: en, zh, es, ja, ar, hi, fr, de)");
            return ExitCode::from(1);
        }
    };

    match vibe::translate::translate_source(&registry, &src, target) {
        Some(translated) => {
            print!("{translated}");
            ExitCode::from(0)
        }
        None => {
            eprintln!("no translation table for locale {locale}");
            ExitCode::from(5)
        }
    }
}

fn cmd_repl() -> ExitCode {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut stderr = io::stderr();
    run_repl_session(stdin.lock(), &mut stdout, &mut stderr)
}

/// Returns `true` when `src` has unclosed `{`, `(`, `[` delimiters, an unclosed
/// string literal, or an unclosed `/* ... */` block comment.
///
/// If a closing delimiter appears without a matching opener (negative depth),
/// returns `false` immediately so the parser can report the syntax error.
fn has_incomplete_delimiters(src: &str) -> bool {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ScanState {
        Code,
        LineComment,
        BlockComment,
        StringLit,
    }

    let bytes = src.as_bytes();
    let mut i = 0;
    let mut state = ScanState::Code;
    let mut braces: i32 = 0;
    let mut parens: i32 = 0;
    let mut brackets: i32 = 0;

    while i < bytes.len() {
        let b = bytes[i];
        match state {
            ScanState::Code => {
                if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    state = ScanState::LineComment;
                    i += 2;
                    continue;
                }
                if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    state = ScanState::BlockComment;
                    i += 2;
                    continue;
                }
                if b == b'"' {
                    state = ScanState::StringLit;
                    i += 1;
                    continue;
                }
                match b {
                    b'{' => braces += 1,
                    b'}' => {
                        braces -= 1;
                        if braces < 0 {
                            return false;
                        }
                    }
                    b'(' => parens += 1,
                    b')' => {
                        parens -= 1;
                        if parens < 0 {
                            return false;
                        }
                    }
                    b'[' => brackets += 1,
                    b']' => {
                        brackets -= 1;
                        if brackets < 0 {
                            return false;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            ScanState::LineComment => {
                if b == b'\n' {
                    state = ScanState::Code;
                }
                i += 1;
            }
            ScanState::BlockComment => {
                if b == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    state = ScanState::Code;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            ScanState::StringLit => {
                if b == b'\\' {
                    i += 2;
                } else if b == b'"' {
                    state = ScanState::Code;
                    i += 1;
                } else {
                    i += 1;
                }
            }
        }
    }

    state == ScanState::BlockComment
        || state == ScanState::StringLit
        || braces > 0
        || parens > 0
        || brackets > 0
}

fn run_repl_session<R: BufRead, W: Write, E: Write>(
    mut input: R,
    out: &mut W,
    err_out: &mut E,
) -> ExitCode {
    let mut host = LocalHost::default();
    let mut session = SourceSession::default();
    let mut buffer = String::new();
    let mut line_num = 1u32;

    writeln!(
        out,
        "vibe repl — VibeScript 0.1 (type :help for commands, :quit to exit)"
    )
    .ok();

    loop {
        if buffer.is_empty() {
            write!(out, "vibe:{line_num}> ").ok();
        } else {
            write!(out, "....:{line_num}> ").ok();
        }
        out.flush().ok();
        line_num += 1;

        let mut line = String::new();
        let n = match input.read_line(&mut line) {
            Ok(n) => n,
            Err(_) => break,
        };
        if n == 0 {
            if !buffer.trim().is_empty() {
                match session.submit(&buffer, &mut host, Budget::default()) {
                    Ok(res) => {
                        print_value(&res.value, out);
                        writeln!(out).ok();
                    }
                    Err(err) => write_diagnostic(&err.diagnostic, &buffer, err_out),
                }
            }
            break;
        }

        let trimmed = line.trim();
        if buffer.is_empty() {
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == ":quit" || trimmed == ":q" {
                break;
            }
            if trimmed == ":help" || trimmed == ":h" {
                writeln!(out, "Commands:").ok();
                writeln!(out, "  :help    Show this help").ok();
                writeln!(out, "  :cancel  Clear buffered multiline input").ok();
                writeln!(out, "  :quit    Exit the REPL").ok();
                writeln!(
                    out,
                    "  <src>    Evaluate declarations, statements, or expressions in a persistent session"
                )
                .ok();
                continue;
            }
        } else if trimmed == ":cancel" {
            buffer.clear();
            continue;
        } else if trimmed == ":quit" || trimmed == ":q" {
            break;
        }

        buffer.push_str(&line);
        if has_incomplete_delimiters(&buffer) {
            continue;
        }

        match session.submit(&buffer, &mut host, Budget::default()) {
            Ok(res) => {
                print_value(&res.value, out);
                writeln!(out).ok();
            }
            Err(err) => write_diagnostic(&err.diagnostic, &buffer, err_out),
        }
        buffer.clear();
    }

    ExitCode::from(0)
}

fn print_value(val: &Value, out: &mut impl Write) {
    match val {
        Value::Null => write!(out, "null").ok(),
        Value::Bool(b) => write!(out, "{b}").ok(),
        Value::I64(n) => write!(out, "{n}").ok(),
        Value::U64(n) => write!(out, "{n}").ok(),
        Value::F64(n) => write!(out, "{n}").ok(),
        Value::String(s) => write!(out, "\"{s}\"").ok(),
        Value::Iri(s) => write!(out, "<{s}>").ok(),
        Value::Enum(e)
            if e.enum_name == "Option" && e.variant_name == "None" && e.payload.is_empty() =>
        {
            write!(out, "None").ok()
        }
        Value::Enum(e)
            if e.enum_name == "Option" && e.variant_name == "Some" && e.payload.len() == 1 =>
        {
            write!(out, "Some(").ok();
            print_value(&e.payload[0], out);
            write!(out, ")").ok()
        }
        _ => write!(out, "{val:?}").ok(),
    };
}

fn print_diagnostic(diag: &Diagnostic, src: &str) {
    write_diagnostic(diag, src, &mut io::stderr());
}

fn write_diagnostic(diag: &Diagnostic, src: &str, err_out: &mut impl Write) {
    // Span uses byte offsets. Find the line containing the start.
    let start = diag.span.start as usize;
    let line_start = src[..start.min(src.len())]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let line_end = src[start.min(src.len())..]
        .find('\n')
        .map(|i| start + i)
        .unwrap_or(src.len());
    let line = &src[line_start..line_end.min(src.len())];
    let col = start - line_start;
    writeln!(
        err_out,
        "error: {} (byte {}, col {})",
        diag.message,
        start,
        col + 1
    )
    .ok();
    writeln!(err_out, "  | {line}").ok();
    writeln!(err_out, "  | {}^", " ".repeat(col)).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_delimiter_tracking_ignores_strings_and_comments() {
        assert!(has_incomplete_delimiters("fn add(a: i64, b: i64) -> i64 {"));
        assert!(has_incomplete_delimiters("let xs = [1, 2,"));
        assert!(has_incomplete_delimiters("let y = (1 + 2"));
        assert!(!has_incomplete_delimiters(r#"let s = "{([";"#));
        assert!(!has_incomplete_delimiters("let x = 1; // unclosed { in comment\n"));
        assert!(has_incomplete_delimiters("/* unclosed block { comment"));
        assert!(!has_incomplete_delimiters("/* { */ let x = 1;"));
    }

    #[test]
    fn repl_persists_bindings_and_buffers_multiline_functions() {
        let script = "\
let mut base: i64 = 10;
fn bump(x: i64) -> i64 {
    // brace in comment: {
    let label = \"{\";
    if label == \"{\" {
        return x + 5;
    }
    return x;
}
base = bump(base);
base * 2
:quit
";
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_repl_session(script.as_bytes(), &mut out, &mut err);
        assert_eq!(code, ExitCode::from(0));
        assert!(
            err.is_empty(),
            "unexpected repl error: {}",
            String::from_utf8_lossy(&err)
        );
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.contains("30\n"), "expected final result 30 in:\n{text}");
    }
}
