"""Rule catalogue for readme-link-check."""

from __future__ import annotations

from dataclasses import dataclass

SEVERITIES = ("low", "medium", "high")
SEVERITY_RANK = {"low": 1, "medium": 2, "high": 3}


@dataclass(frozen=True)
class Rule:
    id: str
    name: str
    severity: str
    description: str


RULES: tuple[Rule, ...] = (
    Rule(
        "RL001",
        "broken-link",
        "high",
        "Relative or root-relative (/path) link target does not exist.",
    ),
    Rule(
        "RL002",
        "broken-image",
        "high",
        "Image source (relative or root-relative path) does not exist.",
    ),
    Rule(
        "RL003",
        "broken-anchor",
        "medium",
        "Fragment (#heading-slug) matches no heading, duplicate-heading suffix or HTML id/name in the target file.",
    ),
    Rule(
        "RL004",
        "empty-link",
        "medium",
        "Link or image destination is empty: [text](), ![alt]() or [text](< >).",
    ),
    Rule(
        "RL005",
        "malformed-url",
        "medium",
        "External URL is malformed: missing host, http:/one-slash, unknown or typo'd scheme (htps://), "
        "www. without scheme, whitespace in the URL, invalid port.",
    ),
    Rule(
        "RL006",
        "case-mismatch",
        "low",
        "Path or anchor exists only when letter case is ignored (breaks on case-sensitive hosts and Linux).",
    ),
    Rule(
        "RL007",
        "image-missing-alt",
        "low",
        "Image has no alt text (accessibility; ![alt](image.png) needs the alt part).",
    ),
    Rule(
        "RL008",
        "path-outside-root",
        "low",
        "Relative link escapes the checked root directory, or is an absolute filesystem path.",
    ),
)

RULES_BY_ID: dict[str, Rule] = {rule.id: rule for rule in RULES}


def get_rule(rule_id: str) -> Rule:
    return RULES_BY_ID[rule_id]
