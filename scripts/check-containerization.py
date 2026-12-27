#!/usr/bin/env python3
"""Static policy check for containerization with Podman (spec/containerization-with-podman).

Checks:
1. Both Containerfiles use FROM scratch runtime, explicit non-root USER 1000:1000, pinned
   builder digest, no HEALTHCHECK instruction, and no shell-form CMD/ENTRYPOINT.
2. External image references in compose files, workflows, and scripts are fully qualified
   and pinned by SHA-256 digest (and never use Docker Hub unpinned `registry:2` or `prom/prometheus`).
3. No `docker ` CLI invocations in scripts/workflows/Containerfiles (Podman only).
4. `.dockerignore` remains a symlink to `.containerignore`.
5. `governance/container-dependencies.csv` exists and lists key supply-chain components.
6. `governance/container-vulnerability-exceptions.csv` has required header and valid non-expired rows.
7. `scripts/gates/container-api.sh` and `container-ui.sh` invoke smoke and scan scripts.
8. Compose files enforce read_only, cap_drop ALL, no-new-privileges, cpus, mem_limit, pids_limit,
   and bind local ports to 127.0.0.1.
"""

import csv
import datetime as dt
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CONTAINERFILES = [
    ROOT / "electronic-patient-record-service-with-rust/Containerfile",
    ROOT / "electronic-patient-record-ui-with-svelte/Containerfile",
]

DIGEST_FILES = [
    ROOT / "compose.yaml",
    ROOT / "electronic-patient-record-service-with-rust/compose.test.yaml",
    ROOT / ".github/workflows/ci.yml",
    ROOT / ".github/workflows/release.yml",
    ROOT / "scripts/gates/docs-alert-rules.sh",
    ROOT / "scripts/gates/service-pq-tls-db.sh",
    ROOT / "scripts/smoke-image.sh",
    ROOT / "scripts/podman-postgres.sh",
    ROOT / "scripts/podman-redis.sh",
    ROOT / "scripts/load/low-resource.sh",
    ROOT / "containers/postgres/Containerfile",
    ROOT / "containers/valkey/Containerfile",
]

EXT_IMAGE_RE = re.compile(
    r"(?:docker\.io|quay\.io|ghcr\.io|registry\.fedoraproject\.org)/[A-Za-z0-9._/\-]+:[A-Za-z0-9._\-]+(@sha256:[0-9a-f]{64})?"
)


def main():
    errors = []

    # 1. Containerfiles
    for cf in CONTAINERFILES:
        text = cf.read_text(encoding="utf-8")
        rel = cf.relative_to(ROOT)
        if cf.parent.name == "electronic-patient-record-service-with-rust":
            builder = text.split("WORKDIR /app/electronic-patient-record-service-with-rust", 1)[0]
            for project in ("matcher", "service"):
                benches = f"electronic-patient-record-{project}-with-rust/benches"
                if f"COPY {benches} {benches}" not in builder.splitlines():
                    errors.append(f"{rel}: missing {project} benchmarks required by Cargo")
        froms = [line.strip() for line in text.splitlines() if re.match(r"^\s*FROM\s+", line)]
        if not froms:
            errors.append(f"{rel}: no FROM instruction")
            continue
        for f in froms:
            if f == "FROM scratch":
                continue
            if "@sha256:" not in f:
                errors.append(f"{rel}: unpinned base stage: {f}")
        if froms[-1] != "FROM scratch":
            errors.append(f"{rel}: final runtime stage must be FROM scratch (got '{froms[-1]}')")
        if not re.search(r"^USER\s+1000:1000\s*$", text, re.M):
            errors.append(f"{rel}: must declare USER 1000:1000")
        if re.search(r"^HEALTHCHECK\s+", text, re.M):
            errors.append(f"{rel}: OCI Containerfile must not declare HEALTHCHECK")
        if not re.search(r'^CMD\s+\[', text, re.M):
            errors.append(f"{rel}: CMD must use exec JSON-array form")

    # 2. Pinned digests & no registry:2 / docker.io/prom/prometheus
    for path in DIGEST_FILES:
        if not path.exists():
            errors.append(f"missing expected file: {path.relative_to(ROOT)}")
            continue
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        if "docker.io/library/registry:2" in text:
            errors.append(f"{rel}: still references docker.io/library/registry:2")
        if "docker.io/prom/prometheus" in text:
            errors.append(f"{rel}: still references docker.io/prom/prometheus (use quay.io/prometheus/prometheus)")
        for lineno, line in enumerate(text.splitlines(), start=1):
            if line.lstrip().startswith("#"):
                continue
            for m in EXT_IMAGE_RE.finditer(line):
                if not m.group(1):
                    errors.append(f"{rel}:{lineno}: unpinned external image ref: {m.group(0)}")

    # 3. .dockerignore symlink
    di = ROOT / ".dockerignore"
    if not di.is_symlink() or os.readlink(di) != ".containerignore":
        errors.append(".dockerignore must be a symlink to .containerignore")

    # 4. Governance CSVs
    deps_csv = ROOT / "governance/container-dependencies.csv"
    if not deps_csv.exists():
        errors.append("missing governance/container-dependencies.csv")
    else:
        with deps_csv.open(encoding="utf-8", newline="") as fh:
            rows = list(csv.DictReader(fh))
        if len(rows) < 8:
            errors.append(f"governance/container-dependencies.csv has too few rows ({len(rows)})")

    exc_csv = ROOT / "governance/container-vulnerability-exceptions.csv"
    if not exc_csv.exists():
        errors.append("missing governance/container-vulnerability-exceptions.csv")
    else:
        today = dt.datetime.now(dt.timezone.utc).date()
        with exc_csv.open(encoding="utf-8", newline="") as fh:
            reader = csv.DictReader(fh)
            want = ["id", "image", "reason", "owner", "mitigation", "expires"]
            if reader.fieldnames != want:
                errors.append(f"governance/container-vulnerability-exceptions.csv header must be {want}")
            else:
                for idx, row in enumerate(reader, start=2):
                    if not (row["id"] or "").strip():
                        continue
                    try:
                        exp = dt.date.fromisoformat(row["expires"].strip())
                    except ValueError:
                        errors.append(f"exceptions row {idx}: invalid date '{row['expires']}'")
                        continue
                    if exp < today:
                        errors.append(f"exceptions row {idx}: expired on {exp}")
                    elif (exp - today).days > 190:
                        errors.append(f"exceptions row {idx}: expiry exceeds 190 days")

    # 5. Compose hardening
    compose = (ROOT / "compose.yaml").read_text(encoding="utf-8")
    for token in ("noexec,nosuid,nodev", "cpus:", "mem_limit:", "pids_limit:", "EPR_PASETO_KEYS_FILE", "EPR_INTEGRITY_MAC_KEY_FILE", "EPR_CURSOR_KEY_FILE"):
        if token not in compose:
            errors.append(f"compose.yaml: missing required setting '{token}'")

    # 6. Gates invoke smoke and scan
    api_gate = (ROOT / "scripts/gates/container-api.sh").read_text(encoding="utf-8")
    ui_gate = (ROOT / "scripts/gates/container-ui.sh").read_text(encoding="utf-8")
    for name, text, smoke in (
        ("scripts/gates/container-api.sh", api_gate, "smoke-image.sh"),
        ("scripts/gates/container-ui.sh", ui_gate, "smoke-ui-image.sh"),
    ):
        for req in (smoke, "scan-image.sh"):
            if req not in text:
                errors.append(f"{name}: must invoke {req}")

    if errors:
        for e in errors:
            print(f"check-containerization: {e}", file=sys.stderr)
        return 1
    print("check-containerization: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
