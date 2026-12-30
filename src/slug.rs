//! GitHub-style heading slugs.
//!
//! The algorithm mirrors how GitHub anchors headings (`github-slugger`):
//!
//! 1. render the heading's inline Markdown to plain text,
//! 2. lowercase it,
//! 3. drop everything that is not a Unicode letter, digit, space, `-` or `_`
//!    (so Korean, CJK, accented letters and digits survive; punctuation, emoji and
//!    symbols are removed),
//! 4. turn every space into `-` (runs of spaces become runs of hyphens),
//! 5. append `-1`, `-2`, ... to repeated slugs, in order of appearance.

use crate::pytext::{py_lower, py_split_ws, py_strip};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

fn re_html_tag() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap())
}
fn re_image() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"!\[([^\]]*)\]\([^)]*\)").unwrap())
}
fn re_image_ref() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"!\[([^\]]*)\]\[[^\]]*\]").unwrap())
}
fn re_link() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap())
}
fn re_link_ref() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[([^\]]*)\]\[[^\]]*\]").unwrap())
}
fn re_escape() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\\([\\`*_{}\[\]()#+\-.!|~])").unwrap())
}

fn sub_keep_group1(re: &Regex, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for caps in re.captures_iter(text) {
        let whole = caps.get(0).unwrap();
        out.push_str(&text[last..whole.start()]);
        if let Some(g1) = caps.get(1) {
            out.push_str(g1.as_str());
        }
        last = whole.end();
    }
    out.push_str(&text[last..]);
    out
}

/// Python `re.sub(r"(?<![A-Za-z0-9])_+|_+(?![A-Za-z0-9])", "", text)` (no look-around
/// in the regex crate, so the two alternatives are emulated explicitly).
fn remove_emphasis_underscores(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_alnum = |c: char| c.is_ascii_alphanumeric();
    let mut out = String::with_capacity(text.len());
    let mut p = 0usize;
    let n = chars.len();
    while p < n {
        if chars[p] != '_' {
            out.push(chars[p]);
            p += 1;
            continue;
        }
        let mut e = p;
        while e < n && chars[e] == '_' {
            e += 1;
        }
        // alt 1: (?<![A-Za-z0-9])_+
        if p == 0 || !is_alnum(chars[p - 1]) {
            p = e;
            continue;
        }
        // alt 2: _+(?![A-Za-z0-9]) with backtracking
        let after_ok = e >= n || !is_alnum(chars[e]);
        if after_ok {
            p = e;
            continue;
        }
        if e - p > 1 {
            // greedy match backtracks one underscore; the next char is '_' (not alnum)
            p = e - 1;
            continue;
        }
        out.push('_');
        p = e;
    }
    out
}

/// Render inline Markdown to the text GitHub would put in the heading.
pub fn plain_text(inline: &str) -> String {
    let mut text = py_strip(inline).to_string();
    let mut placeholders: Vec<(String, String)> = Vec::new();
    // escape replacement with placeholders
    {
        let re = re_escape();
        let mut out = String::with_capacity(text.len());
        let mut last = 0usize;
        for caps in re.captures_iter(&text) {
            let whole = caps.get(0).unwrap();
            out.push_str(&text[last..whole.start()]);
            let ch = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let key = format!("\x00{}\x00", placeholders.len());
            placeholders.push((key.clone(), ch));
            out.push_str(&key);
            last = whole.end();
        }
        out.push_str(&text[last..]);
        text = out;
    }
    text = re_html_tag().replace_all(&text, "").into_owned();
    text = sub_keep_group1(re_image(), &text);
    text = sub_keep_group1(re_image_ref(), &text);
    text = sub_keep_group1(re_link(), &text);
    text = sub_keep_group1(re_link_ref(), &text);
    text = text.replace('`', "");
    text = remove_emphasis_underscores(&text);
    for marker in ["**", "~~", "*"] {
        text = text.replace(marker, "");
    }
    for (key, ch) in &placeholders {
        text = text.replace(key, ch);
    }
    py_split_ws(&text).join(" ")
}

/// Slug for one heading, before duplicate disambiguation.
pub fn slugify(text: &str) -> String {
    let lowered = py_lower(text);
    let mut kept = String::new();
    for ch in lowered.chars() {
        if ch == ' ' {
            kept.push('-');
        } else if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            kept.push(ch);
        }
    }
    kept
}

