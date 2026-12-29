"""Link / anchor / image checking logic (offline: no network calls are ever made)."""

from __future__ import annotations

import fnmatch
import os
import re
from dataclasses import dataclass, field
from pathlib import Path
from urllib.parse import unquote

from .markdown import Document, Link, parse_document
from .rules import SEVERITY_RANK, get_rule

MARKDOWN_SUFFIXES = (".md", ".markdown", ".mdx")
SKIP_DIRS = frozenset(
    {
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
    }
)

_SCHEME_RE = re.compile(r"^([A-Za-z][A-Za-z0-9+.\-]*):(.*)$", re.DOTALL)
_SCHEMELESS_URL_RE = re.compile(r"^(?:ht|htt|http|https|htps|ttps)[:/]", re.IGNORECASE)
_HOST_RE = re.compile(
    r"^[A-Za-z0-9](?:[A-Za-z0-9\-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9\-]*[A-Za-z0-9])?)*$"
)
_KNOWN_NON_WEB_SCHEMES = frozenset({"mailto", "tel", "data", "sms", "irc", "ssh", "git"})
_WEB_SCHEMES = frozenset({"http", "https", "ftp", "ftps"})
_SCHEME_TYPOS = {
    "htps": "https",
    "htp": "http",
    "ttps": "https",
    "htpss": "https",
    "httpss": "https",
    "htttp": "http",
    "httsp": "https",
    "hhtps": "https",
}


class CheckError(Exception):
    """Unreadable input or invalid invocation -> exit code 2."""


@dataclass
class Finding:
    file: str
    line: int
    column: int
    rule: str
    name: str
    severity: str
    target: str
    message: str

    def to_dict(self) -> dict:
        return {
            "file": self.file,
            "line": self.line,
            "column": self.column,
            "rule": self.rule,
            "name": self.name,
            "severity": self.severity,
            "target": self.target,
            "message": self.message,
        }


@dataclass
class CheckResult:
    root: str
    fail_on: str
    files: list[str] = field(default_factory=list)
    links_checked: int = 0
    anchors_checked: int = 0
    findings: list[Finding] = field(default_factory=list)

    @property
    def counts(self) -> dict[str, int]:
        counts = {"high": 0, "medium": 0, "low": 0}
        for finding in self.findings:
            counts[finding.severity] += 1
        return counts

    @property
    def passed(self) -> bool:
        threshold = SEVERITY_RANK[self.fail_on]
        return all(SEVERITY_RANK[finding.severity] < threshold for finding in self.findings)


# ---------------------------------------------------------------------------
# URL helpers
# ---------------------------------------------------------------------------


def validate_web_url(url: str, scheme: str) -> str | None:
    """Return a problem description for a malformed http(s)/ftp URL, else ``None``."""
    prefix = scheme + "://"
    if not url.lower().startswith(prefix):
        return f"malformed URL: '{scheme}:' links must start with '{prefix}'"
    rest = url[len(prefix) :]
    if rest == "" or rest.startswith("/"):
        return "malformed URL: missing host name"
    if any(char.isspace() for char in url):
        return "malformed URL: contains whitespace (percent-encode spaces as %20)"
    authority = re.split(r"[/?#]", rest, maxsplit=1)[0]
    if "@" in authority:
        authority = authority.rsplit("@", 1)[1]
    ipv6 = False
    if authority.startswith("["):
        end = authority.find("]")
        if end == -1:
            return "malformed URL: unterminated IPv6 host"
        host = authority[1:end]
        port_part = authority[end + 1 :]
        if port_part and not re.fullmatch(r":\d+", port_part):
            return f"malformed URL: invalid port '{port_part.lstrip(':')}'"
        ipv6 = True
    else:
        host = authority
        if ":" in authority:
            host, port = authority.rsplit(":", 1)
            if not port.isdigit():
                return f"malformed URL: invalid port '{port}'"
    if not host:
        return "malformed URL: missing host name"
    if ipv6:
        if ":" not in host:
            return f"malformed URL: invalid IPv6 host '[{host}]'"
        return None
    if not _HOST_RE.match(host):
        return f"malformed URL: invalid host '{host}'"
    if "." not in host and host.lower() != "localhost":
        return f"malformed URL: host '{host}' has no top-level domain"
    return None


