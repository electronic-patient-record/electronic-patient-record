#!/usr/bin/env python3
"""Check the clinical hazard log (task AS-1): governance/clinical-safety/hazard-log.csv.

Usage: python3 scripts/check-hazard-log.py [--report | --counts] [repo-root]
       python3 scripts/check-hazard-log.py --base <git-ref> --author <login> [repo-root]
       python3 scripts/check-hazard-log.py --touched <git-ref> [repo-root]

It checks the shape, not the clinical judgement: the columns, unique ids, severity and likelihood in
1..5 with score = severity x likelihood, a known status, an ISO `added` date, evidence paths that
exist, and that no hazard is `accepted` or `closed` without a named reviewer. Only a person (the
Clinical Safety Officer, OQ-2) may set those, so an automated change cannot close a hazard.

A `closed` hazard also needs its closure (AS-13, spec/hazard/index.md): `closed_on` (an ISO date), `closure_evidence`
(entries like `evidence`, each of which must exist, at least one) and `closure_note` (what was checked and why it no longer
applies). The closure columns of a row that is not `closed` are left as they were: a reopened hazard keeps the record of
its earlier closure.

An evidence entry may be `path::test_name`: the control then names the test that proves it, and the check
fails when the file or the test function is missing (renaming a named test fails it). A hazard that is not `open`
must name at least one (PR-2, 2026-11-25): a control nobody can point to a test for is not in place. `--report` lists
the open hazards that name none, and the hazards that no measure serves (SM-1, governance/clinical-safety/measures.csv);
that is a report, not a failure.

`--counts` prints `<hazards> <open> <accepted or closed> <naming a test>` and nothing else, for the generated status
block (scripts/generate-status.sh), so that no document keeps a count by hand (AG-9).

With `--base` it also compares the log with that revision (CQ-21). A change that moves a hazard into
`accepted` or `closed`, adds one in either status, changes `reviewed_by`, or changes the closure columns of a
hazard that is `closed` fails unless `--author`
is listed in the reviewer allow-list AS IT IS IN THE BASE revision (so a change cannot add its own
author). No row may be removed. The list is empty until a Clinical Safety Officer is named. A revision git does not have
is a failure, never a check skipped (AD-5); scripts/hazard-base.sh chooses the revision in CI.

A sign-off also needs a signature (AS-14): when the change does any of those, every commit since the base revision that
touches the log must carry an SSH signature by a key in `reviewer-keys` (git's allowed-signers format) as it is in the
base revision. An unsigned commit, or one signed by an unlisted key, fails. The file is empty, so every sign-off fails.

`--touched` prints, as Markdown, each hazard whose evidence names a file this branch changed since it left that
revision, reading the evidence at both ends so that a change cannot drop its own mention (PR-2). It is a hint for the
Clinical Safety Officer and not a decision, so it never fails because of what it lists; it fails (exit 2) when git
cannot say what changed, so that "none" always means none.
"""
import csv
import datetime
import io
import os
import re
import subprocess
import sys
import tempfile

COLUMNS = ["id", "title", "hazard", "cause", "effect", "severity", "likelihood", "score",
           "controls", "evidence", "residual", "status", "reviewed_by", "added",
           "closed_on", "closure_evidence", "closure_note"]
CLOSURE = ("closed_on", "closure_evidence", "closure_note")
STATUSES = {"open", "controlled-unreviewed", "accepted", "closed"}
LOG = os.path.join("governance", "clinical-safety", "hazard-log.csv")
MEASURES = os.path.join("governance", "clinical-safety", "measures.csv")
REVIEWERS = os.path.join("governance", "clinical-safety", "reviewers.txt")
SIGNERS = os.path.join("governance", "clinical-safety", "reviewer-keys")
SIGNED_OFF = {"accepted", "closed"}


def split_evidence(cell):
    """Evidence entries: a path, or `path::test_name` when the control names the test that proves it."""
    return [e.strip() for e in cell.split(";") if e.strip()]


def named_tests(row):
    """The `(path, name)` pairs a hazard's evidence names."""
    return [tuple(e.split("::", 1)) for e in split_evidence(row["evidence"]) if "::" in e]


def test_exists(root, path, name):
    """True when `path` holds a test called `name`: `fn name` (Rust), `def name` (Python), else the
    word itself (a test title in TypeScript)."""
    try:
        with open(os.path.join(root, path), encoding="utf-8") as f:
            text = f.read()
    except OSError:
        return False
    word = re.escape(name)
    if path.endswith(".rs"):
        return re.search(rf"\bfn\s+{word}\b", text) is not None
    if path.endswith(".py"):
        return re.search(rf"\bdef\s+{word}\b", text) is not None
    return name in text


