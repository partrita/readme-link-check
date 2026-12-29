# Broken Docs Demo

A deliberately broken README used by `examples/run_demo.sh`. The links that point at real files
resolve; everything else is broken on purpose so every rule fires at least once.

## Quick start

- Read the [installation guide](docs/install.md) first.
- Then the [user guide](docs/guide.md#사용-방법).
- Everything else lives in the [docs folder](docs/).
- Korean first steps: [빠른 시작](#빠른-시작)

## Install

```bash
# inside a fenced code block: none of these are links
curl -sSL https://example.invalid/install.sh | bash
[not a link](missing/inside-fence.md)
![not an image](missing/inside-fence.png)
```

~~~

Tilde fences are skipped too: [also fake](docs/does-not-exist.md)

~~~

Inline code such as `[fake](missing-inline.md)` and `` ![fake](missing-inline.png) `` is skipped,
and so is <!-- [commented](missing-comment.md) --> this HTML comment.

## Links that are broken on purpose

1. Missing relative file: [changelog](docs/changelog.md)
2. Missing anchor here: [jump](#no-such-section)
3. Missing anchor in another file: [guide anchor](docs/guide.md#없는-섹션)
4. Empty link: [nothing]( "still empty")
5. Empty image: ![no source]()
6. Missing image: ![architecture diagram](assets/architecture.png)
7. Image without alt text: ![](assets/logo.svg)
8. Malformed external URLs: [no host](https://), [one slash](http:/example.com/path), [typo scheme](htps://example.com), [missing scheme](www.example.com)
9. Reference link to a missing file: [legacy notes][legacy]
10. Wrong letter case: [readme](readme.md) and ![logo](assets/Logo.svg)
11. Root-relative missing file: [licence](/LICENSE)
12. Link that escapes the root: [clean docs](../clean_docs/README.md)
13. Valid anchor to an HTML id: [custom anchor](docs/guide.md#custom-anchor)

## Duplicate heading demo

### Setup

### Setup

### Setup

- Valid duplicates: [first](#setup) · [second](#setup-1) · [third](#setup-2)
- Missing duplicate: [fourth](#setup-3)

[legacy]: docs/legacy-notes.md

## 빠른 시작

본문은 여기 있습니다. [Quick start](#quick-start) 로 돌아가세요.
