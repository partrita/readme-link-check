//! Checker integration tests (ported from tests/test_checker.py).

mod common;

use common::*;
use readme_link_check::checker::{
    collect_markdown_files, default_root, validate_web_url, CheckResult, Checker, Finding,
};
use std::path::Path;

fn run_files(
    tmp: &Path,
    files: Option<&[(&str, &str)]>,
    fail_on: &str,
    ignore: &[&str],
    root: Option<&Path>,
    subdir: Option<&str>,
) -> CheckResult {
    let target = match subdir {
        Some(sub) => tmp.join(sub),
        None => tmp.to_path_buf(),
    };
    if let Some(files) = files {
        build(&target, files);
    }
    let target_str = target.to_str().unwrap().to_string();
    let collected = collect_markdown_files(&[target_str]).unwrap();
    let root_str = match root {
        Some(r) => r.to_str().unwrap().to_string(),
        None => target.to_str().unwrap().to_string(),
    };
    let mut checker = Checker::new(
        &root_str,
        fail_on,
        ignore.iter().map(|s| s.to_string()).collect(),
        None,
    );
    checker.check(&collected).unwrap()
}

fn run(tmp: &Path, files: &[(&str, &str)]) -> CheckResult {
    run_files(tmp, Some(files), "high", &[], None, None)
}

fn rules_of(result: &CheckResult) -> Vec<&'static str> {
    result.findings.iter().map(|f| f.rule).collect()
}

// ---------------------------------------------------------------------------
// links and images
// ---------------------------------------------------------------------------

#[test]
fn test_valid_relative_link_and_directory_link() {
    let dir = TempDir::new("valid");
    let result = run(
        dir.path(),
        &[
            (
                "README.md",
                "[guide](docs/guide.md) [folder](docs/) [folder2](docs)\n",
            ),
            ("docs/guide.md", "# Guide\n"),
        ],
    );
    assert!(result.findings.is_empty());
    assert_eq!(result.links_checked, 3);
    assert!(result.passed());
}

#[test]
fn test_broken_relative_link() {
    let dir = TempDir::new("brokenrel");
    let result = run(
        dir.path(),
        &[("README.md", "see [missing](docs/missing.md)\n")],
    );
    assert_eq!(rules_of(&result), vec!["RL001"]);
    let finding = &result.findings[0];
    assert_eq!(finding.severity, "high");
    assert_eq!((finding.line, finding.column), (1, 5));
    assert_eq!(finding.target, "docs/missing.md");
    assert!(finding.message.contains("does not exist"));
    assert!(!result.passed());
}