def without_a_named_test(rows):
    """Ids of hazards whose evidence names no test, split into those with controls in place and the rest."""
    bare = [r for r in rows if not named_tests(r)]
    return ([r["id"] for r in bare if r["status"] != "open"], [r["id"] for r in bare if r["status"] == "open"])


def without_a_measure(rows, measures):
    """Ids of hazards that no row of the measures registry serves."""
    served = {h.strip() for m in measures for h in m["hazards"].split(";")}
    return [r["id"] for r in rows if r["id"] not in served]


def counts(rows):
    """How many hazards there are, are open, are accepted or closed, and name a test."""
    return (len(rows), sum(r["status"] == "open" for r in rows),
            sum(r["status"] in SIGNED_OFF for r in rows), sum(bool(named_tests(r)) for r in rows))


def problems(rows, header, root):
    found = []
    if header != COLUMNS:
        return [f"columns must be exactly: {','.join(COLUMNS)}"]
    seen = set()
    for n, r in enumerate(rows, start=2):
        where = f"{LOG}:{n} ({r.get('id') or '?'})"
        if not r["id"].startswith("H-") or not r["id"][2:].isdigit():
            found.append(f"{where}: id must look like H-001")
        if r["id"] in seen:
            found.append(f"{where}: duplicate id")
        seen.add(r["id"])
        for col in ("title", "hazard", "cause", "effect", "residual", "added"):
            if not r[col].strip():
                found.append(f"{where}: {col} is empty")
        if r["added"].strip():
            try:
                if len(r["added"]) != 10:
                    raise ValueError
                datetime.date.fromisoformat(r["added"])
            except ValueError:
                found.append(f"{where}: added must be a real YYYY-MM-DD date")
        try:
            s, l, score = int(r["severity"]), int(r["likelihood"]), int(r["score"])
            if not (1 <= s <= 5 and 1 <= l <= 5):
                found.append(f"{where}: severity and likelihood must be 1..5")
            elif score != s * l:
                found.append(f"{where}: score must be severity x likelihood ({s * l})")
        except ValueError:
            found.append(f"{where}: severity, likelihood and score must be integers")
        if r["status"] not in STATUSES:
            found.append(f"{where}: status must be one of {sorted(STATUSES)}")
        if r["status"] in ("accepted", "closed") and not r["reviewed_by"].strip():
            found.append(f"{where}: {r['status']} needs reviewed_by (a named person)")
        if r["status"] == "controlled-unreviewed" and not r["controls"].strip():
            found.append(f"{where}: controlled-unreviewed needs controls")
        if r["status"] != "open" and not named_tests(r):
            found.append(f"{where}: {r['status']} needs a named test in evidence (path::test_name)")
        for entry in split_evidence(r["evidence"]):
            found += missing(root, where, "evidence", entry)
        if r["status"] == "closed":
            found += closure_problems(r, root, where)
    return found


def missing(root, where, column, entry):
    """A problem when an evidence entry's path, or the test it names, does not exist."""
    path, _, name = entry.partition("::")
    if not os.path.exists(os.path.join(root, path)):
        return [f"{where}: {column} path does not exist: {path}"]
    if "::" in entry and not test_exists(root, path, name):
        return [f"{where}: {path} has no test called {name}"]
    return []


def closure_problems(r, root, where):
    """AS-13: a closed hazard says when, on what evidence, and why."""
    found = []
    try:
        if len(r["closed_on"]) != 10:
            raise ValueError
        datetime.date.fromisoformat(r["closed_on"])
    except ValueError:
        found.append(f"{where}: closed needs closed_on, a real YYYY-MM-DD date")
    entries = split_evidence(r["closure_evidence"])
    if not entries:
        found.append(f"{where}: closed needs closure_evidence (paths that exist)")
    for entry in entries:
        found += missing(root, where, "closure_evidence", entry)
    if not r["closure_note"].strip():
        found.append(f"{where}: closed needs closure_note (what was checked, and why it no longer applies)")
    return found


def parse_reviewers(text):
    """Logins allowed to sign a hazard off: one per line; blank lines and `#` comments ignored."""
    return {line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("#")}