/// Assigns unique slugs in document order, like github-slugger.
#[derive(Default)]
pub struct Slugger {
    used: HashSet<String>,
    counts: HashMap<String, usize>,
}

impl Slugger {
    pub fn new() -> Slugger {
        Slugger::default()
    }

    pub fn slug(&mut self, heading: &str) -> String {
        let base = slugify(heading);
        if !self.used.contains(&base) {
            self.used.insert(base.clone());
            self.counts.entry(base.clone()).or_insert(0);
            return base;
        }
        let mut counter = self.counts.get(&base).copied().unwrap_or(0);
        loop {
            counter += 1;
            let candidate = format!("{base}-{counter}");
            if !self.used.contains(&candidate) {
                self.counts.insert(base.clone(), counter);
                self.used.insert(candidate.clone());
                return candidate;
            }
        }
    }

    pub fn add(&mut self, heading: &str) -> String {
        self.slug(heading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_matches_github() {
        let cases: &[(&str, &str)] = &[
            ("Hello World", "hello-world"),
            ("Quick start", "quick-start"),
            ("빠른 시작", "빠른-시작"),
            ("설치 방법 (Linux)", "설치-방법-linux"),
            ("1. Getting Started", "1-getting-started"),
            ("API: v2.0 — Release Notes!", "api-v20--release-notes"),
            ("snake_case_name", "snake_case_name"),
            ("a  b", "a--b"),
            ("Café déjà vu", "café-déjà-vu"),
            ("Emoji 🚀 party 🎉", "emoji--party-"),
            ("日本語 の 見出し", "日本語-の-見出し"),
            ("Dash - already", "dash---already"),
            ("", ""),
        ];
        for (heading, expected) in cases {
            assert_eq!(slugify(heading), *expected, "{heading}");
        }
    }

    #[test]
    fn plain_text_cases() {
        let cases: &[(&str, &str)] = &[
            ("Hello World", "Hello World"),
            ("**Bold** and _em_ and `code`", "Bold and em and code"),
            ("See [the docs](https://example.com)", "See the docs"),
            ("![alt text](img.png) Title", "alt text Title"),
            ("`my_var` stays", "my_var stays"),
            ("snake_case stays", "snake_case stays"),
            ("<b>html</b> tag", "html tag"),
            ("escaped \\*star\\*", "escaped *star*"),
            ("  spaced   out  ", "spaced out"),
        ];
        for (inline, expected) in cases {
            assert_eq!(plain_text(inline), *expected, "{inline}");
        }
    }

    #[test]
    fn underscore_emphasis_removal_matches_python() {
        assert_eq!(remove_emphasis_underscores("_a_"), "a");
        assert_eq!(remove_emphasis_underscores("a__b"), "ab");
        assert_eq!(remove_emphasis_underscores("a__1"), "a1");
        assert_eq!(
            remove_emphasis_underscores("snake_case_name"),
            "snake_case_name"
        );
        assert_eq!(remove_emphasis_underscores("__init__"), "init");
    }

    #[test]
    fn slugger_duplicates_and_collisions() {
        let mut slugger = Slugger::new();
        let slugs: Vec<String> = ["Setup", "Setup", "Setup", "Other", "Setup"]
            .iter()
            .map(|s| slugger.slug(s))
            .collect();
        assert_eq!(
            slugs,
            vec!["setup", "setup-1", "setup-2", "other", "setup-3"]
        );

        let mut slugger = Slugger::new();
        assert_eq!(slugger.slug("Setup"), "setup");
        assert_eq!(slugger.slug("Setup 1"), "setup-1");
        assert_eq!(slugger.slug("Setup"), "setup-2");

        let mut slugger = Slugger::new();
        let slugs: Vec<String> = ["설치", "설치", "사용 방법"]
            .iter()
            .map(|s| slugger.slug(s))
            .collect();
        assert_eq!(slugs, vec!["설치", "설치-1", "사용-방법"]);
    }
}
