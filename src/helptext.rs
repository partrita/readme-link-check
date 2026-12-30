//! Verbatim argparse help texts and usage lines (from v0.1.0).

pub const TOP_HELP: &str = "usage: readme-link-check [-h] [--version] COMMAND ...\n\nOffline CI checker for README and Markdown docs: broken relative links,\nmissing anchors (#heading-slug), missing images, empty links and malformed\nexternal URLs. No network calls. Exit codes: 0 ok, 1 findings at/above --fail-\non, 2 error.\n\npositional arguments:\n  COMMAND\n    check     check Markdown files (or directories of them) for broken links\n              and anchors\n    rules     list rule IDs, names, severities and descriptions\n    version   print the version\n\noptions:\n  -h, --help  show this help message and exit\n  --version   show program's version number and exit\n\nRun 'readme-link-check rules' to list the rule catalogue.\n";

pub const CHECK_HELP: &str = "usage: readme-link-check check [-h] [--format {text,json,markdown}]\n                               [--fail-on {high,medium,low}] [--ignore GLOB]\n                               [--output FILE] [--root DIR]\n                               [PATH ...]\n\nCheck Markdown files. Fenced code blocks (``` / ~~~), HTML comments and inline\ncode spans are skipped, so example links inside code never produce findings.\nRoot-relative links (/docs/x.md) resolve against the checked root (the\ndirectory you pass, or --root).\n\npositional arguments:\n  PATH                  Markdown files or directories (default: .)\n\noptions:\n  -h, --help            show this help message and exit\n  --format {text,json,markdown}\n                        report format\n  --fail-on {high,medium,low}\n                        lowest severity that makes the run exit 1 (default:\n                        high)\n  --ignore GLOB         skip files matching GLOB (matches the path as given,\n                        the root-relative path and the file name); repeatable\n  --output FILE         write the report to FILE instead of stdout\n  --root DIR            root for root-relative (/path) links and outside-root\n                        checks\n";

pub const RULES_HELP: &str = "usage: readme-link-check rules [-h] [--format {text,json,markdown}]\n\noptions:\n  -h, --help            show this help message and exit\n  --format {text,json,markdown}\n                        output format\n";

pub const VERSION_HELP: &str = "usage: readme-link-check version [-h]\n\noptions:\n  -h, --help  show this help message and exit\n";

#[allow(dead_code)]
pub const TOP_USAGE: &str = "usage: readme-link-check [-h] [--version] COMMAND ...\n";

#[allow(dead_code)]
pub const CHECK_USAGE: &str = "usage: readme-link-check check [-h] [--format {text,json,markdown}]\n                               [--fail-on {high,medium,low}] [--ignore GLOB]\n                               [--output FILE] [--root DIR]\n                               [PATH ...]\n";

#[allow(dead_code)]
pub const RULES_USAGE: &str =
    "usage: readme-link-check rules [-h] [--format {text,json,markdown}]\n";

#[allow(dead_code)]
pub const VERSION_USAGE: &str = "usage: readme-link-check version [-h]\n";