def _scheme_suggestion(scheme: str) -> str | None:
    if scheme in _SCHEME_TYPOS:
        return _SCHEME_TYPOS[scheme]
    return None


# ---------------------------------------------------------------------------
# checker
# ---------------------------------------------------------------------------


class Checker:
    """Checks Markdown files. All paths passed in are display paths (relative to cwd)."""

    def __init__(
        self,
        root: Path,
        *,
        fail_on: str = "high",
        ignore: list[str] | None = None,
        display_root: str | None = None,
    ) -> None:
        self.root = root.resolve()
        self.fail_on = fail_on
        self.ignore = list(ignore or [])
        self.display_root = display_root if display_root is not None else self.root.as_posix()
        self._docs: dict[Path, Document] = {}
        self._anchor_index: dict[Path, tuple[set[str], dict[str, str]]] = {}

    # -- caching ---------------------------------------------------------
    def doc_for(self, path: Path) -> Document:
        resolved = path.resolve()
        document = self._docs.get(resolved)
        if document is None:
            try:
                text = resolved.read_text(encoding="utf-8-sig", errors="replace")
            except OSError as exc:
                raise CheckError(f"cannot read {path.as_posix()}: {exc.strerror or exc}") from exc
            document = parse_document(text)
            self._docs[resolved] = document
        return document

    def anchors_for(self, path: Path) -> tuple[set[str], dict[str, str]]:
        resolved = path.resolve()
        index = self._anchor_index.get(resolved)
        if index is None:
            document = self.doc_for(path)
            exact = set(document.anchors)
            lower: dict[str, str] = {}
            for anchor in document.anchors:
                lower.setdefault(anchor.lower(), anchor)
            index = (exact, lower)
            self._anchor_index[resolved] = index
        return index

    # -- helpers ---------------------------------------------------------
    def is_ignored(self, path: Path) -> bool:
        if not self.ignore:
            return False
        as_given = path.as_posix()
        try:
            relative = path.resolve().relative_to(self.root).as_posix()
        except ValueError:
            relative = as_given
        candidates = {as_given, relative, path.name}
        for pattern in self.ignore:
            for candidate in candidates:
                if fnmatch.fnmatch(candidate, pattern):
                    return True
        return False

    def _rel(self, candidate: Path) -> str:
        try:
            return candidate.relative_to(self.root).as_posix()
        except ValueError:
            return candidate.as_posix()

    def _finding(self, display: str, link: Link, rule_id: str, target: str, message: str) -> Finding:
        rule = get_rule(rule_id)
        return Finding(
            file=display,
            line=link.line,
            column=link.column,
            rule=rule.id,
            name=rule.name,
            severity=rule.severity,
            target=target,
            message=message,
        )

    @staticmethod
    def _case_insensitive_lookup(candidate: Path) -> Path | None:
        parts: list[str] = []
        current = candidate
        while not current.exists():
            parts.append(current.name)
            parent = current.parent
            if parent == current:
                return None
            current = parent
        for name in reversed(parts):
            if not current.is_dir():
                return None
            match: Path | None = None
            try:
                for entry in current.iterdir():
                    if entry.name == name:
                        match = entry
                        break
                    if match is None and entry.name.lower() == name.lower():
                        match = entry
            except OSError:
                return None
            if match is None:
                return None
            current = match
        return current if current != candidate else None

    # -- anchor checking -------------------------------------------------
    def _check_anchor(
        self, anchor_path: Path, display: str, link: Link, fragment: str, where: str
    ) -> list[Finding]:
        exact, lower = self.anchors_for(anchor_path)
        anchor = unquote(fragment)
        if anchor in exact:
            return []
        if anchor.lower() in lower:
            return [
                self._finding(
                    display,
                    link,
                    "RL006",
                    link.raw_target,
                    f"anchor '#{anchor}' matches only with different letter case: the heading slug is "
                    f"'#{lower[anchor.lower()]}'",
                )
            ]
        return [
            self._finding(
                display,
                link,
                "RL003",
                link.raw_target,
                f"no heading or HTML anchor '#{anchor}' in {where}",
            )
        ]

    # -- the main per-link check ----------------------------------------
    def check_link(
        self, path: Path, document: Document, link: Link, display: str
    ) -> tuple[list[Finding], int]:
        findings: list[Finding] = []
        anchors_checked = 0
        target = link.target.strip()
        broken_rule = "RL002" if link.is_image else "RL001"
        resolved_self = path.resolve()

        if link.is_image and not link.text.strip():
            findings.append(self._finding(display, link, "RL007", link.raw_target, "image has no alt text"))

        if target == "":
            findings.append(self._finding(display, link, "RL004", link.raw_target, "empty link destination"))
            return findings, anchors_checked

        if target == "#":
            return findings, anchors_checked  # bare "#" = page top, accepted

        if target.startswith("#"):
            anchors_checked += 1
            findings.extend(self._check_anchor(resolved_self, display, link, target[1:], "this file"))
            return findings, anchors_checked

        if target.startswith("//"):
            problem = validate_web_url("https:" + target, "https")
            if problem:
                findings.append(self._finding(display, link, "RL005", link.raw_target, problem))
            return findings, anchors_checked

        if target.startswith("\\\\") or target.startswith("~/") or re.match(r"^[A-Za-z]:[\\/]", target):
            findings.append(
                self._finding(
                    display,
                    link,
                    "RL008",
                    link.raw_target,
                    "absolute filesystem path cannot resolve inside a repository",
                )
            )
            return findings, anchors_checked

        scheme_match = _SCHEME_RE.match(target)
        if scheme_match:
            scheme = scheme_match.group(1).lower()
            rest = scheme_match.group(2)
            if scheme in _WEB_SCHEMES:
                problem = validate_web_url(target, scheme)
                if problem:
                    findings.append(self._finding(display, link, "RL005", link.raw_target, problem))
            elif scheme == "mailto":
                if not rest.strip():
                    findings.append(
                        self._finding(display, link, "RL005", link.raw_target, "mailto: link has no address")
                    )
            elif scheme == "tel":
                if not rest.strip():
                    findings.append(
                        self._finding(display, link, "RL005", link.raw_target, "tel: link has no number")
                    )
            elif scheme in _KNOWN_NON_WEB_SCHEMES:
                pass
            else:
                suggestion = _scheme_suggestion(scheme)
                message = f"unknown URL scheme '{scheme}:'"
                if suggestion:
                    message += f" — did you mean '{suggestion}://'?"
                findings.append(self._finding(display, link, "RL005", link.raw_target, message))
            return findings, anchors_checked

        if target.lower().startswith("www.") or _SCHEMELESS_URL_RE.match(target):
            findings.append(
                self._finding(
                    display,
                    link,
                    "RL005",
                    link.raw_target,
                    f"malformed external URL: missing scheme (write 'https://{target.lstrip('/')}')",
                )
            )
            return findings, anchors_checked

        # ---- local path ------------------------------------------------
        path_part, _, fragment = target.partition("#")
        path_part = path_part.split("?", 1)[0]
        decoded = unquote(path_part)
        if decoded.startswith("\\") or re.match(r"^[A-Za-z]:[\\/]", decoded) or decoded.startswith("~/"):
            findings.append(
                self._finding(
                    display,
                    link,
                    "RL008",
                    link.raw_target,
                    "absolute filesystem path cannot resolve inside a repository",
                )
            )
            return findings, anchors_checked

        if decoded.strip() == "":
            # e.g. "?query#frag": same document
            if fragment:
                anchors_checked += 1
                findings.extend(self._check_anchor(resolved_self, display, link, fragment, "this file"))
            return findings, anchors_checked

        if decoded.startswith("/"):
            candidate = Path(os.path.normpath(str(self.root / decoded.lstrip("/"))))
            root_relative = True
        else:
            candidate = Path(os.path.normpath(str(resolved_self.parent / decoded)))
            root_relative = False

        try:
            candidate.relative_to(self.root)
        except ValueError:
            escaped = Path(os.path.relpath(str(candidate), str(resolved_self.parent))).as_posix()
            findings.append(
                self._finding(
                    display,
                    link,
                    "RL008",
                    link.raw_target,
                    f"relative link escapes the root directory '{self.display_root}': {escaped}",
                )
            )
            return findings, anchors_checked

        if not candidate.exists():
            actual = self._case_insensitive_lookup(candidate)
            if actual is None:
                kind = "image" if link.is_image else "link"
                prefix = "root-relative" if root_relative else "relative"
                findings.append(
                    self._finding(
                        display,
                        link,
                        broken_rule,
                        link.raw_target,
                        f"{prefix} {kind} target does not exist: {self._rel(candidate)}",
                    )
                )
                return findings, anchors_checked
            findings.append(
                self._finding(
                    display,
                    link,
                    "RL006",
                    link.raw_target,
                    f"path exists only with different letter case: '{self._rel(actual)}'",
                )
            )
            candidate = actual

        if fragment:
            if candidate.is_dir() or candidate.suffix.lower() in MARKDOWN_SUFFIXES:
                anchor_path = candidate / "README.md" if candidate.is_dir() else candidate
                if anchor_path.exists():
                    anchors_checked += 1
                    where = f"'{self._rel(candidate)}'"
                    findings.extend(self._check_anchor(anchor_path, display, link, fragment, where))

        return findings, anchors_checked

    # -- entry point -----------------------------------------------------
    def check(self, files: list[Path]) -> CheckResult:
        result = CheckResult(root=self.display_root, fail_on=self.fail_on)
        for path in files:
            if self.is_ignored(path):
                continue
            display = path.as_posix()
            result.files.append(display)
            document = self.doc_for(path)
            for link in document.links:
                result.links_checked += 1
                findings, anchors = self.check_link(path, document, link, display)
                result.findings.extend(findings)
                result.anchors_checked += anchors
        result.findings.sort(key=lambda f: (f.file, f.line, f.column, f.rule))
        return result


