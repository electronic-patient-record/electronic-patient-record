#!/usr/bin/env python3
"""Claims in documents that can be read off the code (RV-69): a page that says otherwise fails.

- The pages that list the paths needing no token name every one in `auth::is_public_path`.
- A page that counts the alert rules counts what `operations/monitoring/alerts.yml` holds.

It checks these facts and no others: it is not a review of the pages.

    python3 scripts/check-doc-claims.py [root]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AUTH = "electronic-patient-record-service-with-rust/src/auth.rs"
ALERTS = "operations/monitoring/alerts.yml"
# (page, text that marks the one line listing the public paths)
PUBLIC_PATH_PAGES = (
    ("SECURITY.md", "unauthenticated"),
    ("docs/security/index.md", "unauthenticated"),
    ("spec/adoption/cyber-resilience-act.md", "| I(2)(j) |"),
)
ALERT_COUNT_PAGES = ("docs/reliability/index.md",)


def public_paths(root):
    text = (root / AUTH).read_text(encoding="utf-8")
    body = re.search(r"fn is_public_path\([^)]*\) -> bool \{\s*matches!\(\s*path,(.*?)\)\s*\}", text, re.S)
    return re.findall(r'"([^"]+)"', body.group(1)) if body else []


def problems(root):
    found = []
    paths = public_paths(root)
    if not paths:
        return [f"{AUTH}: the public paths were not found; the check is broken"]
    for page, mark in PUBLIC_PATH_PAGES:
        lines = [line for line in (root / page).read_text(encoding="utf-8").splitlines() if mark in line]
        if len(lines) != 1:
            found.append(f"{page}: {len(lines)} lines contain '{mark}'; the check expects the one that lists the paths")
            continue
        for path in paths:
            # The health probes may be named together.
            named = "health" in lines[0].lower() if path.startswith("/_health/") else f"`{path}`" in lines[0]
            if not named:
                found.append(f"{page}: needs no token and is not listed: {path}")
    rules = len(re.findall(r"^\s*- alert:", (root / ALERTS).read_text(encoding="utf-8"), re.M))
    for page in ALERT_COUNT_PAGES:
        counts = re.findall(r"\b(\d+) rules\b", (root / page).read_text(encoding="utf-8"))
        if not counts:
            found.append(f"{page}: no count of rules found; the check expects 'N rules'")
        found.extend(f"{page}: says {n} rules, {ALERTS} has {rules}" for n in counts if int(n) != rules)
    return found


def main():
    found = problems(Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT)
    for problem in found:
        print(f"check-doc-claims: {problem}", file=sys.stderr)
    if not found:
        print("check-doc-claims: ok")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
