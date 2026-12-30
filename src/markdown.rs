//! A small, dependency-free Markdown scanner for links, images and heading anchors.
//!
//! Deliberately not a full CommonMark parser. What it handles:
//!
//! * fenced code blocks (``` and ~~~, any length >= 3, also inside blockquotes)
//!   and their contents are ignored completely;
//! * HTML comments `<!-- ... -->` (single or multi-line) are ignored;
//! * inline code spans (`` `...` ``, ``` ``...`` ```, ...) are ignored;
//! * ATX headings (`#` .. `######`) and setext headings (`===` / `---`);
//! * inline links `[text](dest "title")` and images `![alt](src)`, with
//!   balanced parentheses and `<pointy bracket>` destinations;
//! * reference links `[text][label]`, `[text][]`, `[text]` and image
//!   references, resolved against link definitions `[label]: dest`;
//! * HTML anchors (`id="..."` / `name="..."`) that also make a fragment valid.
//!
//! Positions are 1-based lines and 1-based columns of the opening `[` (or `!`
//! for images).

use crate::pytext::{char_len, is_py_space, py_lower, py_splitlines, py_strip};
use crate::slug::{plain_text, Slugger};
use regex::Regex;
use std::sync::OnceLock;

fn re_atx() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}(#{1,6})(?:[ \t]+(.*?))?[ \t]*$").unwrap())
}
fn re_atx_closing() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[ \t]+#+[ \t]*$").unwrap())
}
fn re_fence() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})(.*)$").unwrap())
}
fn re_setext() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}(=+|-+)[ \t]*$").unwrap())
}
fn re_def() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}\[([^\[\]^][^\[\]]*)\]:[ \t]*(.*)$").unwrap())
}
fn re_html_anchor() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"<[^>]*?\b(?:id|name)\s*=\s*["']([^"']+)["']"#).unwrap())
}
fn re_thematic() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^ {0,3}(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})$").unwrap()
    })
}
fn re_blockquote() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^ {0,3}> ?").unwrap())
}
fn re_dest_title() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"^(.+?)\s+(?:"[^"]*"|'[^']*'|\([^()]*\))\s*$"#).unwrap())
}
fn re_ordered_prefix() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\d+[.)]\s").unwrap())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub line: usize,
    pub level: usize,
    pub text: String,
    pub slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub line: usize,
    pub column: usize,
    pub target: String,
    pub raw_target: String,
    pub text: String,
    pub is_image: bool,
    pub kind: String, // "inline" or "reference"
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub label: String,
    pub target: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Definitions {
    entries: Vec<(String, Definition)>,
}

