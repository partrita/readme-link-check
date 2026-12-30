//! Command-line interface for readme-link-check.
//!
//! Argparse-compatible behaviour: same options, verbatim help texts, error messages and
//! exit codes as v0.1.0. Long options must be spelled out in full.

use crate::checker::{collect_markdown_files, default_root, Checker};
use crate::fsutil;
use crate::helptext::{CHECK_HELP, RULES_HELP, TOP_HELP, VERSION_HELP};
use crate::pytext::{normalise_path, py_repr_str};
use crate::render;
use crate::{TOOL_NAME, VERSION};
use std::io::Write;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAIL: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

fn stdout_write(text: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

fn stderr_write(text: &str) {
    let mut err = std::io::stderr();
    let _ = err.write_all(text.as_bytes());
    let _ = err.flush();
}

fn usage_error(message: &str) -> i32 {
    // Argparse parse errors carry the "Try ... --help" hint.
    stderr_write(&format!(
        "{TOOL_NAME}: error: {message}\nTry '{TOOL_NAME} --help'.\n"
    ));
    EXIT_USAGE
}

fn runtime_error(message: &str) -> i32 {
    // CheckError (missing path, bad --root, unwritable --output, unreadable file): no hint line.
    stderr_write(&format!("{TOOL_NAME}: error: {message}\n"));
    EXIT_USAGE
}

fn is_negative_number(tok: &str) -> bool {
    let Some(body) = tok.strip_prefix('-') else {
        return false;
    };
    if !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some((int_part, frac)) = body.split_once('.') {
        return int_part.bytes().all(|b| b.is_ascii_digit())
            && !frac.is_empty()
            && frac.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn is_option_like(tok: &str) -> bool {
    tok.starts_with('-') && tok != "-" && !is_negative_number(tok)
}

fn take_value(
    args: &[String],
    i: &mut usize,
    inline: Option<String>,
    display: &str,
) -> Result<String, String> {
    if let Some(v) = inline {
        return Ok(v);
    }
    if *i + 1 >= args.len() {
        return Err(format!("argument {display}: expected one argument"));
    }
    let next = &args[*i + 1];
    if is_option_like(next) {
        return Err(format!("argument {display}: expected one argument"));
    }
    *i += 1;
    Ok(next.clone())
}

fn check_choice(value: &str, display: &str, choices: &str, allowed: &[&str]) -> Result<(), String> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "argument {display}: invalid choice: '{value}' (choose from {choices})"
        ))
    }
}

struct CheckArgs {
    paths: Vec<String>,
    fmt: String,
    fail_on: String,
    ignore: Vec<String>,
    output: Option<String>,
    root: Option<String>,
}

enum ParseOutcome<T> {
    Args(T),
    Help,
    Error(String),
}

