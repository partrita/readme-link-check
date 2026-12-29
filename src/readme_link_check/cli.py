"""Command line interface for readme-link-check."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import __version__, render
from .checker import Checker, CheckError, collect_markdown_files, default_root

PROG = "readme-link-check"


class UsageError(Exception):
    """Invalid command line option -> exit code 2."""


class _Parser(argparse.ArgumentParser):
    def error(self, message: str) -> None:  # type: ignore[override]
        raise UsageError(message)


def build_parser() -> argparse.ArgumentParser:
    parser = _Parser(
        prog=PROG,
        description=(
            "Offline CI checker for README and Markdown docs: broken relative links, missing anchors "
            "(#heading-slug), missing images, empty links and malformed external URLs. No network calls. "
            "Exit codes: 0 ok, 1 findings at/above --fail-on, 2 error."
        ),
        epilog="Run 'readme-link-check rules' to list the rule catalogue.",
    )
    parser.add_argument("--version", action="version", version=f"{PROG} {__version__}")
    sub = parser.add_subparsers(dest="command", metavar="COMMAND")
    sub.required = True

    c = sub.add_parser(
        "check",
        help="check Markdown files (or directories of them) for broken links and anchors",
        description=(
            "Check Markdown files. Fenced code blocks (``` / ~~~), HTML comments and inline code spans are "
            "skipped, so example links inside code never produce findings. Root-relative links (/docs/x.md) "
            "resolve against the checked root (the directory you pass, or --root)."
        ),
    )
    c.add_argument("paths", nargs="*", metavar="PATH", help="Markdown files or directories (default: .)")
    c.add_argument("--format", choices=["text", "json", "markdown"], default="text", help="report format")
    c.add_argument(
        "--fail-on",
        choices=["high", "medium", "low"],
        default="high",
        help="lowest severity that makes the run exit 1 (default: high)",
    )
    c.add_argument(
        "--ignore",
        action="append",
        default=[],
        metavar="GLOB",
        help="skip files matching GLOB (matches the path as given, the root-relative path and the file name); repeatable",
    )
    c.add_argument("--output", metavar="FILE", help="write the report to FILE instead of stdout")
    c.add_argument(
        "--root", metavar="DIR", help="root for root-relative (/path) links and outside-root checks"
    )

    r = sub.add_parser("rules", help="list rule IDs, names, severities and descriptions")
    r.add_argument("--format", choices=["text", "json", "markdown"], default="text", help="output format")

    sub.add_parser("version", help="print the version")
    return parser


def emit(text: str, output: str | None, label: str) -> None:
    if output:
        try:
            with open(output, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text)
        except OSError as exc:
            raise UsageError(f"cannot write output file {output!r}: {exc.strerror or exc}") from exc
        print(f"{PROG}: wrote {label} to {output}", file=sys.stderr)
    else:
        sys.stdout.write(text)


def run_check(args: argparse.Namespace) -> int:
    raw_paths = list(args.paths) or ["."]
    files = collect_markdown_files(raw_paths)
    root = Path(args.root) if args.root else default_root(raw_paths, files)
    if args.root and not Path(args.root).is_dir():
        raise CheckError(f"--root {args.root}: no such directory")
    resolved_root = root.resolve()
    cwd = Path.cwd().resolve()
    if resolved_root == cwd:
        display_root = "."
    elif resolved_root.is_relative_to(cwd):
        display_root = resolved_root.relative_to(cwd).as_posix()
    else:
        display_root = resolved_root.as_posix()
    checker = Checker(root, fail_on=args.fail_on, ignore=list(args.ignore), display_root=display_root)
    result = checker.check(files)

    if args.format == "text":
        text = render.render_text(result)
    elif args.format == "markdown":
        text = render.render_markdown(result)
    else:
        text = render.render_json(result)

    emit(text, args.output, f"{len(result.findings)} finding(s) report")
    return 0 if result.passed else 1


def run_rules(args: argparse.Namespace) -> int:
    if args.format == "text":
        text = render.render_rules_text()
    elif args.format == "markdown":
        text = render.render_rules_markdown()
    else:
        text = render.render_rules_json()
    sys.stdout.write(text)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    try:
        args = parser.parse_args(argv)
    except UsageError as exc:
        print(f"{PROG}: error: {exc}", file=sys.stderr)
        print(f"Try '{PROG} --help'.", file=sys.stderr)
        return 2
    except SystemExit as exc:  # --help / --version
        code = exc.code
        return code if isinstance(code, int) else 0

    try:
        if args.command == "version":
            print(f"{PROG} {__version__}")
            return 0
        if args.command == "check":
            return run_check(args)
        if args.command == "rules":
            return run_rules(args)
        raise UsageError(f"unknown command {args.command!r}")
    except (UsageError, CheckError) as exc:
        print(f"{PROG}: error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
