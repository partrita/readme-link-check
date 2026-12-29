from readme_link_check.markdown import (
    mask_comments,
    mask_fences,
    mask_inline_code,
    parse_document,
    split_destination,
)


def targets(doc):
    return [link.target for link in doc.links]


def test_inline_links_and_images():
    text = 'See [docs](docs/guide.md) and ![logo](assets/logo.png "Logo").\n'
    doc = parse_document(text)
    assert targets(doc) == ["docs/guide.md", "assets/logo.png"]
    link, image = doc.links
    assert (link.line, link.column, link.text, link.is_image, link.kind) == (1, 5, "docs", False, "inline")
    assert (image.line, image.column, image.text, image.is_image) == (1, text.index("![") + 1, "logo", True)


def test_link_columns_are_one_based_and_multiline_documents_are_counted():
    text = "# Title\n\nparagraph\n\ntext [a](a.md) and [b](b.md)\n"
    doc = parse_document(text)
    line = text.splitlines()[4]
    assert [(link.line, link.column) for link in doc.links] == [
        (5, line.index("[a]") + 1),
        (5, line.index("[b]") + 1),
    ]
    assert [link.column for link in doc.links] == [6, 20]


def test_fenced_code_blocks_are_skipped():
    text = (
        "before [real](real.md)\n"
        "```bash\n"
        "[fake](missing.md)\n"
        "![fake](missing.png)\n"
        "```\n"
        "after [real2](real2.md)\n"
        "~~~\n"
        "[fake2](missing2.md)\n"
        "~~~\n"
    )
    doc = parse_document(text)
    assert targets(doc) == ["real.md", "real2.md"]


def test_longer_fence_and_closing_rules():
    text = "````\n```\n[fake](x.md)\n```\n````\n[real](y.md)\n"
    assert targets(parse_document(text)) == ["y.md"]
    # a closing fence must be at least as long as the opening one
    text = "```\n[fake](x.md)\n````\n[still fake](z.md)\n"
    assert targets(parse_document(text)) == ["z.md"]


def test_fence_with_info_string_does_not_close_on_text_line():
    text = "```python\nprint('```')\n[fake](x.md)\n```\n[real](y.md)\n"
    assert targets(parse_document(text)) == ["y.md"]


def test_backticks_inside_info_string_are_not_a_fence():
    text = "``` `not a fence`\n[real](y.md)\n"
    assert targets(parse_document(text)) == ["y.md"]


def test_fence_inside_blockquote():
    text = "> ```\n> [fake](x.md)\n> ```\n[real](y.md)\n"
    assert targets(parse_document(text)) == ["y.md"]


def test_unclosed_fence_masks_to_end_of_file():
    text = "```\n[fake](x.md)\n[also fake](z.md)\n"
    assert targets(parse_document(text)) == []


def test_inline_code_is_skipped():
    text = "a `[fake](x.md)` and ``[fake2](y.md)`` and `` `nested` `` but [real](r.md) stays\n"
    assert targets(parse_document(text)) == ["r.md"]


def test_inline_code_with_double_backticks_does_not_close_on_single():
    line = "``code ` with [x](y.md) inside`` [real](r.md)"
    assert targets(parse_document(line)) == ["r.md"]


def test_unmatched_backtick_does_not_swallow_the_line():
    assert targets(parse_document("a lone ` backtick then [real](r.md)\n")) == ["r.md"]


def test_html_comments_are_skipped_single_and_multi_line():
    text = (
        "[real](r.md) <!-- [fake](x.md) --> still real [r2](r2.md)\n"
        "<!--\n"
        "[fake2](y.md)\n"
        "-->\n"
        "after [r3](r3.md)\n"
    )
    assert targets(parse_document(text)) == ["r.md", "r2.md", "r3.md"]


def test_escaped_brackets_are_not_links():
    assert targets(parse_document("\\[not a link](x.md) and [real](r.md)\n")) == ["r.md"]


def test_nested_brackets_in_link_text():
    doc = parse_document("see [![badge](badge.svg) the docs](docs/index.md)\n")
    # the outer link is found with its full text; the image inside the link text stays part of that text
    assert targets(doc) == ["docs/index.md"]
    assert doc.links[0].text == "![badge](badge.svg) the docs"


def test_balanced_parentheses_in_destination():
    assert targets(parse_document("[wiki](docs/Guide_(v2).md)\n")) == ["docs/Guide_(v2).md"]


def test_pointy_bracket_destination_with_spaces():
    assert targets(parse_document("[doc](<docs/my file.md>)\n")) == ["docs/my file.md"]


def test_title_is_stripped_from_destination():
    assert targets(parse_document("[a](a.md \"Title\") [b](b.md 'single') [c](c.md (paren))\n")) == [
        "a.md",
        "b.md",
        "c.md",
    ]


def test_link_with_spaces_in_destination_is_kept_whole():
    assert targets(parse_document("[doc](my file.md)\n")) == ["my file.md"]