fn parse_check(sub: &[String], extras: &mut Vec<String>) -> ParseOutcome<CheckArgs> {
    let mut paths: Vec<String> = Vec::new();
    let mut fmt = "text".to_string();
    let mut fail_on = "high".to_string();
    let mut ignore: Vec<String> = Vec::new();
    let mut output: Option<String> = None;
    let mut root: Option<String> = None;
    let mut after_ddash = false;
    let mut positional_taken = false;
    let mut in_positional_run = false;
    let mut i = 0usize;
    while i < sub.len() {
        let tok = &sub[i];
        if !after_ddash {
            if tok == "--" {
                after_ddash = true;
                in_positional_run = false;
                i += 1;
                continue;
            }
            if tok == "-h" || tok == "--help" {
                stdout_write(CHECK_HELP);
                return ParseOutcome::Help;
            }
            let (name, inline) = if tok.starts_with("--") {
                match tok.split_once('=') {
                    Some((n, v)) => (n.to_string(), Some(v.to_string())),
                    None => (tok.clone(), None),
                }
            } else {
                (tok.clone(), None)
            };
            match name.as_str() {
                "--format" => {
                    let value = match take_value(sub, &mut i, inline, "--format") {
                        Ok(v) => v,
                        Err(msg) => return ParseOutcome::Error(msg),
                    };
                    if let Err(msg) = check_choice(
                        &value,
                        "--format",
                        "text, json, markdown",
                        &["text", "json", "markdown"],
                    ) {
                        return ParseOutcome::Error(msg);
                    }
                    fmt = value;
                    in_positional_run = false;
                    i += 1;
                    continue;
                }
                "--fail-on" => {
                    let value = match take_value(sub, &mut i, inline, "--fail-on") {
                        Ok(v) => v,
                        Err(msg) => return ParseOutcome::Error(msg),
                    };
                    if let Err(msg) = check_choice(
                        &value,
                        "--fail-on",
                        "high, medium, low",
                        &["high", "medium", "low"],
                    ) {
                        return ParseOutcome::Error(msg);
                    }
                    fail_on = value;
                    in_positional_run = false;
                    i += 1;
                    continue;
                }
                "--ignore" => {
                    let value = match take_value(sub, &mut i, inline, "--ignore") {
                        Ok(v) => v,
                        Err(msg) => return ParseOutcome::Error(msg),
                    };
                    ignore.push(value);
                    in_positional_run = false;
                    i += 1;
                    continue;
                }
                "--output" => {
                    let value = match take_value(sub, &mut i, inline, "--output") {
                        Ok(v) => v,
                        Err(msg) => return ParseOutcome::Error(msg),
                    };
                    output = Some(value);
                    in_positional_run = false;
                    i += 1;
                    continue;
                }
                "--root" => {
                    let value = match take_value(sub, &mut i, inline, "--root") {
                        Ok(v) => v,
                        Err(msg) => return ParseOutcome::Error(msg),
                    };
                    root = Some(value);
                    in_positional_run = false;
                    i += 1;
                    continue;
                }
                _ => {}
            }
            if is_option_like(tok) {
                extras.push(tok.clone());
                in_positional_run = false;
                i += 1;
                continue;
            }
        }
        if !positional_taken {
            positional_taken = true;
            in_positional_run = true;
            paths.push(tok.clone());
        } else if in_positional_run {
            paths.push(tok.clone());
        } else {
            extras.push(tok.clone());
        }
        i += 1;
    }
    ParseOutcome::Args(CheckArgs {
        paths,
        fmt,
        fail_on,
        ignore,
        output,
        root,
    })
}

fn parse_rules(sub: &[String], extras: &mut Vec<String>) -> ParseOutcome<String> {
    let mut fmt = "text".to_string();
    let mut after_ddash = false;
    let mut i = 0usize;
    while i < sub.len() {
        let tok = &sub[i];
        if !after_ddash {
            if tok == "--" {
                after_ddash = true;
                i += 1;
                continue;
            }
            if tok == "-h" || tok == "--help" {
                stdout_write(RULES_HELP);
                return ParseOutcome::Help;
            }
            let (name, inline) = if tok.starts_with("--") {
                match tok.split_once('=') {
                    Some((n, v)) => (n.to_string(), Some(v.to_string())),
                    None => (tok.clone(), None),
                }
            } else {
                (tok.clone(), None)
            };
            if name == "--format" {
                let value = match take_value(sub, &mut i, inline, "--format") {
                    Ok(v) => v,
                    Err(msg) => return ParseOutcome::Error(msg),
                };
                if let Err(msg) = check_choice(
                    &value,
                    "--format",
                    "text, json, markdown",
                    &["text", "json", "markdown"],
                ) {
                    return ParseOutcome::Error(msg);
                }
                fmt = value;
                i += 1;
                continue;
            }
            if is_option_like(tok) {
                extras.push(tok.clone());
                i += 1;
                continue;
            }
        }
        extras.push(tok.clone());
        i += 1;
    }
    ParseOutcome::Args(fmt)
}

fn parse_version(sub: &[String], extras: &mut Vec<String>) -> ParseOutcome<()> {
    for tok in sub {
        if tok == "-h" || tok == "--help" {
            stdout_write(VERSION_HELP);
            return ParseOutcome::Help;
        }
        extras.push(tok.clone());
    }
    ParseOutcome::Args(())
}

fn emit(text: &str, output: Option<&str>, label: &str) -> Result<(), String> {
    match output {
        Some(path) => match std::fs::write(path, text.as_bytes()) {
            Ok(_) => {
                stderr_write(&format!("{TOOL_NAME}: wrote {label} to {path}\n"));
                Ok(())
            }
            Err(exc) => Err(format!(
                "cannot write output file {}: {}",
                py_repr_str(path),
                fsutil::strerror(&exc)
            )),
        },
        None => {
            stdout_write(text);
            Ok(())
        }
    }
}

