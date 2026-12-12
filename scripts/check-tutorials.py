#!/usr/bin/env python3
"""Check the tutorials that are run with curl against a local stack (NA-20).

    python3 scripts/check-tutorials.py           # no stack: what can be checked from the files
    python3 scripts/check-tutorials.py --run     # start the stack with scripts/try-it.sh and run every command

Without --run, for each docs/tutorials/NN-*/index.md from 03 on: every `sh` block is valid shell (sh -n), every
script or sample file a command names exists, and every /api path a command or the text names is a path of the
service's openapi.json. That catches a renamed route or a moved script; it does not catch a changed answer.

With --run, the blocks of each page are run in order in one shell, on a stack this script starts and stops, and the
`text` block after a command is compared with what the command printed: each quoted line must appear, and "…" in a
quoted line stands for anything. It refuses to start when a try-it stack is already there, so it never stops one it
did not start. It needs Podman, Rust, Node and pnpm, and takes several minutes. Tutorial 6 stops and starts the stack
itself. Exit status 0 when everything agrees, 1 when something differs, 2 when --run cannot start.
"""
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
OPENAPI = ROOT / "electronic-patient-record-service-with-rust" / "openapi.json"
FENCE = re.compile(r"^```(\w*)\n(.*?)^```\s*$", re.M | re.S)
ANYTHING = "…"


def pages():
    """The tutorials that are command lines against the stack: 03 onward."""
    out = []
    for d in sorted((ROOT / "docs" / "tutorials").iterdir()):
        m = re.match(r"(\d+)-", d.name)
        if d.is_dir() and m and int(m.group(1)) >= 3 and (d / "index.md").exists():
            out.append(d / "index.md")
    return out


def blocks(text):
    """[(language, body)] for every fenced block, in order."""
    return [(m.group(1), m.group(2)) for m in FENCE.finditer(text)]


def steps(text):
    """[(command, expected or None)]: each sh block with the text block that directly follows it, if one does."""
    found = blocks(text)
    out = []
    for i, (lang, body) in enumerate(found):
        if lang != "sh":
            continue
        nxt = found[i + 1] if i + 1 < len(found) else None
        out.append((body, nxt[1] if nxt and nxt[0] == "text" else None))
    return out


def shape(path):
    """A path with every variable part as {}: /api/patients/$ADA/merge and /api/patients/{id}/merge agree."""
    path = path.split("?")[0]
    path = re.sub(r"\$\{?\w+\}?", "{}", path)
    path = re.sub(r"\{[^}]*\}", "{}", path)
    return path.rstrip("/.,;:)")


def api_paths(text):
    """Every /api/... path in the page: after $API in a command, or in backticks in the text."""
    return {shape(p) for p in re.findall(r"(/api/[A-Za-z0-9_\-/{}$]+(?:\.json)?)", text)}


def named_files(command):
    """Repository files a command names: scripts/..., operations/... ."""
    return set(re.findall(r"(?<![\w./$])((?:scripts|operations)/[\w./-]+\.(?:sh|mjs|py|hl7|json))", command))


def check_static(page):
    """What can be checked with no stack."""
    problems = []
    text = page.read_text(encoding="utf-8")
    known = {shape(p) for p in json.loads(OPENAPI.read_text(encoding="utf-8"))["paths"]}
    rel = page.relative_to(ROOT)
    found = steps(text)
    if not found:
        problems.append(f"{rel}: no sh block")
    for n, (command, _) in enumerate(found, 1):
        r = subprocess.run(["sh", "-n"], input=command, text=True, capture_output=True, check=False)
        if r.returncode != 0:
            problems.append(f"{rel}: sh block {n} is not valid shell: {r.stderr.strip()}")
        for f in sorted(named_files(command)):
            if not (ROOT / f).exists():
                problems.append(f"{rel}: sh block {n} names {f}, which does not exist")
    for p in sorted(api_paths(text)):
        if p not in known:
            problems.append(f"{rel}: {p} is not a path of openapi.json")
    if "Run as written on " not in text:
        problems.append(f"{rel}: does not say when it was run as written")
    return problems


def quoted(line):
    """A quoted line as a pattern: the ellipsis stands for anything."""
    return re.compile(".*".join(re.escape(part) for part in line.split(ANYTHING)))


def check_run(page):
    """Run the page's sh blocks in one shell and compare each quoted answer."""
    rel = page.relative_to(ROOT)
    found = steps(page.read_text(encoding="utf-8"))
    script = ["set -u"]
    for n, (command, _) in enumerate(found, 1):
        script += [f'echo; echo "@@BLOCK {n}"', command.rstrip("\n"), f'echo; echo "@@DONE {n}"']
    # From a file, with no input: a command that reads its input (podman compose exec) would eat the rest of a script
    # that the shell was reading from there.
    with tempfile.NamedTemporaryFile("w", suffix=".sh", encoding="utf-8") as f:
        f.write("\n".join(script) + "\n")
        f.flush()
        r = subprocess.run(
            ["sh", f.name], stdin=subprocess.DEVNULL, text=True, capture_output=True, cwd=ROOT, check=False
        )
    problems = []
    for n, (_, expected) in enumerate(found, 1):
        m = re.search(rf"^@@BLOCK {n}\n(.*?)^@@DONE {n}$", r.stdout, re.M | re.S)
        if not m:
            problems.append(f"{rel}: sh block {n} did not finish (the shell said: {r.stderr.strip()[-300:]})")
            break
        got = m.group(1).splitlines()
        for line in (expected or "").splitlines():
            if line.strip() and not any(quoted(line.rstrip()).search(g) for g in got):
                # Say what it printed instead, so a failure that does not repeat can still be read (seen 2026-12-12).
                printed = " | ".join(g.strip() for g in got if g.strip())[:400] or "nothing"
                problems.append(
                    f"{rel}: sh block {n} did not print the quoted line: {line.strip()[:160]}; it printed: {printed}"
                )
    # What the shell said on its error output, once for the page: a helper's refusal shows only there.
    if problems and r.stderr.strip():
        problems.append(f"{rel}: the shell's error output ended: {r.stderr.strip()[-500:]}")
    return problems


def try_it(*args):
    """scripts/try-it.sh with these arguments."""
    return subprocess.run(["sh", "scripts/try-it.sh", *args], cwd=ROOT, capture_output=True, text=True, check=False)


def main(argv):
    """Check every page; with --run, on a stack started and stopped here."""
    run = "--run" in argv
    problems = []
    todo = pages()
    for page in todo:
        problems += check_static(page)
    if run and not problems:
        if (ROOT / ".try-it").exists():
            print("check-tutorials: a try-it stack is already there (.try-it); stop it first", file=sys.stderr)
            return 2
        up = try_it("up")
        if up.returncode != 0:
            print("check-tutorials: try-it.sh up failed:\n" + (up.stdout + up.stderr)[-2000:], file=sys.stderr)
            try_it("down")
            return 2
        try:
            for page in todo:
                print(f"running {page.relative_to(ROOT)}", flush=True)
                problems += check_run(page)
        finally:
            try_it("down")
    for p in problems:
        print(p)
    if problems:
        print(f"{len(problems)} problem(s) in the tutorials")
        return 1
    how = "run" if run else "checked without a stack (routes, files, shell syntax; not the answers)"
    print(f"check-tutorials: {len(todo)} tutorials {how}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
