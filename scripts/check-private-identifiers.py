#!/usr/bin/env python3
"""A scan for private identifiers (LC-17; spec/local-ci.md).

    check-private-identifiers.py            the lines added in the staged diff (the pre-commit hook)
    check-private-identifiers.py --all      every tracked file (the gate docs-private-identifiers, and CI)

Patterns come from governance/private-identifiers.txt and, if it exists, the untracked `.private-identifiers.local`.
A match listed in governance/private-identifiers-allowed.txt (path glob | matched text | reason | date) is let through.
The output names the file, the line and the pattern's reason and never prints the matched text, because the text is what
must not be copied into a log. Exit 0 clean, 1 a finding, 2 a file that cannot be read or is malformed.
"""

import fnmatch
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PATTERNS = os.path.join(ROOT, "governance", "private-identifiers.txt")
ALLOWED = os.path.join(ROOT, "governance", "private-identifiers-allowed.txt")
LOCAL = os.path.join(ROOT, ".private-identifiers.local")
# The files that define the rules name the things they look for, so they are not scanned.
SELF = {
    "governance/private-identifiers.txt",
    "governance/private-identifiers-allowed.txt",
    "scripts/check-private-identifiers.py",
}
# Lock files hold package names and versions, not people; the secret scan reads them.
SKIP = ("pnpm-lock.yaml", "Cargo.lock", "package-lock.json")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def load_patterns(path, needs_reason):
    out, reason = [], None
    with open(path, encoding="utf-8") as f:
        for n, raw in enumerate(f, 1):
            line = raw.rstrip("\n")
            if not line.strip():
                reason = None
            elif line.startswith("#"):
                reason = line[1:].strip()
            else:
                if needs_reason and not reason:
                    raise ValueError(f"{os.path.relpath(path, ROOT)}:{n}: a pattern needs a comment line above it saying why")
                try:
                    out.append((re.compile(line, re.IGNORECASE), reason or "listed in .private-identifiers.local"))
                except re.error as e:
                    raise ValueError(f"{os.path.relpath(path, ROOT)}:{n}: not a regular expression: {e}")
                if not needs_reason:
                    reason = None
                # a comment line above applies to the one pattern after it
                if needs_reason:
                    reason = None
    return out


def load_allowed(path):
    out = []
    with open(path, encoding="utf-8") as f:
        for n, raw in enumerate(f, 1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            parts = [p.strip() for p in line.split("|")]
            if len(parts) != 4 or not all(parts) or not DATE.match(parts[3]):
                raise ValueError(f"{os.path.relpath(path, ROOT)}:{n}: need `path glob | matched text | reason | YYYY-MM-DD`, all four filled")
            out.append(tuple(parts))
    return out


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def staged_lines():
    path = None
    for line in git("diff", "--cached", "-U0", "--no-color", "--diff-filter=ACMR").splitlines():
        if line.startswith("+++ b/"):
            path = line[6:]
        elif line.startswith("+++ "):
            path = None
        elif line.startswith("@@"):
            m = re.search(r"\+(\d+)", line)
            number = int(m.group(1)) if m else 0
        elif line.startswith("+") and path:
            yield path, number, line[1:]
            number += 1


def all_lines():
    for path in git("ls-files", "-z").split("\0"):
        if not path:
            continue
        try:
            with open(os.path.join(ROOT, path), encoding="utf-8") as f:
                for n, line in enumerate(f, 1):
                    yield path, n, line.rstrip("\n")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue  # binary, deleted or a link: nothing to read


def main(argv):
    try:
        patterns = load_patterns(PATTERNS, True)
        if os.path.exists(LOCAL):
            patterns += load_patterns(LOCAL, False)
        allowed = load_allowed(ALLOWED)
    except (OSError, ValueError) as e:
        print(f"check-private-identifiers: {e}", file=sys.stderr)
        return 2
    lines = all_lines() if "--all" in argv else staged_lines()
    found = 0
    for path, number, text in lines:
        if path in SELF or path.endswith(SKIP):
            continue
        for regex, reason in patterns:
            for m in regex.finditer(text):
                if any(fnmatch.fnmatch(path, g) and m.group(0) == t for g, t, _, _ in allowed):
                    continue
                print(f"{path}:{number}: private identifier ({reason})")
                found += 1
    if found:
        print(f"check-private-identifiers: {found} finding(s). Remove the text, or list it with a reason in "
              "governance/private-identifiers-allowed.txt. The matched text is not printed.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
