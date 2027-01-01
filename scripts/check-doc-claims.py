#!/usr/bin/env python3
"""Claims in documents that can be read off the code (RV-69): a page that says otherwise fails.

- The pages that list the paths needing no token name every one in `auth::is_public_path`.
- A page that counts the alert rules counts what `operations/monitoring/alerts.yml` holds.
- The backup runbook (AD-55) names only options the drill script has, the tables the drill counts (each created by
  a migration), response fields the service answers with, and every integrity key setting the service reads, each of
  which `compose.yaml` passes to the API.
- A systemd unit on an `operations/` page keeps the keys systemd reads only under `[Unit]` there, and the daily audit
  check has its `OnFailure=` (AD-56). systemd ignores such a key elsewhere, so the alarm would never be raised.

It checks these facts and no others: it is not a review of the pages.

    python3 scripts/check-doc-claims.py [root]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AUTH = "electronic-patient-record-service-with-rust/src/auth.rs"
ALERTS = "operations/monitoring/alerts.yml"
# (page, text that marks the one line listing the public paths)
PUBLIC_PATH_PAGES = (
    ("SECURITY.md", "unauthenticated"),
    ("docs/security/index.md", "unauthenticated"),
    ("spec/adoption/cyber-resilience-act.md", "| I(2)(j) |"),
)
ALERT_COUNT_PAGES = ("docs/reliability/index.md",)
RUNBOOK = "operations/backup/README.md"
DRILL = "scripts/backup-restore-drill.sh"
MIGRATIONS = "electronic-patient-record-service-with-rust/migrations"
CHAIN = "electronic-patient-record-service-with-rust/src/audit.rs"
VERIFY_ROUTE = "electronic-patient-record-service-with-rust/src/controllers/audit.rs"
COMPOSE = "compose.yaml"
AUDIT_CHECK_PAGE = "operations/audit/verify-daily.md"
UNIT_ONLY_KEYS = ("After", "Description", "OnFailure", "OnSuccess", "Requires", "Wants")
# Options in the runbook that belong to podman, pg_dump or pg_restore, not to the drill script.
OTHER_TOOLS = {"--profile", "--rm", "--name", "--wait", "--format", "--exit-on-error"}
# What the crate appends to the `EPR_` prefix for each variable the service can read.
KEY_VARIABLES = {
    "key_env": "EPR_INTEGRITY_MAC_KEY",
    "key_file_env": "EPR_INTEGRITY_MAC_KEY_FILE",
    "key_id_env": "EPR_INTEGRITY_MAC_KEY_ID",
    "retired_keys_env": "EPR_INTEGRITY_MAC_KEYS_RETIRED",
}


def public_paths(root):
    text = (root / AUTH).read_text(encoding="utf-8")
    body = re.search(r"fn is_public_path\([^)]*\) -> bool \{\s*matches!\(\s*path,(.*?)\)\s*\}", text, re.S)
    return re.findall(r'"([^"]+)"', body.group(1)) if body else []


def section(text, title):
    match = re.search(rf"^## {re.escape(title)}$(.*?)(?=^## |\Z)", text, re.M | re.S)
    return match.group(1) if match else ""


def runbook_problems(root):
    def read(name):
        return (root / name).read_text(encoding="utf-8")

    found = []
    text, drill = read(RUNBOOK), read(DRILL)

    usage = re.search(r"^usage\(\) \{(.*?)^\}", drill, re.M | re.S)
    options = set(re.findall(r"(?<![\w-])--[a-z][a-z-]*", usage.group(1))) if usage else set()
    if not options:
        return [f"{DRILL}: its options were not found; the check is broken"]
    for option in sorted(set(re.findall(r"(?<![\w-])--[a-z][a-z-]*", text)) - options - OTHER_TOOLS):
        found.append(f"{RUNBOOK}: names an option {DRILL} does not have: {option}")

    loop = re.search(r"^for tbl in (.+); do$", drill, re.M)
    counted = set(loop.group(1).split()) if loop else set()
    if not counted:
        return [f"{DRILL}: the tables it counts were not found; the check is broken"]
    rows = re.search(r"^\d+\. Row counts match(.*)$", text, re.M)
    named = set(re.findall(r"`([a-z][a-z_]+)`", rows.group(1))) if rows else set()
    if named != counted:
        found.append(f"{RUNBOOK}: the row counts name {sorted(named)}, the drill counts {sorted(counted)}")
    sql = "\n".join(p.read_text(encoding="utf-8") for p in sorted((root / MIGRATIONS).glob("*.sql")))
    for table in sorted(counted | named):
        if not re.search(rf"^\s*CREATE TABLE (IF NOT EXISTS )?{table}\b", sql, re.M | re.I):
            found.append(f"{RUNBOOK}: no migration creates the table {table}")

    route = read(VERIFY_ROUTE)
    fields = re.findall(r'"([a-z_]+)": true', text)
    if not fields:
        found.append(f"{RUNBOOK}: names no field of the verification answer")
    for field in fields:
        if f'"{field}":' not in route:
            found.append(f"{RUNBOOK}: the service answers no field \"{field}\"")

    read_by_service = re.findall(r"settings\.get\(&KEY_CONFIG\.(\w+)\(\)\)", read(CHAIN))
    if not read_by_service:
        return [*found, f"{CHAIN}: the integrity key settings were not found; the check is broken"]
    secrets = section(text, "What must be backed up alongside PostgreSQL")
    compose = read(COMPOSE)
    for name in (KEY_VARIABLES[call] for call in read_by_service):
        if f"`{name}`" not in secrets:
            found.append(f"{RUNBOOK}: the service reads {name}; the list of secrets leaves it out")
        if not re.search(rf"^\s+{name}:", compose, re.M):
            found.append(f"{COMPOSE}: does not pass {name} to the API")
    return found


def unit_problems(root):
    found = []
    alarmed = False
    for path in sorted((root / "operations").rglob("*.md")):
        page = path.relative_to(root).as_posix()
        for block in re.findall(r"^```ini\n(.*?)^```", path.read_text(encoding="utf-8"), re.M | re.S):
            heading = None
            for line in block.splitlines():
                if line.startswith("# /"):  # the next file in the same block
                    heading = None
                elif line.startswith("["):
                    heading = line.strip()
                elif line.split("=", 1)[0].strip() in UNIT_ONLY_KEYS:
                    key = line.split("=", 1)[0].strip()
                    if heading != "[Unit]":
                        found.append(f"{page}: systemd reads {key}= only under [Unit], not {heading}")
                    elif key == "OnFailure" and page == AUDIT_CHECK_PAGE:
                        alarmed = True
    if not alarmed:
        found.append(f"{AUDIT_CHECK_PAGE}: no OnFailure= under [Unit], so a failed check raises no alarm")
    return found


def problems(root):
    found = []
    paths = public_paths(root)
    if not paths:
        return [f"{AUTH}: the public paths were not found; the check is broken"]
    for page, mark in PUBLIC_PATH_PAGES:
        lines = [line for line in (root / page).read_text(encoding="utf-8").splitlines() if mark in line]
        if len(lines) != 1:
            found.append(f"{page}: {len(lines)} lines contain '{mark}'; the check expects the one that lists the paths")
            continue
        for path in paths:
            # The health probes may be named together.
            named = "health" in lines[0].lower() if path.startswith("/_health/") else f"`{path}`" in lines[0]
            if not named:
                found.append(f"{page}: needs no token and is not listed: {path}")
    rules = len(re.findall(r"^\s*- alert:", (root / ALERTS).read_text(encoding="utf-8"), re.M))
    for page in ALERT_COUNT_PAGES:
        counts = re.findall(r"\b(\d+) rules\b", (root / page).read_text(encoding="utf-8"))
        if not counts:
            found.append(f"{page}: no count of rules found; the check expects 'N rules'")
        found.extend(f"{page}: says {n} rules, {ALERTS} has {rules}" for n in counts if int(n) != rules)
    return found + runbook_problems(root) + unit_problems(root)


def main():
    found = problems(Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT)
    for problem in found:
        print(f"check-doc-claims: {problem}", file=sys.stderr)
    if not found:
        print("check-doc-claims: ok")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
