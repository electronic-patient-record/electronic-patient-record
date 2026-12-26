#!/usr/bin/env python3
"""Check or propose updated SHA-256 digests for pinned external container images.

Uses `skopeo inspect --raw` (or `podman manifest inspect`) without Docker or Google services.

Usage:
  python3 scripts/update-container-digests.py --check
  python3 scripts/update-container-digests.py --write
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

IMAGES = [
    ("quay.io/almalinuxorg/almalinux:10", [
        "electronic-patient-record-service-with-rust/Containerfile",
        "electronic-patient-record-ui-with-svelte/Containerfile",
    ]),
    ("registry.fedoraproject.org/fedora:45", [
        "containers/postgres/Containerfile",
        "containers/valkey/Containerfile",
    ]),
    ("docker.io/library/postgres:19-alpine", [
        "compose.yaml",
        "electronic-patient-record-service-with-rust/compose.test.yaml",
        ".github/workflows/ci.yml",
        "scripts/smoke-image.sh",
        "scripts/podman-postgres.sh",
        "scripts/gates/service-pq-tls-db.sh",
        "scripts/load/low-resource.sh",
        "operations/backup/README.md",
    ]),
    ("docker.io/library/redis:7-alpine", [
        "compose.yaml",
        "electronic-patient-record-service-with-rust/compose.test.yaml",
        "scripts/podman-redis.sh",
    ]),
    ("quay.io/prometheus/prometheus:v3.16.0", [
        "scripts/gates/docs-alert-rules.sh",
        "operations/monitoring/README.md",
    ]),
    ("quay.io/keycloak/keycloak:26.8.3", [
        "compose.yaml",
    ]),
    ("ghcr.io/project-zot/zot-minimal:v2.1.24-nonroot", [
        ".github/workflows/release.yml",
        "operations/release/by-hand.md",
    ]),
]


def resolve_digest(tag_ref):
    try:
        out = subprocess.check_output(
            ["skopeo", "inspect", "--raw", f"docker://{tag_ref}"],
            stderr=subprocess.PIPE,
        )
        import hashlib
        return "sha256:" + hashlib.sha256(out).hexdigest()
    except (FileNotFoundError, subprocess.CalledProcessError):
        pass
    out = subprocess.check_output(
        ["podman", "manifest", "inspect", tag_ref],
        stderr=subprocess.PIPE,
    )
    import hashlib
    return "sha256:" + hashlib.sha256(out).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    mode = ap.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    args = ap.parse_args()

    drift = 0
    for tag_ref, rel_paths in IMAGES:
        latest = resolve_digest(tag_ref)
        pattern = re.compile(re.escape(tag_ref) + r"@sha256:[0-9a-f]{64}")
        for rel in rel_paths:
            path = ROOT / rel
            if not path.exists():
                continue
            text = path.read_text(encoding="utf-8")
            matches = pattern.findall(text)
            if not matches:
                print(f"update-container-digests: WARN no pinned ref for {tag_ref} in {rel}")
                continue
            for m in set(matches):
                cur = m.split("@", 1)[1]
                if cur != latest:
                    print(f"update-container-digests: {rel}: {tag_ref} {cur} -> {latest}")
                    drift += 1
            if args.write and drift:
                updated = pattern.sub(f"{tag_ref}@{latest}", text)
                if updated != text:
                    path.write_text(updated, encoding="utf-8")
    if args.check and drift:
        print(f"update-container-digests: {drift} pinned digest(s) out of date", file=sys.stderr)
        return 1
    print(f"update-container-digests: ok ({drift} update(s))")
    return 0


if __name__ == "__main__":
    sys.exit(main())
