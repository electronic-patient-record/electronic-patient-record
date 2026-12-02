#!/usr/bin/env python3
"""Tests for check-private-identifiers.py (LC-17): each rule fails on a seeded file in a scratch repository."""

import os
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
failures = []


def run(cwd, *args):
    return subprocess.run([sys.executable, "scripts/check-private-identifiers.py", *args], cwd=cwd, capture_output=True, text=True)


def repo(allowed="", local=None, patterns=None):
    d = tempfile.mkdtemp()
    for rel in ("scripts/check-private-identifiers.py", "governance/private-identifiers.txt"):
        os.makedirs(os.path.join(d, os.path.dirname(rel)), exist_ok=True)
        shutil.copy(os.path.join(ROOT, rel), os.path.join(d, rel))
    if patterns is not None:
        open(os.path.join(d, "governance/private-identifiers.txt"), "w").write(patterns)
    open(os.path.join(d, "governance/private-identifiers-allowed.txt"), "w").write(allowed)
    if local is not None:
        open(os.path.join(d, ".private-identifiers.local"), "w").write(local)
    subprocess.run(["git", "init", "-q"], cwd=d, check=True)
    return d


def seed(d, text, name="note.md"):
    open(os.path.join(d, name), "w").write(text + "\n")
    subprocess.run(["git", "add", "-A"], cwd=d, check=True)


def check(name, ok):
    if not ok:
        failures.append(name)
        print(f"FAIL {name}")


home = "/" + "Users" + "/" + "someone"  # built in pieces so that this file does not hold a home path itself
cases = [
    ("a home path", f"see {home}/notes", 1),
    ("a private address", "host 192.168." + "1.20", 1),
    ("an internal host", "db at mail" + ".cor" + "p", 1),
    ("a real email", "write to " + "someone@" + "company.io", 1),
    ("a reserved email", "write to someone@example.org", 0),
    ("a version, not an email", "pnpm@11.21.0 and tool@1.2.3", 0),
    ("an address in a URL", "postgres://u:p@127.0.0.1/db", 0),
    ("a number path", "/home/20250211824072", 0),
]
for name, text, want in cases:
    d = repo()
    seed(d, text)
    for mode in ([], ["--all"]):
        r = run(d, *mode)
        check(f"{name} {mode}: exit {r.returncode}, want {want}", r.returncode == want)
        check(f"{name} {mode}: the match is not printed", text.split()[-1] not in r.stdout + r.stderr or want == 0)
    shutil.rmtree(d)

d = repo(allowed="note.md | " + "someone@" + "company.io | a test | 2026-12-02\n")
seed(d, "write to " + "someone@" + "company.io")
check("an allowed match passes", run(d, "--all").returncode == 0)
shutil.rmtree(d)

d = repo(allowed="note.md | " + "someone@" + "company.io | | 2026-12-02\n")
seed(d, "x")
check("an allowed line with no reason is refused (exit 2)", run(d, "--all").returncode == 2)
shutil.rmtree(d)

d = repo(local="Zorbleton\n")
seed(d, "Mr Zorbleton lives here")
check("a local pattern fails", run(d, "--all").returncode == 1)
shutil.rmtree(d)

d = repo(patterns="foo\n")
seed(d, "foo")
check("a pattern with no reason is refused (exit 2)", run(d, "--all").returncode == 2)
shutil.rmtree(d)

d = repo()
seed(d, "clean")
subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", "commit", "-qm", "x"], cwd=d, check=True)
seed(d, "see " + home + "/x", "new.md")
check("the staged scan sees only the added lines", run(d).returncode == 1)
subprocess.run(["git", "reset", "-q"], cwd=d, check=True)
check("nothing staged is clean", run(d).returncode == 0)
shutil.rmtree(d)

print("FAILED: " + ", ".join(failures) if failures else "ok")
sys.exit(1 if failures else 0)
