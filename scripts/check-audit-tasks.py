#!/usr/bin/env python3
"""No audit finding without a task (RV-54): every finding in docs/audits/ is named in tasks.md.

A finding is named in one of two ways, by how the audit names it:

- **By an id** (`AD-5`): every `AD-` id the audit mentions, and any other id that starts a heading, a bold line or a
  table row, is in tasks.md, written out. A range ("AD-46 to AD-64") names its two ends only.
- **By a number** (a heading "### 3. ...", with the table rows that carry the numbering on): a section of tasks.md
  that links the audit says which of them it takes up, as "finding 3" or "findings 1 to 15".

An audit in which neither is found fails, so a new shape of report is noticed. The check reads names: it does not say
that a task is a good one, or that it is done.

    python3 scripts/check-audit-tasks.py [root]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AUDITS = "docs/audits"
TASKS = "tasks.md"

AD_ID = re.compile(r"\bAD-\d+\b")
DEFINED_ID = re.compile(r"^(?:#{2,4} (?:\d+\. )?|\*\*|\| )([A-Z]{2,3}-\d+)\b", re.M)
NUMBERED_HEADING = re.compile(r"^#{2,4} (\d+)\. (?![A-Z]{2,3}-\d)", re.M)
NUMBERED_ROW = re.compile(r"^\| (\d+) \|", re.M)
SPOKEN = re.compile(r"\bfindings?\s+(\d+)(?:\s+to\s+(\d+))?", re.I)


def order(finding):
    prefix, _, number = finding.rpartition("-")
    return prefix, int(number)


def problems(root):
    tasks = (root / TASKS).read_text(encoding="utf-8")
    sections = re.split(r"^(?=## )", tasks, flags=re.M)
    audits = sorted((root / AUDITS).rglob("*.md"))
    if not audits:
        return [f"{AUDITS}: no audit was found; the check is broken"]
    found = []
    for path in audits:
        name = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        ids = set(AD_ID.findall(text)) | set(DEFINED_ID.findall(text))
        numbers = {int(n) for n in NUMBERED_HEADING.findall(text)}
        if numbers:
            numbers |= {int(n) for n in NUMBERED_ROW.findall(text)}
        if not ids and not numbers:
            found.append(f"{name}: no finding id and no numbered finding was recognised")
            continue
        missing = sorted((i for i in ids if not re.search(rf"\b{i}\b", tasks)), key=order)
        if missing:
            found.append(f"{name}: not named in {TASKS}: {', '.join(missing)}")
        taken = set()
        for section in sections:
            if f"({name})" in section:
                for first, last in SPOKEN.findall(section):
                    taken.update(range(int(first), int(last or first) + 1))
        left = sorted(numbers - taken)
        if left:
            found.append(f"{name}: no section of {TASKS} that links it takes up finding "
                         f"{', '.join(map(str, left))}")
    return found


def main():
    found = problems(Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT)
    for problem in found:
        print(f"check-audit-tasks: {problem}", file=sys.stderr)
    if not found:
        print("check-audit-tasks: ok")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
