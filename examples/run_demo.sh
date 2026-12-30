#!/usr/bin/env bash
# Regenerate the committed example reports from examples/broken_docs and examples/clean_docs.
# Used by CI to dogfood the CLI: after running, `git diff --exit-code -- examples/` must be clean.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -n "${README_LINK_CHECK_BIN:-}" ]; then
  BIN="$README_LINK_CHECK_BIN"
elif command -v readme-link-check >/dev/null 2>&1; then
  BIN="readme-link-check"
elif [ -x target/release/readme-link-check ]; then
  BIN="target/release/readme-link-check"
else
  BIN="cargo run --quiet --release --"
fi

# shellcheck disable=SC2086
run() {
  $BIN "$@"
}

expect_exit() {
  # expect_exit <expected code> <command...>
  local expected="$1"
  shift
  local status=0
  run "$@" >/dev/null || status=$?
  if [ "$status" -ne "$expected" ]; then
    echo "::error::expected exit $expected from '$*' but got $status" >&2
    exit 1
  fi
}

# broken_docs: 20 findings (5 high, 11 medium, 4 low) -> exit 1 under the default --fail-on high
expect_exit 1 check examples/broken_docs --format text
run check examples/broken_docs --format text --output examples/report.txt || [ $? -eq 1 ]
run check examples/broken_docs --format markdown --output examples/report.md || [ $? -eq 1 ]
run check examples/broken_docs --format json --output examples/report.json || [ $? -eq 1 ]

# clean_docs: zero findings -> exit 0
run check examples/clean_docs --format text --output examples/clean_report.txt

echo "examples regenerated: report.txt report.md report.json clean_report.txt"
