#!/usr/bin/env python3
"""Exchange real saves between two desktop installs and replay the same next ticks."""
import argparse
import json
import shutil
import subprocess
from pathlib import Path

if __package__:
    from .test_desktop_endurance import cases as endurance_cases
    from .test_retarget_desktop import ANIMATIONS
    from .verify_transfer import digest, executable, require, same_slot, write_json
else:
    from test_desktop_endurance import cases as endurance_cases
    from test_retarget_desktop import ANIMATIONS
    from verify_transfer import digest, executable, require, same_slot, write_json


def cases(rigs, legacy, reference, endurance=None, graph=None, dynamics=None):
    catalogue = {"catalogue-" + p.stem: p for p in ANIMATIONS.rglob("*.vpak")}
    expected = set(catalogue) | {"rigid-root", "retarget-rigid"} | {
        f"{clip}-{target}" for clip in ("step", "jump", "landing") for target in ("authored", "retarget")
    }
    report = json.loads((rigs / "summary.json").read_bytes())
    require(set(report) == expected, "run test_retarget_desktop.py with --catalogue")
    for name in sorted(expected):
        package = catalogue.get(name, rigs / (name + ".vpak"))
        yield name, package, rigs / (name + "-transfer") / "direct.slot", report[name]

    river = json.loads((legacy / "summary.json").read_bytes())
    expected = {f"{start}-{mode}" for start in (74, 239, 244) for mode in ("idle", "breach")}
    require(set(river["runs"]) == expected, "incomplete legacy River Run results")
    for name in sorted(expected):
        yield ("river-" + name, reference / "river-run" / "game.vpak", legacy / name / "direct.slot",
               dict(river["runs"][name], package_sha256=river["package_sha256"]))

    if endurance:
        games = json.loads((reference / "report.json").read_bytes())["projects"]
        runs = json.loads((endurance / "summary.json").read_bytes())
        long_sessions = list(endurance_cases())
        require(set(games) == {game for game, *_ in long_sessions}, "incomplete desktop projects")
        require(set(runs) == {name for _, name, *_ in long_sessions}, "incomplete long sessions")
        for game, report in sorted(games.items()):
            folder = reference / game
            for label, file, stamp in (
                ("checkpoint", "pause.slot", report["portable_checkpoint"]["sha256"]),
                ("final", "uninterrupted.slot", report["slot_sha256"]),
            ):
                yield (f"game-{game}-{label}", folder / "game.vpak", folder / file,
                       dict(package_sha256=report["package_sha256"], final_sha256=stamp))
        for game, name, tape, cut in long_sessions:
            run = runs[name]
            require(run["ticks"] == tape["ticks"] and run["split"] == cut, f"{name} wrong replay")
            package = reference / game / "game.vpak"
            yield (f"long-{name}-checkpoint", package, endurance / name / "player-cut.slot",
                   dict(package_sha256=run["package_sha256"], final_sha256=run["checkpoint_sha256"]))
            yield f"long-{name}-final", package, endurance / name / "direct.slot", run

    def checkpoints(label, root, package, pause, summary):
        for part, save, key in (("paused", pause, "interrupted_slot"), ("final", "direct.slot", "final_slot")):
            yield (label + "-" + part, root / package, root / save,
                   dict(package_sha256=summary["package"], final_sha256=summary[key]))

    if graph:
        fade = json.loads((graph / "summary.json").read_bytes())
        yield from checkpoints("graph", graph, "graph.vpak", "player-pause.slot", fade)
    if dynamics:
        physics = json.loads((dynamics / "summary.json").read_bytes())
        yield from checkpoints("physics", dynamics, "physics.vpak", "player-cut.slot", physics)
        yield from checkpoints("assembly", dynamics / "assembly", "assembly.vpak", "player-cut.slot",
                               physics["assembly"])
        yield from checkpoints("switch", dynamics / "switches", "switch.vpak", "player-start.slot",
                               physics["switches"])


def continue_game(player, package, save, dest, ticks):
    stamp = digest(save)
    previous = json.loads(save.read_bytes()[40:])
    command = [player, package, "--headless", "--ticks", str(ticks), "--load", save, "--save", dest]
    result = subprocess.run(command, capture_output=True, timeout=300)
    require(result.returncode == 0, f"{save}: {result.stderr.decode(errors='replace')[-800:]}")
    body = json.loads(dest.read_bytes()[40:])
    require(digest(save) == stamp, f"{save} changed during replay")
    require(body["project"] == previous["project"] and body["ticks"] == previous["ticks"] + ticks,
            f"{save} did not advance by {ticks} ticks")


def exercise(args):
    player = executable(args.bin, "player")
    out = args.output.resolve()
    out.mkdir(parents=True)
    peer = None
    if args.peer:
        peer = json.loads((args.peer / "summary.json").read_bytes())
        require(peer["ticks"] == args.ticks, "peer tick count differs")
    report = {}
    saves = cases(args.rigs, args.legacy, args.reference, args.endurance, args.graph, args.dynamics)
    for name, package, source, expected in saves:
        require(digest(package) == expected["package_sha256"], f"{name} package changed")
        require(digest(source) == expected["final_sha256"], f"{name} local save changed")
        initial, resumed = out / (name + ".slot"), out / (name + ".resumed.slot")
        shutil.copyfile(source, initial)
        selected = args.peer / initial.name if peer else initial
        continue_game(player, package, selected, resumed, args.ticks)
        if peer:
            same_slot(selected, initial)
            same_slot(args.peer / resumed.name, resumed)
        report[name] = dict(package_sha256=digest(package), input_sha256=digest(initial),
                            resumed_sha256=digest(resumed))
    if peer:
        require(report == peer["cases"], "peer manifest differs")
    if args.expected:
        expected = json.loads(args.expected.read_bytes())
        require(args.ticks == expected["ticks"], "different reference duration")
        changed = sorted(k for k in report.keys() | expected["cases"].keys()
                         if report.get(k) != expected["cases"].get(k))
        for name in changed:
            print(f"{name}: expected {expected['cases'].get(name)}, got {report.get(name)}", flush=True)
        require(not changed, f"portable checkpoint reference differs for {changed}")
    write_json(out / "summary.json", dict(player_sha256=digest(player), ticks=args.ticks,
                                           peer_verified=bool(peer), cases=report))
    print(f"Resumed {len(report)} saves for {args.ticks} ticks, verified peer = {bool(peer)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("bin", "rigs", "legacy", "reference", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--graph", type=Path, help="include a graph with an interrupted transition")
    parser.add_argument("--dynamics", type=Path, help="include flight, spring and scene switch checkpoints")
    parser.add_argument("--endurance", type=Path, help="include desktop and long-session saves")
    parser.add_argument("--expected", type=Path, help="compare digests with a qualified reference run")
    parser.add_argument("--peer", type=Path, help="output of this check from another platform")
    parser.add_argument("--ticks", type=int, default=30)
    args = parser.parse_args()
    require(args.ticks > 0, "expected positive tick count")
    exercise(args)


if __name__ == "__main__":
    main()
