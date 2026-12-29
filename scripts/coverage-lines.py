#!/usr/bin/env python3
"""Validate LLVM's per-file LCOV totals before reporting coverage and gaps."""

from pathlib import Path
import sys


def read_totals(lines):
    files = {}
    source = None
    counts = {}
    for number, line in enumerate(lines, 1):
        line = line.rstrip("\r\n")
        field, _, value = line.partition(":")
        if field == "SF":
            if source is not None or not value:
                raise ValueError(f"invalid source record at line {number}")
            source = Path(value).resolve()
            if source in files:
                raise ValueError(f"repeated source at line {number}")
        elif field in ("LH", "LF"):
            if source is None or field in counts or not (value.isascii() and value.isdecimal()):
                raise ValueError(f"invalid {field} at line {number}")
            counts[field] = int(value)
        elif line == "end_of_record":
            if source is None or len(counts) != 2 or counts["LH"] > counts["LF"]:
                raise ValueError(f"invalid file totals at line {number}")
            files[source] = (counts["LH"], counts["LF"])
            source = None
            counts.clear()
    if source is not None:
        raise ValueError("incomplete final source record")
    return files


def report(files):
    hit = sum(h for h, _ in files.values())
    found = sum(f for _, f in files.values())
    if not found:
        raise ValueError("no lines found")
    print(f"LCOV lines (LH/LF) {hit}/{found} ({100 * hit / found:.2f}%)")
    gaps = [(f - h, path) for path, (h, f) in files.items() if f > h]
    root = Path.cwd()
    for missing, path in sorted(gaps, key=lambda item: (-item[0], item[1]))[:5]:
        name = path.relative_to(root) if path.is_relative_to(root) else path.name
        print(f"Uncovered lines: {missing} {name}")


if __name__ == "__main__":
    try:
        report(read_totals(sys.stdin))
    except ValueError as error:
        sys.exit(f"Invalid LCOV line totals: {error}")
