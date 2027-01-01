#!/usr/bin/env python3
"""Check a Trivy JSON vulnerability report for coverage, blocking findings, and expiring exceptions.

Rules (spec/containerization-with-podman):
1. Coverage guard: reject empty/missing `Results`, or image scans with zero detected packages
   (`--require-packages`), so a misconfigured scan never reads as "zero vulnerabilities".
2. Block any fixable HIGH or CRITICAL vulnerability (`FixedVersion` non-empty).
3. Block any known exploited vulnerability (KEV), from `--kev <json>` (CISA-style
   `{"vulnerabilities": [{"cveID": "..."}]}`). A list that is named and is missing, unreadable or empty fails.
4. Exceptions in `governance/container-vulnerability-exceptions.csv` must have non-empty
   `id,image,reason,owner,mitigation,expires` and `expires` must be a valid future ISO date
   at most 190 days from today.
5. Unfixed HIGH/CRITICAL findings without KEV are reported for review and do not fail the gate.
"""

import argparse
import csv
import datetime as dt
import json
import sys


MAX_EXCEPTION_DAYS = 190
REQUIRED_COLUMNS = ("id", "image", "reason", "owner", "mitigation", "expires")


def load_exceptions(path, today):
    active = {}
    problems = []
    if not path:
        return active, problems
    try:
        with open(path, encoding="utf-8", newline="") as fh:
            reader = csv.DictReader(fh)
            missing = [c for c in REQUIRED_COLUMNS if c not in (reader.fieldnames or [])]
            if missing:
                return {}, [f"exceptions file missing columns: {', '.join(missing)}"]
            for idx, row in enumerate(reader, start=2):
                vid = (row.get("id") or "").strip()
                image = (row.get("image") or "").strip()
                if not vid and not image:
                    continue
                for col in REQUIRED_COLUMNS:
                    if not (row.get(col) or "").strip():
                        problems.append(f"exceptions row {idx}: empty {col}")
                expires_raw = (row.get("expires") or "").strip()
                try:
                    expires = dt.date.fromisoformat(expires_raw)
                except ValueError:
                    problems.append(f"exceptions row {idx}: invalid date '{expires_raw}'")
                    continue
                if expires < today:
                    problems.append(f"exceptions row {idx}: exception {vid} expired on {expires_raw}")
                    continue
                if (expires - today).days > MAX_EXCEPTION_DAYS:
                    problems.append(
                        f"exceptions row {idx}: exception {vid} expires in more than {MAX_EXCEPTION_DAYS} days"
                    )
                    continue
                active[(vid, image)] = row
    except FileNotFoundError:
        return {}, []
    return active, problems


def load_kev(path):
    if not path:
        return set()
    with open(path, encoding="utf-8") as fh:
        data = json.load(fh)
    if isinstance(data, dict) and isinstance(data.get("vulnerabilities"), list):
        return {str(v.get("cveID", "")).strip() for v in data["vulnerabilities"] if v.get("cveID")}
    if isinstance(data, list):
        return {str(x).strip() for x in data if x}
    raise ValueError(f"unsupported KEV JSON shape in {path}")


def check_report(report, image_label, exceptions, kev_ids, require_packages):
    results = report.get("Results")
    if not isinstance(results, list) or not results:
        return False, ["coverage check failed: report has no Results"], []

    pkg_count = 0
    blocking = []
    review = []

    for res in results:
        pkgs = res.get("Packages") or []
        pkg_count += len(pkgs)
        for vuln in res.get("Vulnerabilities") or []:
            vid = (vuln.get("VulnerabilityID") or "").strip()
            severity = (vuln.get("Severity") or "").upper()
            fixed = (vuln.get("FixedVersion") or "").strip()
            pkg = vuln.get("PkgName") or "?"
            is_kev = vid in kev_ids

            if (vid, image_label) in exceptions or (vid, "*") in exceptions:
                review.append(f"EXCEPTION {vid} ({severity}) in {pkg}")
                continue

            if is_kev:
                blocking.append(f"KEV {vid} ({severity}) in {pkg} (fixed: {fixed or 'none'})")
            elif severity in ("HIGH", "CRITICAL") and fixed:
                blocking.append(f"FIXABLE {severity} {vid} in {pkg} (fixed: {fixed})")
            elif severity in ("HIGH", "CRITICAL"):
                review.append(f"UNFIXED {severity} {vid} in {pkg}")

    if require_packages and pkg_count == 0:
        return False, ["coverage check failed: 0 packages inventoried (pass --list-all-pkgs to trivy)"], review

    return len(blocking) == 0, blocking, review


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("report", help="Path to Trivy JSON report")
    ap.add_argument("--image", default="*", help="Image label matched against exceptions CSV")
    ap.add_argument(
        "--exceptions",
        default="governance/container-vulnerability-exceptions.csv",
        help="Path to expiring exceptions CSV",
    )
    ap.add_argument("--kev", default=None, help="Optional KEV JSON feed")
    ap.add_argument(
        "--no-require-packages",
        action="store_true",
        help="Allow reports with 0 inventoried packages (for non-image scans only)",
    )
    ap.add_argument("--today", default=None, help="Override UTC date YYYY-MM-DD (for tests)")
    args = ap.parse_args()

    today = dt.date.fromisoformat(args.today) if args.today else dt.datetime.now(dt.timezone.utc).date()
    exceptions, exc_problems = load_exceptions(args.exceptions, today)
    if exc_problems:
        for p in exc_problems:
            print(f"check-vuln-scan: {p}", file=sys.stderr)
        return 1

    with open(args.report, encoding="utf-8") as fh:
        report = json.load(fh)
    try:
        kev_ids = load_kev(args.kev)
    except (OSError, ValueError) as err:
        print(f"check-vuln-scan: the known-exploited list cannot be read: {err}", file=sys.stderr)
        return 1
    if args.kev is not None and not kev_ids:
        print("check-vuln-scan: the known-exploited list is empty", file=sys.stderr)
        return 1

    ok, blocking, review = check_report(
        report,
        args.image,
        exceptions,
        kev_ids,
        require_packages=not args.no_require_packages,
    )
    for line in review:
        print(f"check-vuln-scan: review: {line}")
    if not ok:
        for line in blocking:
            print(f"check-vuln-scan: BLOCK: {line}", file=sys.stderr)
        return 1
    print(f"check-vuln-scan: {args.image} ok ({len(review)} review/exception item(s), 0 blocking)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
