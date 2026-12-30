//! Link / anchor / image checking logic (offline: no network calls are ever made).

use crate::fsutil;
use crate::markdown::{parse_document, Document, Link};
use crate::pytext::{is_py_space, py_lower, py_strip};
use crate::rules::{get_rule, severity_rank};
use regex::{Regex, RegexBuilder};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

pub static MARKDOWN_SUFFIXES: &[&str] = &[".md", ".markdown", ".mdx"];

pub static SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    ".venv",
    "venv",
    "dist",
    "build",
    "__pycache__",
    ".tox",
    ".pytest_cache",
    ".ruff_cache",
    ".mypy_cache",
    ".idea",
    ".vscode",
];

fn re_scheme() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        RegexBuilder::new(r"^([A-Za-z][A-Za-z0-9+.\-]*):(.*)$")
            .dot_matches_new_line(true)
            .build()
            .unwrap()
    })
}
fn re_schemeless() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        RegexBuilder::new(r"^(?:ht|htt|http|https|htps|ttps)[:/]")
            .case_insensitive(true)
            .build()
            .unwrap()
    })
}
fn re_host() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[A-Za-z0-9](?:[A-Za-z0-9\-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9\-]*[A-Za-z0-9])?)*$")
            .unwrap()
    })
}
fn re_port_only() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^:\d+$").unwrap())
}
fn re_drive_path() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z]:[\\/]").unwrap())
}

