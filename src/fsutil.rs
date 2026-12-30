//! Filesystem and POSIX path helpers with Python `pathlib` / `posixpath` semantics.

pub use crate::pytext::normalise_path;
use crate::pytext::{decode_utf8_sig, join_display, py_lower, universal_newlines};
use regex::Regex;
use std::fs;
use std::sync::OnceLock;

pub fn exists(path: &str) -> bool {
    fs::metadata(path).is_ok()
}

pub fn is_file(path: &str) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

pub fn is_dir(path: &str) -> bool {
    fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false)
}

pub fn name_of(path: &str) -> String {
    let normal = normalise_path(path);
    match normal.rfind('/') {
        Some(idx) => normal[idx + 1..].to_string(),
        None => normal,
    }
}

pub fn parent_of(path: &str) -> String {
    let normal = normalise_path(path);
    match normal.rfind('/') {
        Some(0) => "/".to_string(),
        Some(idx) => normal[..idx].to_string(),
        None => ".".to_string(),
    }
}

/// `PurePosixPath(path).suffix`.
pub fn suffix_of(path: &str) -> String {
    let normal = normalise_path(path);
    let name = name_of(&normal);
    match name.rfind('.') {
        Some(idx) if idx > 0 && idx + 1 < name.len() => name[idx..].to_string(),
        _ => String::new(),
    }
}

/// Current working directory as an absolute, resolved POSIX path.
pub fn cwd() -> String {
    match std::env::current_dir() {
        Ok(dir) => {
            let text = dir.to_string_lossy().into_owned();
            match fs::canonicalize(&text) {
                Ok(canon) => canon.to_string_lossy().into_owned(),
                Err(_) => text,
            }
        }
        Err(_) => "/".to_string(),
    }
}

fn absolutize(path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else if path.is_empty() || path == "." {
        cwd()
    } else {
        format!("{}/{}", cwd(), path)
    }
}

/// `Path(path).resolve()` (strict=False): canonicalise, falling back to a lexical
/// absolute path when the target does not exist.
pub fn resolve(path: &str) -> String {
    let normal = normalise_path(path);
    if let Ok(canon) = fs::canonicalize(&normal) {
        return canon.to_string_lossy().into_owned();
    }
    let abs = absolutize(&normal);
    normpath(&abs)
}

/// `os.path.normpath` (POSIX).
pub fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let initial_slashes = if path.starts_with('/') {
        if path.starts_with("//") && !path.starts_with("///") {
            2
        } else {
            1
        }
    } else {
        0
    };
    let mut new_comps: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".."
            || (initial_slashes == 0 && new_comps.is_empty())
            || new_comps.last() == Some(&"..")
        {
            new_comps.push(comp);
        } else if !new_comps.is_empty() {
            new_comps.pop();
        }
    }
    let joined = new_comps.join("/");
    let out = if initial_slashes > 0 {
        format!("{}{}", "/".repeat(initial_slashes), joined)
    } else {
        joined
    };
    if out.is_empty() {
        ".".to_string()
    } else {
        out
    }
}

/// `os.path.relpath(path, start)` where both are absolute.
pub fn relpath(path: &str, start: &str) -> String {
    let start_norm = normpath(start);
    let path_norm = normpath(path);
    let start_list: Vec<&str> = start_norm.split('/').filter(|x| !x.is_empty()).collect();
    let path_list: Vec<&str> = path_norm.split('/').filter(|x| !x.is_empty()).collect();
    let mut i = 0;
    while i < start_list.len() && i < path_list.len() && start_list[i] == path_list[i] {
        i += 1;
    }
    let mut rel: Vec<String> = Vec::new();
    for _ in i..start_list.len() {
        rel.push("..".to_string());
    }
    for part in &path_list[i..] {
        rel.push(part.to_string());
    }
    if rel.is_empty() {
        ".".to_string()
    } else {
        rel.join("/")
    }
}

/// `os.path.commonpath(paths)` for absolute POSIX paths.
pub fn commonpath(paths: &[String]) -> String {
    let norms: Vec<String> = paths.iter().map(|p| normpath(p)).collect();
    let mut lists: Vec<Vec<&str>> = norms
        .iter()
        .map(|p| p.split('/').filter(|x| !x.is_empty()).collect())
        .collect();
    if lists.is_empty() {
        return "/".to_string();
    }
    let mut common = lists.remove(0);
    for other in lists {
        let mut n = 0;
        while n < common.len() && n < other.len() && common[n] == other[n] {
            n += 1;
        }
        common.truncate(n);
    }
    if common.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", common.join("/"))
    }
}

