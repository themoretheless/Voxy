#!/usr/bin/env python3
"""Assemble desktop dependency notices locally with cargo-about and a frozen lockfile."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_TARGETS = ("aarch64-apple-darwin", "aarch64-unknown-linux-gnu",
                   "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu")


def collect(destination, targets):
    command = ["cargo", "about", "generate", "--frozen", "--config",
               str(ROOT / "tools" / "desktop-notices.toml")]
    for target in targets:
        command.extend(["--target", target])
    subprocess.run([*command, "--format", "json", "--output-file", str(destination)],
                   cwd=ROOT, check=True)


def format_report(report, targets=DEFAULT_TARGETS):
    """Keep identifiers and copyright notices. Omit local manifest and source paths."""
    packages = {item["package"]["id"]: item for item in report["crates"]}
    seen = set()
    entries = []
    for item in report["licenses"]:
        text = item["text"]
        if not text.strip() or not item["used_by"]:
            raise ValueError(f"empty license record {item['id']}")
        uses = set()
        for user in item["used_by"]:
            crate = user["crate"]
            record = packages[crate["id"]]
            seen.add(crate["id"])
            uses.add(f"{crate['name']} {crate['version']} ({record['license']})")
        entries.append((item["id"], sorted(uses), text))
    if not packages or seen != packages.keys():
        raise ValueError("missing text for one or more cargo-about packages")
    lines = ["Voxy — Rust packages and license texts",
             "This workspace inventory covers " + ", ".join(targets) + ".",
             "A particular executable may use a subset of these packages.",
             "Each package is listed with its declared license expression.",
             "Sample assets have separate LICENSE.md files.", ""]
    for spdx, users, text in sorted(entries):
        lines.extend(["=" * 72, spdx, "", *users, "", text.rstrip(), ""])
    if any(item["package"].get("name") == "epaint_default_fonts" for item in packages.values()):
        notice = ROOT / "crates/voxy_text/Hack-Regular.txt"
        lines.extend(["=" * 72, "Hack Regular (fallback for editable game fields)", "",
                      notice.read_text(encoding="utf-8").rstrip(), ""])
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--target", action="append", help="repeat to select Rust target triples")
    options = parser.parse_args()
    if options.output.exists():
        parser.error(f"output already exists: {options.output}")
    with tempfile.TemporaryDirectory() as tmp:
        report = Path(tmp) / "about.json"
        collect(report, options.target or DEFAULT_TARGETS)
        inventory = json.loads(report.read_text(encoding="utf-8"))
    text = format_report(inventory, options.target or DEFAULT_TARGETS).encode()
    with options.output.open("xb") as out:
        out.write(text)
    print(len(inventory["crates"]), "packages,", len(inventory["licenses"]), "license records,",
          hashlib.sha256(text).hexdigest())


if __name__ == "__main__":
    main()
