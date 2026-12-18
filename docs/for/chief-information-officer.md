# For a chief information officer

**This software is not for clinical use.** It is a scaffold, used by no clinic, and no chief information officer has reviewed it or this page.
Written 2026-12-18 from the files it links. Where this page and a linked file differ, the linked file is right.

## What it is

A service in Rust with a PostgreSQL database, screens in SvelteKit, and a matching library. Two phone apps are scaffolds.
Sign-in is by OpenID Connect, tried with Keycloak. It runs in containers. [Architecture](../../spec/08-architecture.md).

## What it would cost you

There is no figure. No site has run it, so nobody knows. It has no supplier, no support contract and no on-call, and very
few maintainers: [maintainers](../../MAINTAINERS.md).

## What it connects to

Patient details by HL7 v2 from one feed, and a FHIR R4 facade. It has no SMART App Launch, no bulk export, and no
laboratory, pharmacy or booking connection. No feed has been tried with a real partner.

## Running it

- Performance: [one laptop run](../../BENCHMARKS.md), which is not a capacity claim.
- Backups: a drill script passed once on made-up data. There is no schedule and no point-in-time recovery.
- Upgrades go forwards only. [When a release is bad](../../operations/release/bad-release.md).

## Questions to ask

1. Who would fix it at night?
2. How would we get our data out if the project stopped?
3. Would one of the [other systems](../../COMPARISONS.md) do, today?

The other pages: [index](index.md). What every site must show before real use: [path to production](../../governance/production-readiness.md).