impl Definitions {
    pub fn get(&self, key: &str) -> Option<&Definition> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: String, def: Definition) {
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = def;
        } else {
            self.entries.push((key, def));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct Document {
    pub lines: Vec<String>,
    pub masked: Vec<String>,
    pub headings: Vec<Heading>,
    pub anchors: Vec<String>,
    pub links: Vec<Link>,
    pub definitions: Definitions,
}

// ---------------------------------------------------------------------------
// masking
// ---------------------------------------------------------------------------

pub fn strip_blockquote(line: &str) -> String {
    let mut rest = line.to_string();
    loop {
        let end = match re_blockquote().find(&rest) {
            Some(m) if m.start() == 0 => m.end(),
            _ => return rest,
        };
        let next = rest[end..].to_string();
        rest = next;
    }
}

fn spaces(count: usize) -> String {
    " ".repeat(count)
}

/// Blank out fenced code blocks, fence lines included.
pub fn mask_fences(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in lines {
        let candidate = strip_blockquote(line);
        let caps = re_fence().captures(&candidate);
        let mut match_info: Option<(String, String)> = None;
        if let Some(c) = &caps {
            if c.get(0).map(|m| m.start()) == Some(0) {
                let marker = c.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
                let info = c.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
                match_info = Some((marker, info));
            }
        }
        if let Some((fchar, flen)) = fence {
            out.push(spaces(char_len(line)));
            if let Some((marker, info)) = &match_info {
                if marker.starts_with(fchar)
                    && char_len(marker) >= flen
                    && py_strip(info).is_empty()
                {
                    fence = None;
                }
            }
            continue;
        }
        if let Some((marker, info)) = match_info {
            if marker.starts_with('`') && info.contains('`') {
                out.push(line.clone()); // not a fence: backtick info strings cannot hold backticks
                continue;
            }
            let mchar = marker.chars().next().unwrap_or('`');
            fence = Some((mchar, char_len(&marker)));
            out.push(spaces(char_len(line)));
            continue;
        }
        out.push(line.clone());
    }
    out
}

fn find_sub(chars: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || chars.len() < needle.len() {
        return None;
    }
    let n = chars.len();
    let m = needle.len();
    let mut i = from;
    while i + m <= n {
        if chars[i..i + m] == *needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Blank out `<!-- ... -->` comments while keeping line lengths.
pub fn mask_comments(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_comment = false;
    let open: Vec<char> = "<!--".chars().collect();
    let close: Vec<char> = "-->".chars().collect();
    for line in lines {
        let mut chars: Vec<char> = line.chars().collect();
        let n = chars.len();
        let mut i = 0usize;
        while i < n {
            if in_comment {
                match find_sub(&chars, &close, i) {
                    None => {
                        for slot in chars.iter_mut().skip(i) {
                            *slot = ' ';
                        }
                        i = n;
                    }
                    Some(end) => {
                        for slot in chars.iter_mut().take(end + 3).skip(i) {
                            *slot = ' ';
                        }
                        i = end + 3;
                        in_comment = false;
                    }
                }
            } else {
                match find_sub(&chars, &open, i) {
                    None => break,
                    Some(start) => {
                        in_comment = true;
                        i = start;
                    }
                }
            }
        }
        out.push(chars.into_iter().collect());
    }
    out
}

/// Blank out inline code spans (`` `code` ``, ``` ``code`` ```) keeping positions.
pub fn mask_inline_code(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = chars.clone();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        if chars[i] != '`' {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && chars[j] == '`' {
            j += 1;
        }
        let ticks = j - i;
        let mut k = j;
        let mut closing: isize = -1;
        while k < n {
            if chars[k] == '`' {
                let mut m = k;
                while m < n && chars[m] == '`' {
                    m += 1;
                }
                if m - k == ticks {
                    closing = m as isize;
                    break;
                }
                k = m;
            } else {
                k += 1;
            }
        }
        if closing == -1 {
            i = j;
            continue;
        }
        let closing = closing as usize;
        for slot in out.iter_mut().take(closing).skip(i) {
            *slot = ' ';
        }
        i = closing;
    }
    out.into_iter().collect()
}

// ---------------------------------------------------------------------------
// destinations
// ---------------------------------------------------------------------------

/// Return the destination part of `(destination "optional title")`.
pub fn split_destination(inner: &str) -> String {
    let text = py_strip(inner);
    if text.is_empty() {
        return String::new();
    }
    if let Some(stripped) = text.strip_prefix('<') {
        if let Some(end) = stripped.find('>') {
            return stripped[..end].to_string();
        }
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() >= 2
        && (chars[0] == '"' || chars[0] == '\'')
        && chars[chars.len() - 1] == chars[0]
    {
        return String::new(); // only a title: the destination is empty
    }
    if let Some(caps) = re_dest_title().captures(text) {
        if let Some(m) = caps.get(1) {
            return m.as_str().to_string();
        }
    }
    text.to_string()
}

/// Index of the `)` matching `line[open_idx] == '('`, or -1.
fn find_paren_end(line: &[char], open_idx: usize) -> isize {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let n = line.len();
    let mut i = open_idx;
    while i < n {
        let ch = line[i];
        if ch == '\\' && i + 1 < n {
            i += 2;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if (ch == '"' || ch == '\'') && (i == open_idx + 1 || is_py_space(line[i - 1])) {
            quote = Some(ch);
        } else if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth == 0 {
                return i as isize;
            }
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------------------
// inline scanning
// ---------------------------------------------------------------------------

fn scan_inline(
    text_line: &[char],
    original: &[char],
    lineno: usize,
    definitions: &Definitions,
) -> Vec<Link> {
    let mut links: Vec<Link> = Vec::new();
    let n = text_line.len();
    let mut i = 0usize;
    while i < n {
        let ch = text_line[i];
        if ch == '\\' {
            i += 2;
            continue;
        }
        let is_image = ch == '!' && i + 1 < n && text_line[i + 1] == '[';
        if ch != '[' && !is_image {
            i += 1;
            continue;
        }
        let column = i + 1;
        let open_idx = if is_image { i + 1 } else { i };
        let mut depth = 0i32;
        let mut j = open_idx;
        while j < n {
            if text_line[j] == '\\' {
                j += 2;
                continue;
            }
            if text_line[j] == '[' {
                depth += 1;
            } else if text_line[j] == ']' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            j += 1;
        }
        if j >= n || depth != 0 {
            i += 1;
            continue;
        }
        let label_text: String = original[open_idx + 1..j].iter().collect();
        // [text](destination ...)
        if j + 1 < n && text_line[j + 1] == '(' {
            let close = find_paren_end(text_line, j + 1);
            if close != -1 {
                let close = close as usize;
                let inner: String = text_line[j + 2..close].iter().collect();
                let destination = split_destination(&inner);
                links.push(Link {
                    line: lineno,
                    column,
                    target: destination,
                    raw_target: py_strip(&inner).to_string(),
                    text: label_text.clone(),
                    is_image,
                    kind: "inline".to_string(),
                });
                i = close + 1;
                continue;
            }
        }
        // [text][label] / [text][]
        if j + 1 < n && text_line[j + 1] == '[' {
            let mut k = j + 2;
            while k < n && text_line[k] != ']' && text_line[k] != '[' {
                k += 1;
            }
            if k < n && text_line[k] == ']' {
                let label_raw: String = original[j + 2..k].iter().collect();
                let mut label = py_strip(&label_raw).to_string();
                if label.is_empty() {
                    label = py_strip(&label_text).to_string();
                }
                if let Some(defn) = definitions.get(&py_lower(&label)) {
                    links.push(Link {
                        line: lineno,
                        column,
                        target: defn.target.clone(),
                        raw_target: defn.target.clone(),
                        text: label_text.clone(),
                        is_image,
                        kind: "reference".to_string(),
                    });
                    i = k + 1;
                    continue;
                }
            }
        }
        // shortcut reference [label] / ![label]
        let key = py_lower(py_strip(&label_text));
        if !key.is_empty() {
            if let Some(defn) = definitions.get(&key) {
                links.push(Link {
                    line: lineno,
                    column,
                    target: defn.target.clone(),
                    raw_target: defn.target.clone(),
                    text: label_text.clone(),
                    is_image,
                    kind: "reference".to_string(),
                });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    links
}

// ---------------------------------------------------------------------------
// headings
// ---------------------------------------------------------------------------

fn looks_like_heading_text(line: &str) -> bool {
    let stripped = py_strip(line);
    if stripped.is_empty() {
        return false;
    }
    for prefix in ["#", ">", "|", "- ", "* ", "+ "] {
        if stripped.starts_with(prefix) {
            return false;
        }
    }
    if re_ordered_prefix().is_match(stripped) {
        return false;
    }
    if re_thematic().is_match(line) {
        return false;
    }
    true
}

pub fn parse_document(text: &str) -> Document {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
    let fenced = mask_fences(&lines);
    let masked = mask_comments(&fenced);

    let mut document = Document {
        lines: lines.clone(),
        masked: masked.clone(),
        headings: Vec::new(),
        anchors: Vec::new(),
        links: Vec::new(),
        definitions: Definitions::default(),
    };
    let mut slugger = Slugger::new();
    let mut atx_lines: Vec<usize> = Vec::new();
    let mut def_lines: Vec<usize> = Vec::new();
    let mut setext_used: Vec<usize> = Vec::new();
    let inline_masked: Vec<String> = masked.iter().map(|line| mask_inline_code(line)).collect();

    for (idx, line) in masked.iter().enumerate() {
        let lineno = idx + 1;
        for caps in re_html_anchor().captures_iter(&inline_masked[idx]) {
            if let Some(m) = caps.get(1) {
                document.anchors.push(m.as_str().to_string());
            }
        }

        if let Some(caps) = re_atx().captures(line) {
            if caps.get(0).map(|m| m.start()) == Some(0) {
                let raw2 = caps.get(2).map(|m| m.as_str()).unwrap_or("");
                let stripped = py_strip(raw2);
                let content = py_strip(&re_atx_closing().replace(stripped, "")).to_string();
                atx_lines.push(idx);
                if !content.is_empty() {
                    let plain = plain_text(&content);
                    if !plain.is_empty() {
                        let level = caps.get(1).map(|m| m.as_str().len()).unwrap_or(1);
                        let slug = slugger.add(&plain);
                        document.headings.push(Heading {
                            line: lineno,
                            level,
                            text: plain,
                            slug: slug.clone(),
                        });
                        document.anchors.push(slug);
                    }
                }
                continue;
            }
        }

        if let Some(caps) = re_def().captures(line) {
            if caps.get(0).map(|m| m.start()) == Some(0) {
                let label = py_strip(caps.get(1).map(|m| m.as_str()).unwrap_or("")).to_string();
                let rest = py_strip(caps.get(2).map(|m| m.as_str()).unwrap_or("")).to_string();
                if !label.is_empty() && !rest.is_empty() {
                    let target = split_destination(&rest);
                    let bracket_col = line.chars().position(|c| c == '[').unwrap_or(0) + 1;
                    document.definitions.insert(
                        py_lower(&label),
                        Definition {
                            label,
                            target,
                            line: lineno,
                            column: bracket_col,
                        },
                    );
                    def_lines.push(idx);
                    continue;
                }
            }
        }

        if let Some(caps) = re_setext().captures(line) {
            let is_setext = caps.get(0).map(|m| m.start()) == Some(0);
            if is_setext
                && idx > 0
                && !atx_lines.contains(&(idx - 1))
                && !def_lines.contains(&(idx - 1))
                && !setext_used.contains(&(idx - 1))
            {
                let previous = &masked[idx - 1];
                if looks_like_heading_text(previous) {
                    let plain = plain_text(py_strip(previous));
                    if !plain.is_empty() {
                        let marker = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                        let level = if marker.starts_with('=') { 1 } else { 2 };
                        let slug = slugger.add(&plain);
                        document.headings.push(Heading {
                            line: idx,
                            level,
                            text: plain,
                            slug: slug.clone(),
                        });
                        document.anchors.push(slug);
                        setext_used.push(idx - 1);
                    }
                }
            }
        }
    }

    for idx in 0..masked.len() {
        if def_lines.contains(&idx) {
            continue;
        }
        let scan_line = &inline_masked[idx];
        if !scan_line.contains('[') {
            continue;
        }
        let scan_chars: Vec<char> = scan_line.chars().collect();
        let orig_chars: Vec<char> = lines[idx].chars().collect();
        // `lines[idx]` and `masked[idx]` have identical char lengths (masking keeps positions)
        let orig = if orig_chars.len() == scan_chars.len() {
            orig_chars
        } else {
            scan_chars.clone()
        };
        document.links.extend(scan_inline(
            &scan_chars,
            &orig,
            idx + 1,
            &document.definitions.clone(),
        ));
    }

    document.links.sort_by_key(|l| (l.line, l.column));
    document
}

#[allow(dead_code)]
fn _splitlines_use(text: &str) -> Vec<&str> {
    py_splitlines(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(doc: &Document) -> Vec<String> {
        doc.links.iter().map(|l| l.target.clone()).collect()
    }

    #[test]
    fn inline_links_and_images() {
        let text = "See [docs](docs/guide.md) and ![logo](assets/logo.png \"Logo\").\n";
        let doc = parse_document(text);
        assert_eq!(targets(&doc), vec!["docs/guide.md", "assets/logo.png"]);
        let link = &doc.links[0];
        let image = &doc.links[1];
        assert_eq!(
            (
                link.line,
                link.column,
                link.text.as_str(),
                link.is_image,
                link.kind.as_str()
            ),
            (1, 5, "docs", false, "inline")
        );
        assert_eq!(
            (
                image.line,
                image.column,
                image.text.as_str(),
                image.is_image
            ),
            (
                1,
                text.chars().position(|c| c == '!').unwrap() + 1,
                "logo",
                true
            )
        );
    }

    #[test]
    fn columns_are_one_based() {
        let text = "# Title\n\nparagraph\n\ntext [a](a.md) and [b](b.md)\n";
        let doc = parse_document(text);
        assert_eq!(
            doc.links
                .iter()
                .map(|l| (l.line, l.column))
                .collect::<Vec<_>>(),
            vec![(5, 6), (5, 20)]
        );
    }

    #[test]
    fn fenced_code_and_inline_code_and_comments_are_skipped() {
        let text = "before [real](real.md)\n```bash\n[fake](missing.md)\n![fake](missing.png)\n```\nafter [real2](real2.md)\n~~~\n[fake2](missing2.md)\n~~~\n";
        let doc = parse_document(text);
        assert_eq!(targets(&doc), vec!["real.md", "real2.md"]);

        let text = "````\n```\n[fake](x.md)\n```\n````\n[real](y.md)\n";
        assert_eq!(targets(&parse_document(text)), vec!["y.md"]);
        let text = "```\n[fake](x.md)\n````\n[still fake](z.md)\n";
        assert_eq!(targets(&parse_document(text)), vec!["z.md"]);
        let text = "```python\nprint('```')\n[fake](x.md)\n```\n[real](y.md)\n";
        assert_eq!(targets(&parse_document(text)), vec!["y.md"]);
        let text = "``` `not a fence`\n[real](y.md)\n";
        assert_eq!(targets(&parse_document(text)), vec!["y.md"]);
        let text = "> ```\n> [fake](x.md)\n> ```\n[real](y.md)\n";
        assert_eq!(targets(&parse_document(text)), vec!["y.md"]);
        let text = "```\n[fake](x.md)\n[also fake](z.md)\n";
        assert!(targets(&parse_document(text)).is_empty());

        let text =
            "a `[fake](x.md)` and ``[fake2](y.md)`` and `` `nested` `` but [real](r.md) stays\n";
        assert_eq!(targets(&parse_document(text)), vec!["r.md"]);
        let line = "``code ` with [x](y.md) inside`` [real](r.md)";
        assert_eq!(targets(&parse_document(line)), vec!["r.md"]);
        assert_eq!(
            targets(&parse_document("a lone ` backtick then [real](r.md)\n")),
            vec!["r.md"]
        );

        let text = "[real](r.md) <!-- [fake](x.md) --> still real [r2](r2.md)\n<!--\n[fake2](y.md)\n-->\nafter [r3](r3.md)\n";
        assert_eq!(
            targets(&parse_document(text)),
            vec!["r.md", "r2.md", "r3.md"]
        );
    }

    #[test]
    fn brackets_parens_and_titles() {
        assert_eq!(
            targets(&parse_document("\\[not a link](x.md) and [real](r.md)\n")),
            vec!["r.md"]
        );
        let doc = parse_document("see [![badge](badge.svg) the docs](docs/index.md)\n");
        assert_eq!(targets(&doc), vec!["docs/index.md"]);
        assert_eq!(doc.links[0].text, "![badge](badge.svg) the docs");
        assert_eq!(
            targets(&parse_document("[wiki](docs/Guide_(v2).md)\n")),
            vec!["docs/Guide_(v2).md"]
        );
        assert_eq!(
            targets(&parse_document("[doc](<docs/my file.md>)\n")),
            vec!["docs/my file.md"]
        );
        assert_eq!(
            targets(&parse_document(
                "[a](a.md \"Title\") [b](b.md 'single') [c](c.md (paren))\n"
            )),
            vec!["a.md", "b.md", "c.md"]
        );
        assert_eq!(
            targets(&parse_document("[doc](my file.md)\n")),
            vec!["my file.md"]
        );
        let doc = parse_document("[a]() [b](<>) [c]( \"title only\")\n");
        assert_eq!(targets(&doc), vec!["", "", ""]);
        assert_eq!(split_destination("<>"), "");
        assert_eq!(split_destination(" <path.md> "), "path.md");
        assert_eq!(split_destination("  \"only title\" "), "");
    }

    #[test]
    fn reference_links_and_definitions() {
        let text = "[full][label] [collapsed][] [shortcut] [missing][nope]\n\n[label]: docs/label.md\n[collapsed]: docs/collapsed.md\n[shortcut]: docs/shortcut.md\n";
        let doc = parse_document(text);
        assert_eq!(
            targets(&doc),
            vec!["docs/label.md", "docs/collapsed.md", "docs/shortcut.md"]
        );
        assert!(doc.links.iter().all(|l| l.kind == "reference"));
        assert!(doc.links.iter().all(|l| l.line == 1));
        assert_eq!(
            doc.definitions.keys(),
            vec!["label", "collapsed", "shortcut"]
        );

        let doc = parse_document("![alt text][img]\n\n[img]: assets/x.png\n");
        assert!(doc.links[0].is_image);
        assert_eq!(doc.links[0].target, "assets/x.png");
        assert_eq!(doc.links[0].text, "alt text");

        let doc = parse_document("[a]: <docs/a b.md> \"title\"\n[b]: docs/b.md\n");
        assert_eq!(doc.definitions.get("a").unwrap().target, "docs/a b.md");
        assert_eq!(doc.definitions.get("b").unwrap().target, "docs/b.md");
        assert!(doc.links.is_empty());

        assert!(parse_document("[^1]: not a link definition\n")
            .definitions
            .is_empty());

        let doc = parse_document("[a]: first.md\n[a]: second.md\n\n[a]\n");
        assert_eq!(doc.links[0].target, "second.md");
    }

    #[test]
    fn headings_and_anchors() {
        let text = "# One\n## Two `code`\n### 3. Korean 제목\n####### not a heading\n#hashtag not heading\n";
        let doc = parse_document(text);
        assert_eq!(
            doc.headings
                .iter()
                .map(|h| (h.line, h.level, h.slug.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, 1, "one"), (2, 2, "two-code"), (3, 3, "3-korean-제목")]
        );
        assert_eq!(doc.anchors, vec!["one", "two-code", "3-korean-제목"]);

        assert_eq!(parse_document("## Title ##\n").headings[0].slug, "title");
        assert_eq!(
            parse_document("## Setup\n## Setup\n## Setup\n").anchors,
            vec!["setup", "setup-1", "setup-2"]
        );
        assert_eq!(
            parse_document("```\n# not a heading\n```\n# Real\n").anchors,
            vec!["real"]
        );

        let doc = parse_document("Title\n=====\n\nSub title\n---------\n\nparagraph\n\n---\n");
        assert_eq!(
            doc.headings
                .iter()
                .map(|h| (h.level, h.slug.clone()))
                .collect::<Vec<_>>(),
            vec![(1, "title".to_string()), (2, "sub-title".to_string())]
        );
        assert_eq!(doc.anchors, vec!["title", "sub-title"]);
        assert!(parse_document("paragraph text\n\n---\n")
            .headings
            .is_empty());
        assert!(parse_document("- list item\n---\n").headings.is_empty());

        let text = "<a id=\"custom-anchor\"></a>\n\n<h2 name=\"legacy\">Old</h2>\n\n<div id='single-quoted'></div>\n";
        assert_eq!(
            parse_document(text).anchors,
            vec!["custom-anchor", "legacy", "single-quoted"]
        );
        assert!(
            parse_document("`<a id=\"nope\"></a>`\n\n```html\n<a id=\"nope2\"></a>\n```\n")
                .anchors
                .is_empty()
        );

        let doc = parse_document("## See [docs](docs.md)\n");
        assert_eq!(doc.headings[0].slug, "see-docs");
        assert_eq!(targets(&doc), vec!["docs.md"]);
    }

    #[test]
    fn mask_helpers_keep_lengths_and_crlf() {
        let lines: Vec<String> = vec!["```".into(), "[a](b.md)".into(), "```".into()];
        let masked = mask_fences(&lines);
        for (m, l) in masked.iter().zip(lines.iter()) {
            assert_eq!(m.chars().count(), l.chars().count());
        }
        assert!(masked[1].trim().is_empty());
        let comment: Vec<String> = vec![
            "x <!-- hidden".into(),
            "still hidden --> y".into(),
            "z".into(),
        ];
        let masked = mask_comments(&comment);
        assert_eq!(masked[0].trim(), "x");
        assert_eq!(masked[1].trim(), "y");
        assert_eq!(mask_inline_code("a `b c` d"), "a       d");

        let doc = parse_document("line1\r\n# Heading\r\n[x](y.md)\r");
        assert_eq!(doc.anchors, vec!["heading"]);
        assert_eq!(doc.links[0].line, 3);
    }
}
