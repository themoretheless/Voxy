#!/usr/bin/env python3
"""Synchronize the photoreal-anatomy evidence manifest without duplicating entries."""
from __future__ import annotations

import argparse
from copy import deepcopy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs" / "photoreal-anatomy-2026-12-16"
FOLLOWUP_FILES = (
    "photoreal-pass-106-dense-hair.md",
    "photoreal-pass-107-clumped-hair.md",
    "comparison_vulva_pass107_clumped_hair.png",
    "photoreal-pass-108-baked-hair.md",
    "comparison_vulva_pass108_hair.png",
    "photoreal-pass-109-candidates-board.md",
)
INTEGRATION_NOTE = (
    "; integrated dense/clumped/baked scan-hair follow-ups and candidates board (2026-12-21)"
)
PASS_110 = {
    "files": [
        "photoreal-pass-110-baked-4096-wide.md",
        "comparison_breast_pass101_baked4096_wide.png",
        "scan_breast_pass101_baked4096_wide.png",
    ],
    "note": (
        "BSNN wide render from the 4096² baked set: MAE 0.983, PSNR 41.614 dB, "
        "SSIM 0.9820 against pass 99 wide; heuristic look-dev, not a new best-of"
    ),
}


def synchronized_report(current: dict, docs: Path) -> dict:
    report = deepcopy(current)
    report["schema"] = "voxy.photoreal_anatomy_lookdev.v110"
    passes = report["passes"]
    integration = passes["pass_107_scan_pbr_integration"]
    integration["files"] = list(dict.fromkeys([*integration["files"], *FOLLOWUP_FILES]))
    base_note = integration["note"].split(INTEGRATION_NOTE)[0].rstrip()
    integration["note"] = base_note + INTEGRATION_NOTE
    passes["pass_110_baked_4096_wide"] = deepcopy(PASS_110)
    artifacts = {}
    for path in sorted(docs.iterdir(), key=lambda item: item.name):
        if not path.is_file() or path.name == "report.json":
            continue
        data = path.read_bytes()
        artifacts[path.name] = {
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        }
    report["artifacts"] = artifacts
    return report


def encoded(report: dict) -> bytes:
    return (json.dumps(report, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def synchronize(docs: Path = DOCS, check: bool = False) -> tuple[bool, dict]:
    path = docs / "report.json"
    before = path.read_bytes()
    report = synchronized_report(json.loads(before), docs)
    after = encoded(report)
    changed = before != after
    if check:
        if changed:
            raise RuntimeError(f"{path} is stale; run tools/sync_photoreal_report.py")
    elif changed:
        temporary = path.with_suffix(".json.tmp")
        temporary.write_bytes(after)
        temporary.replace(path)
    return changed, report


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if stale; never write files")
    args = parser.parse_args()
    try:
        changed, report = synchronize(check=args.check)
    except (KeyError, OSError, RuntimeError, json.JSONDecodeError) as error:
        raise SystemExit(f"sync_photoreal_report: {error}") from error
    state = "stale" if args.check and changed else "checked" if args.check else "updated" if changed else "unchanged"
    print(
        f"{state}: schema={report['schema']} passes={len(report['passes'])} "
        f"artifacts={len(report['artifacts'])}"
    )


if __name__ == "__main__":
    main()