/// `path.relative_to(base).as_posix()` when `path` is inside `base` (pure lexical).
pub fn relative_to(base: &str, path: &str) -> Option<String> {
    let b = normalise_path(base);
    let p = normalise_path(path);
    if b.starts_with('/') != p.starts_with('/') {
        return None;
    }
    let bp: Vec<&str> = b.split('/').filter(|x| !x.is_empty()).collect();
    let pp: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
    if pp.len() < bp.len() || pp[..bp.len()] != bp[..] {
        return None;
    }
    let rest = &pp[bp.len()..];
    if rest.is_empty() {
        Some(".".to_string())
    } else {
        Some(rest.join("/"))
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_file: bool,
    pub is_dir: bool,
}

/// Entry names of a directory without stat'ing each child (cheap lookup helper).
pub fn entry_names(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for item in rd.flatten() {
            out.push(item.file_name().to_string_lossy().into_owned());
        }
    }
    out
}

/// `list(Path(dir).iterdir())`.
pub fn iterdir(dir: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return out,
    };
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let path = join_display(dir, &name);
        let meta = fs::metadata(&path);
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let is_file = meta.as_ref().map(|m| m.is_file()).unwrap_or(false);
        out.push(Entry {
            name,
            path,
            is_file,
            is_dir,
        });
    }
    out
}

/// Compare paths like Python `PurePosixPath` ordering (tuple of parts).
pub fn cmp_parts(a: &str, b: &str) -> std::cmp::Ordering {
    let na = normalise_path(a);
    let nb = normalise_path(b);
    let pa: Vec<&str> = na.split('/').filter(|x| !x.is_empty()).collect();
    let pb: Vec<&str> = nb.split('/').filter(|x| !x.is_empty()).collect();
    pa.cmp(&pb)
}

/// `sorted(Path(base).rglob("*"))` as base-joined display paths (no directory symlinks followed).
pub fn rglob_all(base: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<String> = vec![String::new()];
    while let Some(rel) = stack.pop() {
        let dir_path = if rel.is_empty() {
            base.to_string()
        } else {
            join_display(base, &rel)
        };
        for entry in iterdir(&dir_path) {
            let child_rel = if rel.is_empty() {
                entry.name.clone()
            } else {
                format!("{}/{}", rel, entry.name)
            };
            out.push(join_display(base, &child_rel));
            let is_real_dir = fs::symlink_metadata(&entry.path)
                .map(|m| m.is_dir())
                .unwrap_or(false);
            if is_real_dir {
                stack.push(child_rel);
            }
        }
    }
    out.sort_by(|a, b| cmp_parts(a, b));
    out
}

/// `Path.read_text(encoding="utf-8-sig", errors="replace")` (universal newlines).
pub fn read_text_replace(path: &str) -> Result<String, std::io::Error> {
    let bytes = fs::read(path)?;
    let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let text = String::from_utf8_lossy(data).into_owned();
    Ok(universal_newlines(&text))
}

/// `Path.read_text(encoding="utf-8-sig")` (strict decode).
#[allow(dead_code)]
pub fn read_text_sig(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let text = decode_utf8_sig(&bytes)?;
    Ok(universal_newlines(&text))
}

/// `exc.strerror or exc` for an OSError raised by the OS.
pub fn strerror(err: &std::io::Error) -> String {
    let text = match err.raw_os_error() {
        Some(1) => "Operation not permitted",
        Some(2) => "No such file or directory",
        Some(5) => "Input/output error",
        Some(13) => "Permission denied",
        Some(17) => "File exists",
        Some(20) => "Not a directory",
        Some(21) => "Is a directory",
        Some(22) => "Invalid argument",
        Some(28) => "No space left on device",
        Some(30) => "Read-only file system",
        Some(36) => "File name too long",
        Some(40) => "Too many levels of symbolic links",
        _ => return err.to_string(),
    };
    text.to_string()
}

/// `fnmatch.fnmatch(name, pattern)` on POSIX (`*` also matches `/`).
pub fn fnmatch(name: &str, pattern: &str) -> bool {
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<String, Regex>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut map = cache.lock().unwrap();
    let re = map
        .entry(pattern.to_string())
        .or_insert_with(|| translate_fnmatch(pattern));
    re.is_match(name)
}

