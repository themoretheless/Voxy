#!/usr/bin/env python3
"""Continue original VOXYSAV1 states without rounding residual angular momentum."""
import argparse
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile

if __package__:
    from .verify_transfer import compare, digest, executable, require, same_slot, segment, write_json
else:
    from verify_transfer import compare, digest, executable, require, same_slot, segment, write_json


SLOTS = Path(__file__).resolve().parents[1] / "docs/engine-status-2026-12-12/river"
END = 1800
CUT = 423


def exercise(bins, project, package, folder, start, breach):
    folder.mkdir()
    original = SLOTS / f"legacy-{start}.slot"
    stamp = digest(original)
    ticks = [start, 253, 254, 255, 301, 403, 404, 405, CUT, 554, 555,
             854, 1004, 1154, 1304, 1403, 1404, 1405, 1600, END]
    tape = dict(version=1, ticks=END, samples=ticks, viewport=[960, 540],
                watch=["breach-projectile", "wall-2-0", "wall-4-1"],
                events=[dict(tick=300, action=dict(click=[300, 500]))] if breach else [])

    def run(host, name, saved, first, last):
        script = write_json(folder / (name + ".json"), segment(tape, first, last))
        final = folder / (name + ".slot")
        mode = ["--project", project] if host == "editor" else [package, "--headless"]
        cmd = [executable(bins, host), *mode, "--replay", script, "--load", saved, "--save", final]
        process = subprocess.run(cmd, capture_output=True, timeout=900)
        (folder / (name + ".stderr")).write_bytes(process.stderr)
        require(process.returncode == 0, f"{host} {name} " + process.stderr.decode(errors="replace")[-500:])
        report = json.loads(process.stdout)
        if host == "editor":
            require(report["editor_play"] and report["authoring_restored"], "failed to restore Play")
        rows = [dict(r, step=first + r["step"]) for r in report["replay"]]
        expected = [tick for tick in ticks if first <= tick <= last]
        require([r["step"] for r in rows] == expected and [r["tick"] for r in rows] == expected,
                "unexpected checkpoint or tick")
        return rows, final

    full, end = run("player", "direct", original, start, END)
    initial, middle = run("editor", "play", original, start, CUT)
    resumed, final = run("player", "resumed", middle, CUT, END)
    compare([r for r in full if r["tick"] <= CUT], initial, "legacy to Play")
    compare([r for r in full if r["tick"] >= CUT], resumed, "legacy after transfer")
    same_slot(end, final)
    require(digest(original) == stamp, "modified old save")
    for row in full:
        tick = row["tick"]
        watch = row["watch"]
        cube = watch["breach-projectile"]
        x, y, z = cube["translation"]
        require(cube["active"] and math.isclose(x, min(-2.1 + tick / 300, 2.58), abs_tol=3e-7),
                f"unexpected x {x} at {tick}")
        require(y == 0.25 and (tick < 240 or z == 1.25), f"lost support at {tick}")
        require(watch["wall-4-1"]["active"] and watch["wall-2-0"]["active"] == (tick <= 300 or not breach),
                f"unexpected terrain at {tick}")
    require(any(full[0]["watch"]["breach-projectile"]["rotation"][:3]), "lost residual rotation")
    write_json(folder / "samples.json", full)
    return dict(start=start, end=END, breach=breach, split=CUT, observations=len(full),
                original_sha256=stamp, final_sha256=digest(end), samples_sha256=digest(folder / "samples.json"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    package = (args.reference / "river-run/game.vpak").resolve()
    report = dict(package_sha256=digest(package), runs={})
    with tempfile.TemporaryDirectory(prefix="voxy-legacy-") as scratch:
        project = Path(scratch) / "game"
        source = Path(__file__).resolve().parents[1] / "examples/reference-voxel-destruction"
        shutil.copytree(source, project, ignore=shutil.ignore_patterns(".voxy-cache"))
        for start in (244, 74, 239):
            for breach in (False, True):
                name = str(start) + ("-breach" if breach else "-idle")
                report["runs"][name] = exercise(args.bin, project, package, args.output / name, start, breach)
                write_json(args.output / "summary.json", report)
                print("passed", name, flush=True)


if __name__ == "__main__":
    main()
