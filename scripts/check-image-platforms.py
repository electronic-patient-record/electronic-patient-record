#!/usr/bin/env python3
"""Check that a joined image holds exactly the images that were started, one for each platform (LC-28).

    skopeo inspect --raw docker://... | python3 scripts/check-image-platforms.py <directory>...

Each directory is what `release-platform.sh build` kept: `platform` and `digest`.
"""

import json
import sys
from pathlib import Path


def main(directories):
    expected = {}
    for name in directories:
        kept = Path(name)
        platform = (kept / "platform").read_text().strip()
        if platform in expected:
            sys.exit(f"check-image-platforms: two images for {platform}")
        expected[platform] = (kept / "digest").read_text().strip()
    held = [
        (m.get("platform", {}).get("architecture"), m.get("digest"))
        for m in json.load(sys.stdin).get("manifests", [])
    ]
    if not expected or sorted(held, key=str) != sorted(expected.items()):
        sys.exit(f"check-image-platforms: the image holds {held}, and these were started: {expected}")
    print("check-image-platforms: " + ", ".join(f"{p} {d}" for p, d in sorted(expected.items())))


if __name__ == "__main__":
    main(sys.argv[1:])
