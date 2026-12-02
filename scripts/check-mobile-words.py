#!/usr/bin/env python3
"""Census of the mobile apps' words against the web UI's (MP-9, spec/mobile-apps/index.md section 3 item 7).

The iOS and Android apps each hold a typed table of words. This checks, from the source text alone:

  * both apps have the same keys;
  * a key documented as a UI key (`UI `name``) has that name in the UI's `STRINGS` and the same English;
  * both apps list the same locales, in the same order, as the UI's `LOCALES`, and the same right-to-left set.

It checks the key sets and the English source, never the quality or the review state of any translation, and it
never calls a translation reviewed.

    python3 scripts/check-mobile-words.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI = ROOT / "electronic-patient-record-ui-with-svelte" / "src" / "lib"
SWIFT = ROOT / "electronic-patient-record-mobile-app-with-swift" / "Sources" / "EPRCore"
KOTLIN = ROOT / "electronic-patient-record-mobile-app-with-kotlin" / "core" / "src" / "main" / "kotlin" / "org" / "electronicpatientrecord" / "core"

STR = r'"((?:[^"\\]|\\.)*)"'


def unescape(s):
    return s.replace('\\"', '"').replace("\\\\", "\\")


def ui_english(text):
    """key -> English, from the first (English) table of strings.ts."""
    out = {}
    for m in re.finditer(r"^  (\w+):\s*" + STR, text, re.M):
        out.setdefault(m.group(1), unescape(m.group(2)))
    return out


def app_keys_and_docs(text, decl):
    """(keys in order, {key: UI key named in its doc comment})."""
    keys, ui = [], {}
    doc = ""
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("///") or s.startswith("/**"):
            doc = s
            continue
        m = re.match(decl, s)
        if m:
            keys.append(m.group(1))
            d = re.search(r"UI `(\w+)`", doc)
            if d:
                ui[m.group(1)] = d.group(1)
            doc = ""
    return keys, ui


def english_block(text, start, sep):
    """key -> English inside the `english` initialiser (`key: "..."` or `key = "..."`)."""
    i = text.index(start)
    block = text[i:]
    out = {}
    for m in re.finditer(r"(\w+)\s*" + sep + r"\s*" + STR, block):
        out.setdefault(m.group(1), unescape(m.group(2)))
    return out


def codes(text, start):
    """The locale codes in the list that `start` declares: from the `=` (or the `as const` tuple) to its closer."""
    i = text.index(start)
    j = text.index("=", i)
    k = min(x for x in (text.find(c, j) for c in "[(") if x != -1)
    closer = "]" if text[k] == "[" else ")"
    return re.findall(r'"([a-z]{2,3}-[a-z0-9]{2,3})"', text[k:text.index(closer, k)])


def main():
    bad = []
    ui_text = (UI / "strings.ts").read_text()
    ui = ui_english(ui_text)
    swift = (SWIFT / "Strings.swift").read_text()
    kotlin = (KOTLIN / "Strings.kt").read_text()
    s_keys, s_ui = app_keys_and_docs(swift, r"public var (\w+): String")
    k_keys, k_ui = app_keys_and_docs(kotlin, r"val (\w+): String")
    s_en = english_block(swift, "public static let english", ":")
    k_en = english_block(kotlin, "public val ENGLISH", "=")

    if set(s_keys) != set(k_keys):
        bad.append(f"key sets differ: only iOS {sorted(set(s_keys) - set(k_keys))}, only Android {sorted(set(k_keys) - set(s_keys))}")
    for name, keys, en in (("iOS", s_keys, s_en), ("Android", k_keys, k_en)):
        for k in keys:
            if k not in en:
                bad.append(f"{name}: key {k} has no English")
    for name, docs, en in (("iOS", s_ui, s_en), ("Android", k_ui, k_en)):
        for k, uik in docs.items():
            if uik != k:
                bad.append(f"{name}: {k} is documented as UI key {uik}; a shared key has the UI's name")
            if uik not in ui:
                bad.append(f"{name}: {k} names UI key {uik}, which is not in strings.ts")
            elif en.get(k) != ui[uik]:
                bad.append(f"{name}: {k} English differs from the UI's {uik}: {en.get(k)!r} vs {ui[uik]!r}")
    if s_ui != k_ui:
        bad.append("the apps disagree on which keys are UI keys")

    ui_locales = codes((UI / "locales.ts").read_text(), "export const LOCALES")
    ui_rtl = codes((UI / "locales.ts").read_text(), "export const RTL_LOCALES")
    sl = (SWIFT / "Locales.swift").read_text()
    kl = (KOTLIN / "Locales.kt").read_text()
    for name, text, a, r in (("iOS", sl, "public static let all", "public static let rightToLeft"),
                             ("Android", kl, "public val all", "public val rightToLeft")):
        if codes(text, a) != ui_locales:
            bad.append(f"{name}: locales differ from the UI's LOCALES")
        if set(codes(text, r)) != set(ui_rtl):
            bad.append(f"{name}: right-to-left locales differ from the UI's RTL_LOCALES")

    if bad:
        print("mobile words census FAILED:", file=sys.stderr)
        for b in bad:
            print("  " + b, file=sys.stderr)
        return 1
    print(f"mobile words census ok: {len(s_keys)} keys, {len(s_ui)} shared with the UI, {len(ui_locales)} locales")
    return 0


if __name__ == "__main__":
    sys.exit(main())