fn scheme_typo(scheme: &str) -> Option<&'static str> {
    Some(match scheme {
        "htps" => "https",
        "htp" => "http",
        "ttps" => "https",
        "htpss" => "https",
        "httpss" => "https",
        "htttp" => "http",
        "httsp" => "https",
        "hhtps" => "https",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub rule: &'static str,
    pub name: &'static str,
    pub severity: &'static str,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct CheckResult {
    pub root: String,
    pub fail_on: String,
    pub files: Vec<String>,
    pub links_checked: u64,
    pub anchors_checked: u64,
    pub findings: Vec<Finding>,
}

impl CheckResult {
    pub fn counts(&self) -> (u64, u64, u64) {
        let mut high = 0u64;
        let mut medium = 0u64;
        let mut low = 0u64;
        for finding in &self.findings {
            match finding.severity {
                "high" => high += 1,
                "medium" => medium += 1,
                _ => low += 1,
            }
        }
        (high, medium, low)
    }

    pub fn passed(&self) -> bool {
        let threshold = severity_rank(&self.fail_on);
        self.findings
            .iter()
            .all(|f| severity_rank(f.severity) < threshold)
    }
}

// ---------------------------------------------------------------------------
// URL helpers
// ---------------------------------------------------------------------------

/// Return a problem description for a malformed http(s)/ftp URL, else `None`.
pub fn validate_web_url(url: &str, scheme: &str) -> Option<String> {
    let prefix = format!("{scheme}://");
    if !py_lower(url).starts_with(&prefix) {
        return Some(format!(
            "malformed URL: '{scheme}:' links must start with '{prefix}'"
        ));
    }
    let rest = &url[prefix.len()..];
    if rest.is_empty() || rest.starts_with('/') {
        return Some("malformed URL: missing host name".to_string());
    }
    if url.chars().any(is_py_space) {
        return Some(
            "malformed URL: contains whitespace (percent-encode spaces as %20)".to_string(),
        );
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = match authority.rsplit_once('@') {
        Some((_, after)) => after,
        None => authority,
    };
    let mut ipv6 = false;
    let host: String;
    if let Some(after_open) = authority.strip_prefix('[') {
        let end = match after_open.find(']') {
            Some(idx) => idx,
            None => return Some("malformed URL: unterminated IPv6 host".to_string()),
        };
        host = after_open[..end].to_string();
        let port_part = &after_open[end + 1..];
        if !port_part.is_empty() && !re_port_only().is_match(port_part) {
            let shown = port_part.trim_start_matches(':');
            return Some(format!("malformed URL: invalid port '{shown}'"));
        }
        ipv6 = true;
    } else {
        let mut h = authority.to_string();
        if authority.contains(':') {
            let (before, port) = authority.rsplit_once(':').unwrap();
            if port.is_empty() || !port.chars().all(|c| c.is_numeric()) {
                return Some(format!("malformed URL: invalid port '{port}'"));
            }
            h = before.to_string();
        }
        host = h;
    }
    if host.is_empty() {
        return Some("malformed URL: missing host name".to_string());
    }
    if ipv6 {
        if !host.contains(':') {
            return Some(format!("malformed URL: invalid IPv6 host '[{host}]'"));
        }
        return None;
    }
    if !re_host().is_match(&host) {
        return Some(format!("malformed URL: invalid host '{host}'"));
    }
    if !host.contains('.') && py_lower(&host) != "localhost" {
        return Some(format!(
            "malformed URL: host '{host}' has no top-level domain"
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// checker
// ---------------------------------------------------------------------------

pub struct Checker {
    root: String,
    fail_on: String,
    ignore: Vec<String>,
    display_root: String,
    docs: HashMap<String, Document>,
    anchor_index: HashMap<String, Rc<AnchorIndex>>,
}

pub struct AnchorIndex {
    pub exact: HashSet<String>,
    pub lower: HashMap<String, String>,
}

impl Checker {
    pub fn new(
        root: &str,
        fail_on: &str,
        ignore: Vec<String>,
        display_root: Option<&str>,
    ) -> Checker {
        let resolved = fsutil::resolve(root);
        let display = match display_root {
            Some(d) => d.to_string(),
            None => resolved.clone(),
        };
        Checker {
            root: resolved,
            fail_on: fail_on.to_string(),
            ignore,
            display_root: display,
            docs: HashMap::new(),
            anchor_index: HashMap::new(),
        }
    }

    // -- caching ---------------------------------------------------------
    fn doc_for(&mut self, path: &str) -> Result<(), String> {
        let resolved = fsutil::resolve(path);
        if self.docs.contains_key(&resolved) {
            return Ok(());
        }
        let text = match fsutil::read_text_replace(&resolved) {
            Ok(t) => t,
            Err(exc) => return Err(format!("cannot read {}: {}", path, fsutil::strerror(&exc))),
        };
        let document = parse_document(&text);
        self.docs.insert(resolved, document);
        Ok(())
    }

    fn anchors_for(&mut self, path: &str) -> Result<Rc<AnchorIndex>, String> {
        let resolved = fsutil::resolve(path);
        if let Some(index) = self.anchor_index.get(&resolved) {
            return Ok(Rc::clone(index));
        }
        self.doc_for(path)?;
        let anchors = match self.docs.get(&resolved) {
            Some(doc) => doc.anchors.clone(),
            None => Vec::new(),
        };
        let exact: HashSet<String> = anchors.iter().cloned().collect();
        let mut lower: HashMap<String, String> = HashMap::new();
        for anchor in &anchors {
            lower
                .entry(py_lower(anchor))
                .or_insert_with(|| anchor.clone());
        }
        let index = Rc::new(AnchorIndex { exact, lower });
        self.anchor_index.insert(resolved, Rc::clone(&index));
        Ok(index)
    }

    // -- helpers ---------------------------------------------------------
    fn is_ignored(&self, path: &str) -> bool {
        if self.ignore.is_empty() {
            return false;
        }
        let as_given = path.to_string();
        let relative = fsutil::relative_to(&self.root, &fsutil::resolve(path))
            .unwrap_or_else(|| as_given.clone());
        let candidates = [as_given, relative, fsutil::name_of(path)];
        for pattern in &self.ignore {
            for candidate in &candidates {
                if fsutil::fnmatch(candidate, pattern) {
                    return true;
                }
            }
        }
        false
    }

    fn rel(&self, candidate: &str) -> String {
        match fsutil::relative_to(&self.root, candidate) {
            Some(rel) => rel,
            None => candidate.to_string(),
        }
    }

    fn finding(
        &self,
        display: &str,
        link: &Link,
        rule_id: &str,
        target: &str,
        message: String,
    ) -> Finding {
        let rule = get_rule(rule_id);
        Finding {
            file: display.to_string(),
            line: link.line,
            column: link.column,
            rule: rule.id,
            name: rule.name,
            severity: rule.severity,
            target: target.to_string(),
            message,
        }
    }

    fn case_insensitive_lookup(candidate: &str) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        let mut current = candidate.to_string();
        while !fsutil::exists(&current) {
            parts.push(fsutil::name_of(&current));
            let parent = fsutil::parent_of(&current);
            if parent == current {
                return None;
            }
            current = parent;
        }
        for name in parts.iter().rev() {
            if !fsutil::is_dir(&current) {
                return None;
            }
            let mut exact: Option<String> = None;
            let mut ci: Option<String> = None;
            let lower_name = py_lower(name);
            for entry_name in fsutil::entry_names(&current) {
                if entry_name == *name {
                    exact = Some(format!("{}/{}", current, entry_name));
                    break;
                }
                if ci.is_none() && py_lower(&entry_name) == lower_name {
                    ci = Some(format!("{}/{}", current, entry_name));
                }
            }
            current = exact.or(ci)?;
        }
        if current != candidate {
            Some(current)
        } else {
            None
        }
    }

    // -- anchor checking -------------------------------------------------
    fn check_anchor(
        &mut self,
        anchor_path: &str,
        display: &str,
        link: &Link,
        fragment: &str,
        where_: &str,
    ) -> Result<Vec<Finding>, String> {
        let index = self.anchors_for(anchor_path)?;
        let anchor = fsutil::unquote(fragment);
        if index.exact.contains(&anchor) {
            return Ok(Vec::new());
        }
        let key = py_lower(&anchor);
        if let Some(original) = index.lower.get(&key) {
            return Ok(vec![self.finding(
                display,
                link,
                "RL006",
                &link.raw_target,
                format!(
                    "anchor '#{anchor}' matches only with different letter case: the heading slug is '#{original}'"
                ),
            )]);
        }
        Ok(vec![self.finding(
            display,
            link,
            "RL003",
            &link.raw_target,
            format!("no heading or HTML anchor '#{anchor}' in {where_}"),
        )])
    }

    // -- the main per-link check ----------------------------------------
    fn check_link(
        &mut self,
        resolved_self: &str,
        link: &Link,
        display: &str,
    ) -> Result<(Vec<Finding>, u64), String> {
        let mut findings: Vec<Finding> = Vec::new();
        let mut anchors_checked = 0u64;
        let target = py_strip(&link.target).to_string();
        let broken_rule = if link.is_image { "RL002" } else { "RL001" };

        if link.is_image && py_strip(&link.text).is_empty() {
            findings.push(self.finding(
                display,
                link,
                "RL007",
                &link.raw_target,
                "image has no alt text".to_string(),
            ));
        }

        if target.is_empty() {
            findings.push(self.finding(
                display,
                link,
                "RL004",
                &link.raw_target,
                "empty link destination".to_string(),
            ));
            return Ok((findings, anchors_checked));
        }
        if target == "#" {
            return Ok((findings, anchors_checked)); // bare "#" = page top, accepted
        }
        if let Some(fragment) = target.strip_prefix('#') {
            anchors_checked += 1;
            findings.extend(self.check_anchor(
                resolved_self,
                display,
                link,
                fragment,
                "this file",
            )?);
            return Ok((findings, anchors_checked));
        }
        if target.starts_with("//") {
            let combined = format!("https:{target}");
            if let Some(problem) = validate_web_url(&combined, "https") {
                findings.push(self.finding(display, link, "RL005", &link.raw_target, problem));
            }
            return Ok((findings, anchors_checked));
        }
        if target.starts_with("\\\\")
            || target.starts_with("~/")
            || re_drive_path().is_match(&target)
        {
            findings.push(self.finding(
                display,
                link,
                "RL008",
                &link.raw_target,
                "absolute filesystem path cannot resolve inside a repository".to_string(),
            ));
            return Ok((findings, anchors_checked));
        }

        if let Some(caps) = re_scheme().captures(&target) {
            let scheme = py_lower(caps.get(1).unwrap().as_str());
            let rest = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            if matches!(scheme.as_str(), "http" | "https" | "ftp" | "ftps") {
                if let Some(problem) = validate_web_url(&target, &scheme) {
                    findings.push(self.finding(display, link, "RL005", &link.raw_target, problem));
                }
            } else if scheme == "mailto" {
                if py_strip(rest).is_empty() {
                    findings.push(self.finding(
                        display,
                        link,
                        "RL005",
                        &link.raw_target,
                        "mailto: link has no address".to_string(),
                    ));
                }
            } else if scheme == "tel" {
                if py_strip(rest).is_empty() {
                    findings.push(self.finding(
                        display,
                        link,
                        "RL005",
                        &link.raw_target,
                        "tel: link has no number".to_string(),
                    ));
                }
            } else if matches!(scheme.as_str(), "data" | "sms" | "irc" | "ssh" | "git") {
                // known non-web scheme: accepted as-is
            } else {
                let mut message = format!("unknown URL scheme '{scheme}:'");
                if let Some(suggestion) = scheme_typo(&scheme) {
                    message.push_str(&format!(" — did you mean '{suggestion}://'?"));
                }
                findings.push(self.finding(display, link, "RL005", &link.raw_target, message));
            }
            return Ok((findings, anchors_checked));
        }

        if py_lower(&target).starts_with("www.") || re_schemeless().is_match(&target) {
            let stripped = target.trim_start_matches('/');
            findings.push(self.finding(
                display,
                link,
                "RL005",
                &link.raw_target,
                format!("malformed external URL: missing scheme (write 'https://{stripped}')"),
            ));
            return Ok((findings, anchors_checked));
        }

        // ---- local path ------------------------------------------------
        let (path_part, fragment) = match target.split_once('#') {
            Some((before, after)) => (before.to_string(), after.to_string()),
            None => (target.clone(), String::new()),
        };
        let path_part = path_part
            .split_once('?')
            .map(|(before, _)| before)
            .unwrap_or(&path_part)
            .to_string();
        let decoded = fsutil::unquote(&path_part);
        if decoded.starts_with('\\')
            || re_drive_path().is_match(&decoded)
            || decoded.starts_with("~/")
        {
            findings.push(self.finding(
                display,
                link,
                "RL008",
                &link.raw_target,
                "absolute filesystem path cannot resolve inside a repository".to_string(),
            ));
            return Ok((findings, anchors_checked));
        }
        if py_strip(&decoded).is_empty() {
            // e.g. "?query#frag": same document
            if !fragment.is_empty() {
                anchors_checked += 1;
                findings.extend(self.check_anchor(
                    resolved_self,
                    display,
                    link,
                    &fragment,
                    "this file",
                )?);
            }
            return Ok((findings, anchors_checked));
        }

        let (mut candidate, root_relative) = if let Some(stripped) = decoded.strip_prefix('/') {
            let joined = if stripped.is_empty() {
                self.root.clone()
            } else {
                format!("{}/{}", self.root, stripped)
            };
            (fsutil::normpath(&joined), true)
        } else {
            let parent = fsutil::parent_of(resolved_self);
            (fsutil::normpath(&format!("{parent}/{decoded}")), false)
        };

        if fsutil::relative_to(&self.root, &candidate).is_none() {
            let escaped = fsutil::relpath(&candidate, &fsutil::parent_of(resolved_self));
            findings.push(self.finding(
                display,
                link,
                "RL008",
                &link.raw_target,
                format!(
                    "relative link escapes the root directory '{}': {escaped}",
                    self.display_root
                ),
            ));
            return Ok((findings, anchors_checked));
        }

        if !fsutil::exists(&candidate) {
            match Self::case_insensitive_lookup(&candidate) {
                None => {
                    let kind = if link.is_image { "image" } else { "link" };
                    let prefix = if root_relative {
                        "root-relative"
                    } else {
                        "relative"
                    };
                    findings.push(self.finding(
                        display,
                        link,
                        broken_rule,
                        &link.raw_target,
                        format!(
                            "{prefix} {kind} target does not exist: {}",
                            self.rel(&candidate)
                        ),
                    ));
                    return Ok((findings, anchors_checked));
                }
                Some(actual) => {
                    findings.push(self.finding(
                        display,
                        link,
                        "RL006",
                        &link.raw_target,
                        format!(
                            "path exists only with different letter case: '{}'",
                            self.rel(&actual)
                        ),
                    ));
                    candidate = actual;
                }
            }
        }

        if !fragment.is_empty() {
            let suffix = py_lower(&fsutil::suffix_of(&candidate));
            if fsutil::is_dir(&candidate) || MARKDOWN_SUFFIXES.contains(&suffix.as_str()) {
                let anchor_path = if fsutil::is_dir(&candidate) {
                    format!("{}/README.md", candidate)
                } else {
                    candidate.clone()
                };
                if fsutil::exists(&anchor_path) {
                    anchors_checked += 1;
                    let where_ = format!("'{}'", self.rel(&candidate));
                    findings.extend(self.check_anchor(
                        &anchor_path,
                        display,
                        link,
                        &fragment,
                        &where_,
                    )?);
                }
            }
        }

        Ok((findings, anchors_checked))
    }

    // -- entry point -----------------------------------------------------
    pub fn check(&mut self, files: &[String]) -> Result<CheckResult, String> {
        let mut result = CheckResult {
            root: self.display_root.clone(),
            fail_on: self.fail_on.clone(),
            ..CheckResult::default()
        };
        for path in files {
            if self.is_ignored(path) {
                continue;
            }
            let display = path.clone();
            result.files.push(display.clone());
            self.doc_for(path)?;
            let resolved = fsutil::resolve(path);
            let links: Vec<Link> = match self.docs.get(&resolved) {
                Some(doc) => doc.links.clone(),
                None => Vec::new(),
            };
            for link in &links {
                result.links_checked += 1;
                let (findings, anchors) = self.check_link(&resolved, link, &display)?;
                result.findings.extend(findings);
                result.anchors_checked += anchors;
            }
        }
        result.findings.sort_by(|a, b| {
            (a.file.as_str(), a.line, a.column, a.rule).cmp(&(
                b.file.as_str(),
                b.line,
                b.column,
                b.rule,
            ))
        });
        Ok(result)
    }
}

// ---------------------------------------------------------------------------
// file discovery
// ---------------------------------------------------------------------------

/// Expand directories into Markdown files; deterministic order; no duplicates.
pub fn collect_markdown_files(paths: &[String]) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in paths {
        let path = fsutil::normalise_path(raw);
        if fsutil::is_dir(&path) {
            let mut found: Vec<String> = Vec::new();
            for candidate in fsutil::rglob_all(&path) {
                if !fsutil::is_file(&candidate) {
                    continue;
                }
                let suffix = py_lower(&fsutil::suffix_of(&candidate));
                if !MARKDOWN_SUFFIXES.contains(&suffix.as_str()) {
                    continue;
                }
                let rel = fsutil::relative_to(&path, &candidate).unwrap_or_default();
                let parts: Vec<&str> = rel.split('/').collect();
                let rel_parts: &[&str] = if parts.len() <= 1 {
                    &[]
                } else {
                    &parts[..parts.len() - 1]
                };
                if rel_parts.iter().any(|part| SKIP_DIRS.contains(part)) {
                    continue;
                }
                found.push(candidate);
            }
            for candidate in found {
                let resolved = fsutil::resolve(&candidate);
                if seen.insert(resolved) {
                    files.push(candidate);
                }
            }
        } else if fsutil::is_file(&path) {
            let suffix = py_lower(&fsutil::suffix_of(&path));
            if !MARKDOWN_SUFFIXES.contains(&suffix.as_str()) {
                return Err(format!(
                    "{raw}: not a Markdown file (expected .md, .markdown or .mdx)"
                ));
            }
            let resolved = fsutil::resolve(&path);
            if seen.insert(resolved) {
                files.push(path);
            }
        } else {
            return Err(format!("{raw}: no such file or directory"));
        }
    }
    Ok(files)
}

/// Root for root-relative (/path) links and outside-root detection.
///
/// The directory given on the command line wins; for several paths their common
/// parent is used; for a single file its own directory.
pub fn default_root(paths: &[String], files: &[String]) -> String {
    let mut directories: Vec<String> = Vec::new();
    for raw in paths {
        let normal = fsutil::normalise_path(raw);
        if fsutil::is_dir(&normal) {
            directories.push(fsutil::resolve(&normal));
        }
    }
    if !directories.is_empty() {
        if directories.len() == 1 && paths.len() == 1 {
            return directories[0].clone();
        }
        let mut candidates: Vec<String> = Vec::new();
        for raw in paths {
            let normal = fsutil::normalise_path(raw);
            let resolved = fsutil::resolve(&normal);
            if fsutil::is_dir(&normal) {
                candidates.push(resolved);
            } else {
                candidates.push(fsutil::parent_of(&resolved));
            }
        }
        return fsutil::commonpath(&candidates);
    }
    let mut parents: Vec<String> = Vec::new();
    for file in files {
        let resolved = fsutil::resolve(file);
        parents.push(fsutil::parent_of(&resolved));
    }
    if parents.is_empty() {
        parents.push(fsutil::cwd());
    }
    fsutil::commonpath(&parents)
}

#[allow(dead_code)]
fn _document_use(doc: &Document) -> usize {
    doc.lines.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_web_url_cases() {
        let cases: &[(&str, &str, bool)] = &[
            ("https://example.com", "https", true),
            ("http://EXAMPLE.COM/Path", "http", true),
            ("https://sub.domain.co.kr/a/b", "https", true),
            ("https://xn--9d0b75i.com/", "https", true),
            ("https://", "https", false),
            ("http:///path", "http", false),
            ("https://example", "https", false),
            ("https://exa_mple.com", "https", false),
            ("https://-bad.com", "https", false),
            ("https://example..com", "https", false),
            ("https://example.com:99999x", "https", false),
            ("https://example.com/a b", "https", false),
            ("http:example.com", "http", false),
            ("//example.com", "https", false),
            ("https://[::1]:8080/x", "https", true),
            ("https://user@example.com/x", "https", true),
            ("ftp://files.example.com/a.txt", "ftp", true),
            ("http://localhost:8000/x", "http", true),
        ];
        for (url, scheme, ok) in cases {
            let problem = validate_web_url(url, scheme);
            assert_eq!(problem.is_none(), *ok, "{url}: {problem:?}");
        }
    }
}
