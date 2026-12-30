//! Rule catalogue for readme-link-check.

pub const SEVERITIES: [&str; 3] = ["low", "medium", "high"];

pub fn severity_rank(severity: &str) -> u8 {
    match severity {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub name: &'static str,
    pub severity: &'static str,
    pub description: &'static str,
}

pub static RULES: &[Rule] = &[
    Rule {
        id: "RL001",
        name: "broken-link",
        severity: "high",
        description: "Relative or root-relative (/path) link target does not exist.",
    },
    Rule {
        id: "RL002",
        name: "broken-image",
        severity: "high",
        description: "Image source (relative or root-relative path) does not exist.",
    },
    Rule {
        id: "RL003",
        name: "broken-anchor",
        severity: "medium",
        description: "Fragment (#heading-slug) matches no heading, duplicate-heading suffix or HTML id/name in the target file.",
    },
    Rule {
        id: "RL004",
        name: "empty-link",
        severity: "medium",
        description: "Link or image destination is empty: [text](), ![alt]() or [text](< >).",
    },
    Rule {
        id: "RL005",
        name: "malformed-url",
        severity: "medium",
        description: "External URL is malformed: missing host, http:/one-slash, unknown or typo'd scheme (htps://), www. without scheme, whitespace in the URL, invalid port.",
    },
    Rule {
        id: "RL006",
        name: "case-mismatch",
        severity: "low",
        description: "Path or anchor exists only when letter case is ignored (breaks on case-sensitive hosts and Linux).",
    },
    Rule {
        id: "RL007",
        name: "image-missing-alt",
        severity: "low",
        description: "Image has no alt text (accessibility; ![alt](image.png) needs the alt part).",
    },
    Rule {
        id: "RL008",
        name: "path-outside-root",
        severity: "low",
        description: "Relative link escapes the checked root directory, or is an absolute filesystem path.",
    },
];

pub fn get_rule(rule_id: &str) -> &'static Rule {
    RULES
        .iter()
        .find(|rule| rule.id == rule_id)
        .unwrap_or_else(|| panic!("unknown rule id {rule_id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_unique_and_well_formed() {
        assert_eq!(RULES.len(), 8);
        let mut ids: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 8);
        for rule in RULES {
            assert!(rule.id.starts_with("RL"));
            assert!(SEVERITIES.contains(&rule.severity));
            assert!(!rule.name.is_empty());
            assert!(!rule.description.is_empty());
        }
    }
}