#[test]
fn test_broken_image_and_image_missing_alt() {
    let dir = TempDir::new("images");
    let result = run(
        dir.path(),
        &[
            (
                "README.md",
                "![ok](assets/ok.svg) and ![bad](assets/missing.png)\n",
            ),
            ("assets/ok.svg", "<svg/>"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL002"]);
    assert_eq!(result.findings[0].target, "assets/missing.png");
    assert!(result.findings[0]
        .message
        .contains("image target does not exist"));

    let dir2 = TempDir::new("noalt");
    let result = run(
        dir2.path(),
        &[
            ("README.md", "![](assets/ok.svg) ![alt](assets/ok.svg)\n"),
            ("assets/ok.svg", "<svg/>"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL007"]);
    assert_eq!(result.findings[0].column, 1);
    assert_eq!(result.findings[0].severity, "low");
}

#[test]
fn test_root_relative_and_percent_encoded_and_query() {
    let dir = TempDir::new("rootrel");
    let result = run(
        dir.path(),
        &[
            ("README.md", "[ok](/docs/a.md) [bad](/docs/b.md)\n"),
            ("docs/a.md", "# A\n"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL001"]);
    assert!(result.findings[0].message.contains("root-relative"));

    let dir2 = TempDir::new("percent");
    let result = run(
        dir2.path(),
        &[
            (
                "README.md",
                "[space](docs/my%20file.md) [query](docs/a.md?raw=true) [enc](docs/%ED%95%9C.md)\n",
            ),
            ("docs/my file.md", "# My file\n"),
            ("docs/a.md", "# A\n"),
            ("docs/한.md", "# 한\n"),
        ],
    );
    assert!(result.findings.is_empty(), "{:?}", result.findings);
}

#[test]
fn test_link_escapes_root_and_absolute_paths() {
    let dir = TempDir::new("escape");
    build(dir.path(), &[("outside.md", "# Outside\n")]);
    let result = run_files(
        dir.path(),
        Some(&[("docs/README.md", "[out](../../outside.md)\n")]),
        "high",
        &[],
        None,
        Some("docs"),
    );
    assert_eq!(rules_of(&result), vec!["RL008"]);
    assert!(result.findings[0].message.contains("../outside.md"));

    let dir2 = TempDir::new("abspaths");
    let result = run(
        dir2.path(),
        &[(
            "README.md",
            "[abs](/etc/passwd) [home](~/notes.md) [win](C:\\Users\\me\\file.md)\n",
        )],
    );
    assert_eq!(rules_of(&result), vec!["RL001", "RL008", "RL008"]);

    let dir3 = TempDir::new("unc");
    let result = run(
        dir3.path(),
        &[("README.md", "[unc](\\\\server\\share\\file.md)\n")],
    );
    assert_eq!(rules_of(&result), vec!["RL008"]);
}

// ---------------------------------------------------------------------------
// anchors
// ---------------------------------------------------------------------------

#[test]
fn test_same_file_and_cross_file_anchors() {
    let dir = TempDir::new("anchors");
    let result = run(
        dir.path(),
        &[
            (
                "README.md",
                "# Top\n\n## Quick start\n\n[ok](#quick-start) [bad](#nope) [cross ok](docs/guide.md#사용-방법) [cross bad](docs/guide.md#없음)\n",
            ),
            ("docs/guide.md", "# Guide\n\n## 사용 방법\n\n[back](../README.md#top)\n"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL003", "RL003"]);
    assert_eq!(result.findings[0].target, "#nope");
    assert!(result.findings[0].message.contains("in this file"));
    assert_eq!(result.findings[1].target, "docs/guide.md#없음");
    assert!(result.findings[1].message.contains("in 'docs/guide.md'"));
    assert_eq!(result.anchors_checked, 5);
}

#[test]
fn test_duplicate_heading_html_id_and_percent_anchors() {
    let dir = TempDir::new("dupanchors");
    let result = run(
        dir.path(),
        &[("README.md", "## Setup\n## Setup\n## Setup\n\n[a](#setup) [b](#setup-1) [c](#setup-2) [d](#setup-3)\n")],
    );
    assert_eq!(rules_of(&result), vec!["RL003"]);
    assert_eq!(result.findings[0].target, "#setup-3");

    let dir2 = TempDir::new("htmlid");
    let result = run(
        dir2.path(),
        &[("README.md", "<a id=\"custom\"></a>\n<h2 name=\"legacy\">Old</h2>\n\n[ok](#custom) [ok2](#legacy) [bad](#other)\n")],
    );
    assert_eq!(rules_of(&result), vec!["RL003"]);

    let dir3 = TempDir::new("percentanchor");
    let result = run(
        dir3.path(),
        &[(
            "README.md",
            "## 한글 제목\n\n[1](#%ED%95%9C%EA%B8%80-%EC%A0%9C%EB%AA%A9) [2](#한글-제목)\n",
        )],
    );
    assert!(result.findings.is_empty());

    let dir4 = TempDir::new("anchorcase");
    let result = run(
        dir4.path(),
        &[("README.md", "## Quick Start\n\n[wrong](#Quick-Start)\n")],
    );
    assert_eq!(rules_of(&result), vec!["RL006"]);
    assert!(result.findings[0].message.contains("#quick-start"));
}

#[test]
fn test_fragment_non_markdown_directory_readme_and_bare_hash() {
    let dir = TempDir::new("pdfanchor");
    let result = run(
        dir.path(),
        &[
            ("README.md", "[pdf](doc/report.pdf#page=3)\n"),
            ("doc/report.pdf", "%PDF-1.4\n"),
        ],
    );
    assert!(result.findings.is_empty());
    assert_eq!(result.anchors_checked, 0);

    let dir2 = TempDir::new("dirreadme");
    let result = run(
        dir2.path(),
        &[
            ("README.md", "[ok](docs/#section-one) [bad](docs/#nope)\n"),
            ("docs/README.md", "# Docs\n## Section one\n"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL003"]);

    let dir3 = TempDir::new("barehash");
    let result = run(dir3.path(), &[("README.md", "[top](#)\n")]);
    assert!(result.findings.is_empty());
}

// ---------------------------------------------------------------------------
// empty links and malformed URLs
// ---------------------------------------------------------------------------

#[test]
fn test_empty_link_destinations() {
    let dir = TempDir::new("empty");
    let result = run(
        dir.path(),
        &[(
            "README.md",
            "[a]() [b](<>) [c]( \"title\") [d](  ) ![img]()\n",
        )],
    );
    assert_eq!(
        rules_of(&result),
        vec!["RL004", "RL004", "RL004", "RL004", "RL004"]
    );
    assert!(result.findings.iter().all(|f| f.severity == "medium"));
}

#[test]
fn test_external_url_rules() {
    let cases: &[(&str, Option<&str>)] = &[
        ("https://example.com/path?q=1#frag", None),
        ("http://localhost:8000/x", None),
        ("ftp://files.example.com/a.txt", None),
        ("https://user@example.com/x", None),
        ("https://[::1]:8080/x", None),
        ("mailto:docs@example.com", None),
        ("tel:+82-10-2929-2519", None),
        ("data:image/png;base64,AAAA", None),
        ("https://", Some("RL005")),
        ("http:/example.com", Some("RL005")),
        ("htps://example.com", Some("RL005")),
        ("https//example.com", Some("RL005")),
        ("www.example.com/docs", Some("RL005")),
        ("https://exa mple.com", Some("RL005")),
        ("https://example.com:port/x", Some("RL005")),
        ("javascript:alert(1)", Some("RL005")),
        ("mailto:", Some("RL005")),
        ("tel:", Some("RL005")),
    ];
    for (idx, (link, expected)) in cases.iter().enumerate() {
        let dir = TempDir::new(&format!("url{idx}"));
        let content = format!("[x]({link})\n");
        let result = run(dir.path(), &[("README.md", &content)]);
        let want: Vec<&str> = expected.iter().copied().collect();
        assert_eq!(rules_of(&result), want, "{link}");
    }
}

#[test]
fn test_protocol_relative_url_is_validated() {
    let dir_a = TempDir::new("proto_a");
    let result = run(
        dir_a.path(),
        &[("README.md", "[cdn](//cdn.example.com/lib.js)\n")],
    );
    assert!(result.findings.is_empty());
    let dir_b = TempDir::new("proto_b");
    let result = run(dir_b.path(), &[("README.md", "[bad](//)\n")]);
    assert_eq!(rules_of(&result), vec!["RL005"]);
}

// ---------------------------------------------------------------------------
// case mismatch, ignore, thresholds
// ---------------------------------------------------------------------------

#[test]
fn test_path_case_mismatch_and_code_skipping() {
    let dir = TempDir::new("case");
    let result = run(
        dir.path(),
        &[
            ("README.md", "[a](docs/Guide.md) [b](assets/LOGO.svg)\n"),
            ("docs/guide.md", "# G\n"),
            ("assets/logo.svg", "<svg/>"),
        ],
    );
    assert_eq!(rules_of(&result), vec!["RL006", "RL006"]);
    assert!(result.findings.iter().all(|f| f.severity == "low"));
    assert!(result.findings[0].message.contains("'docs/guide.md'"));

    let dir2 = TempDir::new("codeskip");
    let content = "```\n[f](missing1.md)\n```\n~~~\n![i](missing2.png)\n~~~\n`[f](missing3.md)` and <!-- [f](missing4.md) -->\n[real](missing5.md)\n";
    let result = run(dir2.path(), &[("README.md", content)]);
    assert_eq!(rules_of(&result), vec!["RL001"]);
    assert_eq!(result.findings[0].target, "missing5.md");
    assert_eq!(result.links_checked, 1);
}

#[test]
fn test_ignore_globs_and_thresholds_and_sorting() {
    let dir = TempDir::new("ignore");
    build(
        dir.path(),
        &[
            ("README.md", "[bad](vendor/x.md) [bad2](docs/y.md)\n"),
            ("vendor/README.md", "[bad](nope.md)\n"),
            ("docs/y.md", "# y\n"),
        ],
    );
    let files = collect_markdown_files(&[dir.str()]).unwrap();
    let mut checker = Checker::new(
        &dir.str(),
        "high",
        vec!["vendor/*".to_string(), "vendor/**".to_string()],
        None,
    );
    let result = checker.check(&files).unwrap();
    assert_eq!(result.links_checked, 2);
    assert_eq!(
        result
            .findings
            .iter()
            .map(|f| f.target.clone())
            .collect::<Vec<_>>(),
        vec!["vendor/x.md"]
    );
    let expected_file = format!("{}/README.md", dir.str());
    assert!(result.findings.iter().all(|f| f.file == expected_file));

    let dir2 = TempDir::new("thresholds");
    let files = &[("README.md", "[a](#nope)\n")];
    assert!(run_files(dir2.path(), Some(files), "high", &[], None, None).passed());
    assert!(!run_files(dir2.path(), Some(files), "medium", &[], None, None).passed());
    assert!(!run_files(dir2.path(), Some(files), "low", &[], None, None).passed());
    let dir3 = TempDir::new("thresholds_low");
    let low_only = &[
        ("README.md", "![](x.svg) [ok](#a)\n## A\n"),
        ("x.svg", "<svg/>"),
    ];
    assert!(run_files(dir3.path(), Some(low_only), "medium", &[], None, None).passed());
    assert!(!run_files(dir3.path(), Some(low_only), "low", &[], None, None).passed());

    let dir4 = TempDir::new("sorting");
    let result = run(
        dir4.path(),
        &[
            ("b.md", "[x](missing.md)\n"),
            ("a.md", "[y](#nope) [z]()\n"),
        ],
    );
    assert_eq!(result.counts(), (1, 2, 0));
    let files: Vec<&str> = result.findings.iter().map(|f| f.file.as_str()).collect();
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, sorted);
    let a_positions: Vec<(usize, usize)> = result
        .findings
        .iter()
        .filter(|f| f.file.ends_with("a.md"))
        .map(|f| (f.line, f.column))
        .collect();
    assert_eq!(a_positions, vec![(1, 1), (1, 12)]);
}

// ---------------------------------------------------------------------------
// file discovery and root
// ---------------------------------------------------------------------------

#[test]
fn test_collect_markdown_files_and_errors() {
    let dir = TempDir::new("collect");
    build(
        dir.path(),
        &[
            ("README.md", "# A\n"),
            ("docs/b.markdown", "# B\n"),
            ("docs/a.mdx", "# C\n"),
            ("docs/notes.txt", "nope\n"),
            ("node_modules/pkg/README.md", "# N\n"),
            (".venv/lib/README.md", "# V\n"),
            (".git/README.md", "# G\n"),
        ],
    );
    let files = collect_markdown_files(&[dir.str()]).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|f| {
            f.strip_prefix(&format!("{}/", dir.str()))
                .unwrap_or(f)
                .to_string()
        })
        .collect();
    assert_eq!(names, vec!["README.md", "docs/a.mdx", "docs/b.markdown"]);

    let dir_dedup = TempDir::new("dedupe");
    write_file(dir_dedup.path(), "README.md", "# A\n");
    let dedup =
        collect_markdown_files(&[dir_dedup.str(), format!("{}/README.md", dir_dedup.str())])
            .unwrap();
    assert_eq!(dedup.len(), 1);

    let notes = write_file(dir.path(), "notes.txt", "x");
    let err = collect_markdown_files(&[notes]).unwrap_err();
    assert!(err.contains("not a Markdown file"));
    let err = collect_markdown_files(&[format!("{}/missing-dir", dir.str())]).unwrap_err();
    assert!(err.contains("no such file or directory"));
}

#[test]
fn test_default_root_and_json_dict() {
    let dir = TempDir::new("root");
    build(
        dir.path(),
        &[("docs/README.md", "# A\n"), ("docs/sub/x.md", "# B\n")],
    );
    let docs = format!("{}/docs", dir.str());
    let files = collect_markdown_files(std::slice::from_ref(&docs)).unwrap();
    let root_docs = default_root(std::slice::from_ref(&docs), &files);
    assert_eq!(root_docs, readme_link_check::fsutil::resolve(&docs));
    let single = format!("{}/docs/sub/x.md", dir.str());
    let single_files = collect_markdown_files(std::slice::from_ref(&single)).unwrap();
    assert_eq!(
        default_root(std::slice::from_ref(&single), &single_files),
        readme_link_check::fsutil::resolve(&format!("{}/docs/sub", dir.str()))
    );
    let readme = format!("{}/docs/README.md", dir.str());
    let both = collect_markdown_files(&[readme.clone(), single.clone()]).unwrap();
    assert_eq!(
        default_root(&[readme, single], &both),
        readme_link_check::fsutil::resolve(&docs)
    );

    let dir2 = TempDir::new("jsonfriendly");
    let result = run(dir2.path(), &[("README.md", "[x](missing.md)\n")]);
    let f: &Finding = &result.findings[0];
    assert_eq!(f.rule, "RL001");
    assert_eq!(f.severity, "high");
    assert_eq!(f.line, 1);
    assert_eq!(result.counts(), (1, 0, 0));
    let _ = validate_web_url("https://example.com", "https");
}