fn translate_fnmatch(pattern: &str) -> Regex {
    let mut re = String::from("(?s)^");
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            '[' => {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '!' || chars[j] == '^') {
                    j += 1;
                }
                if j < chars.len() && chars[j] == ']' {
                    j += 1;
                }
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j >= chars.len() {
                    re.push_str("\\[");
                } else {
                    let mut stuff: String = chars[i + 1..j].iter().collect();
                    let negate = stuff.starts_with('!') || stuff.starts_with('^');
                    if negate {
                        stuff = stuff[1..].to_string();
                    }
                    // escape backslashes and '[' inside the class for Rust regex
                    let escaped = stuff.replace('\\', "\\\\").replace('[', "\\[");
                    re.push('[');
                    if negate {
                        re.push('^');
                    }
                    re.push_str(&escaped);
                    re.push(']');
                    i = j;
                }
            }
            other => {
                if "\\.^$+{}()|".contains(other) {
                    re.push('\\');
                }
                re.push(other);
            }
        }
        i += 1;
    }
    re.push('$');
    Regex::new(&re).unwrap_or_else(|_| Regex::new("^$").unwrap())
}

/// `urllib.parse.unquote(text)` (UTF-8, errors="replace", `+` left as-is).
pub fn unquote(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(text.len());
    let hex = |c: char| c.is_ascii_hexdigit();
    let mut i = 0usize;
    while i < n {
        if chars[i] == '%' && i + 2 < n && hex(chars[i + 1]) && hex(chars[i + 2]) {
            let mut bytes: Vec<u8> = Vec::new();
            let start = i;
            while i + 2 < n && chars[i] == '%' && hex(chars[i + 1]) && hex(chars[i + 2]) {
                let hi = chars[i + 1].to_digit(16).unwrap() as u8;
                let lo = chars[i + 2].to_digit(16).unwrap() as u8;
                bytes.push((hi << 4) | lo);
                i += 3;
            }
            let _ = start;
            out.push_str(&String::from_utf8_lossy(&bytes));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[allow(dead_code)]
fn _py_lower_use(text: &str) -> String {
    py_lower(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normpath_and_relpath_and_commonpath() {
        assert_eq!(normpath("a/b/../c"), "a/c");
        assert_eq!(normpath("/a/./b/"), "/a/b");
        assert_eq!(normpath(""), ".");
        assert_eq!(normpath("../x"), "../x");
        assert_eq!(normpath("//a//b"), "//a/b");
        assert_eq!(relpath("/a/b/c", "/a/b"), "c");
        assert_eq!(relpath("/a/b", "/a/b/c"), "..");
        assert_eq!(relpath("/x/y", "/x/y"), ".");
        assert_eq!(
            commonpath(&["/tmp/a/docs".into(), "/tmp/a/docs/sub".into()]),
            "/tmp/a/docs"
        );
        assert_eq!(commonpath(&["/tmp/a".into(), "/var/b".into()]), "/");
    }

    #[test]
    fn relative_to_is_lexical() {
        assert_eq!(
            relative_to("/a/b", "/a/b/c/d.md"),
            Some("c/d.md".to_string())
        );
        assert_eq!(relative_to("/a/b", "/a/b"), Some(".".to_string()));
        assert_eq!(relative_to("/a/b", "/a/bc/d"), None);
        assert_eq!(relative_to("/a/b", "/a"), None);
    }

    #[test]
    fn fnmatch_semantics() {
        assert!(fnmatch("vendor/README.md", "vendor/*"));
        assert!(fnmatch("vendor/a/b.md", "vendor/**"));
        assert!(!fnmatch("README.md", "docs/*"));
        assert!(fnmatch("docs/a.md", "*.md"));
        assert!(fnmatch("a.md", "[ab].md"));
        assert!(fnmatch("c.md", "[!ab].md"));
    }

    #[test]
    fn unquote_decodes_utf8_percent_escapes() {
        assert_eq!(unquote("docs/my%20file.md"), "docs/my file.md");
        assert_eq!(unquote("%ED%95%9C"), "한");
        assert_eq!(unquote("한글-제목"), "한글-제목");
        assert_eq!(unquote("a+b%2B"), "a+b+");
        assert_eq!(unquote("%ZZ"), "%ZZ");
    }
}
