# Clean Docs Demo

A tiny documentation set in which every link, anchor and image resolves. Running the checker here
must report zero findings and exit `0`.

## Features

- [Getting started](docs/getting-started.md)
- [Advanced usage](docs/advanced.md#configuration)
- [Contributing](CONTRIBUTING.md#pull-requests)
- [Assets folder](assets/)
- [Top of page](#)
- [Back to features](#features)
- Korean heading: [빠른 시작](#빠른-시작)
- Heading with inline code: [the `readme-link-check` snippet](#the-readme-link-check-snippet)

## 빠른 시작

```bash
# fenced code: the fake link below is skipped
[demo link](missing.md)
```

Inline `[not a link](missing.md)` is skipped too, and so is <!-- [commented](missing.md) --> an HTML comment.
<a id="top"></a> HTML anchors work: [jump](#top).

External links are format-checked only (never fetched): [Python](https://www.python.org/),
[mail](mailto:docs@example.com), [RFC](https://www.rfc-editor.org/rfc/rfc9110.html#section-10).

![Project logo](assets/logo.svg)

Reference links: [see advanced][adv] and [link definitions][].

## The `readme-link-check` snippet

```yaml
- uses: actions/checkout@v7
```

[adv]: docs/advanced.md#configuration
[link definitions]: CONTRIBUTING.md
