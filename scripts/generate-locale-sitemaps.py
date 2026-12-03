#!/usr/bin/env python3
"""Builds, or with --check verifies, the locale sitemaps (the locales rule; spec/locale/index.md).

    generate-locale-sitemaps.py           writes locales/sitemap.xml (an index of the locales) and locales/<locale>/sitemap.xml
    generate-locale-sitemaps.py --check   fails when a file is stale, and on any of the shape errors below

Each locale's sitemap lists the files under its directory, with an `xhtml:link rel="alternate" hreflang` for the same file
in every other locale (a file's peer is the file with the same name; a directory's peer is the `.locale-peer-id` file) and an
`x-default` of en-001. Checks: all 52 locales are present, each directory and subdirectory has a `.locale-peer-id` that is
32 lowercase hex digits and is the same in every locale, the two directory segments are those of scripts/locale-segments.tsv
and are not the English words in a non-English locale, no `README.md` under locales/ is a regular file, and each sitemap is
under 50,000 URLs and 50 MB. Exit 0 clean, 1 on a stale file or a shape error.
"""

import os
import re
import sys
import unicodedata
from urllib.parse import quote

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOCALES = os.path.join(ROOT, "locales")
BASE = "https://github.com/electronic-patient-record/electronic-patient-record/blob/main/locales"
DEFAULT = "en-001"
PEER = re.compile(r"^[0-9a-f]{32}\n$")


def segments():
    out = {}
    with open(os.path.join(ROOT, "scripts", "locale-segments.tsv"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            loc, a, b = line.rstrip("\n").split("\t")
            out[loc] = (unicodedata.normalize("NFC", a), unicodedata.normalize("NFC", b))
    return out


def hreflang(loc):
    lang, region = loc.split("-")
    return lang if region == "001" else f"{lang}-{region.upper()}"


def nfc_listdir(path):
    return sorted(unicodedata.normalize("NFC", n) for n in os.listdir(path))


def real(path, name):
    """The path on disk for an NFC name (macOS may store another form)."""
    for n in os.listdir(path):
        if unicodedata.normalize("NFC", n) == name:
            return os.path.join(path, n)
    return os.path.join(path, name)


def files(loc):
    """The sitemap's files for a locale, as paths relative to the locale directory (NFC), and the file name of each."""
    top = os.path.join(LOCALES, loc)
    out = []
    for dirpath, dirs, names in os.walk(top):
        dirs.sort()
        for n in sorted(names):
            if n.startswith(".") or n == "sitemap.xml":
                continue
            rel = os.path.relpath(os.path.join(dirpath, n), top)
            out.append(unicodedata.normalize("NFC", rel))
    return out


def url(loc, rel):
    return f"{BASE}/{loc}/" + "/".join(quote(p) for p in rel.split("/"))


def build(loc, locales, by_name):
    lines = ['<?xml version="1.0" encoding="UTF-8"?>',
             '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">']
    for rel in files(loc):
        name = rel.rsplit("/", 1)[-1]
        lines.append(f"\t<url><loc>{url(loc, rel)}</loc>")
        for other in locales:
            peer = by_name.get((other, name))
            if peer:
                lines.append(f'\t\t<xhtml:link rel="alternate" hreflang="{hreflang(other)}" href="{url(other, peer)}"/>')
        if (DEFAULT, name) in by_name:
            lines.append(f'\t\t<xhtml:link rel="alternate" hreflang="x-default" href="{url(DEFAULT, by_name[(DEFAULT, name)])}"/>')
        lines.append("\t</url>")
    lines.append("</urlset>")
    return "\n".join(lines) + "\n"


def build_index(locales):
    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    for loc in locales:
        lines.append(f"\t<sitemap><loc>{BASE}/{loc}/sitemap.xml</loc></sitemap>")
    lines.append("</sitemapindex>")
    return "\n".join(lines) + "\n"


def shape_errors(locales, seg):
    errors = []
    if sorted(locales) != sorted(seg):
        errors.append(f"locales on disk and in locale-segments.tsv differ: {sorted(set(locales) ^ set(seg))}")
    peers = {}
    for loc in locales:
        if loc not in seg:
            continue
        a, b = seg[loc]
        top = os.path.join(LOCALES, loc)
        if loc[:2] != "en" and a == "communications" and b == "github-discussions":
            errors.append(f"{loc}: the directory segments are English")
        want = [(top, ""), (real(top, a), "a"), (real(real(top, a), b), "b")]
        for path, depth in want:
            f = os.path.join(path, ".locale-peer-id")
            if not os.path.isfile(f):
                errors.append(f"{loc}/{os.path.relpath(path, top)}: no .locale-peer-id")
                continue
            text = open(f).read()
            if not PEER.match(text):
                errors.append(f"{loc}/{os.path.relpath(path, top)}: .locale-peer-id is not 32 lowercase hex digits and a newline")
            peers.setdefault(depth, {}).setdefault(text, []).append(loc)
        if not os.path.isfile(os.path.join(top, "sitemap.xml")):
            errors.append(f"{loc}: no sitemap.xml")
    for depth, seen in peers.items():
        if len(seen) > 1:
            errors.append(f"the .locale-peer-id at depth '{depth or 'top'}' is not the same in every locale")
    for dirpath, _, names in os.walk(LOCALES):
        for n in names:
            p = os.path.join(dirpath, n)
            if n == "README.md" and not os.path.islink(p):
                errors.append(f"{os.path.relpath(p, ROOT)} is not a symlink to index.md")
    return errors


def main(argv):
    check = "--check" in argv
    seg = segments()
    locales = sorted(d for d in os.listdir(LOCALES) if os.path.isdir(os.path.join(LOCALES, d)))
    errors = shape_errors(locales, seg)
    by_name = {}
    for loc in locales:
        for rel in files(loc):
            by_name[(loc, rel.rsplit("/", 1)[-1])] = rel
    outputs = {os.path.join(LOCALES, "sitemap.xml"): build_index(locales)}
    for loc in locales:
        outputs[os.path.join(LOCALES, loc, "sitemap.xml")] = build(loc, locales, by_name)
    for path, text in outputs.items():
        urls = text.count("<url>")
        if urls > 50000 or len(text.encode()) > 50 * 1024 * 1024:
            errors.append(f"{os.path.relpath(path, ROOT)} is over 50,000 URLs or 50 MB")
        if check:
            have = open(path, encoding="utf-8").read() if os.path.exists(path) else None
            if have != text:
                errors.append(f"{os.path.relpath(path, ROOT)} is stale (python3 scripts/generate-locale-sitemaps.py)")
        else:
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
    for e in errors:
        print(e, file=sys.stderr)
    if check and not errors:
        print(f"locale sitemaps ok: {len(locales)} locales, {sum(t.count('<url>') for t in outputs.values())} URLs")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
