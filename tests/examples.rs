//! Dogfood tests: committed example reports and this repository's own docs
//! (ported from tests/test_examples.py).

mod common;

use common::*;
use readme_link_check::json::{self, JsonValue};
use std::collections::{BTreeMap, BTreeSet};

fn as_int(value: &JsonValue) -> i64 {
    match value {
        JsonValue::Int(i) => *i,
        other => panic!("not an int: {other:?}"),
    }
}

#[test]
fn test_committed_reports_match_fresh_runs() {
    let cases: [(&[&str], &str, i32); 4] = [
        (
            &["check", "examples/broken_docs", "--format", "text"],
            "report.txt",
            1,
        ),
        (
            &["check", "examples/broken_docs", "--format", "markdown"],
            "report.md",
            1,
        ),
        (
            &["check", "examples/broken_docs", "--format", "json"],
            "report.json",
            1,
        ),
        (
            &["check", "examples/clean_docs", "--format", "text"],
            "clean_report.txt",
            0,
        ),
    ];
    for (args, filename, expected_code) in cases {
        let out = run_cli(args, &repo_root());
        assert_eq!(code(&out), expected_code, "{filename}");
        let committed =
            std::fs::read_to_string(repo_root().join("examples").join(filename)).unwrap();
        assert_eq!(
            stdout_text(&out),
            committed,
            "examples/{filename} is stale - run examples/run_demo.sh"
        );
    }
}

#[test]
fn test_broken_docs_report_numbers() {
    let dir = TempDir::new("brokenjson");
    let out_file = dir.path().join("report.json");
    let out = run_cli(
        &[
            "check",
            "examples/broken_docs",
            "--format",
            "json",
            "--output",
            out_file.to_str().unwrap(),
        ],
        &repo_root(),
    );
    assert_eq!(code(&out), 1);
    let data = json::parse(&std::fs::read_to_string(&out_file).unwrap()).unwrap();
    assert_eq!(
        data.get("root").unwrap().as_str(),
        Some("examples/broken_docs")
    );
    assert_eq!(as_int(data.get("files_checked").unwrap()), 4);
    assert_eq!(as_int(data.get("links_checked").unwrap()), 41);
    assert_eq!(as_int(data.get("anchors_checked").unwrap()), 19);
    assert_eq!(as_int(data.get("total_findings").unwrap()), 20);
    let counts = data.get("counts").unwrap();
    assert_eq!(as_int(counts.get("high").unwrap()), 5);
    assert_eq!(as_int(counts.get("medium").unwrap()), 11);
    assert_eq!(as_int(counts.get("low").unwrap()), 4);
    assert_eq!(data.get("passed").unwrap(), &JsonValue::Bool(false));
    let findings = data.get("findings").unwrap().as_array().unwrap();
    let rules: BTreeSet<&str> = findings
        .iter()
        .map(|f| f.get("rule").unwrap().as_str().unwrap())
        .collect();
    let expected_rules: BTreeSet<&str> = (1..=8)
        .map(|i| match i {
            1 => "RL001",
            2 => "RL002",
            3 => "RL003",
            4 => "RL004",
            5 => "RL005",
            6 => "RL006",
            7 => "RL007",
            _ => "RL008",
        })
        .collect();
    assert_eq!(rules, expected_rules);
    let severities: BTreeMap<&str, &str> = findings
        .iter()
        .map(|f| {
            (
                f.get("rule").unwrap().as_str().unwrap(),
                f.get("severity").unwrap().as_str().unwrap(),
            )
        })
        .collect();
    let expected_sev: BTreeMap<&str, &str> = [
        ("RL001", "high"),
        ("RL002", "high"),
        ("RL003", "medium"),
        ("RL004", "medium"),
        ("RL005", "medium"),
        ("RL006", "low"),
        ("RL007", "low"),
        ("RL008", "low"),
    ]
    .into_iter()
    .collect();
    assert_eq!(severities, expected_sev);
    let targets: BTreeSet<&str> = findings
        .iter()
        .map(|f| f.get("target").unwrap().as_str().unwrap())
        .collect();
    assert!(!targets
        .iter()
        .any(|t| t.contains("inside-fence") || t.contains("fake") || t.contains("commented")));
    assert!(targets.contains("#setup-3"));
    assert!(!targets.contains("#setup"));
}

#[test]
fn test_clean_docs_and_own_docs_pass() {
    let dir = TempDir::new("cleanjson");
    let out_file = dir.path().join("clean.json");
    let out = run_cli(
        &[
            "check",
            "examples/clean_docs",
            "--format",
            "json",
            "--output",
            out_file.to_str().unwrap(),
        ],
        &repo_root(),
    );
    assert_eq!(code(&out), 0);
    let data = json::parse(&std::fs::read_to_string(&out_file).unwrap()).unwrap();
    assert_eq!(as_int(data.get("files_checked").unwrap()), 4);
    assert_eq!(as_int(data.get("links_checked").unwrap()), 28);
    assert_eq!(as_int(data.get("anchors_checked").unwrap()), 17);
    assert_eq!(as_int(data.get("total_findings").unwrap()), 0);
    assert_eq!(data.get("passed").unwrap(), &JsonValue::Bool(true));
    assert!(data.get("findings").unwrap().as_array().unwrap().is_empty());

    let out = run_cli(
        &["check", "examples/broken_docs", "--fail-on", "medium"],
        &repo_root(),
    );
    assert_eq!(code(&out), 1);

    let out = run_cli(&["check", "README.md", "CHANGELOG.md"], &repo_root());
    assert_eq!(code(&out), 0);
    let text = stdout_text(&out);
    assert!(text.contains("Result: PASS"));
    assert!(text.contains("No broken links"));
}
