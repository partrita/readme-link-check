"""GitHub-style heading slugs.

The algorithm mirrors how GitHub anchors headings (``github-slugger``):

1. render the heading's inline Markdown to plain text,
2. lowercase it,
3. drop everything that is not a Unicode letter, digit, space, ``-`` or ``_``
   (so Korean, CJK, accented letters and digits survive; punctuation, emoji and
   symbols are removed),
4. turn every space into ``-`` (runs of spaces become runs of hyphens),
5. append ``-1``, ``-2``, ... to repeated slugs, in order of appearance.
"""

from __future__ import annotations

import re

_HTML_TAG_RE = re.compile(r"<[^>]+>")
_IMAGE_RE = re.compile(r"!\[([^\]]*)\]\([^)]*\)")
_IMAGE_REF_RE = re.compile(r"!\[([^\]]*)\]\[[^\]]*\]")
_LINK_RE = re.compile(r"\[([^\]]*)\]\([^)]*\)")
_LINK_REF_RE = re.compile(r"\[([^\]]*)\]\[[^\]]*\]")
_ESCAPE_RE = re.compile(r"\\([\\`*_{}\[\]()#+\-.!|~])")
_EMPHASIS_UNDERSCORE_RE = re.compile(r"(?<![A-Za-z0-9])_+|_+(?![A-Za-z0-9])")


def plain_text(inline: str) -> str:
    """Render inline Markdown to the text GitHub would put in the heading."""
    text = inline.strip()
    placeholders: dict[str, str] = {}

    def protect(match: re.Match[str]) -> str:
        key = f"\x00{len(placeholders)}\x00"
        placeholders[key] = match.group(1)
        return key

    text = _ESCAPE_RE.sub(protect, text)
    text = _HTML_TAG_RE.sub("", text)
    text = _IMAGE_RE.sub(r"\1", text)
    text = _IMAGE_REF_RE.sub(r"\1", text)
    text = _LINK_RE.sub(r"\1", text)
    text = _LINK_REF_RE.sub(r"\1", text)
    text = text.replace("`", "")
    text = _EMPHASIS_UNDERSCORE_RE.sub("", text)
    for marker in ("**", "~~", "*"):
        text = text.replace(marker, "")
    for key, char in placeholders.items():
        text = text.replace(key, char)
    return " ".join(text.split())


def slugify(text: str) -> str:
    """Slug for one heading, before duplicate disambiguation."""
    lowered = text.lower()
    kept = []
    for char in lowered:
        if char == " ":
            kept.append("-")
        elif char.isalnum() or char in "-_":
            kept.append(char)
    return "".join(kept)


class Slugger:
    """Assigns unique slugs in document order, like github-slugger."""

    def __init__(self) -> None:
        self.used: set[str] = set()
        self.counts: dict[str, int] = {}

    def slug(self, heading: str) -> str:
        base = slugify(heading)
        if base not in self.used:
            self.used.add(base)
            self.counts.setdefault(base, 0)
            return base
        counter = self.counts.get(base, 0)
        while True:
            counter += 1
            candidate = f"{base}-{counter}"
            if candidate not in self.used:
                self.counts[base] = counter
                self.used.add(candidate)
                return candidate

    def add(self, heading: str) -> str:
        return self.slug(heading)
