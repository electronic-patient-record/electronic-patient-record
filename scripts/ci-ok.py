#!/usr/bin/env python3
"""The one answer for a CI run (job `ci-ok`, AD-4): did every job it needs pass, or was it left out on purpose?

Usage: NEEDS='${{ toJSON(needs) }}' python3 scripts/ci-ok.py

A list of what may pass, not of what may not: `success`, or `skipped` (the `changes` job left it out). Any other word
fails, so a job that never got a runner (`abandoned`), or a result GitHub adds later, is not read as a pass. `changes`
itself must succeed: when it does not, every job after it is `skipped` and nothing was checked. It must also answer
"true" or "false" for every project.
"""
import json
import os
import sys

PASSES = {"success", "skipped"}
MUST_SUCCEED = {"changes"}
# The answers of `changes`: each job is skipped unless its answer is "true", so an answer that is missing would skip
# jobs with nothing to show for it (RV-65).
CHOICES = ("rust", "service", "ui", "swift", "kotlin")


def problems(needs):
    """What stops this run from counting as passed, one line a job."""
    if not needs:
        return ["no job results were given"]
    found = [f"{job}: not among the jobs" for job in sorted(MUST_SUCCEED - set(needs))]
    for job, answer in sorted(needs.items()):
        result = answer.get("result") or "no result"
        if result not in PASSES or (job in MUST_SUCCEED and result != "success"):
            found.append(f"{job}: {result}")
    if (needs.get("changes") or {}).get("result") == "success":
        outputs = needs["changes"].get("outputs") or {}
        found.extend(f"changes: no answer for {name}" for name in CHOICES if outputs.get(name) not in ("true", "false"))
    return found


def main():
    try:
        needs = json.loads(os.environ.get("NEEDS", ""))
    except ValueError:
        print("ci-ok: NEEDS is not JSON", file=sys.stderr)
        return 1
    for job, answer in sorted(needs.items()):
        print(f"{job}: {answer.get('result')}")
    found = problems(needs)
    for p in found:
        print(f"ci-ok: {p}", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
