"""Text, Markdown and JSON rendering for readme-link-check."""

from __future__ import annotations

import json
from typing import Any

from . import __version__
from .checker import CheckResult, Finding
from .rules import RULES


def _table(headers: list[str], rows: list[list[str]], right: set[int] | None = None) -> list[str]:
    right = right or set()
    widths = [len(h) for h in headers]
    for row in rows:
        for i, cell in enumerate(row):
            widths[i] = max(widths[i], len(cell))
    lines = []
    lines.append(
        "  ".join(
            h.rjust(widths[i]) if i in right else h.ljust(widths[i]) for i, h in enumerate(headers)
        ).rstrip()
    )
    for row in rows:
        lines.append(
            "  ".join(
                cell.rjust(widths[i]) if i in right else cell.ljust(widths[i]) for i, cell in enumerate(row)
            ).rstrip()
        )
    return lines


def _counts_line(result: CheckResult) -> str:
    counts = result.counts
    return f"{counts['high']} high · {counts['medium']} medium · {counts['low']} low"


def _cell(text: str) -> str:
    return text.replace("\\", "\\\\").replace("|", "\\|").replace("\n", " ")


# ---------------------------------------------------------------------------
# check report: text
# ---------------------------------------------------------------------------


def render_text(result: CheckResult) -> str:
    findings = result.findings
    header = (
        f"readme-link-check · {len(result.files)} file(s) · {result.links_checked} link(s) · "
        f"{result.anchors_checked} anchor(s) checked · root {result.root}"
    )
    lines = [header, ""]
    if not findings:
        lines.append("No broken links, anchors, images or URLs found.")
        lines.append("")
    else:
        by_file: dict[str, list[Finding]] = {}
        for finding in findings:
            by_file.setdefault(finding.file, []).append(finding)
        for file in sorted(by_file):
            file_findings = by_file[file]
            lines.append(f"{file} ({len(file_findings)} finding(s))")
            rows = []
            for f in file_findings:
                rows.append(
                    [
                        f"{f.line}:{f.column}",
                        f.severity,
                        f"{f.rule} {f.name}",
                        f"{f.target} — {f.message}",
                    ]
                )
            for row_line in _table(["LINE:COL", "SEVERITY", "RULE", "TARGET — MESSAGE"], rows):
                lines.append("  " + row_line)
            lines.append("")
    if findings:
        lines.append(
            f"Summary: {len(findings)} finding(s) — {_counts_line(result)} · threshold: {result.fail_on}"
        )
    else:
        lines.append(f"Summary: no findings · threshold: {result.fail_on}")
    lines.append("Result: " + ("PASS" if result.passed else "FAIL"))
    return "\n".join(lines) + "\n"


# ---------------------------------------------------------------------------
# check report: markdown
# ---------------------------------------------------------------------------


def render_markdown(result: CheckResult) -> str:
    findings = result.findings
    status = "PASS" if result.passed else "FAIL"
    lines = ["## readme-link-check", ""]
    if findings:
        lines.append(
            f"**{status}** — {len(findings)} finding(s): {_counts_line(result)} · "
            f"{len(result.files)} file(s) · {result.links_checked} link(s) · {result.anchors_checked} anchor(s) · "
            f"threshold `{result.fail_on}`"
        )
    else:
        lines.append(
            f"**{status}** — no findings · {len(result.files)} file(s) · {result.links_checked} link(s) · "
            f"{result.anchors_checked} anchor(s) · threshold `{result.fail_on}`"
        )
    lines.append("")
    by_file: dict[str, list[Finding]] = {}
    for finding in findings:
        by_file.setdefault(finding.file, []).append(finding)
    for file in sorted(by_file):
        lines.append(f"### `{file}`")
        lines.append("")
        lines.append("| Line | Severity | Rule | Target | Message |")
        lines.append("|--:|---|---|---|---|")
        for f in by_file[file]:
            lines.append(
                f"| {f.line}:{f.column} | {f.severity} | {f.rule} {f.name} | `{_cell(f.target)}` | {_cell(f.message)} |"
            )
        lines.append("")
    return "\n".join(lines).rstrip("\n") + "\n"


# ---------------------------------------------------------------------------
# check report: json
# ---------------------------------------------------------------------------


def render_json(result: CheckResult) -> str:
    counts = result.counts
    payload: dict[str, Any] = {
        "tool": "readme-link-check",
        "version": __version__,
        "root": result.root,
        "fail_on": result.fail_on,
        "files_checked": len(result.files),
        "links_checked": result.links_checked,
        "anchors_checked": result.anchors_checked,
        "total_findings": len(result.findings),
        "counts": counts,
        "passed": result.passed,
        "findings": [finding.to_dict() for finding in result.findings],
    }
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"


# ---------------------------------------------------------------------------
# rules
# ---------------------------------------------------------------------------


def render_rules_text() -> str:
    rows = [[rule.id, rule.name, rule.severity, rule.description] for rule in RULES]
    return "\n".join(_table(["ID", "RULE", "SEVERITY", "DESCRIPTION"], rows)) + "\n"


def render_rules_markdown() -> str:
    lines = ["## readme-link-check rules", "", "| ID | Rule | Severity | Description |", "|---|---|---|---|"]
    for rule in RULES:
        lines.append(f"| {rule.id} | {rule.name} | {rule.severity} | {_cell(rule.description)} |")
    return "\n".join(lines) + "\n"


def render_rules_json() -> str:
    payload = [
        {"id": rule.id, "name": rule.name, "severity": rule.severity, "description": rule.description}
        for rule in RULES
    ]
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"
