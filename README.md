# readme-link-check

[![CI](https://github.com/partrita/readme-link-check/actions/workflows/ci.yml/badge.svg)](https://github.com/partrita/readme-link-check/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/partrita/readme-link-check?color=blue)](https://github.com/partrita/readme-link-check/releases)
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-orange.svg?logo=rust&logoColor=white)](Cargo.toml)
[![dependencies: none](https://img.shields.io/badge/dependencies-none-brightgreen.svg)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow.svg)](LICENSE)

**Catch every broken link in your README in a few milliseconds — a single static binary, offline, no network calls, and without a single false alarm from a code block.**

`readme-link-check` is a zero-dependency Rust CLI and CI gate for README and Markdown docs. It checks the things that actually break
when a document is read on GitHub:

- **broken relative links** — `[guide](docs/guide.md)` when the file is gone, and root-relative `/docs/guide.md` paths;
- **broken anchors** — `#quick-start` or `other.md#설치-방법` that match no heading (GitHub-style slugs, Korean included, duplicate `-1` suffixes, HTML `id`/`name` anchors);
- **missing images** — `![arch](assets/arch.png)` with no such file (and images with no alt text);
- **empty links** — `[text]()` / `![alt]()` / `[text]( "title only")`;
- **malformed external URLs** — `https://`, `http:/example.com`, `htps://example.com`, `https//x.com`, `www.example.com` without a scheme, spaces, bad ports, `javascript:`.

- **One static binary, zero runtime dependencies** — pure Rust, only the `regex` crate; links statically with musl (2.0 MB stripped), no Python, no libc
- **Offline by design** — external URLs are format-checked only; nothing is ever fetched
- **Code-aware** — fenced blocks (```` ``` ```` and `~~~`), inline code spans and HTML comments are skipped exactly
- **CI-ready** — `0` clean · `1` findings at/above `--fail-on` · `2` error; `text`, `markdown` (Step Summary) and `json` reports
- **Deterministic** — findings are sorted by file, line, column, rule, so `git diff --exit-code` is a clean CI dogfood test
- **6–7× faster than the Python v0.1.0** on a 640-file docs tree (see the benchmark below)

## Install

Download the static `x86_64-unknown-linux-musl` binary from the [latest release](https://github.com/partrita/readme-link-check/releases/latest):

```bash
curl -fsSL -o readme-link-check \
  https://github.com/partrita/readme-link-check/releases/download/v0.2.0/readme-link-check-x86_64-unknown-linux-musl
chmod +x readme-link-check
./readme-link-check version
```

Or build from source (Rust 1.80+):

```bash
cargo install --git https://github.com/partrita/readme-link-check --tag v0.2.0
# or from a clone:
cargo build --release            # target/release/readme-link-check
```

The v0.1.0 Python implementation stays available in git history at tag `v0.1.0`.

## Quick start

```bash
# 1. check the whole repository (directories are searched recursively for *.md / *.markdown / *.mdx)
readme-link-check check .

# 2. only one file or one folder
readme-link-check check README.md docs/

# 3. fail CI on medium findings too (broken anchors, malformed URLs), skip vendor docs
readme-link-check check . --fail-on medium --ignore "vendor/**" --ignore "CHANGELOG.md"

# 4. Markdown for $GITHUB_STEP_SUMMARY and a JSON artifact
readme-link-check check . --format markdown --output link-report.md
readme-link-check check . --format json --output link-report.json

# 5. what does each rule mean?
readme-link-check rules
```

The repository ships two demo trees:

- [`examples/broken_docs/`](examples/broken_docs/README.md) — deliberately broken: every rule fires (20 findings: 5 high, 11 medium, 4 low) and the run exits `1`;
- [`examples/clean_docs/`](examples/clean_docs/README.md) — valid links, Korean anchors, duplicate headings, HTML anchors, code blocks with fake links: zero findings, exits `0`.

## `check`

```
readme-link-check check [PATH ...] [--format text|json|markdown] [--fail-on high|medium|low]
                        [--ignore GLOB]... [--output FILE] [--root DIR]
```

| Option | Meaning |
|---|---|
| `PATH ...` | Markdown files or directories (default: `.`). Directories are searched recursively for `*.md`, `*.markdown`, `*.mdx`; `.git`, `node_modules`, `.venv`, `dist`, `build`, caches are skipped |
| `--format` | `text` (default), `markdown` (GitHub Step Summary-ready), `json` |
| `--fail-on` | lowest severity that makes the run exit `1`: `high` (default), `medium` or `low` |
| `--ignore GLOB` | skip files matching `GLOB`; matched against the path as given, the root-relative path and the file name; repeatable |
| `--output FILE` | write the report to `FILE` (a note goes to stderr) |
| `--root DIR` | root for root-relative (`/path`) links and escape detection; default: the directory you pass (or the common parent of the files) |

### Real output: `examples/broken_docs` (`examples/report.txt`)

```console
$ readme-link-check check examples/broken_docs
readme-link-check · 4 file(s) · 41 link(s) · 19 anchor(s) checked · root examples/broken_docs

examples/broken_docs/README.md (17 finding(s))
  LINE:COL  SEVERITY  RULE                     TARGET — MESSAGE
  33:27     high      RL001 broken-link        docs/changelog.md — relative link target does not exist: docs/changelog.md
  34:25     medium    RL003 broken-anchor      #no-such-section — no heading or HTML anchor '#no-such-section' in this file
  35:36     medium    RL003 broken-anchor      docs/guide.md#없는-섹션 — no heading or HTML anchor '#없는-섹션' in 'docs/guide.md'
  36:16     medium    RL004 empty-link         "still empty" — empty link destination
  37:17     medium    RL004 empty-link          — empty link destination
  38:19     high      RL002 broken-image       assets/architecture.png — relative image target does not exist: assets/architecture.png
  39:28     low       RL007 image-missing-alt  assets/logo.svg — image has no alt text
  40:29     medium    RL005 malformed-url      https:// — malformed URL: missing host name
  40:50     medium    RL005 malformed-url      http:/example.com/path — malformed URL: 'http:' links must start with 'http://'
  40:87     medium    RL005 malformed-url      htps://example.com — unknown URL scheme 'htps:' — did you mean 'https://'?
  40:122    medium    RL005 malformed-url      www.example.com — malformed external URL: missing scheme (write 'https://www.example.com')
  41:38     high      RL001 broken-link        docs/legacy-notes.md — relative link target does not exist: docs/legacy-notes.md
  42:24     low       RL006 case-mismatch      readme.md — path exists only with different letter case: 'README.md'
  42:48     low       RL006 case-mismatch      assets/Logo.svg — path exists only with different letter case: 'assets/logo.svg'
  43:33     high      RL001 broken-link        /LICENSE — root-relative link target does not exist: LICENSE
  44:33     low       RL008 path-outside-root  ../clean_docs/README.md — relative link escapes the root directory 'examples/broken_docs': ../clean_docs/README.md
  56:22     medium    RL003 broken-anchor      #setup-3 — no heading or HTML anchor '#setup-3' in this file

examples/broken_docs/docs/guide.md (2 finding(s))
  LINE:COL  SEVERITY  RULE                 TARGET — MESSAGE
  20:61     medium    RL003 broken-anchor  #custom-anchorx — no heading or HTML anchor '#custom-anchorx' in this file
  21:60     medium    RL003 broken-anchor  install.md#설치-단계-9 — no heading or HTML anchor '#설치-단계-9' in 'docs/install.md'

examples/broken_docs/docs/install.md (1 finding(s))
  LINE:COL  SEVERITY  RULE                TARGET — MESSAGE
  22:1      high      RL002 broken-image  diagram.png — relative image target does not exist: docs/diagram.png

Summary: 20 finding(s) — 5 high · 11 medium · 4 low · threshold: high
Result: FAIL
$ echo $?
1
```

Notice what is **not** in that list: the fake links inside the ```` ```bash ```` fence, inside the `~~~` fence, inside inline
`` `code` `` spans, and inside the HTML comment in `README.md` were all skipped. The valid links (`docs/install.md`,
`docs/guide.md#사용-방법`, `#빠른-시작`, `#setup`, `#setup-1`, `#setup-2`, the HTML anchor `custom-anchor`, `/README.md#quick-start`
from `docs/archive/setup.md`) produced no finding.

### Real output: `examples/clean_docs` (`examples/clean_report.txt`)

```console
$ readme-link-check check examples/clean_docs
readme-link-check · 4 file(s) · 28 link(s) · 17 anchor(s) checked · root examples/clean_docs

No broken links, anchors, images or URLs found.

Summary: no findings · threshold: high
Result: PASS
$ echo $?
0
```

### Markdown output (`examples/report.md`, first part)

```markdown
## readme-link-check

**FAIL** — 20 finding(s): 5 high · 11 medium · 4 low · 4 file(s) · 41 link(s) · 19 anchor(s) · threshold `high`

### `examples/broken_docs/README.md`

| Line | Severity | Rule | Target | Message |
|--:|---|---|---|---|
| 33:27 | high | RL001 broken-link | `docs/changelog.md` | relative link target does not exist: docs/changelog.md |
| 34:25 | medium | RL003 broken-anchor | `#no-such-section` | no heading or HTML anchor '#no-such-section' in this file |
| 35:36 | medium | RL003 broken-anchor | `docs/guide.md#없는-섹션` | no heading or HTML anchor '#없는-섹션' in 'docs/guide.md' |
```

### JSON output (`examples/report.json`, first part)

```json
{
  "tool": "readme-link-check",
  "version": "0.2.0",
  "root": "examples/broken_docs",
  "fail_on": "high",
  "files_checked": 4,
  "links_checked": 41,
  "anchors_checked": 19,
  "total_findings": 20,
  "counts": {
    "high": 5,
    "medium": 11,
    "low": 4
  },
  "passed": false,
  "findings": [
    {
      "file": "examples/broken_docs/README.md",
      "line": 33,
      "column": 27,
      "rule": "RL001",
      "name": "broken-link",
      "severity": "high",
      "target": "docs/changelog.md",
      "message": "relative link target does not exist: docs/changelog.md"
    }
  ]
}
```

## Rules

`readme-link-check rules` prints the catalogue; the same table is below.

| ID | Rule | Default severity | What it catches |
|---|---|---|---|
| RL001 | broken-link | high | relative or repo-root `(/path)` link target that does not exist |
| RL002 | broken-image | high | image source that does not exist |
| RL003 | broken-anchor | medium | `#slug` fragment matching no heading, duplicate suffix or HTML `id`/`name` anchor |
| RL004 | empty-link | medium | `[text]()`, `![alt]()`, `[text](<>)`, `[text]( "title only")` |
| RL005 | malformed-url | medium | `https://`, `http:/host`, `htps://`, `https//host`, `www.` without scheme, spaces, invalid port, `javascript:`, empty `mailto:`/`tel:` |
| RL006 | case-mismatch | low | path or anchor that only matches when letter case is ignored (`readme.md` vs `README.md`) |
| RL007 | image-missing-alt | low | `![](image.svg)` — image without alt text |
| RL008 | path-outside-root | low | `../../outside.md` that escapes the checked root, or absolute paths (`/abs` is checked as root-relative; `~/x`, `C:\x`, UNC paths are RL008) |

```console
$ readme-link-check rules
ID     RULE               SEVERITY  DESCRIPTION
RL001  broken-link        high      Relative or root-relative (/path) link target does not exist.
RL002  broken-image       high      Image source (relative or root-relative path) does not exist.
RL003  broken-anchor      medium    Fragment (#heading-slug) matches no heading, duplicate-heading suffix or HTML id/name in the target file.
RL004  empty-link         medium    Link or image destination is empty: [text](), ![alt]() or [text](< >).
RL005  malformed-url      medium    External URL is malformed: missing host, http:/one-slash, unknown or typo'd scheme (htps://), www. without scheme, whitespace in the URL, invalid port.
RL006  case-mismatch      low       Path or anchor exists only when letter case is ignored (breaks on case-sensitive hosts and Linux).
RL007  image-missing-alt  low       Image has no alt text (accessibility; ![alt](image.png) needs the alt part).
RL008  path-outside-root  low       Relative link escapes the checked root directory, or is an absolute filesystem path.
```

## GitHub-style heading slugs

Anchors are compared against the slugs GitHub would generate for the target file's headings:

1. render the heading's inline Markdown to plain text (links become their text, `` `code` `` loses its backticks, `**` / `*` / `~~` disappear);
2. lowercase it;
3. drop everything that is not a Unicode letter, digit, space, `-` or `_` — so `빠른 시작 (Quick Start)` keeps its Korean and becomes `빠른-시작-quick-start`, `1. 설치 방법` becomes `1-설치-방법`;
4. every space becomes a `-` (runs of spaces become runs of hyphens);
5. repeated headings get `-1`, `-2`, … in order of appearance (`## Setup`, `## Setup`, `## Setup` → `#setup`, `#setup-1`, `#setup-2`).

Also accepted as valid anchors: HTML anchors `<a id="custom-anchor">`, `<h2 name="legacy">` in the target file, percent-encoded
fragments (`#%ED%95%9C%EA%B8%80` = `#한글`), and a bare `#` (page top). Both ATX (`## Title`) and setext (`Title` + `=====` / `-----`)
headings are recognised. A fragment on a non-Markdown target (a PDF `#page=3`, an SVG `#icon`) is not checked.

## What is skipped

- **Fenced code blocks**: lines opened by ```` ``` ```` or `~~~` (3 or more characters; the closing fence must use the same character and be at least as long). Fences inside blockquotes (`> ``` `) are handled too, and an unclosed fence hides the rest of the file.
- **Inline code spans**: `` `[fake](x.md)` ``, ``` ``[fake](x.md)`` ``` — a closing backtick run must have exactly the opening run's length.
- **HTML comments**: `<!-- [fake](x.md) -->`, single- or multi-line.
- **Escaped brackets**: `\[not a link](x.md)`.

Link syntax that is understood: inline links and images (`[t](dest "title")`, `![alt](src)`, balanced parentheses in `dest`, `<dest with spaces>`),
reference links (`[t][label]`, `[t][]`, `[t]`), reference images, and link definitions (`[label]: dest "title"`).
Reference *definitions* are not checked on their own — only the places that use them.

## Root-relative links and `--root`

`[docs](/docs/guide.md)` is resolved against the **root**, which is:

- the directory you passed (`readme-link-check check docs` → root `docs`), or
- the common parent directory of the files you passed, or
- `--root DIR` when given.

A relative link that normalises to a path outside that root (`../clean_docs/README.md` from `examples/broken_docs`)
is reported as RL008, because GitHub cannot serve it from the repository view either. Paths are percent-decoded
(`docs/my%20file.md` → `docs/my file.md`) and `?query` strings are ignored before the file check.

## Exit codes and `--fail-on`

| Code | Meaning |
|---|---|
| `0` | no finding at or above `--fail-on` (default `high`) |
| `1` | at least one finding at or above `--fail-on` |
| `2` | error: missing path, explicit non-Markdown file, invalid option, unwritable `--output`, missing `--root` |

With the defaults, broken files/images (`high`) fail the build while broken anchors, malformed URLs (`medium`) and case
mismatches (`low`) are still printed. Use `--fail-on medium` or `--fail-on low` to make them blocking.

## Benchmark: Rust v0.2.0 vs Python v0.1.0

Warm median of 3 runs (Python 3.12 vs the static release binary), byte-identical output on every case.
Synthetic docs tree: `site_big` = 642 Markdown files (1.34 MB, 600 docs with cross-file links, Korean anchors, duplicate
headings, fences, reference links and ~25% documents with deliberate findings), `site_clean` = 442 files (0.89 MB) with
zero findings.

| Workload | Python v0.1.0 | Rust v0.2.0 | Speed-up |
|---|---:|---:|---:|
| `check site_big` (text, 128 KB output) | 2.064 s | 0.328 s | **6.29×** |
| `check site_big --format json` | 2.073 s | 0.338 s | **6.14×** |
| `check site_big --format markdown` | 2.069 s | 0.338 s | **6.13×** |
| `check site_big --fail-on medium --format json` | 2.003 s | 0.326 s | **6.14×** |
| `check site_big --ignore 'vendor/*' --format json` | 2.033 s | 0.325 s | **6.26×** |
| `check site_big --format markdown --output out.md` | 2.037 s | 0.329 s | **6.20×** |
| `check site_clean` (text, 0 findings) | 1.196 s | 0.171 s | **6.98×** |
| `rules` | 0.036 s | 0.0005 s | **66.4×** |
| `version` (process startup) | 0.039 s | 0.0006 s | **67.2×** |

## Examples

| Path | What it is |
|---|---|
| `examples/broken_docs/README.md` | every rule fires: 20 findings (5 high · 11 medium · 4 low) |
| `examples/broken_docs/docs/guide.md`, `docs/install.md`, `docs/archive/setup.md` | cross-file anchors, HTML anchor, duplicate Korean headings, a missing image |
| `examples/clean_docs/` | the same features done right: 0 findings |
| `examples/report.txt` / `report.md` / `report.json` | committed reports for `broken_docs` (text / markdown / json) |
| `examples/clean_report.txt` | committed report for `clean_docs` |
| `examples/run_demo.sh` | regenerates all four reports and asserts exit `1` for broken, `0` for clean |

```bash
bash examples/run_demo.sh   # rewrites examples/report.* and examples/clean_report.txt; git diff must stay clean
```

## CI

The workflow lives in [`ci/ci.yml`](ci/ci.yml) (kept out of `.github/workflows/` only because the token that pushed this repository
lacks the *workflows* scope). Copy it to enable CI:

```bash
mkdir -p .github/workflows && cp ci/ci.yml .github/workflows/ci.yml
git add .github/workflows/ci.yml && git commit -m "ci: add workflow" && git push
```

or in the GitHub web UI: **Add file → Create new file →** `.github/workflows/ci.yml` → paste the contents of [`ci/ci.yml`](ci/ci.yml).

It runs on stable Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, the bundled demo (regenerating every
committed report and failing on any diff), and a static `x86_64-unknown-linux-musl` build job.

A minimal gate inside an existing workflow:

```yaml
- name: Check README links (offline)
  run: |
    curl -fsSL -o readme-link-check \
      https://github.com/partrita/readme-link-check/releases/download/v0.2.0/readme-link-check-x86_64-unknown-linux-musl
    chmod +x readme-link-check
    ./readme-link-check check . --fail-on high --format markdown --output link-report.md
    cat link-report.md >> "$GITHUB_STEP_SUMMARY"
```

## Development

```bash
cargo build --release          # target/release/readme-link-check
cargo test                     # 62 tests
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
bash examples/run_demo.sh
```

## License

MIT — see [LICENSE](LICENSE).
