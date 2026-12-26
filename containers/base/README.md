# Shared base image and non-Docker service recipes

The API and UI production images are built `FROM scratch` directly from signed Fedora 45 packages
(see `electronic-patient-record-service-with-rust/Containerfile` and
`electronic-patient-record-ui-with-svelte/Containerfile`). This directory holds optional shared
base and service-image recipes so deployments can operate without Docker Hub.

## Security update ownership

- **Owner:** Electronic Patient Record maintainers.
- **Cadence:** Rebuild on distribution security updates and on the scheduled CI rescan workflow.
- **Verification:** Run `sh containers/base/test-base.sh <tag>` after rebuilding the shared base.

## Recipes

| Directory | Purpose | Notes |
| --- | --- | --- |
| `containers/base/` | Optional minimal Debian Trixie (`mmdebstrap`) shared base image | Requires `mmdebstrap` plus `buildah` or `podman`; fetches signed packages from `https://deb.debian.org/debian` (override with `EPR_DEBIAN_MIRROR`). |
| `containers/postgres/` | Non-Docker PostgreSQL image from Fedora 45 | Alternative to `docker.io/library/postgres:19-alpine` via `EPR_POSTGRES_IMAGE`. Check the Fedora 45 `postgresql-server` major version before using against a PostgreSQL 19 data directory or extension set. |
| `containers/valkey/` | Non-Docker Valkey (Redis-compatible) image from Fedora 45 | Alternative to `docker.io/library/redis:7-alpine` via `EPR_REDIS_IMAGE`. |

## Rebuilding the shared base

```sh
sh containers/base/build-mmdebstrap.sh epr-base-trixie:local
sh containers/base/test-base.sh epr-base-trixie:local
```

No Docker daemon, Docker Hub account, or Google service is required.
