#!/usr/bin/env python3
"""Generate llms.txt and llms.json at the repository root from one table, so the two cannot drift.

    python3 scripts/generate-llms.py          # write both
    python3 scripts/generate-llms.py --check  # exit 1 if either is out of date (the docs job)

Every path in the table must exist; a missing file fails the run. Edit the table below, not the outputs.
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPO = "https://github.com/electronic-patient-record/electronic-patient-record"

NAME = "Electronic Patient Record"
SUMMARY = (
    "Open-source electronic patient record software: a safe, append-only, audited longitudinal patient record "
    "with FHIR R4 as both data model and API, and explainable patient identity matching. A Rust matcher library, "
    "a Rust service (Axum, PostgreSQL), a SvelteKit 3 / Svelte 5 UI, and scaffolds of iOS (SwiftUI) and Android (Jetpack Compose) apps, specified in spec/. "
    "Pre-release scaffold (milestone M0): NOT FOR CLINICAL USE; do not enter real patient data; no accreditation, "
    "certification or clinical validation is claimed."
)
NOTES = [
    "The specification in spec/ and each project's spec/index.md is the source of truth; code and docs follow it. A behavioural change is one commit with a spec edit, a code edit and a test edit.",
    "One item, one commit, one push, then look at CI. Stage named files, never `git add -A`.",
    "Say plainly what is not built or not tested: every CHANGELOG.md entry states what was not done or not verified. Never weaken a guard or census test to get green.",
    "Clinical risk: a change that could alter what a clinician sees, decides or signs updates governance/clinical-safety/hazard-log.csv in the same commit. Never set a hazard to accepted or closed; only the Clinical Safety Officer does.",
    "The clinical record is append-only: no delete path for clinical data. Absent evidence is null with a reason, never zero; a missing field blocks an automatic patient link.",
    "API versioning is the Accepts-version request header on the unversioned /api path, never /api/v1. Use Podman, not Docker.",
    "Translations are machine-written until a speaker reviews them. Never claim a translation is reviewed.",
    "Never put real patient data in examples, tests or fixtures; use synthetic data.",
]
STACK = {
    "matcher": "Rust library (pure, deterministic, explainable identity matching), published as electronic-patient-record-matcher",
    "service": "Rust, Axum, axa and sqlx, PostgreSQL 19, REST and FHIR R4",
    "ui": "SvelteKit 3, Svelte 5 runes, backend-for-frontend proxy",
    "ios": "Swift 6, SwiftUI, Lily Design System for Swift (a scaffold)",
    "android": "Kotlin, Jetpack Compose, Lily Design System for Kotlin (a scaffold)",
}

# (section, [(title, path, description)])
SECTIONS = [
    ("Start here", [
        ("README", "README.md", "What the project is, the five subprojects, how to run the API from a fresh clone."),
        ("AGENTS", "AGENTS.md", "How work is done here: spec first, one commit per item, the gates, and the things that are easy to get wrong."),
        ("Specification index", "spec/index.md", "Entry point to the specification."),
        ("Implementation status", "spec/14-implementation-status.md", "Generated: exactly what is built and how many tests pass."),
        ("Schema map", "spec/schema-map.md", "Generated: every table and view the migrations create, with columns."),
        ("Data dictionary", "spec/data-quality/dictionary.md", "Generated: every field a person writes into a patient's record, with its meaning, what absence means and its rules."),
        ("Tasks", "tasks.md", "The task queue with what landed, what is open and what was not verified."),
        ("Changelog", "CHANGELOG.md", "Every change, newest first, each stating what was not done or not verified."),
    ]),
    ("Specification", [
        ("Purpose and vision", "spec/01-purpose-and-vision.md", "The problem and what this provides."),
        ("Scope", "spec/02-scope.md", "What is in and out."),
        ("Domain model", "spec/05-domain-model.md", "Entities and relationships."),
        ("Functional requirements", "spec/06-functional-requirements.md", "Numbered functional requirements."),
        ("Non-functional requirements", "spec/07-non-functional-requirements.md", "Safety, security, performance, accessibility."),
        ("Architecture", "spec/08-architecture.md", "Components and data flow."),
        ("Architecture decisions", "spec/adrs/index.md", "Fourteen decision records (Rust from a reference stack, FHIR R4, append-only, header versioning, the matcher, PostgreSQL, no token in the browser, packs as data, Podman and others), each with its source; written after the fact, unconfirmed."),
        ("API surface", "spec/09-api-surface.md", "Routes, versioning by header, error bodies."),
        ("Persistence", "spec/10-persistence.md", "Append-only tables and audit triggers."),
        ("Testing strategy", "spec/11-testing-strategy.md", "Gates, census tests, oracles."),
        ("Test optimizations", "spec/tests/optimizations/index.md", "Normative rules for smoke-first gates, Clippy fingerprint sharing, pure-CPU speed-ups, Vitest Node isolation, path classification, and 3-mirror pre-push deduplication (TO)."),
        ("Containerization with Podman", "spec/containerization-with-podman/index.md", "Rootless Podman, FROM scratch OCI images, supply-chain independence, secret mounts, scanning, and portable release bundles."),
        ("Compliance", "spec/12-compliance.md", "The regulatory position and what is not claimed."),
        ("Benchmark", "spec/benchmark.md", "Where the repository stands against open-source EPR, EHR and FHIR systems."),
        ("Closed-loop referral (draft)", "spec/interoperability/closed-loop-referral.md", "The referral state model, unmatched-outcome queue and closed-loop extensions."),
        ("Protected information", "spec/access-control/protected-information.md", "Especially sensitive information and every route it can leak by; a proposal, not built."),
        ("System quality attributes", "docs/index.md", "Twelve pages on quality attributes, from ISO/IEC 25010:2023."),
        ("Duties and rights", "docs/duties-and-rights/index.md", "Who may write, share, see and remove a health record, patient or provider, in 71 countries and territories, with sources by region; not legal advice, unreviewed."),
        ("Tutorials", "docs/tutorials/index.md", "Eight tutorials run as written: match two records; run the whole record locally with made-up patients; a duplicate, a merge and the audit trail; emergency access and its review; the patient's own view; a patient arrives by HL7 v2; exploring the API; the record as FHIR."),
        ("Style", "STYLE.md", "How code and documents are written, by language, and which gate holds each rule or that only review does."),
        ("Testing workshop", "docs/testing-workshop/index.md", "Five hands-on labs: a matcher test about missing data, the domain crate's tests, a census test caught failing, a database test, and the UI's unit and browser tests."),
        ("Learning FHIR", "docs/learning/fhir.md", "A path for a developer new to FHIR R4: what to read, tutorial 8, and exercises against this server."),
        ("Rust patterns for clinical software", "docs/learning/rust-healthcare.md", "Ten rules the code keeps (missing is not zero, no panics, checked arithmetic, strict parsing, no values in logs, append-only, census tests), each with where it is and what holds it."),
        ("Adoption", "spec/adoption/index.md", "What a buyer asks before adoption, where each answer is, and its state; no claim of compliance."),
        ("European Health Data Space", "spec/adoption/european-health-data-space.md", "Regulation (EU) 2025/327 read for what it asks of an EHR system, with Annex II set against this repository; not legal advice."),
        ("Cyber Resilience Act", "spec/adoption/cyber-resilience-act.md", "Where the project stands under Regulation (EU) 2024/2847, and what it offers a downstream manufacturer; not legal advice."),
        ("EN 301 549", "spec/adoption/en-301-549.md", "The clauses of EN 301 549 (V3.2.1 and V4.1.1) that apply to the web UI and the mobile apps beside WCAG, and whether a test covers each; no conformance stated."),
        ("DTAC answers", "spec/adoption/dtac-answers.md", "Draft answers to the NHS DTAC form 2.0 (24 February 2026) that the software can support, with the manufacturer's and deployer's questions marked as theirs; unreviewed."),
        ("NIS2 supplier answers", "spec/adoption/nis2-supplier-answers.md", "What a hospital's assessor would ask of this project under Directive (EU) 2022/2555, each answer with a file or 'not offered'; not legal advice."),
        ("The newcomer's path", "spec/newcomers.md", "What a newcomer is offered, and the tests and rules that keep it working."),
        ("Roadmap", "spec/15-roadmap.md", "Milestones M0 onward."),
        ("Open questions", "spec/16-open-questions.md", "Decisions that need a maintainer, a clinician or the Clinical Safety Officer."),
        ("Frequently asked questions", "docs/faq/index.md", "Common questions for practices, patients, staff, integrators and contributors."),
        ("Who may read what", "electronic-patient-record-service-with-rust/who-may-read.md", "Generated permission table: roles, labels and FHIR endpoints."),
        ("Plan", "plan.md", "The long plan behind the task queue."),
    ]),
    ("Subprojects", [
        ("Matcher AGENTS", "electronic-patient-record-matcher-with-rust/AGENTS.md", "Working in the matching library."),
        ("Matcher spec", "electronic-patient-record-matcher-with-rust/spec/index.md", "What the matcher does and refuses."),
        ("Service AGENTS", "electronic-patient-record-service-with-rust/AGENTS.md", "Working in the Axum and axa service."),
        ("Service spec", "electronic-patient-record-service-with-rust/spec/index.md", "What the service does, row by row."),
        ("UI AGENTS", "electronic-patient-record-ui-with-svelte/AGENTS.md", "Working in the SvelteKit UI."),
        ("UI spec", "electronic-patient-record-ui-with-svelte/spec/index.md", "What each page does."),
        ("Mobile apps contract", "spec/mobile-apps/index.md", "What the iOS and Android apps share: direct /api calls, PKCE sign-in, nothing kept on the device."),
        ("iOS app AGENTS", "electronic-patient-record-mobile-app-with-swift/AGENTS.md", "Working in the SwiftUI app."),
        ("Android app AGENTS", "electronic-patient-record-mobile-app-with-kotlin/AGENTS.md", "Working in the Jetpack Compose app."),
    ]),
    ("Clinical safety and governance", [
        ("Hazard log", "governance/clinical-safety/hazard-log.csv", "The hazard log (never edit a status to accepted or closed)."),
        ("Risk management plan", "governance/clinical-safety/risk-management-plan.md", "How hazards are managed."),
        ("Governance", "GOVERNANCE.md", "How decisions are made."),
        ("Security policy", "SECURITY.md", "Reporting a vulnerability."),
    ]),
    ("Agent skill", [
        ("Skill", "electronic-patient-record-skill/SKILL.md", "A skill for agents working in this repository (short form)."),
        ("User skill", "skills/electronic-patient-record-skill/SKILL.md", "Full skill for users running and calling the project (21 locales)."),
        ("Maintainer skill", "skills/electronic-patient-record-maintainer-skill/SKILL.md", "Expert maintainer workflow skill (21 locales)."),
    ]),
]
OPTIONAL = [
    ("Contributing", "CONTRIBUTING.md", "How to contribute."),
    ("Code of conduct", "CODE_OF_CONDUCT.md", "Contributor Covenant 3.0 and how to report."),
    ("AI statement", "AI_STATEMENT.md", "How AI is used in this project."),
    ("RFC", "RFC.md", "Request for comments."),
    ("News", "NEWS.md", "Project news."),
    ("Maintainers", "MAINTAINERS.md", "Who maintains this."),
]
COMMANDS = {
    "local smoke (changed only)": "sh scripts/ci-local.sh --changed",
    "matcher": "cd electronic-patient-record-matcher-with-rust && cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test",
    "service": "cd electronic-patient-record-service-with-rust && cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test",
    "service database tests": "TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f compose.test.yaml up -d --wait, then DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test cargo test -- --ignored --test-threads=1",
    "ui": "cd electronic-patient-record-ui-with-svelte && pnpm run check && pnpm exec vitest run && PW_PORT=4183 CI=true pnpm exec playwright test",
    "mobile": "sh scripts/gates/mobile-swift-test.sh && sh scripts/gates/mobile-swift-build.sh && sh scripts/gates/mobile-kotlin-test.sh && sh scripts/gates/mobile-kotlin-build.sh",
    "docs": "python3 scripts/check-links.py . && sh scripts/generate-status.sh --check && python3 scripts/generate-llms.py --check && python3 scripts/check-hazard-log.py",
}


def link(path: str) -> str:
    if not (ROOT / path).exists():
        sys.exit(f"generate-llms: {path} does not exist; fix the table in scripts/generate-llms.py")
    return f"{REPO}/blob/main/{path}"


def txt() -> str:
    out = [f"# {NAME}", "", f"> {SUMMARY}", ""]
    out += [f"- {n}" for n in NOTES] + [""]
    for section, links in SECTIONS:
        out += [f"## {section}", ""]
        out += [f"- [{t}]({link(p)}): {d}" for t, p, d in links] + [""]
    out += ["## Optional", ""] + [f"- [{t}]({link(p)}): {d}" for t, p, d in OPTIONAL] + [""]
    out += ["## Commands", ""] + [f"- {k}: `{v}`" for k, v in COMMANDS.items()]
    return "\n".join(out) + "\n"


def as_json() -> str:
    def item(t, p, d):
        return {"title": t, "url": link(p), "path": p, "description": d}

    doc = {
        "name": NAME,
        "summary": SUMMARY,
        "repository": REPO,
        "status": "pre-release scaffold (M0); not for clinical use",
        "stack": STACK,
        "notes": NOTES,
        "sections": [{"name": s, "links": [item(*l) for l in links]} for s, links in SECTIONS],
        "optional": [item(*l) for l in OPTIONAL],
        "commands": COMMANDS,
    }
    return json.dumps(doc, indent=2, ensure_ascii=False) + "\n"


def main() -> None:
    outputs = {"llms.txt": txt(), "llms.json": as_json()}
    if "--check" in sys.argv:
        stale = [n for n, body in outputs.items() if not (ROOT / n).exists() or (ROOT / n).read_text() != body]
        if stale:
            sys.exit(f"{', '.join(stale)} out of date: run python3 scripts/generate-llms.py")
        print("llms.txt and llms.json are up to date")
        return
    for name, body in outputs.items():
        (ROOT / name).write_text(body)
        print(f"wrote {name} ({len(body)} bytes)")


if __name__ == "__main__":
    main()
