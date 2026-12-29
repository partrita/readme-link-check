import pytest

from readme_link_check.slug import Slugger, plain_text, slugify


@pytest.mark.parametrize(
    "heading,expected",
    [
        ("Hello World", "hello-world"),
        ("Quick start", "quick-start"),
        ("빠른 시작", "빠른-시작"),
        ("설치 방법 (Linux)", "설치-방법-linux"),
        ("1. Getting Started", "1-getting-started"),
        ("API: v2.0 — Release Notes!", "api-v20--release-notes"),
        ("snake_case_name", "snake_case_name"),
        ("a  b", "a--b"),
        ("Café déjà vu", "café-déjà-vu"),
        ("Emoji 🚀 party 🎉", "emoji--party-"),
        ("日本語 の 見出し", "日本語-の-見出し"),
        ("Dash - already", "dash---already"),
        ("", ""),
    ],
)
def test_slugify_matches_github(heading, expected):
    assert slugify(heading) == expected


@pytest.mark.parametrize(
    "inline,expected",
    [
        ("Hello World", "Hello World"),
        ("**Bold** and _em_ and `code`", "Bold and em and code"),
        ("See [the docs](https://example.com)", "See the docs"),
        ("![alt text](img.png) Title", "alt text Title"),
        ("`my_var` stays", "my_var stays"),
        ("snake_case stays", "snake_case stays"),
        ("<b>html</b> tag", "html tag"),
        ("escaped \\*star\\*", "escaped *star*"),
        ("  spaced   out  ", "spaced out"),
    ],
)
def test_plain_text(inline, expected):
    assert plain_text(inline) == expected


def test_slugger_duplicates():
    slugger = Slugger()
    assert [slugger.slug(s) for s in ["Setup", "Setup", "Setup", "Other", "Setup"]] == [
        "setup",
        "setup-1",
        "setup-2",
        "other",
        "setup-3",
    ]


def test_slugger_avoids_collision_with_explicit_suffix():
    slugger = Slugger()
    assert slugger.slug("Setup") == "setup"
    assert slugger.slug("Setup 1") == "setup-1"
    # the natural "setup-1" is taken, so the duplicate Setup skips to "setup-2"
    assert slugger.slug("Setup") == "setup-2"


def test_slugger_korean_duplicates():
    slugger = Slugger()
    assert [slugger.slug(s) for s in ["설치", "설치", "사용 방법"]] == ["설치", "설치-1", "사용-방법"]
