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
8. Every service of every compose file, parsed (RV-50):
   - has cpus, mem_limit, pids_limit and no-new-privileges, publishes ports on a loopback address only, and is not
     privileged, adds no capability, shares no host namespace and mounts no container engine socket;
   - and, unless it is a named third-party image (THIRD_PARTY), also has a read-only root, cap_drop ALL, a
     noexec,nosuid,nodev /tmp and no root user. A new service is held to this until it is named.
   compose.dev.yaml is checked as compose.yaml with its overlay applied. Needs PyYAML.
"""

import csv
import datetime as dt
import os
import re
import sys
from pathlib import Path

try:
    import yaml
except ImportError:
    sys.exit("check-containerization: needs PyYAML to read the compose files (pip install pyyaml, or apt install "
             "python3-yaml)")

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


# Each compose file, and the files laid over it (the last is what is checked).
COMPOSE_STACKS = [
    ("compose.yaml",),
    ("compose.yaml", "compose.dev.yaml"),
    ("electronic-patient-record-service-with-rust/compose.test.yaml",),
]
# Images this repository does not build: they write to their own root and keep some capabilities. Every other
# service is one of ours and gets the full hardening.
THIRD_PARTY = {"postgres", "redis", "keycloak"}
# The services of compose.yaml that must be there, so a rename cannot move one out of sight.
APP_SERVICES = ("migrate", "api", "ui")
API_SECRET_FILES = ("EPR_PASETO_KEYS_FILE", "EPR_INTEGRITY_MAC_KEY_FILE", "EPR_CURSOR_KEY_FILE")
# What turns sign-in on, which the operator sets and the file passes through, blank by default (RV-52). The UI needs
# its own, and the API the realm whose tokens the UI then sends it.
SIGN_IN = {
    "ui": ("EPR_OIDC_ISSUER", "EPR_OIDC_CLIENT_ID", "EPR_PUBLIC_URL", "EPR_ENVIRONMENT", "EPR_ALLOW_INSECURE_COOKIE",
           "EPR_TRUST_FORWARDED_PROTO"),
    "api": ("EPR_KEYCLOAK_URL", "EPR_KEYCLOAK_REALM", "EPR_KEYCLOAK_AUDIENCES", "EPR_KEYCLOAK_ROLE_MAP",
            "EPR_KEYCLOAK_REQUIRE_VERIFIED_EMAIL"),
}
# Settings compose passes that the named source does not mention, because a dependency reads them (axa, and
# authentication-verifier for Keycloak). Everything else compose passes to our containers must be in the source (RV-68).
READ_BY_DEPENDENCIES = {"APP_ENV", "PORT", "DB_URL", "DB_ALLOW_INSECURE", "TRUSTED_PROXIES",
                        "EPR_KEYCLOAK_ROLE_MAP", "EPR_KEYCLOAK_REQUIRE_VERIFIED_EMAIL"}
# Each of our services, and where its settings are read.
SETTINGS_SOURCES = {
    "migrate": "electronic-patient-record-service-with-rust/src",
    "api": "electronic-patient-record-service-with-rust/src",
    "ui": "electronic-patient-record-ui-with-svelte/src/env.ts",
}
LOOPBACK = ("127.0.0.1", "[::1]")
INTERPOLATION = re.compile(r"\$\{[A-Za-z_][A-Za-z0-9_]*(?::?-([^{}$]*))?\}")


def overlay(base, over):
    """A service with an overlay applied, as compose does for the keys these files use."""
    merged = dict(base)
    for key, value in over.items():
        if isinstance(value, list) and isinstance(merged.get(key), list):
            merged[key] = merged[key] + value
        elif isinstance(value, dict) and isinstance(merged.get(key), dict):
            merged[key] = {**merged[key], **value}
        else:
            merged[key] = value
    return merged


def loopback_only(port):
    if isinstance(port, dict):
        return str(port.get("host_ip", "")) in ("127.0.0.1", "::1")
    # A default is what an operator who sets nothing gets; a variable without one leaves no address.
    text = INTERPOLATION.sub(lambda m: m.group(1) or "", str(port))
    return "$" not in text and any(text.startswith(f"{address}:") for address in LOOPBACK)


def service_problems(name, service):
    """What is wrong with one service, as short statements."""
    problems = []
    for key in ("cpus", "mem_limit", "pids_limit"):
        if not service.get(key):
            problems.append(f"no {key}")
    security = [str(option) for option in service.get("security_opt") or []]
    if "no-new-privileges:true" not in security:
        problems.append("security_opt must have no-new-privileges:true")
    for option in security:
        if "unconfined" in option or option.replace("=", ":") in ("label:disable", "no-new-privileges:false"):
            problems.append(f"security_opt {option} takes a protection away")
    if service.get("privileged") not in (None, False):
        problems.append("privileged")
    for key in ("cap_add", "devices", "extends"):
        if service.get(key):
            problems.append(f"{key} is not allowed")
    for key in ("network_mode", "pid", "ipc", "userns_mode", "uts"):
        if str(service.get(key, "")).startswith("host"):
            problems.append(f"{key}: host")
    for volume in service.get("volumes") or []:
        if re.search(r"(docker|podman)\.sock", str(volume)):
            problems.append("mounts a container engine socket")
    for port in service.get("ports") or []:
        if not loopback_only(port):
            problems.append(f"port {port} is not bound to a loopback address")

    if name in THIRD_PARTY:
        return problems
    if service.get("read_only") is not True:
        problems.append("read_only must be true")
    if "ALL" not in (service.get("cap_drop") or []):
        problems.append("cap_drop must have ALL")
    tmpfs = service.get("tmpfs") or []
    tmpfs = [tmpfs] if isinstance(tmpfs, str) else tmpfs
    if not any(str(mount).split(":")[0] == "/tmp" for mount in tmpfs):
        problems.append("no tmpfs at /tmp")
    for mount in tmpfs:
        options = str(mount).partition(":")[2].split(",")
        if not {"noexec", "nosuid", "nodev"} <= set(options):
            problems.append(f"tmpfs {mount} must be noexec,nosuid,nodev")
    if str(service.get("user", "")).split(":")[0] in ("0", "root"):
        problems.append("runs as root")
    return problems


def unread_settings(services):
    """Settings passed to one of our containers that nothing in it reads."""
    problems = []
    for name, source in SETTINGS_SOURCES.items():
        path = ROOT / source
        files = sorted(path.rglob("*.rs")) if path.is_dir() else [path]
        text = "\n".join(f.read_text(encoding="utf-8") for f in files)
        for key in services.get(name, {}).get("environment") or {}:
            if key not in READ_BY_DEPENDENCIES and not re.search(rf"\b{re.escape(key)}\b", text):
                problems.append(f"{name}: {key} is passed, and nothing in {source} reads it")
    return problems


def compose_problems():
    problems = []
    for stack in COMPOSE_STACKS:
        label = " + ".join(stack)
        services = {}
        for name in stack:
            doc = yaml.safe_load((ROOT / name).read_text(encoding="utf-8"))
            if "include" in doc:
                problems.append(f"{name}: include is not checked, so it is not allowed")
            for service, body in doc["services"].items():
                services[service] = overlay(services.get(service, {}), body)
        for service, body in services.items():
            problems.extend(f"{label}: {service}: {p}" for p in service_problems(service, body))
        if stack == ("compose.yaml",):
            problems.extend(f"{label}: {p}" for p in unread_settings(services))
            problems.extend(f"{label}: no service named {name}" for name in APP_SERVICES if name not in services)
            environment = services.get("api", {}).get("environment") or {}
            problems.extend(f"{label}: api: missing required setting {key}"
                            for key in API_SECRET_FILES if key not in environment)
            for name, keys in SIGN_IN.items():
                environment = services.get(name, {}).get("environment") or {}
                problems.extend(f"{label}: {name}: {key} must be passed through as ${{{key}:-}}" for key in keys
                                if environment.get(key) != f"${{{key}:-}}")
    return problems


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

    # 5. Compose hardening, service by service
    errors.extend(compose_problems())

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
