"""A small, dependency-free Markdown scanner for links, images and heading anchors.

It is deliberately not a full CommonMark parser.  What it does handle:

* fenced code blocks (``` and ~~~, any length >= 3, also inside blockquotes)
  and their contents are ignored completely;
* HTML comments <!-- ... --> (single or multi-line) are ignored;
* inline code spans (`...`, ``...``, ...) are ignored;
* ATX headings (``#`` .. ``######``) and setext headings (``===`` / ``---``);
* inline links ``[text](dest "title")`` and images ``![alt](src)``, with
  balanced parentheses and ``<pointy bracket>`` destinations;
* reference links ``[text][label]``, ``[text][]``, ``[text]`` and image
  references, resolved against link definitions ``[label]: dest``;
* HTML anchors (``id="..."`` / ``name="..."``) that also make a fragment valid.

Positions are 1-based lines and 1-based columns of the opening ``[`` (or ``!``
for images).
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from .slug import Slugger, plain_text

ATX_RE = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+(.*?))?[ \t]*$")
ATX_CLOSING_RE = re.compile(r"[ \t]+#+[ \t]*$")
FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
SETEXT_RE = re.compile(r"^ {0,3}(=+|-+)[ \t]*$")
DEF_RE = re.compile(r"^ {0,3}\[([^\[\]^][^\[\]]*)\]:[ \t]*(.*)$")
HTML_ANCHOR_RE = re.compile(r"<[^>]*?\b(?:id|name)\s*=\s*[\"']([^\"']+)[\"']")
THEMATIC_RE = re.compile(r"^ {0,3}(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})$")


@dataclass
class Heading:
    line: int
    level: int
    text: str
    slug: str


@dataclass
class Link:
    line: int
    column: int
    target: str
    raw_target: str
    text: str
    is_image: bool
    kind: str  # "inline" or "reference"


@dataclass
class Definition:
    label: str
    target: str
    line: int
    column: int


@dataclass
class Document:
    lines: list[str]
    masked: list[str]
    headings: list[Heading] = field(default_factory=list)
    anchors: list[str] = field(default_factory=list)
    links: list[Link] = field(default_factory=list)
    definitions: dict[str, Definition] = field(default_factory=dict)


# ---------------------------------------------------------------------------
# masking
# ---------------------------------------------------------------------------


def strip_blockquote(line: str) -> str:
    rest = line
    while True:
        match = re.match(r"^ {0,3}> ?", rest)
        if not match:
            return rest
        rest = rest[match.end() :]


def mask_fences(lines: list[str]) -> list[str]:
    """Blank out fenced code blocks, fence lines included."""
    out: list[str] = []
    fence: tuple[str, int] | None = None
    for line in lines:
        candidate = strip_blockquote(line)
        match = FENCE_RE.match(candidate)
        if fence is not None:
            out.append(" " * len(line))
            if match and match.group(1)[0] == fence[0] and len(match.group(1)) >= fence[1]:
                if match.group(2).strip() == "":
                    fence = None
            continue
        if match:
            marker, info = match.group(1), match.group(2)
            if marker[0] == "`" and "`" in info:
                out.append(line)  # not a fence: backtick info strings cannot hold backticks
                continue
            fence = (marker[0], len(marker))
            out.append(" " * len(line))
            continue
        out.append(line)
    return out


def mask_comments(lines: list[str]) -> list[str]:
    """Blank out <!-- ... --> comments while keeping line lengths."""
    out: list[str] = []
    in_comment = False
    for line in lines:
        chars = list(line)
        i = 0
        n = len(line)
        while i < n:
            if in_comment:
                end = line.find("-->", i)
                if end == -1:
                    chars[i:] = " " * (n - i)
                    i = n
                else:
                    chars[i : end + 3] = " " * (end + 3 - i)
                    i = end + 3
                    in_comment = False
            else:
                start = line.find("<!--", i)
                if start == -1:
                    break
                in_comment = True
                i = start
        out.append("".join(chars))
    return out


def mask_inline_code(line: str) -> str:
    """Blank out inline code spans (`code`, ``code``) keeping positions."""
    out = list(line)
    n = len(line)
    i = 0
    while i < n:
        if line[i] != "`":
            i += 1
            continue
        j = i
        while j < n and line[j] == "`":
            j += 1
        ticks = j - i
        k = j
        closing = -1
        while k < n:
            if line[k] == "`":
                m = k
                while m < n and line[m] == "`":
                    m += 1
                if m - k == ticks:
                    closing = m
                    break
                k = m
            else:
                k += 1
        if closing == -1:
            i = j
            continue
        out[i:closing] = " " * (closing - i)
        i = closing
    return "".join(out)


# ---------------------------------------------------------------------------
# destinations
# ---------------------------------------------------------------------------


def split_destination(inner: str) -> str:
    """Return the destination part of ``(destination "optional title")``."""
    text = inner.strip()
    if not text:
        return ""
    if text.startswith("<"):
        end = text.find(">")
        if end != -1:
            return text[1:end]
    if len(text) >= 2 and text[0] in ('"', "'") and text[-1] == text[0]:
        return ""  # only a title: the destination is empty
    match = re.match(r"^(.+?)\s+(?:\"[^\"]*\"|'[^']*'|\([^()]*\))\s*$", text)
    if match:
        return match.group(1)
    return text


def _find_paren_end(line: str, open_idx: int) -> int:
    """Index of the ``)`` matching ``line[open_idx] == '('``, or -1."""
    depth = 0
    quote: str | None = None
    n = len(line)
    i = open_idx
    while i < n:
        char = line[i]
        if char == "\\" and i + 1 < n:
            i += 2
            continue
        if quote:
            if char == quote:
                quote = None
        elif char in ('"', "'") and (i == open_idx + 1 or line[i - 1].isspace()):
            quote = char
        elif char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


# ---------------------------------------------------------------------------
# inline scanning
# ---------------------------------------------------------------------------


def _scan_inline(
    text_line: str, original: str, lineno: int, definitions: dict[str, Definition]
) -> list[Link]:
    links: list[Link] = []
    n = len(text_line)
    i = 0
    while i < n:
        char = text_line[i]
        if char == "\\":
            i += 2
            continue
        is_image = char == "!" and i + 1 < n and text_line[i + 1] == "["
        if char != "[" and not is_image:
            i += 1
            continue
        column = i + 1
        open_idx = i + 1 if is_image else i
        depth = 0
        j = open_idx
        while j < n:
            if text_line[j] == "\\":
                j += 2
                continue
            if text_line[j] == "[":
                depth += 1
            elif text_line[j] == "]":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        if j >= n or depth != 0:
            i += 1
            continue
        label_text = original[open_idx + 1 : j]
        # [text](destination ...)
        if j + 1 < n and text_line[j + 1] == "(":
            close = _find_paren_end(text_line, j + 1)
            if close != -1:
                inner = text_line[j + 2 : close]
                destination = split_destination(inner)
                links.append(
                    Link(
                        line=lineno,
                        column=column,
                        target=destination,
                        raw_target=inner.strip(),
                        text=label_text,
                        is_image=is_image,
                        kind="inline",
                    )
                )
                i = close + 1
                continue
        # [text][label] / [text][]
        if j + 1 < n and text_line[j + 1] == "[":
            k = j + 2
            while k < n and text_line[k] != "]" and text_line[k] != "[":
                k += 1
            if k < n and text_line[k] == "]":
                label = original[j + 2 : k].strip() or label_text.strip()
                definition = definitions.get(label.lower())
                if definition is not None:
                    links.append(
                        Link(
                            line=lineno,
                            column=column,
                            target=definition.target,
                            raw_target=definition.target,
                            text=label_text,
                            is_image=is_image,
                            kind="reference",
                        )
                    )
                    i = k + 1
                    continue
        # shortcut reference [label] / ![label]
        key = label_text.strip().lower()
        definition = definitions.get(key) if key else None
        if definition is not None:
            links.append(
                Link(
                    line=lineno,
                    column=column,
                    target=definition.target,
                    raw_target=definition.target,
                    text=label_text,
                    is_image=is_image,
                    kind="reference",
                )
            )
            i = j + 1
            continue
        i += 1
    return links


# ---------------------------------------------------------------------------
# headings
# ---------------------------------------------------------------------------


def _looks_like_heading_text(line: str) -> bool:
    stripped = line.strip()
    if not stripped:
        return False
    if stripped.startswith(("#", ">", "|", "- ", "* ", "+ ")):
        return False
    if re.match(r"^\d+[.)]\s", stripped):
        return False
    if THEMATIC_RE.match(line):
        return False
    return True


def parse_document(text: str) -> Document:
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    lines = text.split("\n")
    masked = mask_comments(mask_fences(lines))

    document = Document(lines=lines, masked=masked)
    slugger = Slugger()
    atx_lines: set[int] = set()
    def_lines: set[int] = set()
    setext_used: set[int] = set()
    inline_masked = [mask_inline_code(line) for line in masked]

    for idx, line in enumerate(masked):
        lineno = idx + 1
        for match in HTML_ANCHOR_RE.finditer(inline_masked[idx]):
            document.anchors.append(match.group(1))

        atx = ATX_RE.match(line)
        if atx:
            content = ATX_CLOSING_RE.sub("", (atx.group(2) or "").strip()).strip()
            atx_lines.add(idx)
            if content:
                plain = plain_text(content)
                if plain:
                    slug = slugger.add(plain)
                    document.headings.append(Heading(lineno, len(atx.group(1)), plain, slug))
                    document.anchors.append(slug)
            continue

        definition = DEF_RE.match(line)
        if definition:
            label = definition.group(1).strip()
            rest = definition.group(2).strip()
            if label and rest:
                target = split_destination(rest)
                document.definitions[label.lower()] = Definition(
                    label=label, target=target, line=lineno, column=line.find("[") + 1
                )
                def_lines.add(idx)
                continue

        setext = SETEXT_RE.match(line)
        if setext and idx > 0 and idx - 1 not in atx_lines | def_lines | setext_used:
            previous = masked[idx - 1]
            if _looks_like_heading_text(previous):
                plain = plain_text(previous.strip())
                if plain:
                    level = 1 if setext.group(1).startswith("=") else 2
                    slug = slugger.add(plain)
                    document.headings.append(Heading(idx, level, plain, slug))
                    document.anchors.append(slug)
                    setext_used.add(idx - 1)

    for idx in range(len(masked)):
        if idx in def_lines:
            continue
        scan_line = inline_masked[idx]
        if "[" not in scan_line:
            continue
        document.links.extend(_scan_inline(scan_line, lines[idx], idx + 1, document.definitions))

    document.links.sort(key=lambda link: (link.line, link.column))
    return document
