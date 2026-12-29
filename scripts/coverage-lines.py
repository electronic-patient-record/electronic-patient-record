#!/usr/bin/env python3
"""Validate LLVM's per-file LCOV totals before reporting coverage and gaps."""

import argparse
from functools import cache
import os
from pathlib import Path
import re
import subprocess
import sys

from rust_source import TEST_ITEM

CRATES = (Path("."), Path("electronic-patient-record-domain"))


@cache
def rust_library():
    """Use the active compiler's source tree, never a suffix from an LCOV path."""
    compiler = os.environ.get("RUSTC") or "rustc"
    sysroot = Path(subprocess.check_output([compiler, "--print", "sysroot"], text=True).strip())
    if not sysroot.is_absolute():
        raise ValueError("invalid Rust sysroot")
    return (sysroot / "lib/rustlib/src/rust/library").resolve()


def is_production(source, root):
    """Classify known Rust targets without dropping unfamiliar sources."""
    if not source.is_relative_to(root):
        if source.suffix == ".rs" and source.is_relative_to(rust_library()):
            return False
        raise ValueError(f"source outside workspace: {source}")
    path = source.relative_to(root)
    for crate in CRATES:
        if path.is_relative_to(crate / "src"):
            return True
        if any(path.is_relative_to(crate / d) for d in ("tests", "benches", "examples", "fuzz")):
            return False
    raise ValueError(f"unknown source location: {path}")


def production_totals(source, mapped):
    """Count distinct mapped lines after removing only known test items."""
    text = source.read_text(encoding="utf-8")
    source_lines = text.splitlines()
    if mapped and max(mapped) > len(source_lines):
        raise ValueError(f"invalid DA line beyond {source}")
    tests = set()
    for item in TEST_ITEM.finditer(text):
        first = text.count("\n", 0, item.start()) + 1
        tests.update(range(first, first + item[0].count("\n") + 1))
    for line, body in enumerate(source_lines, 1):
        if line not in tests and re.match(r"\s*#\[(?:cfg\(test\)|(?:\w+::)?test)\]", body):
            raise ValueError(f"unrecognised test item at {source}:{line}")
    lines = mapped.keys() - tests
    return sum(mapped[n] for n in lines), len(lines)


def read_totals(lines, production=None):
    files = {}
    source = None
    counts = {}
    mapped = {}
    root = Path.cwd()
    for number, line in enumerate(lines, 1):
        line = line.rstrip("\r\n")
        field, _, value = line.partition(":")
        if field == "SF":
            if source is not None or not value:
                raise ValueError(f"invalid source record at line {number}")
            source = Path(value).resolve()
            if source in files:
                raise ValueError(f"repeated source at line {number}")
        elif field == "DA" and production is not None:
            match = re.fullmatch(r"([0-9]+),([0-9]+)(?:,[^,]+)?", value)
            if source is None or not match or not int(match[1]):
                raise ValueError(f"invalid DA at line {number}")
            n = int(match[1])
            if n in mapped:
                raise ValueError(f"repeated DA at line {number}")
            mapped[n] = int(match[2]) > 0
        elif field in ("LH", "LF"):
            if source is None or field in counts or not (value.isascii() and value.isdecimal()):
                raise ValueError(f"invalid {field} at line {number}")
            counts[field] = int(value)
        elif line == "end_of_record":
            if source is None or len(counts) != 2 or counts["LH"] > counts["LF"]:
                raise ValueError(f"invalid file totals at line {number}")
            files[source] = (counts["LH"], counts["LF"])
            if production is not None:
                include = is_production(source, root)
                if counts["LF"] and not mapped:
                    raise ValueError(f"missing DA for {source}")
                if include and mapped:
                    production[source] = production_totals(source, mapped)
            source = None
            counts.clear()
            mapped.clear()
    if source is not None:
        raise ValueError("incomplete final source record")
    if production is not None:
        for crate in CRATES:
            directory = root / crate / "src"
            if directory.is_dir() and not any(
                found and path.is_relative_to(directory) for path, (_, found) in production.items()
            ):
                raise ValueError(f"no production lines for {directory}")
    return files


def report(files, label="LCOV lines (LH/LF)", gap="Uncovered lines"):
    hit = sum(h for h, _ in files.values())
    found = sum(f for _, f in files.values())
    if not found:
        raise ValueError("no lines found")
    print(f"{label} {hit}/{found} ({100 * hit / found:.2f}%)")
    gaps = [(f - h, path) for path, (h, f) in files.items() if f > h]
    root = Path.cwd()
    for missing, path in sorted(gaps, key=lambda item: (-item[0], item[1]))[:5]:
        name = path.relative_to(root) if path.is_relative_to(root) else path.name
        print(f"{gap}: {missing} {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--production", action="store_true", help="also count mapped Rust production lines")
    production = {} if parser.parse_args().production else None
    try:
        files = read_totals(sys.stdin, production)
        report(files)
        if production is not None:
            root = Path.cwd()
            for path in sorted(files):
                if not path.is_relative_to(root):
                    print(f"Rust library (inclusive only): {path.relative_to(rust_library())}")
            report(production, "Production source lines (DA)", "Uncovered production lines")
            for crate in CRATES:
                for path in sorted((crate / "src").rglob("*.rs")):
                    if path.resolve() not in production:
                        print(f"No mapped lines: {path}")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Invalid LCOV line totals: {error}")
