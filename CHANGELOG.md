# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-30

### Changed

- **Rewritten in pure Rust** — the CLI is now a single statically linked binary (x86_64 Linux musl, 2,046,136 B / 2.05 MB,
  stripped, static-pie) with only the pure-Rust `regex =1.13.2` crate (6 packages in `Cargo.lock`); no Python runtime, no
  C compiler, no libc needed. The v0.1.0 Python implementation remains in git history at tag `v0.1.0`.
- CLI parity preserved 1:1: `check`, `rules`, `version`, `--version`, `--help`, verbatim argparse help texts, argparse
  error messages (`readme-link-check: error: …` + `Try 'readme-link-check --help'.`), stderr notes and exit codes
  (`0` clean · `1` findings at/above `--fail-on` · `2` error). Verified by a **Python-vs-Rust parity harness: 133/133
  cases byte-identical** (stdout, stderr, exit code and generated `--output` files; 0 mismatches) covering the argparse
  surface, every rule, slugs, fences, inline code, HTML comments, reference links, URL validation, path resolution,
  `--root`, `--ignore`, percent-encoding, case mismatch, CRLF/BOM/invalid-UTF-8 inputs, symlinked paths and the committed
  examples.
- In-crate components replacing the Python standard library: GitHub-style heading slugs (`src/slug.rs`, including a
  look-around-free emulation of the underscore-emphasis regex), the Markdown scanner (`src/markdown.rs`), POSIX path
  logic (`src/fsutil.rs`: `normpath`/`relpath`/`commonpath`/`resolve`, `fnmatch`, `unquote`), CPython-compatible JSON
  serializer (`src/json.rs`) and `str`/`Path` semantics (`src/pytext.rs`).
- Deliberate differences: long options must be spelled out in full (argparse's unambiguous-prefix abbreviation is reported
  as `unrecognized arguments`).
- Performance: **6.1×–7.0× faster** than v0.1.0 on a 640-file / 1.34 MB Markdown docs tree (`check` text/json/markdown,
  `--fail-on medium`, `--ignore`, `--output`), and ~66× faster on `rules`/`version` startup (warm median of 3 runs,
  parity-checked on every case).
- Python packaging removed (`pyproject.toml`, `src/readme_link_check/`, pytest suite, `dist/`); the pytest suite was ported
  to Rust unit + integration tests under `src/` and `tests/` (**62 tests**: 36 unit, 15 checker, 8 CLI, 3 example/self-check
  dogfood). `examples/run_demo.sh` fallback switched from `python3 -m` to `target/release`/`cargo run`; example reports
  regenerated with the v0.2.0 binary (only the version string changed). `ci/ci.yml` is now a Rust CI workflow; README
  updated with Rust install, benchmark table and parity notes.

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
[0.2.0]: https://github.com/partrita/readme-link-check/releases/tag/v0.2.0
