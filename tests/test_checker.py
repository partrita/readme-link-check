from pathlib import Path

import pytest

from readme_link_check.checker import (
    Checker,
    CheckError,
    collect_markdown_files,
    default_root,
    validate_web_url,
)


def build(tmp_path: Path, files: dict[str, str]) -> Path:
    for rel, content in files.items():
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    return tmp_path


def run(tmp_path, files=None, *, fail_on="high", ignore=None, root=None, subdir=None):
    target = tmp_path / subdir if subdir else tmp_path
    if files is not None:
        build(target, files)
    collected = collect_markdown_files([str(target)])
    checker = Checker(root or target, fail_on=fail_on, ignore=ignore or [])
    return checker.check(collected)


def rules_of(result):
    return [f.rule for f in result.findings]


# ---------------------------------------------------------------------------
# links and images
# ---------------------------------------------------------------------------


def test_valid_relative_link_and_directory_link(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "[guide](docs/guide.md) [folder](docs/) [folder2](docs)\n",
            "docs/guide.md": "# Guide\n",
        },
    )
    assert result.findings == []
    assert result.links_checked == 3
    assert result.passed


def test_broken_relative_link(tmp_path):
    result = run(tmp_path, {"README.md": "see [missing](docs/missing.md)\n"})
    assert rules_of(result) == ["RL001"]
    finding = result.findings[0]
    assert finding.severity == "high"
    assert (finding.line, finding.column) == (1, 5)
    assert finding.target == "docs/missing.md"
    assert "does not exist" in finding.message
    assert not result.passed


def test_broken_image_and_valid_image(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "![ok](assets/ok.svg) and ![bad](assets/missing.png)\n",
            "assets/ok.svg": "<svg/>",
        },
    )
    assert rules_of(result) == ["RL002"]
    assert result.findings[0].target == "assets/missing.png"
    assert "image target does not exist" in result.findings[0].message


def test_image_missing_alt_text(tmp_path):
    result = run(
        tmp_path, {"README.md": "![](assets/ok.svg) ![alt](assets/ok.svg)\n", "assets/ok.svg": "<svg/>"}
    )
    assert rules_of(result) == ["RL007"]
    assert result.findings[0].column == 1
    assert result.findings[0].severity == "low"


def test_root_relative_links(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "[ok](/docs/a.md) [bad](/docs/b.md)\n",
            "docs/a.md": "# A\n",
        },
    )
    assert rules_of(result) == ["RL001"]
    assert "root-relative" in result.findings[0].message


def test_percent_encoded_path_and_query_string(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "[space](docs/my%20file.md) [query](docs/a.md?raw=true) [enc](docs/%ED%95%9C.md)\n",
            "docs/my file.md": "# My file\n",
            "docs/a.md": "# A\n",
            "docs/한.md": "# 한\n",
        },
    )
    assert result.findings == []


def test_link_escapes_root(tmp_path):
    build(tmp_path, {"outside.md": "# Outside\n"})
    result = run(tmp_path, {"docs/README.md": "[out](../../outside.md)\n"}, subdir="docs")
    assert rules_of(result) == ["RL008"]
    assert "../outside.md" in result.findings[0].message


def test_absolute_and_home_paths(tmp_path):
    result = run(
        tmp_path,
        {"README.md": "[abs](/etc/passwd) [home](~/notes.md) [win](C:\\Users\\me\\file.md)\n"},
        root=None,
    )
    # "/etc/passwd" is root-relative -> missing local file (high); "~/" and "C:\" are filesystem paths (low)
    assert rules_of(result) == ["RL001", "RL008", "RL008"]


def test_absolute_filesystem_path_with_backslash(tmp_path):
    result = run(tmp_path, {"README.md": "[unc](\\\\server\\share\\file.md)\n"})
    assert rules_of(result) == ["RL008"]


# ---------------------------------------------------------------------------
# anchors
# ---------------------------------------------------------------------------


def test_same_file_and_cross_file_anchors(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": (
                "# Top\n\n## Quick start\n\n"
                "[ok](#quick-start) [bad](#nope) [cross ok](docs/guide.md#사용-방법) [cross bad](docs/guide.md#없음)\n"
            ),
            "docs/guide.md": "# Guide\n\n## 사용 방법\n\n[back](../README.md#top)\n",
        },
    )
    assert rules_of(result) == ["RL003", "RL003"]
    assert result.findings[0].target == "#nope"
    assert "in this file" in result.findings[0].message
    assert result.findings[1].target == "docs/guide.md#없음"
    assert "in 'docs/guide.md'" in result.findings[1].message
    assert result.anchors_checked == 5


def test_duplicate_heading_anchors(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "## Setup\n## Setup\n## Setup\n\n[a](#setup) [b](#setup-1) [c](#setup-2) [d](#setup-3)\n"
        },
    )
    assert rules_of(result) == ["RL003"]
    assert result.findings[0].target == "#setup-3"


