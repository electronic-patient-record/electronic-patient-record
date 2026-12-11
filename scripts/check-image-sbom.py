#!/usr/bin/env python3
"""Check a CycloneDX SBOM of a container image (NA-16).

    scripts/check-image-sbom.py image.cdx.json

Fails (exit 1) unless the file is CycloneDX, names the operating system of the image, and lists at least one of its
system packages (a purl of type deb, rpm or apk). It prints what it found. It cannot tell whether a package is missing:
the scanner reads the image's package database, and a file copied in by hand is in no database.
"""
import json
import sys

SYSTEM = ("pkg:deb/", "pkg:rpm/", "pkg:apk/")


def problems(sbom: dict) -> tuple[list[str], str]:
    """What is wrong with the SBOM, and a line saying what is in it."""
    found = []
    if sbom.get("bomFormat") != "CycloneDX":
        found.append("not a CycloneDX document")
    components = sbom.get("components") or []
    systems = [c for c in components if c.get("type") == "operating-system"]
    packages = [c for c in components if str(c.get("purl", "")).startswith(SYSTEM)]
    if not systems:
        found.append("no operating-system component: the image's base was not recognised")
    if not packages:
        found.append("no system package (deb, rpm or apk)")
    named = ", ".join(f"{c.get('name')} {c.get('version', '')}".strip() for c in systems) or "none"
    return found, f"{len(components)} components: operating system {named}, {len(packages)} system packages"


def main(argv: list[str]) -> int:
    """Check the file named, and say what it holds."""
    if len(argv) != 1:
        print("usage: check-image-sbom.py image.cdx.json", file=sys.stderr)
        return 2
    try:
        sbom = json.load(open(argv[0], encoding="utf-8"))
    except (OSError, ValueError) as e:
        print(f"{argv[0]}: cannot read: {e}")
        return 1
    found, summary = problems(sbom)
    print(f"{argv[0]}: {summary}")
    for p in found:
        print(f"{argv[0]}: {p}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
