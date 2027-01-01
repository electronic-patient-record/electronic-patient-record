# Containerization with Podman — Project Mapping

Maps each requirement in [`index.md`](index.md) to its concrete implementation in this repository.

## Supply-chain independence

- **Runtime images**: Both production images are built `FROM scratch` in multi-stage Containerfiles using pinned
  `quay.io/almalinuxorg/almalinux:10@sha256:498b0b31dab82c3be22ac50efb8bf865adce85576495da20de8cedc48b29eec6`
  builders with SHA-256/SHA-512 verified official Rust (`1.101.0`), `cargo-auditable` (`0.7.8`), Node (`26.15.1`),
  and pnpm (`11.21.0`) tarballs:
  - [`electronic-patient-record-service-with-rust/Containerfile`](../../electronic-patient-record-service-with-rust/Containerfile)
  - [`electronic-patient-record-ui-with-svelte/Containerfile`](../../electronic-patient-record-ui-with-svelte/Containerfile)
- **Rust build inputs.** Cargo resolves the local matcher and service manifests before compiling the API binary. The builder must include both declared benchmark directories. Only the runtime root filesystem goes into the final image.
- **Dependency inventory**: [`governance/container-dependencies.csv`](../../governance/container-dependencies.csv)
  tracks every build stage, test service, CI helper, tool download, vulnerability scanner, signing method, IdP, and
  registry. Docker Hub-hosted `postgres:19-alpine` and `redis:7-alpine` are explicitly flagged with Fedora 45
  alternatives in `containers/postgres/` and `containers/valkey/`.
- **Optional shared base recipe**: [`containers/base/`](../../containers/base/README.md) provides a Debian Trixie
  `mmdebstrap` recipe, explicit package list, security update ownership, and `test-base.sh`.
- **Replaceable registry**: `.github/workflows/release.yml` uses non-root `zot-minimal:v2.1.24-nonroot` for local
  staging (replacing `docker.io/library/registry:2`) and honours `vars.EPR_RELEASE_REGISTRY` (defaulting to `ghcr.io/<owner>/<repository>`).
  Verification resolves one lower-case image path. Login uses its host, including any port. Both images use this
  path throughout digest publication, provenance, attestation, promotion and release notes, with `-ui` for the UI.
  Only ghcr.io receives the GitHub token. Other registries require separate credentials (RV-34).
- **Release attestations (CP-8).** Only the release workflow's `image` job gets `artifact-metadata: write` to
  associate both image digests with their provenance. A rehearsal stops before uploading attestations.
- **Offline input caching**: [`scripts/cache-container-inputs.sh`](../../scripts/cache-container-inputs.sh) caches
  verified tarballs, vendored Cargo crates, and pnpm store data for `/var/cache/epr-inputs` mounts.

## Least privilege and runtime hardening

- Both images run as explicit non-root `USER 1000:1000` with no shells, package managers, compilers, or debuggers.
- Build-time assertions verify `ldd` closure, NSS DNS libraries (`libnss_dns.so*`, `libnss_files.so*`), CA bundle,
  and absence of forbidden binaries (`/bin/sh`, `bash`, `dash`, `dnf5`, `rpm`, `curl`, `wget`).
- `compose.yaml` enforces `read_only: true`, `/tmp:size=16m,noexec,nosuid,nodev`, `cap_drop: [ALL]`,
  `no-new-privileges:true`, `cpus`, `mem_limit`, `pids_limit`, and loopback port binding (`127.0.0.1`).
- `scripts/check-containerization.py` parses every compose file (needs PyYAML) and checks each service, with the
  development overlay applied to `compose.yaml` (RV-50). All services need the limits, `no-new-privileges` and
  loopback ports, and may not be privileged, add a capability, share a host namespace or mount an engine socket.
  `postgres`, `redis` and `keycloak` are third-party images and need no more. Every other service, a new one
  included, also needs the read-only root, `cap_drop: [ALL]`, the hardened `/tmp` and a non-root user.
  `scripts/test_containerization.sh` weakens one setting at a time and expects a failure.
- **No unread settings (RV-68).** Every setting `compose.yaml` passes to the API or the UI must be named in that
  project's source, or be one a dependency reads.
- **The `ui` profile can be given sign-in (RV-52).** `compose.yaml` passes the UI its OIDC issuer, client, public
  address and cookie settings, and the API its Keycloak realm, each blank by default; the check requires all of them.
  With none set the profile serves only public pages. The development Keycloak is plain HTTP on the host's loopback
  address, which a container cannot reach, so `scripts/try-it.sh` runs the UI on the host.
- Secret mounts (`*_FILE`) are supported across API and UI (`DB_URL_FILE`, `EPR_INTEGRITY_MAC_KEY_FILE`,
  `EPR_EXPORT_KEY_FILE`, `EPR_MLLP_TLS_*_FILE`, `EPR_CURSOR_KEY_FILE`, `EPR_PASETO_KEYS_FILE`,
  `EPR_SESSION_REDIS_URL_FILE`, `EPR_SESSION_ENCRYPTION_KEY_FILE`).

## Verification, scanning, signing, and portable bundles

- **An offline archive is loaded only if it is the signed one (RV-71).** `release-bundle.sh load-and-smoke` checks the
  signature and provenance against the digest, and then that the OCI archive holds the image of that digest and no other,
  with every blob matching its own digest, before `podman load`.
- **Smoke tests**: `scripts/smoke-image.sh` (TLS 1.3 `X25519MLKEM768` Postgres, persistent volume restart, Podman
  secret mounts, `Config.Env` leak check, `health --ready`, `401`, graceful stop) and `scripts/smoke-ui-image.sh`
  (UID:GID `1000:1000`, health probe, ephemeral HTTPS peer DNS/TLS check, graceful stop).
- **Scanning**: `scripts/trivy.sh`, `scripts/scan-image.sh`, `scripts/check-vuln-scan.py`, and
  `governance/container-vulnerability-exceptions.csv` (coverage guard, blocks fixable `HIGH`/`CRITICAL` and KEV,
  expiring `<=190d` exceptions). AlmaLinux 10 RPM metadata (`almalinux-release` and `/usr/lib/sysimage/rpm`) is
  retained without `rpm`/`dnf` binaries so Trivy `0.77.0` natively scans OS packages (`family="alma" version="10.3"`),
  and the API binary is built with `cargo-auditable` `0.7.8` so Trivy's `[rustbinary]` scanner checks compiled-in
  crates directly inside the image. Scheduled rescans run via `scripts/rescan-released-images.sh` and CI `rescan` job.
- **Known-exploited list (RV-51).** `scan-image.sh` fetches the CISA list for each scan, from cisa.gov or CISA's GitHub
  mirror (`EPR_KEV_FILE` names a copy, offline), and passes it to the check. A missing, unreadable or empty list fails
  the scan.
- **A rescan of nothing fails (RV-51).** With no image in `EPR_RESCAN_IMAGES` the `rescan` job fails. The repository
  variable is not set yet (task CP-7), so the scheduled run fails until it is.
- **Portable OCI release bundles**: `scripts/release-bundle.sh` produces OCI archives, SLSA v1 provenance JSON, and
  independently controlled OpenSSH Ed25519 signatures (`epr-oci-release` namespace) verified offline before load.
- **Automated digest checks**: `scripts/update-container-digests.py` and `.github/dependabot.yml` (including
  `/containers/postgres` and `/containers/valkey`).
- **Policy gate**: `scripts/gates/docs-containers.sh` runs in CI and `scripts/ci-local.sh` (`check-containerization.py`
  and `test_containerization.sh`).