def transitions(base_rows, head_rows, author, reviewers):
    """Sign-off changes between two revisions of the log that `author` may not make."""
    found = []
    allowed = author in reviewers
    base = {r["id"]: r for r in base_rows}
    head_ids = {r["id"] for r in head_rows}
    for gone in sorted(set(base) - head_ids):
        found.append(f"{LOG}: {gone} was removed; a hazard is never removed (record why it no longer applies)")
    for r in head_rows:
        before = base.get(r["id"])
        was = before["status"] if before else None
        if r["status"] in SIGNED_OFF and was != r["status"] and not allowed:
            found.append(f"{LOG}: {r['id']} set to {r['status']} by {author}, who is not on {REVIEWERS}")
        if before and before["reviewed_by"] != r["reviewed_by"] and not allowed:
            found.append(f"{LOG}: {r['id']} reviewed_by changed by {author}, who is not on {REVIEWERS}")
        if (r["status"] == "closed" and before and not allowed
                and any(before.get(c, "") != r[c] for c in CLOSURE)):
            found.append(f"{LOG}: {r['id']} closure changed by {author}, who is not on {REVIEWERS}")
    return found


def closed_evidence_changed(head_rows, changed, author, reviewers):
    """AS-15: a change to a file a closed hazard names as evidence needs a listed reviewer. Reopening the
    hazard in the same change is the way for anyone else (reopening is open to anyone)."""
    if author in reviewers:
        return []
    found = []
    for r in head_rows:
        if r["status"] != "closed":
            continue
        hits = set()
        for entry in split_evidence(r["evidence"]) + split_evidence(r["closure_evidence"]):
            named = entry.partition("::")[0].rstrip("/")
            hits |= {c for c in changed if c != LOG and (c == named or c.startswith(named + "/"))}
        if hits:
            found.append(f"{LOG}: {r['id']} is closed and this change touches its evidence "
                         f"({', '.join(sorted(hits))}); {author} is not on {REVIEWERS}: ask a reviewer, "
                         f"or reopen the hazard")
    return found


def sign_offs(base_rows, head_rows):
    """Ids whose change needs a reviewer: into `accepted` or `closed`, `reviewed_by` changed, or a closed hazard's
    closure changed. Removals are refused outright by `transitions`."""
    base = {r["id"]: r for r in base_rows}
    ids = []
    for r in head_rows:
        before = base.get(r["id"])
        if ((r["status"] in SIGNED_OFF and (before or {}).get("status") != r["status"])
                or (before and before["reviewed_by"] != r["reviewed_by"])
                or (r["status"] == "closed" and before and any(before.get(c, "") != r[c] for c in CLOSURE))):
            ids.append(r["id"])
    return ids


def unsigned_commits(root, base_ref, signers_text):
    """AS-14: each commit since `base_ref` that touches the log, unless git verifies its SSH signature against
    `signers_text` (allowed-signers format). An empty list of signers verifies nothing."""
    try:
        out = subprocess.run(["git", "-C", root, "log", "--format=%H", f"{base_ref}..HEAD", "--", LOG],
                             check=True, capture_output=True, text=True).stdout
    except subprocess.CalledProcessError:
        return [f"git cannot list the commits since {base_ref}, so sign-off signatures are unchecked"]
    found = []
    with tempfile.NamedTemporaryFile("w", suffix=".signers", delete=False) as f:
        f.write(signers_text)
        signers = f.name
    try:
        for sha in out.split():
            ok = subprocess.run(["git", "-C", root, "-c", "gpg.format=ssh", "-c", f"gpg.ssh.allowedSignersFile={signers}",
                                 "verify-commit", sha], capture_output=True, text=True).returncode == 0
            if not ok:
                found.append(f"{LOG}: commit {sha[:12]} signs off a hazard without a signature by a key in {SIGNERS}")
    finally:
        os.unlink(signers)
    return found


def git_show(root, ref, path):
    """The file at `ref`, or None when it does not exist there."""
    try:
        return subprocess.run(["git", "-C", root, "show", f"{ref}:{path}"], check=True,
                              capture_output=True, text=True).stdout
    except subprocess.CalledProcessError:
        return None


def has_commit(root, ref):
    """Whether git has the revision at all, so that "no log there" is not mistaken for "no such revision"."""
    return subprocess.run(["git", "-C", root, "cat-file", "-e", f"{ref}^{{commit}}"],
                          capture_output=True).returncode == 0