def test_html_id_and_name_anchors(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": '<a id="custom"></a>\n<h2 name="legacy">Old</h2>\n\n[ok](#custom) [ok2](#legacy) [bad](#other)\n'
        },
    )
    assert rules_of(result) == ["RL003"]


def test_percent_encoded_anchor(tmp_path):
    result = run(
        tmp_path,
        {"README.md": "## 한글 제목\n\n[1](#%ED%95%9C%EA%B8%80-%EC%A0%9C%EB%AA%A9) [2](#한글-제목)\n"},
    )
    assert result.findings == []


def test_anchor_case_mismatch(tmp_path):
    result = run(tmp_path, {"README.md": "## Quick Start\n\n[wrong](#Quick-Start)\n"})
    assert rules_of(result) == ["RL006"]
    assert "#quick-start" in result.findings[0].message


def test_fragment_on_non_markdown_existing_file_is_not_checked(tmp_path):
    result = run(tmp_path, {"README.md": "[pdf](doc/report.pdf#page=3)\n", "doc/report.pdf": "%PDF-1.4\n"})
    assert result.findings == []
    assert result.anchors_checked == 0


def test_anchor_on_directory_uses_its_readme(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "[ok](docs/#section-one) [bad](docs/#nope)\n",
            "docs/README.md": "# Docs\n## Section one\n",
        },
    )
    assert rules_of(result) == ["RL003"]


def test_bare_hash_is_accepted(tmp_path):
    result = run(tmp_path, {"README.md": "[top](#)\n"})
    assert result.findings == []


# ---------------------------------------------------------------------------
# empty links and malformed URLs
# ---------------------------------------------------------------------------


def test_empty_link_destinations(tmp_path):
    result = run(tmp_path, {"README.md": '[a]() [b](<>) [c]( "title") [d](  ) ![img]()\n'})
    assert rules_of(result) == ["RL004", "RL004", "RL004", "RL004", "RL004"]
    assert all(f.severity == "medium" for f in result.findings)


@pytest.mark.parametrize(
    "link,expected_rule",
    [
        ("https://example.com/path?q=1#frag", None),
        ("http://localhost:8000/x", None),
        ("ftp://files.example.com/a.txt", None),
        ("https://user@example.com/x", None),
        ("https://[::1]:8080/x", None),
        ("mailto:docs@example.com", None),
        ("tel:+82-10-2929-2519", None),
        ("data:image/png;base64,AAAA", None),
        ("https://", "RL005"),
        ("http:/example.com", "RL005"),
        ("htps://example.com", "RL005"),
        ("https//example.com", "RL005"),
        ("www.example.com/docs", "RL005"),
        ("https://exa mple.com", "RL005"),
        ("https://example.com:port/x", "RL005"),
        ("javascript:alert(1)", "RL005"),
        ("mailto:", "RL005"),
        ("tel:", "RL005"),
    ],
)
def test_external_url_rules(tmp_path, link, expected_rule):
    result = run(tmp_path, {"README.md": f"[x]({link})\n"})
    assert rules_of(result) == ([expected_rule] if expected_rule else [])


@pytest.mark.parametrize(
    "url,ok",
    [
        ("https://example.com", True),
        ("http://EXAMPLE.COM/Path", True),
        ("https://sub.domain.co.kr/a/b", True),
        ("https://xn--9d0b75i.com/", True),
        ("https://", False),
        ("http:///path", False),
        ("https://example", False),
        ("https://exa_mple.com", False),
        ("https://-bad.com", False),
        ("https://example..com", False),
        ("https://example.com:99999x", False),
        ("https://example.com/a b", False),
        ("http:example.com", False),
        ("//example.com", False),
    ],
)
def test_validate_web_url(url, ok):
    scheme = "http" if url.lower().startswith("http:") else "https"
    problem = validate_web_url(url, scheme)
    assert (problem is None) is ok, problem


def test_protocol_relative_url_is_validated(tmp_path):
    assert run(tmp_path / "a", {"README.md": "[cdn](//cdn.example.com/lib.js)\n"}).findings == []
    result = run(tmp_path / "b", {"README.md": "[bad](//)\n"})
    assert rules_of(result) == ["RL005"]


# ---------------------------------------------------------------------------
# case mismatch, ignore, thresholds
# ---------------------------------------------------------------------------


def test_path_case_mismatch(tmp_path):
    result = run(
        tmp_path,
        {
            "README.md": "[a](docs/Guide.md) [b](assets/LOGO.svg)\n",
            "docs/guide.md": "# G\n",
            "assets/logo.svg": "<svg/>",
        },
    )
    assert rules_of(result) == ["RL006", "RL006"]
    assert all(f.severity == "low" for f in result.findings)
    assert "'docs/guide.md'" in result.findings[0].message


