import json

import pytest

from readme_link_check import __version__
from readme_link_check.cli import main


@pytest.fixture
def site(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs" / "guide.md").write_text("# Guide\n\n## 사용 방법\n", encoding="utf-8")
    (tmp_path / "README.md").write_text(
        "# Demo\n\n"
        "## Quick start\n\n"
        "[ok](docs/guide.md) [anchor](docs/guide.md#사용-방법) [bad](docs/missing.md)\n"
        "[broken anchor](#nope)\n",
        encoding="utf-8",
    )
    return tmp_path


def test_version_command(capsys):
    assert main(["version"]) == 0
    assert capsys.readouterr().out.strip() == f"readme-link-check {__version__}"


def test_version_flag(capsys):
    assert main(["--version"]) == 0
    assert f"readme-link-check {__version__}" in capsys.readouterr().out


def test_help_returns_zero(capsys):
    assert main(["--help"]) == 0
    assert "check" in capsys.readouterr().out


def test_no_command_is_error(capsys):
    assert main([]) == 2
    assert "error" in capsys.readouterr().err


def test_rules_text_lists_every_rule(capsys):
    assert main(["rules"]) == 0
    out = capsys.readouterr().out
    for rule_id in ("RL001", "RL002", "RL003", "RL004", "RL005", "RL006", "RL007", "RL008"):
        assert rule_id in out
    assert "broken-anchor" in out


def test_rules_json_and_markdown(capsys):
    assert main(["rules", "--format", "json"]) == 0
    data = json.loads(capsys.readouterr().out)
    assert len(data) == 8
    assert data[0] == {
        "id": "RL001",
        "name": "broken-link",
        "severity": "high",
        "description": "Relative or root-relative (/path) link target does not exist.",
    }
    assert main(["rules", "--format", "markdown"]) == 0
    assert "| RL003 | broken-anchor | medium |" in capsys.readouterr().out


def test_check_text_exit_one_on_high(site, capsys):
    assert main(["check", "."]) == 1
    out = capsys.readouterr().out
    assert "readme-link-check · 2 file(s)" in out
    assert "RL001 broken-link" in out
    assert "RL003 broken-anchor" in out
    assert "Result: FAIL" in out
    assert "Summary: 2 finding(s) — 1 high · 1 medium · 0 low · threshold: high" in out


def test_check_explicit_dir_and_files(site, capsys):
    assert main(["check", "README.md"]) == 1
    assert "1 file(s)" in capsys.readouterr().out
    assert main(["check", "docs", "README.md"]) == 1
    assert "2 file(s)" in capsys.readouterr().out


def test_check_json_output(site, capsys):
    assert main(["check", ".", "--format", "json"]) == 1
    data = json.loads(capsys.readouterr().out)
    assert data["tool"] == "readme-link-check"
    assert data["version"] == __version__
    assert data["root"] == "."
    assert data["fail_on"] == "high"
    assert data["files_checked"] == 2
    assert data["links_checked"] == 4
    assert data["total_findings"] == 2
    assert data["counts"] == {"high": 1, "medium": 1, "low": 0}
    assert data["passed"] is False
    assert [f["rule"] for f in data["findings"]] == ["RL001", "RL003"]
    assert data["findings"][0]["file"] == "README.md"


def test_check_markdown_output(site, capsys):
    assert main(["check", ".", "--format", "markdown"]) == 1
    out = capsys.readouterr().out
    assert out.startswith("## readme-link-check")
    assert "**FAIL** — 2 finding(s)" in out
    assert "### `README.md`" in out
    assert "| 5:" in out
    assert (
        "| high | RL001 broken-link | `docs/missing.md` | relative link target does not exist: docs/missing.md |"
        in out
    )


def test_fail_on_medium_and_low(site, capsys):
    # make the site only have a medium finding by fixing the high one
    (site / "README.md").write_text("# Demo\n\n[broken anchor](#nope)\n", encoding="utf-8")
    assert main(["check", "."]) == 0
    out = capsys.readouterr().out
    assert "Result: PASS" in out
    assert main(["check", ".", "--fail-on", "medium"]) == 1
    capsys.readouterr()
    assert main(["check", ".", "--fail-on", "low"]) == 1


def test_clean_site_passes(site, capsys):
    (site / "README.md").write_text("# Demo\n\n[ok](docs/guide.md#사용-방법)\n", encoding="utf-8")
    assert main(["check", "."]) == 0
    out = capsys.readouterr().out
    assert "No broken links, anchors, images or URLs found." in out
    assert "Result: PASS" in out
    assert main(["check", ".", "--format", "json"]) == 0
    data = json.loads(capsys.readouterr().out)
    assert data["passed"] is True
    assert data["total_findings"] == 0


def test_ignore_option(site, capsys):
    (site / "docs" / "guide.md").write_text("# Guide\n\n[dead](nope.md)\n", encoding="utf-8")
    assert main(["check", "."]) == 1
    capsys.readouterr()
    assert main(["check", ".", "--ignore", "docs/*"]) == 1  # README still has findings
    out = capsys.readouterr().out
    assert "1 file(s)" in out
    assert "nope.md" not in out


def test_output_file(site, tmp_path, capsys):
    out_file = tmp_path / "report.json"
    assert main(["check", ".", "--format", "json", "--output", str(out_file)]) == 1
    captured = capsys.readouterr()
    assert captured.out == ""
    assert "wrote 2 finding(s) report" in captured.err
    assert json.loads(out_file.read_text(encoding="utf-8"))["total_findings"] == 2


def test_output_unwritable_is_error(site, tmp_path, capsys):
    out_file = tmp_path / "missing-dir" / "report.txt"
    assert main(["check", ".", "--output", str(out_file)]) == 2
    assert "cannot write output" in capsys.readouterr().err


def test_root_option(site, capsys):
    (site / "docs" / "a.md").write_text("# A\n", encoding="utf-8")
    (site / "README.md").write_text(
        "# Demo\n\n[root ok](/docs/a.md) [root bad](/docs/b.md)\n", encoding="utf-8"
    )
    assert main(["check", "."]) == 1
    capsys.readouterr()
    assert main(["check", ".", "--root", "docs"]) == 1  # now /docs/a.md -> docs/docs/a.md missing
    out = capsys.readouterr().out
    assert out.count("RL001 broken-link") == 2
    assert main(["check", ".", "--root", "does-not-exist"]) == 2
    assert "no such directory" in capsys.readouterr().err


def test_missing_path_is_error(site, capsys):
    assert main(["check", "nope.md"]) == 2
    assert "no such file or directory" in capsys.readouterr().err


def test_non_markdown_explicit_file_is_error(site, capsys):
    (site / "notes.txt").write_text("x", encoding="utf-8")
    assert main(["check", "notes.txt"]) == 2
    assert "not a Markdown file" in capsys.readouterr().err


def test_unknown_option_is_error(site, capsys):
    assert main(["check", ".", "--bogus"]) == 2


def test_invalid_format_is_error(site, capsys):
    assert main(["check", ".", "--format", "xml"]) == 2
    assert main(["check", ".", "--fail-on", "critical"]) == 2


def test_default_path_is_cwd(site, capsys):
    assert main(["check"]) == 1
    assert "2 file(s)" in capsys.readouterr().out


def test_no_markdown_files_in_empty_dir(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    assert main(["check", "."]) == 0
    out = capsys.readouterr().out
    assert "0 file(s)" in out
    assert "Result: PASS" in out
