#!/usr/bin/env python3
"""Check the shape of the agent skill's translations (WL-9, spec/locales.md).

`skills/<skill>/SKILL.md` (the user skill and the maintainer skill) is the English source. Each
`locales/<locale>.md` beside it must keep its structure: the same headings, table rows and list items, fenced code
blocks equal to English, every inline-code token, the same bold marks, a notice (a block quote) that it is machine-written,
and no prose line left in English. This checks the shape, never the quality of the words, and never calls a translation
reviewed.

    python3 scripts/check-skill-locales.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKILLS = ["electronic-patient-record-skill", "electronic-patient-record-maintainer-skill"]
LOCALES_TS = ROOT / "electronic-patient-record-ui-with-svelte" / "src" / "lib" / "locales.ts"
OWN = {"pt-pt", "zh-tw"}  # regions with their own file


def expected_files():
    """One file per language's -001 locale, plus the two regions with their own, less English."""
    src = LOCALES_TS.read_text()
    block = src[src.index("export const LOCALES"):src.index("] as const")]
    codes = re.findall(r'"([a-z]{2,3}-[a-z0-9]{2,3})"', block)
    files = {c for c in codes if c.endswith("-001") or c in OWN}
    return {f for f in files if not f.startswith("en-")}


def parts(text):
    """(fenced code blocks, the other lines)."""
    code, prose, cur = [], [], None
    for line in text.splitlines():
        if line.startswith("```"):
            if cur is None:
                cur = [line]
            else:
                cur.append(line)
                code.append("\n".join(cur))
                cur = None
        elif cur is not None:
            cur.append(line)
        else:
            prose.append(line)
    return code, prose


def kind(line):
    if re.match(r"#{1,6} ", line):
        return "h" + str(len(line.split()[0]))
    if line.startswith("|"):
        return "row"
    if re.match(r"\s*([-*]|\d+\.) ", line):
        return "item"
    if line.startswith(">"):
        return "quote"
    return None


def tokens(prose):
    return sorted(re.findall(r"`[^`]+`", "\n".join(prose)))


def english_like(line):
    """The letters left once code, punctuation and table bars are removed."""
    s = re.sub(r"`[^`]*`", "", line)
    return re.sub(r"[^A-Za-z]", "", s)


def check(name, problems):
    SKILL = ROOT / "skills" / name
    en_text = (SKILL / "SKILL.md").read_text()
    en_code, en_prose = parts(en_text.split("---", 2)[2])
    en_kinds = [k for k in map(kind, en_prose) if k]
    en_tokens = tokens(en_prose)
    en_prose_set = {l for l in en_prose if len(english_like(l)) >= 12}

    want = expected_files()
    have = {p.stem for p in (SKILL / "locales").glob("*.md")}
    for missing in sorted(want - have):
        problems.append(f"{missing}: no file")
    for extra in sorted(have - want):
        problems.append(f"{extra}: not a locale file")

    for code in sorted(want & have):
        text = (SKILL / "locales" / f"{code}.md").read_text()
        c, prose = parts(text)
        if c != en_code:
            problems.append(f"{code}: fenced code blocks differ from English")
        k = [x for x in map(kind, prose) if x]
        if [x for x in k if x != "quote"] != en_kinds:
            problems.append(f"{code}: headings, rows or items differ from English ({len(k)} vs {len(en_kinds)})")
        if "quote" not in k:
            problems.append(f"{code}: no notice (a block quote) saying it is machine-written")
        missing = sorted(set(en_tokens) - set(tokens(prose)))
        if missing:
            problems.append(f"{code}: inline code missing: {', '.join(missing[:6])}")
        if text.count("**") != en_text.split("---", 2)[2].count("**"):
            problems.append(f"{code}: bold marks differ from English")
        if code != "en-001":
            same = [l for l in prose if l in en_prose_set]
            if same:
                problems.append(f"{code}: {len(same)} prose line(s) still English, e.g. {same[0][:60]!r}")
    return len(want & have), len(want)


def main():
    problems, checked, wanted = [], 0, 0
    for name in SKILLS:
        before = len(problems)
        a, b = check(name, problems)
        checked, wanted = checked + a, wanted + b
        problems[before:] = [f"{name}: {p}" for p in problems[before:]]
    for p in problems:
        print("FAIL", p)
    print(f"{checked} of {wanted} locale files checked, {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
