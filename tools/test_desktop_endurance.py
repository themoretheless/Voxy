#!/usr/bin/env python3
"""Check late collisions, activation and interprocess slots beyond short game tapes."""
import argparse
import math
import shutil
import tempfile
from pathlib import Path

if __package__:
    from .qualify_desktop import GAMES, read_tape, require, write_json
    from .verify_transfer import verify_transfer
else:
    from qualify_desktop import GAMES, read_tape, require, write_json
    from verify_transfer import verify_transfer


def cases():
    for game in GAMES:
        tape = read_tape(game)
        tape.update(events=[], samples=[0, 1, 120, 239, 240, 253, 254, 255, 403, 404, 405,
                                       554, 555, 854, 1154, 1403, 1404, 1405, 1600, 1800],
                    ticks=1800)
        if game == "river-run":
            tape["watch"].append("breach-projectile")
            tape["ticks"] = 3600
            tape["samples"] += [2400, 3600]
        yield game, game, tape, 253
        if game == "river-run":
            for label, actions, cut in [
                ("breach", [(43, 300), (54, 470)], 404),
                ("repair", [(150, 300), (237, 470), (290, 663)], 254),
            ]:
                events = [dict(tick=tick, action=dict(click=[x, 500])) for tick, x in actions]
                samples = sorted(set(tape["samples"][:20] + [t+1 for t, _ in actions]))
                yield game, game+"-"+label, dict(tape, events=events, samples=samples, ticks=1800), cut

            restart = read_tape(game)
            require(restart["events"][-1]["tick"] == 168, "review the reset tick")
            restart.update(ticks=1800, watch=["breach-projectile"],
                           samples=[169, 170, 173, 422, 423, 424, 573, 723, 1572, 1573, 1574, 1800])
            yield game, "river-run-reset", restart, 423


def verify_cube(samples, name):
    reset = 169 if name == "river-run-reset" else 0
    points = {s["step"]: s["watch"]["breach-projectile"] for s in samples}
    for tick, point in points.items():
        require(point and point["active"], f"{name} lost the cube at {tick}")
        x, y, z = point["translation"]
        require(point["rotation"] == [0, 0, 0, 1], f"{name} spurious torque at {tick}")
        # Authored 0.5 m cube starts at -2.1. The side rail is at 2.95
        # with half-width 0.12. No friction, unit time step of 1/60 s.
        expected = min(-2.1 + (tick - reset) * .2 / 60, 2.95 - .12 - .25)
        require(math.isclose(x, expected, abs_tol=3e-7), f"{name} incorrect position at {tick}")
        if tick - reset >= 240:
            require([y, z] == [.25, 1.25], f"{name} lost support at {tick}")
    require(points[reset + 1404] == points[max(points)], f"{name} drift at rest")
    if name in ("river-run-breach", "river-run-repair"):
        wall = {s["step"]: s["watch"]["wall-2-0"]["active"] for s in samples}
        require(not wall[253] and wall[max(points)] == name.endswith("repair"),
                f"{name} incorrect wall state")
    return points[max(points)]["translation"]


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--bin", type=Path, required=True)
    args.add_argument("--reference", type=Path, required=True, help="qualify_desktop.py output")
    args.add_argument("--output", type=Path, required=True)
    args.add_argument("--case", action="append", choices=[label for _, label, _, _ in cases()])
    opts = args.parse_args()
    opts.output.mkdir(parents=True)
    results = {}
    for game, name, tape, cut in cases():
        if opts.case and name not in opts.case:
            continue
        package = opts.reference / game / "game.vpak"
        with tempfile.TemporaryDirectory(prefix="voxy-endurance-") as directory:
            project = Path(directory) / "game"
            source = Path(__file__).resolve().parents[1] / "examples" / GAMES[game][0]
            shutil.copytree(source, project, ignore=shutil.ignore_patterns(".voxy-cache"))
            rows, report = verify_transfer(opts.bin, project, package, tape, cut, opts.output / name)
        require([r["tick"] for r in rows] == tape["samples"], f"{name} missed ticks")
        if game == "river-run":
            report["end_m"] = verify_cube(rows, name)
        results[name] = report
        write_json(opts.output / "summary.json", results)
        print("passed", name, report["ticks"], report["observations"], flush=True)


if __name__ == "__main__":
    main()

