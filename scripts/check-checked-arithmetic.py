#!/usr/bin/env python3
"""The review greps of spec/rust-checked-arithmetic (RCA-ENF-5, RCA-ENF-7), as a gate.

Skip test directories, benches, examples and individual test-only items (RCA-EXC-5). Fails on:

- `saturating_*`, `wrapping_*`, `overflowing_*` (RCA-INT-4, RCA-INT-5);
- a checked result unwrapped: `checked_*(..).unwrap()`, `.expect`, `.unwrap_unchecked`, `.unwrap_or_default` (RCA-NONE-1);
- a parse or lookup whose error is discarded and replaced (RCA-ENF-7), unless the statement carries `RCA-IN-3: absent only`.

Detected arithmetic fallbacks need a comment citing a declared figure (RCA-NONE-3).
`--list-fallbacks` prints the locations for manual review without enforcing the checks.
Run from anywhere; exit 0 when clean.
"""

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# `.claude` holds agent worktrees (other checkouts of this repository) and settings: never this tree's code.
SKIP_DIRS = {"target", "node_modules", ".git", ".claude", "tests", "benches", "examples", "fuzz", "locales"}

RULES = [
    ("RCA-INT-4/5", re.compile(r"\b(saturating|wrapping|overflowing)_\w+")),
    (
        "RCA-NONE-1",
        re.compile(r"checked_\w+\([^;{}]*?\)\s*\.(unwrap|expect|unwrap_unchecked|unwrap_or_default)\b", re.S),
    ),
    (
        "RCA-ENF-7",
        re.compile(r"\.parse(::<[^>]+>)?\(\)[^;{}]*?\.(ok\(\)|unwrap_or|unwrap_or_default|unwrap_or_else)\b", re.S),
    ),
    (
        "RCA-ENF-7",
        re.compile(
            r"(env::var|var_os|get|get_param|query)\([^;{}]*?\.ok\(\)[^;{}]*?\.(unwrap_or|unwrap_or_default|unwrap_or_else)\b",
            re.S,
        ),
    ),
]
FALLBACKS = re.compile(r"checked_\w+\([^;{}]*?\)\s*\.(unwrap_or|unwrap_or_else|map_or|map_or_else)\b", re.S)
MARKER = "RCA-IN-3: absent only"

# The top-level test items in this tree are rustfmt modules, helper functions and
# array constants. Require a matching unindented terminator. Leave unfamiliar
# shapes in the review rather than losing the production code that follows.
TEST_ITEM = re.compile(
    r"^#\[cfg\(test\)\]\n(?:pub(?:\(\w+\))? )?"
    r"(?:(?:mod|(?:async )?fn) [^\n{};]*\{\n.*?^\}|const [^\n]+ = \[\n.*?^\];)$",
    re.MULTILINE | re.DOTALL,
)


def production_sources():
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        for name in files:
            if name.endswith(".rs"):
                yield os.path.join(base, name)


def production_text(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    return TEST_ITEM.sub(lambda item: "\n" * item[0].count("\n"), text)


def lines_of(text, match):
    first = text.count("\n", 0, match.start()) + 1
    return first, text[match.start() : match.end()]


def declared_figures():
    path = os.path.join(ROOT, "spec", "arithmetic-figures", "index.md")
    with open(path, encoding="utf-8") as figures:
        return set(re.findall(r"^\|[ \t]*(ARITH-\d+)[ \t]*\|", figures.read(), re.MULTILINE))


def fallback_citation(text, match):
    """Find a leading citation without crossing a statement or block boundary."""
    for line in reversed(text[:match.start()].splitlines()):
        line = line.strip()
        if line.startswith("//"):
            citation = re.match(r"//\s*(ARITH-\d+)\b", line)
            if citation:
                return citation[1]
        elif not line or any(mark in line for mark in ";{}"):
            break
    return None


def main(argv):
    listing = "--list-fallbacks" in argv
    figures = set() if listing else declared_figures()
    failures = []
    for path in sorted(production_sources()):
        text = production_text(path)
        rel = os.path.relpath(path, ROOT)
        for m in FALLBACKS.finditer(text):
            line, _ = lines_of(text, m)
            if listing:
                print(f"{rel}:{line}")
            elif fallback_citation(text, m) not in figures:
                failures.append(f"{rel}:{line}: RCA-NONE-3: cite a declared ARITH- number at the fallback")
        if listing:
            continue
        for rule, pattern in RULES:
            for m in pattern.finditer(text):
                line, snippet = lines_of(text, m)
                statement_start = text.rfind(";", 0, m.start()) + 1
                statement_end = text.find(";", m.end())
                statement = text[statement_start : statement_end if statement_end >= 0 else len(text)]
                if rule == "RCA-ENF-7" and MARKER in statement:
                    continue
                failures.append(f"{rel}:{line}: {rule}: {' '.join(snippet.split())[:110]}")
    for f in failures:
        print(f)
    if failures:
        print(f"{len(failures)} hit(s) against spec/rust-checked-arithmetic (see the rule IDs).", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