fn run_check(args: CheckArgs) -> Result<i32, String> {
    let raw_paths: Vec<String> = if args.paths.is_empty() {
        vec![".".to_string()]
    } else {
        args.paths.clone()
    };
    let files = collect_markdown_files(&raw_paths)?;
    let root = match &args.root {
        Some(root) => {
            let normal = normalise_path(root);
            if !fsutil::is_dir(&normal) {
                return Err(format!("--root {root}: no such directory"));
            }
            normal
        }
        None => default_root(&raw_paths, &files),
    };
    let resolved_root = fsutil::resolve(&root);
    let cwd = fsutil::cwd();
    let display_root = if resolved_root == cwd {
        ".".to_string()
    } else if let Some(rel) = fsutil::relative_to(&cwd, &resolved_root) {
        rel
    } else {
        resolved_root.clone()
    };
    let mut checker = Checker::new(
        &root,
        &args.fail_on,
        args.ignore.clone(),
        Some(&display_root),
    );
    let result = checker.check(&files)?;
    let text = match args.fmt.as_str() {
        "markdown" => render::render_markdown(&result),
        "json" => render::render_json(&result),
        _ => render::render_text(&result),
    };
    emit(
        &text,
        args.output.as_deref(),
        &format!("{} finding(s) report", result.findings.len()),
    )?;
    Ok(if result.passed() { EXIT_OK } else { EXIT_FAIL })
}

pub fn run(args: &[String]) -> i32 {
    let mut idx = 0usize;
    let mut pending: Vec<String> = Vec::new();
    while idx < args.len() {
        let tok = &args[idx];
        if tok == "-h" || tok == "--help" {
            stdout_write(TOP_HELP);
            return EXIT_OK;
        }
        if tok == "--version" {
            stdout_write(&format!("{TOOL_NAME} {VERSION}\n"));
            return EXIT_OK;
        }
        if tok == "--" {
            idx += 1;
            break;
        }
        if is_option_like(tok) {
            pending.push(tok.clone());
            idx += 1;
            continue;
        }
        break;
    }
    if idx >= args.len() {
        return usage_error("the following arguments are required: COMMAND");
    }
    let command = args[idx].clone();
    let sub: Vec<String> = args[idx + 1..].to_vec();
    if !matches!(command.as_str(), "check" | "rules" | "version") {
        return usage_error(&format!(
            "argument COMMAND: invalid choice: '{command}' (choose from check, rules, version)"
        ));
    }
    let mut extras = pending;
    let outcome: Result<i32, String> = match command.as_str() {
        "check" => match parse_check(&sub, &mut extras) {
            ParseOutcome::Help => return EXIT_OK,
            ParseOutcome::Error(msg) => return usage_error(&msg),
            ParseOutcome::Args(parsed) => {
                if !extras.is_empty() {
                    return usage_error(&format!("unrecognized arguments: {}", extras.join(" ")));
                }
                run_check(parsed)
            }
        },
        "rules" => match parse_rules(&sub, &mut extras) {
            ParseOutcome::Help => return EXIT_OK,
            ParseOutcome::Error(msg) => return usage_error(&msg),
            ParseOutcome::Args(fmt) => {
                if !extras.is_empty() {
                    return usage_error(&format!("unrecognized arguments: {}", extras.join(" ")));
                }
                let text = match fmt.as_str() {
                    "markdown" => render::render_rules_markdown(),
                    "json" => render::render_rules_json(),
                    _ => render::render_rules_text(),
                };
                stdout_write(&text);
                Ok(EXIT_OK)
            }
        },
        _ => match parse_version(&sub, &mut extras) {
            ParseOutcome::Help => return EXIT_OK,
            ParseOutcome::Error(msg) => return usage_error(&msg),
            ParseOutcome::Args(()) => {
                if !extras.is_empty() {
                    return usage_error(&format!("unrecognized arguments: {}", extras.join(" ")));
                }
                stdout_write(&format!("{TOOL_NAME} {VERSION}\n"));
                Ok(EXIT_OK)
            }
        },
    };
    match outcome {
        Ok(code) => code,
        Err(message) => runtime_error(&message),
    }
}