def test_code_fences_inline_code_and_comments_are_skipped(tmp_path):
    content = (
        "```\n[f](missing1.md)\n```\n"
        "~~~\n![i](missing2.png)\n~~~\n"
        "`[f](missing3.md)` and <!-- [f](missing4.md) -->\n"
        "[real](missing5.md)\n"
    )
    result = run(tmp_path, {"README.md": content})
    assert rules_of(result) == ["RL001"]
    assert result.findings[0].target == "missing5.md"
    assert result.links_checked == 1


def test_ignore_globs(tmp_path):
    files = {
        "README.md": "[bad](vendor/x.md) [bad2](docs/y.md)\n",
        "vendor/README.md": "[bad](nope.md)\n",
        "docs/y.md": "# y\n",
    }
    build(tmp_path, files)
    files_list = collect_markdown_files([str(tmp_path)])
    checker = Checker(tmp_path, ignore=["vendor/*", "vendor/**"])
    result = checker.check(files_list)
    assert result.links_checked == 2  # README.md only; vendor/README.md ignored
    assert [f.target for f in result.findings] == ["vendor/x.md"]
    assert [f.file for f in result.findings] == [str(tmp_path / "README.md")]


def test_fail_on_thresholds(tmp_path):
    files = {"README.md": "[a](#nope)\n"}  # one medium finding
    assert run(tmp_path, files, fail_on="high").passed is True
    assert run(tmp_path, files, fail_on="medium").passed is False
    assert run(tmp_path, files, fail_on="low").passed is False
    low_only = {"README.md": "![](x.svg) [ok](#a)\n## A\n", "x.svg": "<svg/>"}  # RL007 low
    assert run(tmp_path / "low", low_only, fail_on="medium").passed is True
    assert run(tmp_path / "low", low_only, fail_on="low").passed is False


def test_counts_and_sorting(tmp_path):
    result = run(
        tmp_path,
        {
            "b.md": "[x](missing.md)\n",
            "a.md": "[y](#nope) [z]()\n",
        },
    )
    assert result.counts == {"high": 1, "medium": 2, "low": 0}
    assert [f.file for f in result.findings] == sorted(f.file for f in result.findings)
    assert [(f.line, f.column) for f in result.findings if f.file.endswith("a.md")] == [(1, 1), (1, 12)]


# ---------------------------------------------------------------------------
# file discovery and root
# ---------------------------------------------------------------------------


def test_collect_markdown_files_skips_cache_dirs_and_sorts(tmp_path):
    build(
        tmp_path,
        {
            "README.md": "# A\n",
            "docs/b.markdown": "# B\n",
            "docs/a.mdx": "# C\n",
            "docs/notes.txt": "nope\n",
            "node_modules/pkg/README.md": "# N\n",
            ".venv/lib/README.md": "# V\n",
            ".git/README.md": "# G\n",
        },
    )
    files = collect_markdown_files([str(tmp_path)])
    names = [p.relative_to(tmp_path).as_posix() for p in files]
    assert names == ["README.md", "docs/a.mdx", "docs/b.markdown"]


def test_collect_markdown_files_deduplicates(tmp_path):
    build(tmp_path, {"README.md": "# A\n"})
    files = collect_markdown_files([str(tmp_path), str(tmp_path / "README.md")])
    assert len(files) == 1


def test_collect_markdown_files_errors(tmp_path):
    (tmp_path / "notes.txt").write_text("x", encoding="utf-8")
    with pytest.raises(CheckError):
        collect_markdown_files([str(tmp_path / "notes.txt")])
    with pytest.raises(CheckError):
        collect_markdown_files([str(tmp_path / "missing-dir")])


def test_default_root_single_dir_vs_files(tmp_path):
    build(tmp_path, {"docs/README.md": "# A\n", "docs/sub/x.md": "# B\n"})
    files = collect_markdown_files([str(tmp_path / "docs")])
    assert default_root([str(tmp_path / "docs")], files) == (tmp_path / "docs").resolve()
    single_file = collect_markdown_files([str(tmp_path / "docs/sub/x.md")])
    assert default_root([str(tmp_path / "docs/sub/x.md")], single_file) == (tmp_path / "docs/sub").resolve()
    both = collect_markdown_files([str(tmp_path / "docs/README.md"), str(tmp_path / "docs/sub/x.md")])
    assert (
        default_root([str(tmp_path / "docs/README.md"), str(tmp_path / "docs/sub/x.md")], both)
        == (tmp_path / "docs").resolve()
    )


def test_check_result_is_json_friendly(tmp_path):
    result = run(tmp_path, {"README.md": "[x](missing.md)\n"})
    data = result.findings[0].to_dict()
    assert data["rule"] == "RL001"
    assert data["severity"] == "high"
    assert data["line"] == 1
    assert result.counts == {"high": 1, "medium": 0, "low": 0}