def test_empty_destinations():
    doc = parse_document('[a]() [b](<>) [c]( "title only")\n')
    assert targets(doc) == ["", "", ""]


def test_angle_bracket_empty_destination():
    # "<>" is an empty pointy destination
    assert split_destination("<>") == ""
    assert split_destination(" <path.md> ") == "path.md"
    assert split_destination('  "only title" ') == ""


def test_reference_links_full_collapsed_shortcut():
    text = (
        "[full][label] [collapsed][] [shortcut] [missing][nope]\n"
        "\n"
        "[label]: docs/label.md\n"
        "[collapsed]: docs/collapsed.md\n"
        "[shortcut]: docs/shortcut.md\n"
    )
    doc = parse_document(text)
    assert targets(doc) == ["docs/label.md", "docs/collapsed.md", "docs/shortcut.md"]
    assert all(link.kind == "reference" for link in doc.links)
    assert all(link.line == 1 for link in doc.links)
    assert set(doc.definitions) == {"label", "collapsed", "shortcut"}


def test_reference_image():
    doc = parse_document("![alt text][img]\n\n[img]: assets/x.png\n")
    assert doc.links[0].is_image is True
    assert doc.links[0].target == "assets/x.png"
    assert doc.links[0].text == "alt text"


def test_definition_titles_and_angle_destinations():
    doc = parse_document('[a]: <docs/a b.md> "title"\n[b]: docs/b.md\n')
    assert doc.definitions["a"].target == "docs/a b.md"
    assert doc.definitions["b"].target == "docs/b.md"
    assert doc.links == []


def test_footnote_label_is_not_a_definition():
    doc = parse_document("[^1]: not a link definition\n")
    assert doc.definitions == {}


def test_atx_headings_and_slugs():
    text = "# One\n## Two `code`\n### 3. Korean 제목\n####### not a heading\n#hashtag not heading\n"
    doc = parse_document(text)
    assert [(h.line, h.level, h.slug) for h in doc.headings] == [
        (1, 1, "one"),
        (2, 2, "two-code"),
        (3, 3, "3-korean-제목"),
    ]
    assert doc.anchors == ["one", "two-code", "3-korean-제목"]


def test_atx_closing_hashes_are_removed():
    doc = parse_document("## Title ##\n")
    assert doc.headings[0].slug == "title"


def test_duplicate_headings_get_numeric_suffixes():
    doc = parse_document("## Setup\n## Setup\n## Setup\n")
    assert doc.anchors == ["setup", "setup-1", "setup-2"]


def test_headings_inside_fences_are_ignored():
    doc = parse_document("```\n# not a heading\n```\n# Real\n")
    assert doc.anchors == ["real"]


def test_setext_headings():
    text = "Title\n=====\n\nSub title\n---------\n\nparagraph\n\n---\n"
    doc = parse_document(text)
    assert [(h.level, h.slug) for h in doc.headings] == [(1, "title"), (2, "sub-title")]
    assert doc.anchors == ["title", "sub-title"]


def test_thematic_break_is_not_a_setext_heading():
    doc = parse_document("paragraph text\n\n---\n")
    assert doc.headings == []
    doc = parse_document("- list item\n---\n")
    assert doc.headings == []


def test_html_anchors_are_collected():
    text = '<a id="custom-anchor"></a>\n\n<h2 name="legacy">Old</h2>\n\n<div id=\'single-quoted\'></div>\n'
    doc = parse_document(text)
    assert doc.anchors == ["custom-anchor", "legacy", "single-quoted"]


def test_html_anchor_inside_code_is_ignored():
    doc = parse_document('`<a id="nope"></a>`\n\n```html\n<a id="nope2"></a>\n```\n')
    assert doc.anchors == []


def test_links_inside_headings_are_still_checked():
    doc = parse_document("## See [docs](docs.md)\n")
    assert doc.headings[0].slug == "see-docs"
    assert targets(doc) == ["docs.md"]


def test_mask_helpers_keep_lengths():
    lines = ["```", "[a](b.md)", "```"]
    masked = mask_fences(lines)
    assert [len(m) for m in masked] == [len(line) for line in lines]
    assert masked[1].strip() == ""
    comment = ["x <!-- hidden", "still hidden --> y", "z"]
    masked = mask_comments(comment)
    assert [len(m) for m in masked] == [len(c) for c in comment]
    assert masked[0].strip() == "x"
    assert masked[1].strip() == "y"
    code = "a `b c` d"
    assert mask_inline_code(code) == "a       d"
    assert len(mask_inline_code(code)) == len(code)


def test_crlf_and_cr_line_endings_are_normalized():
    doc = parse_document("line1\r\n# Heading\r\n[x](y.md)\r")
    assert doc.anchors == ["heading"]
    assert doc.links[0].line == 3


def test_duplicate_definition_last_one_wins_but_all_lines_are_consumed():
    doc = parse_document("[a]: first.md\n[a]: second.md\n\n[a]\n")
    assert doc.links[0].target == "second.md"
