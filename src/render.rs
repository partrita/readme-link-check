//! Text, Markdown and JSON rendering for readme-link-check.

use crate::checker::{CheckResult, Finding};
use crate::json::{dump_pretty, JsonValue};
use crate::pytext::{char_len, py_strip};
use crate::rules::RULES;
use crate::VERSION;
use std::collections::BTreeMap;

fn pad_left(cell: &str, width: usize) -> String {
    let len = char_len(cell);
    if len >= width {
        cell.to_string()
    } else {
        format!("{}{}", " ".repeat(width - len), cell)
    }
}

fn pad_right_cell(cell: &str, width: usize) -> String {
    let len = char_len(cell);
    if len >= width {
        cell.to_string()
    } else {
        format!("{}{}", cell, " ".repeat(width - len))
    }
}

fn table(headers: &[&str], rows: &[Vec<String>], right: &[usize]) -> Vec<String> {
    let mut widths: Vec<usize> = headers.iter().map(|h| char_len(h)).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if i < widths.len() {
                widths[i] = widths[i].max(char_len(cell));
            }
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let format_row = |cells: Vec<String>, widths: &[usize]| -> String {
        let mut parts: Vec<String> = Vec::new();
        for (i, cell) in cells.iter().enumerate() {
            let w = widths.get(i).copied().unwrap_or(0);
            if right.contains(&i) {
                parts.push(pad_left(cell, w));
            } else {
                parts.push(pad_right_cell(cell, w));
            }
        }
        let joined = parts.join("  ");
        joined.trim_end().to_string()
    };
    lines.push(format_row(
        headers.iter().map(|h| h.to_string()).collect(),
        &widths,
    ));
    for row in rows {
        lines.push(format_row(row.clone(), &widths));
    }
    lines
}

fn counts_line(result: &CheckResult) -> String {
    let (high, medium, low) = result.counts();
    format!("{high} high · {medium} medium · {low} low")
}

fn cell(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('\n', " ")
}

fn group_by_file(findings: &[Finding]) -> BTreeMap<String, Vec<&Finding>> {
    let mut by_file: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        by_file
            .entry(finding.file.clone())
            .or_default()
            .push(finding);
    }
    by_file
}

// ---------------------------------------------------------------------------
// check report: text
// ---------------------------------------------------------------------------

pub fn render_text(result: &CheckResult) -> String {
    let findings = &result.findings;
    let header = format!(
        "readme-link-check · {} file(s) · {} link(s) · {} anchor(s) checked · root {}",
        result.files.len(),
        result.links_checked,
        result.anchors_checked,
        result.root
    );
    let mut lines: Vec<String> = vec![header, String::new()];
    if findings.is_empty() {
        lines.push("No broken links, anchors, images or URLs found.".to_string());
        lines.push(String::new());
    } else {
        let by_file = group_by_file(findings);
        for (file, file_findings) in &by_file {
            lines.push(format!("{file} ({} finding(s))", file_findings.len()));
            let mut rows: Vec<Vec<String>> = Vec::new();
            for f in file_findings {
                rows.push(vec![
                    format!("{}:{}", f.line, f.column),
                    f.severity.to_string(),
                    format!("{} {}", f.rule, f.name),
                    format!("{} — {}", f.target, f.message),
                ]);
            }
            for row_line in table(
                &["LINE:COL", "SEVERITY", "RULE", "TARGET — MESSAGE"],
                &rows,
                &[],
            ) {
                lines.push(format!("  {row_line}"));
            }
            lines.push(String::new());
        }
    }
    if !findings.is_empty() {
        lines.push(format!(
            "Summary: {} finding(s) — {} · threshold: {}",
            findings.len(),
            counts_line(result),
            result.fail_on
        ));
    } else {
        lines.push(format!(
            "Summary: no findings · threshold: {}",
            result.fail_on
        ));
    }
    lines.push(format!(
        "Result: {}",
        if result.passed() { "PASS" } else { "FAIL" }
    ));
    format!("{}\n", lines.join("\n"))
}

// ---------------------------------------------------------------------------
// check report: markdown
// ---------------------------------------------------------------------------

