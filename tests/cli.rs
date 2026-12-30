//! CLI integration tests (ported from tests/test_cli.py).

mod common;

use common::*;
use readme_link_check::json::{self, JsonValue};
use std::fs;

fn site(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    build(
        dir.path(),
        &[
            ("docs/guide.md", "# Guide\n\n## 사용 방법\n"),
            (
                "README.md",
                "# Demo\n\n## Quick start\n\n[ok](docs/guide.md) [anchor](docs/guide.md#사용-방법) [bad](docs/missing.md)\n[broken anchor](#nope)\n",
            ),
        ],
    );
    dir
}

fn as_int(value: &JsonValue) -> i64 {
    match value {
        JsonValue::Int(i) => *i,
        other => panic!("not an int: {other:?}"),
    }
}

#[test]
fn test_version_and_help() {
    let dir = TempDir::new("version");
    let out = run_cli(&["version"], dir.path());
    assert_eq!(code(&out), 0);
    assert_eq!(stdout_text(&out).trim(), "readme-link-check 0.2.0");
    let out = run_cli(&["--version"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("readme-link-check 0.2.0"));
    let out = run_cli(&["--help"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("check"));
    for sub in ["check", "rules", "version"] {
        let out = run_cli(&[sub, "--help"], dir.path());
        assert_eq!(code(&out), 0);
        assert!(stdout_text(&out).starts_with(&format!("usage: readme-link-check {sub}")));
    }
    let out = run_cli(&[], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .contains("readme-link-check: error: the following arguments are required: COMMAND"));
    assert!(stderr_text(&out).contains("Try 'readme-link-check --help'."));
}

#[test]
fn test_rules_outputs() {
    let dir = TempDir::new("rules");
    let out = run_cli(&["rules"], dir.path());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    for rule_id in [
        "RL001", "RL002", "RL003", "RL004", "RL005", "RL006", "RL007", "RL008",
    ] {
        assert!(text.contains(rule_id), "{rule_id}");
    }
    assert!(text.contains("broken-anchor"));

    let out = run_cli(&["rules", "--format", "json"], dir.path());
    assert_eq!(code(&out), 0);
    let data = json::parse(&stdout_text(&out)).unwrap();
    let rules = data.as_array().unwrap();
    assert_eq!(rules.len(), 8);
    assert_eq!(rules[0].get("id").unwrap().as_str(), Some("RL001"));
    assert_eq!(rules[0].get("name").unwrap().as_str(), Some("broken-link"));
    assert_eq!(rules[0].get("severity").unwrap().as_str(), Some("high"));
    assert_eq!(
        rules[0].get("description").unwrap().as_str(),
        Some("Relative or root-relative (/path) link target does not exist.")
    );

    let out = run_cli(&["rules", "--format", "markdown"], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("| RL003 | broken-anchor | medium |"));
}

#[test]
fn test_check_text_json_markdown() {
    let dir = site("check_text");
    let out = run_cli(&["check", "."], dir.path());
    assert_eq!(code(&out), 1);
    let text = stdout_text(&out);
    assert!(text.contains("readme-link-check · 2 file(s)"));
    assert!(text.contains("RL001 broken-link"));
    assert!(text.contains("RL003 broken-anchor"));
    assert!(text.contains("Result: FAIL"));
    assert!(text.contains("Summary: 2 finding(s) — 1 high · 1 medium · 0 low · threshold: high"));

    let out = run_cli(&["check", "README.md"], dir.path());
    assert_eq!(code(&out), 1);
    assert!(stdout_text(&out).contains("1 file(s)"));
    let out = run_cli(&["check", "docs", "README.md"], dir.path());
    assert_eq!(code(&out), 1);
    assert!(stdout_text(&out).contains("2 file(s)"));

    let out = run_cli(&["check", ".", "--format", "json"], dir.path());
    assert_eq!(code(&out), 1);
    let data = json::parse(&stdout_text(&out)).unwrap();
    assert_eq!(
        data.get("tool").unwrap().as_str(),
        Some("readme-link-check")
    );
    assert_eq!(data.get("version").unwrap().as_str(), Some("0.2.0"));
    assert_eq!(data.get("root").unwrap().as_str(), Some("."));
    assert_eq!(data.get("fail_on").unwrap().as_str(), Some("high"));
    assert_eq!(as_int(data.get("files_checked").unwrap()), 2);
    assert_eq!(as_int(data.get("links_checked").unwrap()), 4);
    assert_eq!(as_int(data.get("total_findings").unwrap()), 2);
    let counts = data.get("counts").unwrap();
    assert_eq!(as_int(counts.get("high").unwrap()), 1);
    assert_eq!(as_int(counts.get("medium").unwrap()), 1);
    assert_eq!(as_int(counts.get("low").unwrap()), 0);
    assert_eq!(data.get("passed").unwrap(), &JsonValue::Bool(false));
    let findings = data.get("findings").unwrap().as_array().unwrap();
    let rules: Vec<&str> = findings
        .iter()
        .map(|f| f.get("rule").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(rules, vec!["RL001", "RL003"]);
    assert_eq!(findings[0].get("file").unwrap().as_str(), Some("README.md"));

    let out = run_cli(&["check", ".", "--format", "markdown"], dir.path());
    assert_eq!(code(&out), 1);
    let text = stdout_text(&out);
    assert!(text.starts_with("## readme-link-check"));
    assert!(text.contains("**FAIL** — 2 finding(s)"));
    assert!(text.contains("### `README.md`"));
    assert!(text.contains("| 5:"));
    assert!(text.contains("| high | RL001 broken-link | `docs/missing.md` | relative link target does not exist: docs/missing.md |"));
}

#[test]
fn test_fail_on_thresholds_and_clean_site() {
    let dir = site("thresholds");
    write_file(
        dir.path(),
        "README.md",
        "# Demo\n\n[broken anchor](#nope)\n",
    );
    let out = run_cli(&["check", "."], dir.path());
    assert_eq!(code(&out), 0);
    assert!(stdout_text(&out).contains("Result: PASS"));
    let out = run_cli(&["check", ".", "--fail-on", "medium"], dir.path());
    assert_eq!(code(&out), 1);
    let out = run_cli(&["check", ".", "--fail-on", "low"], dir.path());
    assert_eq!(code(&out), 1);

    write_file(
        dir.path(),
        "README.md",
        "# Demo\n\n[ok](docs/guide.md#사용-방법)\n",
    );
    let out = run_cli(&["check", "."], dir.path());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.contains("No broken links, anchors, images or URLs found."));
    assert!(text.contains("Result: PASS"));
    let out = run_cli(&["check", ".", "--format", "json"], dir.path());
    assert_eq!(code(&out), 0);
    let data = json::parse(&stdout_text(&out)).unwrap();
    assert_eq!(data.get("passed").unwrap(), &JsonValue::Bool(true));
    assert_eq!(as_int(data.get("total_findings").unwrap()), 0);
}

#[test]
fn test_ignore_option_and_output_file() {
    let dir = site("ignore");
    write_file(dir.path(), "docs/guide.md", "# Guide\n\n[dead](nope.md)\n");
    let out = run_cli(&["check", "."], dir.path());
    assert_eq!(code(&out), 1);
    let out = run_cli(&["check", ".", "--ignore", "docs/*"], dir.path());
    assert_eq!(code(&out), 1); // README still has findings
    let text = stdout_text(&out);
    assert!(text.contains("1 file(s)"));
    assert!(!text.contains("nope.md"));

    let dir_out = site("outputfile");
    let out_file = dir_out.path().join("report.json");
    let out_file_str = out_file.to_str().unwrap();
    let out = run_cli(
        &["check", ".", "--format", "json", "--output", out_file_str],
        dir_out.path(),
    );
    assert_eq!(code(&out), 1);
    assert_eq!(stdout_text(&out), "");
    assert!(stderr_text(&out).contains("readme-link-check: wrote 2 finding(s) report to"));
    let data = json::parse(&fs::read_to_string(&out_file).unwrap()).unwrap();
    assert_eq!(as_int(data.get("total_findings").unwrap()), 2);

    let unwritable = dir_out.path().join("missing-dir").join("report.txt");
    let out = run_cli(
        &["check", ".", "--output", unwritable.to_str().unwrap()],
        dir_out.path(),
    );
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("cannot write output file"));
    assert!(stderr_text(&out).contains("No such file or directory"));
}

#[test]
fn test_root_option_and_errors() {
    let dir = site("rootopt");
    write_file(dir.path(), "docs/a.md", "# A\n");
    write_file(
        dir.path(),
        "README.md",
        "# Demo\n\n[root ok](/docs/a.md) [root bad](/docs/b.md)\n",
    );
    let out = run_cli(&["check", "."], dir.path());
    assert_eq!(code(&out), 1);
    let out = run_cli(&["check", ".", "--root", "docs"], dir.path());
    assert_eq!(code(&out), 1);
    assert_eq!(stdout_text(&out).matches("RL001 broken-link").count(), 2);
    let out = run_cli(&["check", ".", "--root", "does-not-exist"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("--root does-not-exist: no such directory"));

    let out = run_cli(&["check", "nope.md"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("no such file or directory"));

    write_file(dir.path(), "notes.txt", "x");
    let out = run_cli(&["check", "notes.txt"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("not a Markdown file"));
}

#[test]
fn test_invalid_options_and_defaults() {
    let dir = site("badopts");
    let out = run_cli(&["check", ".", "--bogus"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("unrecognized arguments: --bogus"));
    let out = run_cli(&["check", ".", "--format", "xml"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out)
        .contains("argument --format: invalid choice: 'xml' (choose from text, json, markdown)"));
    let out = run_cli(&["check", ".", "--fail-on", "critical"], dir.path());
    assert_eq!(code(&out), 2);
    let out = run_cli(&["check", "--format"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("argument --format: expected one argument"));
    let out = run_cli(&["version", "extra"], dir.path());
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("unrecognized arguments: extra"));

    let out = run_cli(&["check"], dir.path());
    assert_eq!(code(&out), 1);
    assert!(stdout_text(&out).contains("2 file(s)"));

    let empty = TempDir::new("empty");
    let out = run_cli(&["check", "."], empty.path());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.contains("0 file(s)"));
    assert!(text.contains("Result: PASS"));
}

#[test]
fn test_option_equals_syntax_and_paths_after_options() {
    let dir = site("eqsyntax");
    let out = run_cli(
        &["check", "--format=json", "--fail-on=low", "."],
        dir.path(),
    );
    assert_eq!(code(&out), 1);
    let data = json::parse(&stdout_text(&out)).unwrap();
    assert_eq!(as_int(data.get("total_findings").unwrap()), 2);
    let out = run_cli(
        &["check", "README.md", "--format", "json", "docs/guide.md"],
        dir.path(),
    );
    assert_eq!(code(&out), 2);
    assert!(stderr_text(&out).contains("unrecognized arguments: docs/guide.md"));
}
