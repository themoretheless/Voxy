#!/usr/bin/env python3
"""Verify (and optionally fetch) the CC0 We Are Beautiful scan base.

Usage:
  python3 tools/photoreal-anatomy/fetch_we_are_beautiful_scans.py --check
  python3 tools/photoreal-anatomy/fetch_we_are_beautiful_scans.py --fetch

The three STL files live in assets/anatomy/we-are-beautiful/ and are CC0 1.0
(see that directory's README.md). The script downloads only from
upload.wikimedia.org and verifies byte size and SHA-256 before accepting bytes.
"""
from __future__ import annotations

import argparse
import hashlib
import pathlib
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEST = ROOT / "assets" / "anatomy" / "we-are-beautiful"

FILES = [
    {
        "name": "865997-VSNN-1_surface.stl",
        "bytes": 1_776_584,
        "sha256": "10a0466ac7e22e07a642c1e537050ea0a9b41a999dd2a67e73779a6364e5998f",
        "url": "https://upload.wikimedia.org/wikipedia/commons/2/21/We_Are_Beautiful_%E2%80%93_865997-VSNN-1_%E2%80%93_surface.stl",
    },
    {
        "name": "289574-VLNN-1_surface.stl",
        "bytes": 2_846_934,
        "sha256": "eb6fbbe5676d26ddbd7cde4cbdf72a1adc404f579c207f560dda1051f58fe9e0",
        "url": "https://upload.wikimedia.org/wikipedia/commons/d/d2/We_Are_Beautiful_%E2%80%93_289574-VLNN-1_%E2%80%93_surface.stl",
    },
    {
        "name": "865997-BSNN-1_surface.stl",
        "bytes": 4_842_484,
        "sha256": "1e763e25983c8b7e984081db0dac63a05e52bb7e3dfb7bedb8b532a3f35c27c6",
        "url": "https://upload.wikimedia.org/wikipedia/commons/2/21/We_Are_Beautiful_%E2%80%93_865997-BSNN-1_%E2%80%93_surface.stl",
    },
]

USER_AGENT = "VoxyPhotorealResearch/1.0 (local art-asset provenance check)"


def check_file(entry: dict) -> str | None:
    path = DEST / entry["name"]
    if not path.exists():
        return f"missing: {path}"
    data = path.read_bytes()
    if len(data) != entry["bytes"]:
        return f"{entry['name']}: size {len(data)} != {entry['bytes']}"
    digest = hashlib.sha256(data).hexdigest()
    if digest != entry["sha256"]:
        return f"{entry['name']}: sha256 {digest} != {entry['sha256']}"
    return None


def fetch(entry: dict) -> None:
    path = DEST / entry["name"]
    if path.exists() and check_file(entry) is None:
        print(f"ok {entry['name']}")
        return
    req = urllib.request.Request(entry["url"], headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=120) as response:
        data = response.read(entry["bytes"] + 1)
    if len(data) != entry["bytes"]:
        raise SystemExit(f"{entry['name']}: downloaded {len(data)} bytes, expected {entry['bytes']}")
    digest = hashlib.sha256(data).hexdigest()
    if digest != entry["sha256"]:
        raise SystemExit(f"{entry['name']}: sha256 {digest} != {entry['sha256']}")
    DEST.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    print(f"fetched {entry['name']} ({len(data)} bytes)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="download missing files")
    parser.add_argument("--check", action="store_true", help="verify local files only")
    args = parser.parse_args()
    errors = []
    for entry in FILES:
        if args.fetch:
            fetch(entry)
        else:
            problem = check_file(entry)
            if problem:
                errors.append(problem)
            else:
                print(f"ok {entry['name']}")
    for problem in errors:
        print(problem, file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
