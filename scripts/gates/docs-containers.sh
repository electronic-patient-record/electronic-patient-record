#!/bin/sh
# Gate docs-containers (LC-3): verify containerization rules, vulnerability scan checker, and release bundle signing.
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
python3 "$root/scripts/check-containerization.py"
sh "$root/scripts/test_containerization.sh"