pub fn render_markdown(result: &CheckResult) -> String {
    let findings = &result.findings;
    let status = if result.passed() { "PASS" } else { "FAIL" };
    let mut lines: Vec<String> = vec!["## readme-link-check".to_string(), String::new()];
    if !findings.is_empty() {
        lines.push(format!(
            "**{status}** — {} finding(s): {} · {} file(s) · {} link(s) · {} anchor(s) · threshold `{}`",
            findings.len(),
            counts_line(result),
            result.files.len(),
            result.links_checked,
            result.anchors_checked,
            result.fail_on
        ));
    } else {
        lines.push(format!(
            "**{status}** — no findings · {} file(s) · {} link(s) · {} anchor(s) · threshold `{}`",
            result.files.len(),
            result.links_checked,
            result.anchors_checked,
            result.fail_on
        ));
    }
    lines.push(String::new());
    let by_file = group_by_file(findings);
    for (file, file_findings) in &by_file {
        lines.push(format!("### `{file}`"));
        lines.push(String::new());
        lines.push("| Line | Severity | Rule | Target | Message |".to_string());
        lines.push("|--:|---|---|---|---|".to_string());
        for f in file_findings {
            lines.push(format!(
                "| {}:{} | {} | {} {} | `{}` | {} |",
                f.line,
                f.column,
                f.severity,
                f.rule,
                f.name,
                cell(&f.target),
                cell(&f.message)
            ));
        }
        lines.push(String::new());
    }
    let joined = lines.join("\n");
    format!("{}\n", joined.trim_end_matches('\n'))
}

// ---------------------------------------------------------------------------
// check report: json
// ---------------------------------------------------------------------------

pub fn render_json(result: &CheckResult) -> String {
    let (high, medium, low) = result.counts();
    let findings: Vec<JsonValue> = result
        .findings
        .iter()
        .map(|f| {
            JsonValue::Object(vec![
                ("file".to_string(), JsonValue::Str(f.file.clone())),
                ("line".to_string(), JsonValue::Int(f.line as i64)),
                ("column".to_string(), JsonValue::Int(f.column as i64)),
                ("rule".to_string(), JsonValue::Str(f.rule.to_string())),
                ("name".to_string(), JsonValue::Str(f.name.to_string())),
                (
                    "severity".to_string(),
                    JsonValue::Str(f.severity.to_string()),
                ),
                ("target".to_string(), JsonValue::Str(f.target.clone())),
                ("message".to_string(), JsonValue::Str(f.message.clone())),
            ])
        })
        .collect();
    let payload = JsonValue::Object(vec![
        (
            "tool".to_string(),
            JsonValue::Str("readme-link-check".to_string()),
        ),
        ("version".to_string(), JsonValue::Str(VERSION.to_string())),
        ("root".to_string(), JsonValue::Str(result.root.clone())),
        (
            "fail_on".to_string(),
            JsonValue::Str(result.fail_on.clone()),
        ),
        (
            "files_checked".to_string(),
            JsonValue::Int(result.files.len() as i64),
        ),
        (
            "links_checked".to_string(),
            JsonValue::Int(result.links_checked as i64),
        ),
        (
            "anchors_checked".to_string(),
            JsonValue::Int(result.anchors_checked as i64),
        ),
        (
            "total_findings".to_string(),
            JsonValue::Int(result.findings.len() as i64),
        ),
        (
            "counts".to_string(),
            JsonValue::Object(vec![
                ("high".to_string(), JsonValue::Int(high as i64)),
                ("medium".to_string(), JsonValue::Int(medium as i64)),
                ("low".to_string(), JsonValue::Int(low as i64)),
            ]),
        ),
        ("passed".to_string(), JsonValue::Bool(result.passed())),
        ("findings".to_string(), JsonValue::Array(findings)),
    ]);
    format!("{}\n", dump_pretty(&payload))
}

// ---------------------------------------------------------------------------
// rules
// ---------------------------------------------------------------------------

pub fn render_rules_text() -> String {
    let rows: Vec<Vec<String>> = RULES
        .iter()
        .map(|rule| {
            vec![
                rule.id.to_string(),
                rule.name.to_string(),
                rule.severity.to_string(),
                rule.description.to_string(),
            ]
        })
        .collect();
    let lines = table(&["ID", "RULE", "SEVERITY", "DESCRIPTION"], &rows, &[]);
    format!("{}\n", lines.join("\n"))
}

pub fn render_rules_markdown() -> String {
    let mut lines = vec![
        "## readme-link-check rules".to_string(),
        String::new(),
        "| ID | Rule | Severity | Description |".to_string(),
        "|---|---|---|---|".to_string(),
    ];
    for rule in RULES {
        lines.push(format!(
            "| {} | {} | {} | {} |",
            rule.id,
            rule.name,
            rule.severity,
            cell(rule.description)
        ));
    }
    format!("{}\n", lines.join("\n"))
}

pub fn render_rules_json() -> String {
    let payload = JsonValue::Array(
        RULES
            .iter()
            .map(|rule| {
                JsonValue::Object(vec![
                    ("id".to_string(), JsonValue::Str(rule.id.to_string())),
                    ("name".to_string(), JsonValue::Str(rule.name.to_string())),
                    (
                        "severity".to_string(),
                        JsonValue::Str(rule.severity.to_string()),
                    ),
                    (
                        "description".to_string(),
                        JsonValue::Str(rule.description.to_string()),
                    ),
                ])
            })
            .collect(),
    );
    format!("{}\n", dump_pretty(&payload))
}

#[allow(dead_code)]
fn _strip_use(text: &str) -> &str {
    py_strip(text)
}
