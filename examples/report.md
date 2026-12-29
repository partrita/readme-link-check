## readme-link-check

**FAIL** — 20 finding(s): 5 high · 11 medium · 4 low · 4 file(s) · 41 link(s) · 19 anchor(s) · threshold `high`

### `examples/broken_docs/README.md`

| Line | Severity | Rule | Target | Message |
|--:|---|---|---|---|
| 33:27 | high | RL001 broken-link | `docs/changelog.md` | relative link target does not exist: docs/changelog.md |
| 34:25 | medium | RL003 broken-anchor | `#no-such-section` | no heading or HTML anchor '#no-such-section' in this file |
| 35:36 | medium | RL003 broken-anchor | `docs/guide.md#없는-섹션` | no heading or HTML anchor '#없는-섹션' in 'docs/guide.md' |
| 36:16 | medium | RL004 empty-link | `"still empty"` | empty link destination |
| 37:17 | medium | RL004 empty-link | `` | empty link destination |
| 38:19 | high | RL002 broken-image | `assets/architecture.png` | relative image target does not exist: assets/architecture.png |
| 39:28 | low | RL007 image-missing-alt | `assets/logo.svg` | image has no alt text |
| 40:29 | medium | RL005 malformed-url | `https://` | malformed URL: missing host name |
| 40:50 | medium | RL005 malformed-url | `http:/example.com/path` | malformed URL: 'http:' links must start with 'http://' |
| 40:87 | medium | RL005 malformed-url | `htps://example.com` | unknown URL scheme 'htps:' — did you mean 'https://'? |
| 40:122 | medium | RL005 malformed-url | `www.example.com` | malformed external URL: missing scheme (write 'https://www.example.com') |
| 41:38 | high | RL001 broken-link | `docs/legacy-notes.md` | relative link target does not exist: docs/legacy-notes.md |
| 42:24 | low | RL006 case-mismatch | `readme.md` | path exists only with different letter case: 'README.md' |
| 42:48 | low | RL006 case-mismatch | `assets/Logo.svg` | path exists only with different letter case: 'assets/logo.svg' |
| 43:33 | high | RL001 broken-link | `/LICENSE` | root-relative link target does not exist: LICENSE |
| 44:33 | low | RL008 path-outside-root | `../clean_docs/README.md` | relative link escapes the root directory 'examples/broken_docs': ../clean_docs/README.md |
| 56:22 | medium | RL003 broken-anchor | `#setup-3` | no heading or HTML anchor '#setup-3' in this file |

### `examples/broken_docs/docs/guide.md`

| Line | Severity | Rule | Target | Message |
|--:|---|---|---|---|
| 20:61 | medium | RL003 broken-anchor | `#custom-anchorx` | no heading or HTML anchor '#custom-anchorx' in this file |
| 21:60 | medium | RL003 broken-anchor | `install.md#설치-단계-9` | no heading or HTML anchor '#설치-단계-9' in 'docs/install.md' |

### `examples/broken_docs/docs/install.md`

| Line | Severity | Rule | Target | Message |
|--:|---|---|---|---|
| 22:1 | high | RL002 broken-image | `diagram.png` | relative image target does not exist: docs/diagram.png |