# ---------------------------------------------------------------------------
# file discovery
# ---------------------------------------------------------------------------


def collect_markdown_files(paths: list[str]) -> list[Path]:
    """Expand directories into Markdown files; deterministic order; no duplicates."""
    files: list[Path] = []
    seen: set[Path] = set()
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            found: list[Path] = []
            for candidate in sorted(path.rglob("*")):
                if not candidate.is_file():
                    continue
                if candidate.suffix.lower() not in MARKDOWN_SUFFIXES:
                    continue
                rel_parts = candidate.relative_to(path).parts[:-1]
                if any(part in SKIP_DIRS for part in rel_parts):
                    continue
                found.append(candidate)
            for candidate in found:
                resolved = candidate.resolve()
                if resolved not in seen:
                    seen.add(resolved)
                    files.append(candidate)
        elif path.is_file():
            if path.suffix.lower() not in MARKDOWN_SUFFIXES:
                raise CheckError(f"{raw}: not a Markdown file (expected .md, .markdown or .mdx)")
            resolved = path.resolve()
            if resolved not in seen:
                seen.add(resolved)
                files.append(path)
        else:
            raise CheckError(f"{raw}: no such file or directory")
    return files


def default_root(paths: list[str], files: list[Path]) -> Path:
    """Root for root-relative (/path) links and outside-root detection.

    The directory given on the command line wins; for several paths their common
    parent is used; for a single file its own directory.
    """
    directories = [Path(raw).resolve() for raw in paths if Path(raw).is_dir()]
    if directories:
        if len(directories) == 1 and len(paths) == 1:
            return directories[0]
        all_paths = [Path(raw).resolve() for raw in paths]
        common = os.path.commonpath([str(p if p.is_dir() else p.parent) for p in all_paths])
        return Path(common)
    parents = [str(f.resolve().parent) for f in files] or [str(Path.cwd())]
    return Path(os.path.commonpath(parents))