def changed_paths(root, ref):
    """What changed since this branch left `ref`, both names of a rename, or None when git cannot say."""
    try:
        out = subprocess.run(["git", "-C", root, "diff", "--name-only", "--no-renames", "-z", f"{ref}...HEAD"],
                             check=True, capture_output=True, text=True).stdout
    except subprocess.CalledProcessError:
        return None
    return {p for p in out.split("\0") if p}


def touched(base_rows, head_rows, changed):
    """`(id, status, title, paths)` for each hazard whose evidence, at either end, names a changed file or a
    directory above one, in the log's order. The log itself is evidence of nothing and is left out."""
    paths, latest = {}, {}
    for r in [*base_rows, *head_rows]:
        latest[r["id"]] = r
        for entry in split_evidence(r["evidence"]):
            named = entry.partition("::")[0].rstrip("/")
            hits = {c for c in changed if c != LOG and (c == named or c.startswith(named + "/"))}
            if hits:
                paths.setdefault(r["id"], set()).update(hits)
    return [(i, r["status"], r["title"], sorted(paths[i])) for i, r in latest.items() if i in paths]


def touched_report(hits):
    lines = ["### Hazards whose evidence this change touches", "",
             "A hint for the Clinical Safety Officer, not a decision: the files below are named as evidence.", ""]
    if not hits:
        return "\n".join([*lines, "None."])
    return "\n".join(lines + [f"- **{i}** ({status}) {title}: {', '.join(f'`{p}`' for p in paths)}"
                              for i, status, title, paths in hits])


def read_rows(text):
    reader = csv.DictReader(io.StringIO(text))
    return reader.fieldnames, list(reader)


def main(argv):
    args = argv[1:]
    base_ref = author = touched_ref = None
    report = only_counts = False
    while args and args[0].startswith("--"):
        flag = args.pop(0)
        if flag == "--report":
            report = True
        elif flag == "--counts":
            only_counts = True
        elif flag == "--base" and args:
            base_ref = args.pop(0)
        elif flag == "--touched" and args:
            touched_ref = args.pop(0)
        elif flag == "--author" and args:
            author = args.pop(0)
        else:
            print(f"unknown or incomplete option {flag}", file=sys.stderr)
            return 2
    if (base_ref is None) != (author is None):
        print("--base and --author go together", file=sys.stderr)
        return 2
    root = args[0] if args else "."
    with open(os.path.join(root, LOG), newline="", encoding="utf-8") as f:
        header, rows = read_rows(f.read())
    if only_counts:
        print(*counts(rows))
        return 0
    if touched_ref is not None:
        changed = changed_paths(root, touched_ref)
        if changed is None:
            print(f"git cannot compare with {touched_ref}", file=sys.stderr)
            return 2
        base_text = git_show(root, touched_ref, LOG)
        print(touched_report(touched(read_rows(base_text)[1] if base_text else [], rows, changed)))
        return 0
    found = problems(rows, header, root)
    if base_ref is not None:
        base_text = git_show(root, base_ref, LOG)
        if not has_commit(root, base_ref):
            found.append(f"git does not have {base_ref}, so sign-offs are unchecked")
        if base_text is not None:
            reviewers = parse_reviewers(git_show(root, base_ref, REVIEWERS) or "")
            base_rows = read_rows(base_text)[1]
            found += transitions(base_rows, rows, author, reviewers)
            if sign_offs(base_rows, rows):
                found += unsigned_commits(root, base_ref, git_show(root, base_ref, SIGNERS) or "")
            changed = changed_paths(root, base_ref)
            if changed is None:
                found.append(f"git cannot compare with {base_ref}, so changes to closed hazards' evidence are unchecked")
            else:
                found += closed_evidence_changed(rows, changed, author, reviewers)
    for p in found:
        print(p, file=sys.stderr)
    if found:
        print(f"{len(found)} problem(s) in the hazard log", file=sys.stderr)
        return 1
    controlled, still_open = without_a_named_test(rows)
    if report:
        print(f"no named test, controls in place ({len(controlled)}): {', '.join(controlled) or 'none'}")
        print(f"no named test, still open ({len(still_open)}): {', '.join(still_open) or 'none'}")
        with open(os.path.join(root, MEASURES), newline="", encoding="utf-8") as f:
            bare = without_a_measure(rows, list(csv.DictReader(f)))
        print(f"no measure ({len(bare)}): {', '.join(bare) or 'none'}")
    open_n = sum(r["status"] == "open" for r in rows)
    print(f"hazard log ok: {len(rows)} hazards, {open_n} open, none accepted or closed without a reviewer")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
