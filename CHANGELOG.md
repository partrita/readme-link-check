# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-29

### Added

- `readme-link-check check [PATH ...]` — offline Markdown link checker for files and directories (recursive `*.md`, `*.markdown`,
  `*.mdx`; `.git`, `node_modules`, `.venv`, `dist`, `build`, caches skipped; explicit non-Markdown files rejected).
- Rule catalogue (`readme-link-check rules [--format text|json|markdown]`):
  `RL001 broken-link` (high), `RL002 broken-image` (high), `RL003 broken-anchor` (medium), `RL004 empty-link` (medium),
  `RL005 malformed-url` (medium), `RL006 case-mismatch` (low), `RL007 image-missing-alt` (low), `RL008 path-outside-root` (low).
- Markdown scanner (dependency-free, not a full CommonMark parser): fenced code blocks (```` ``` ```` / `~~~`, any length >= 3,
  inside blockquotes, unclosed fences mask to EOF), HTML comments (single and multi-line), inline code spans (exact backtick-run
  matching), escaped brackets, ATX and setext headings, inline links/images with titles, balanced parentheses and `<pointy>`
  destinations, reference links (`[t][label]`, `[t][]`, `[t]`) and link definitions (`[label]: dest`), HTML `id`/`name` anchors.
- GitHub-style heading slugs: plain-text rendering of inline Markdown, lowercase, Unicode letters/digits/`-`/`_` kept (Korean, CJK,
  accents), spaces to hyphens, duplicate headings suffixed `-1`, `-2`, … with collision avoidance.
- Anchor checking across files: same-file fragments, `other.md#slug`, percent-encoded fragments, directory targets resolved through
  their `README.md`, anchors on non-Markdown targets skipped, case-insensitive anchor match reported as RL006.
- External URL format validation without any network call: `http`/`https`/`ftp` must start with `scheme://`, have a host with a dot
  (or `localhost`, or an IPv6 literal), valid port, no whitespace; `mailto:`/`tel:` must carry an address; `data:` accepted; typo'd
  schemes (`htps://`, `http:/x`, `https//x`, `www.x.com`) reported as RL005 with a suggestion.
- Path resolution: percent-decoding, `?query` stripping, root-relative `/path` links resolved against the checked root
  (directory argument, common parent of files, or `--root DIR`), `../` escapes and absolute filesystem paths reported as RL008,
  case-only mismatches reported as RL006.
- Reports: aligned `text`, GitHub Step Summary-ready `markdown`, and `json`
  (`{tool, version, root, fail_on, files_checked, links_checked, anchors_checked, total_findings, counts, passed, findings[]}`),
  with 1-based line and column of each link, sorted deterministically by file, line, column, rule; `--output FILE`.
- Exit codes: `0` clean at/above `--fail-on`, `1` findings at/above `--fail-on` (`high` default, `medium`, `low`), `2` error
  (missing path, non-Markdown explicit file, invalid option, unwritable output, missing `--root`).
- `--ignore GLOB` (repeatable) matched against the path as given, the root-relative path and the file name.
- `readme-link-check version`, `--version`, `--help`.
- Demo assets: `examples/broken_docs/` (deliberately broken: 20 findings across all 8 rules, 41 links, 19 anchors checked),
  `examples/clean_docs/` (zero findings: Korean anchors, duplicate headings, HTML anchors, reference links, code blocks with
  fake links), `examples/run_demo.sh`, and committed reports `report.txt`, `report.md`, `report.json`, `clean_report.txt`.
- 149 pytest tests (slug, Markdown scanner, checker rules, CLI exit codes and formats, committed-example dogfood,
  self-check of this repository's README/CHANGELOG) and a CI workflow template in `ci/ci.yml`
  (Python 3.10–3.13, ruff, pytest, demo diff, build).

[0.1.0]: https://github.com/partrita/readme-link-check/releases/tag/v0.1.0
