import json
from pathlib import Path

from readme_link_check.cli import main

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"


def run_in_root(monkeypatch, argv):
    monkeypatch.chdir(ROOT)
    return main(argv)


def test_committed_reports_match_fresh_runs(monkeypatch, capsys):
    cases = [
        (["check", "examples/broken_docs", "--format", "text"], "report.txt", 1),
        (["check", "examples/broken_docs", "--format", "markdown"], "report.md", 1),
        (["check", "examples/broken_docs", "--format", "json"], "report.json", 1),
        (["check", "examples/clean_docs", "--format", "text"], "clean_report.txt", 0),
    ]
    for argv, filename, expected_code in cases:
        assert run_in_root(monkeypatch, argv) == expected_code, filename
        rendered = capsys.readouterr().out
        committed = (EXAMPLES / filename).read_text(encoding="utf-8")
        assert rendered == committed, f"examples/{filename} is stale - run examples/run_demo.sh"


def test_broken_docs_report_numbers(monkeypatch, tmp_path, capsys):
    out = tmp_path / "report.json"
    code = run_in_root(
        monkeypatch, ["check", "examples/broken_docs", "--format", "json", "--output", str(out)]
    )
    capsys.readouterr()
    assert code == 1
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["root"] == "examples/broken_docs"
    assert data["files_checked"] == 4
    assert data["links_checked"] == 41
    assert data["anchors_checked"] == 19
    assert data["total_findings"] == 20
    assert data["counts"] == {"high": 5, "medium": 11, "low": 4}
    assert data["passed"] is False
    assert {f["rule"] for f in data["findings"]} == {f"RL00{i}" for i in range(1, 9)}
    severities = {f["rule"]: f["severity"] for f in data["findings"]}
    assert severities == {
        "RL001": "high",
        "RL002": "high",
        "RL003": "medium",
        "RL004": "medium",
        "RL005": "medium",
        "RL006": "low",
        "RL007": "low",
        "RL008": "low",
    }
    targets = {f["target"] for f in data["findings"]}
    # code fences, inline code and HTML comments in broken_docs/README.md must never show up
    assert not any("inside-fence" in t or "fake" in t or "commented" in t for t in targets)
    assert "#setup" not in targets and "#setup-3" in targets


def test_clean_docs_report_numbers(monkeypatch, tmp_path, capsys):
    out = tmp_path / "clean.json"
    assert (
        run_in_root(monkeypatch, ["check", "examples/clean_docs", "--format", "json", "--output", str(out)])
        == 0
    )
    capsys.readouterr()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["files_checked"] == 4
    assert data["links_checked"] == 28
    assert data["anchors_checked"] == 17
    assert data["total_findings"] == 0
    assert data["passed"] is True
    # anchors that only exist thanks to Korean slugs, duplicate suffixes and HTML ids resolve
    assert data["findings"] == []


def test_broken_docs_fail_on_medium_drops_low_findings_from_failure(monkeypatch, capsys):
    # 5 high + 11 medium -> still fails at medium; but the low findings are below the threshold
    assert run_in_root(monkeypatch, ["check", "examples/broken_docs", "--fail-on", "medium"]) == 1


def test_own_readme_and_changelog_pass(monkeypatch, capsys):
    assert run_in_root(monkeypatch, ["check", "README.md", "CHANGELOG.md"]) == 0
    out = capsys.readouterr().out
    assert "Result: PASS" in out
    assert "No broken links" in out
