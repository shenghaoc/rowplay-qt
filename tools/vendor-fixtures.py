#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Vendor the golden parity fixtures from a rowplay-studio checkout.

Usage: tools/vendor-fixtures.py <rowplay-studio-checkout>

Copies Tests/RowPlayCoreTests/Fixtures/*.json (plus Concept2/*) into
tests/fixtures/, then rewrites tests/fixtures/manifest.json with the SHA-256 of
every file and the source commit (read from the checkout's git HEAD).

Only plain copies of Studio's files belong here: nothing in tests/fixtures/ is
produced by executing rowplay's code (ADR 0020).
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import shutil
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
DEST = REPO / "tests" / "fixtures"

# The golden fixtures are only reproducible from the rowplay-studio commit
# pinned in docs/source-map.md; the default reference checkout must be at it
# before vendoring (a stale
# checkout silently re-vendors reverted fixtures, and only the manifest's
# recorded commit would show it).
PINNED_STUDIO_COMMIT = "3d406a5b7677372de35fb0817c7133a2589c6564"
DEFAULT_STUDIO = REPO / "reference" / "rowplay-studio"
FILES = [
    "duration-band-parity.json",
    "performance-predictor-parity.json",
    "stroke-pose-parity.json",
    "replay-race-gap-parity.json",
    "replay-race-result-parity.json",
    "replay-rival-sources-parity.json",
    "Concept2/REDACTION.md",
    "Concept2/rower-steady.fixture.json",
    "Concept2/rower-interval.fixture.json",
    "Concept2/ski-steady.fixture.json",
    "Concept2/bike-steady.fixture.json",
]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    studio = pathlib.Path(sys.argv[1]).resolve()
    if studio == DEFAULT_STUDIO:
        head = subprocess.check_output(
            ["git", "-C", str(studio), "rev-parse", "HEAD"], text=True
        ).strip()
        if head != PINNED_STUDIO_COMMIT:
            print(
                f"reference/rowplay-studio is at {head}, expected the pinned "
                f"{PINNED_STUDIO_COMMIT}.\nCheck out the pinned commit "
                "(docs/source-map.md) or update the pin in this script.",
                file=sys.stderr,
            )
            return 1
    else:
        print(
            f"note: vendoring from {studio}; skipping the pinned-studio guard "
            f"(expected {DEFAULT_STUDIO} at {PINNED_STUDIO_COMMIT} per docs/source-map.md).",
            file=sys.stderr,
        )
    src = studio / "Tests" / "RowPlayCoreTests" / "Fixtures"
    commit = subprocess.check_output(["git", "-C", str(studio), "rev-parse", "HEAD"], text=True).strip()
    entries = []
    for rel in FILES:
        source = src / rel
        target = DEST / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        data = target.read_bytes()
        entries.append(
            {
                "path": rel,
                "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
                "source": {
                    "repository": "https://github.com/shenghaoc/rowplay-studio",
                    "commit": commit,
                    "path": f"Tests/RowPlayCoreTests/Fixtures/{rel}",
                },
            }
        )
    entries.sort(key=lambda e: e["path"])
    manifest = {
        "schema": "rowplay-qt.fixtures.manifest.v1",
        "description": "Golden parity fixtures vendored from rowplay-studio. Regenerate with tools/vendor-fixtures.py.",
        "fixtures": entries,
    }
    (DEST / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"vendored {len(entries)} fixtures from {commit}; update tests/fixtures/PROVENANCE.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
