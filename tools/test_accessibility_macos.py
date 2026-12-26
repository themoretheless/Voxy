#!/usr/bin/env python3
"""Verify native Voxy windows with a PID-scoped macOS Accessibility probe."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

if __package__:
    from .accessibility_fixture import check_render_log, create
else:
    from accessibility_fixture import check_render_log, create


BUNDLES = {"sky-relay": "Sky Relay", "river-run": "River Run", "atelier": "Atelier"}


def run_one(args, game, host, probe):
    folder = args.output / f"{game}-{host}"
    folder.mkdir()
    if args.distribution and host == "player" and game in BUNDLES:
        # Omit the project argument. This checks automatic discovery of the
        # signed game's own resource directory from a different working directory.
        player = args.distribution / (BUNDLES[game] + ".app") / "Contents/MacOS/voxy_player"
        command = [player, "--width", "1024", "--height", "768"]
    else:
        command = create(args.bin, folder, game, host, args.reference)
    env = dict(os.environ, HOME=str(folder), XDG_DATA_HOME=str(folder / "data"))
    if host == "editor":
        env["VOXY_EDITOR_LIVE_DIR"] = str(folder / "live")
    with (folder / "window.log").open("wb") as log, subprocess.Popen(
            command, cwd=folder, env=env, stdout=log, stderr=log) as process:
        try:
            with (folder / "results.log").open("wb") as results:
                subprocess.run([probe, str(process.pid), host, game],
                               cwd=folder, timeout=300, check=True, stdout=results, stderr=results)
            lines = (folder / "results.log").read_text().splitlines()
            if not lines or lines[-1] != f"PASS {game} {host}" or process.poll() is not None:
                raise RuntimeError("incomplete AX session")
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
    check_render_log(folder)
    print(game, host, len(lines), "checks", flush=True)
    return dict(host=host, game=game, checks=lines, executable_sha256=hashlib.sha256(
        command[0].read_bytes()).hexdigest())


def main():
    if sys.platform != "darwin":
        raise SystemExit("Requires macOS with an authorized Accessibility client.")
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--bin", type=Path)
    source.add_argument("--distribution", type=Path, help="directory with the four signed .app bundles")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--probe", type=Path)
    parser.add_argument("--games", nargs="+", choices=["sky-relay", "river-run", "atelier", "fields"],
                        default=["fields", "sky-relay", "river-run", "atelier"])
    parser.add_argument("--hosts", nargs="+", choices=["editor", "player"], default=["player", "editor"])
    args = parser.parse_args()
    args.output = args.output.resolve()
    if args.distribution:
        if args.reference:
            parser.error("--distribution uses the bundled projects")
        args.distribution = args.distribution.resolve(strict=True)
        args.bin = args.distribution / "Voxy.app/Contents/MacOS"
        for name in ["Voxy", *BUNDLES.values()]:
            subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "--deep",
                            args.distribution / (name + ".app")], check=True)
    args.bin = args.bin.resolve(strict=True)
    if args.reference:
        args.reference = args.reference.resolve()
    args.output.mkdir(parents=True)
    if args.probe:
        probe = args.probe.resolve(strict=True)
    else:
        probe = args.output / "probe"
        subprocess.run(["swiftc", Path(__file__).with_suffix(".swift"), "-o", probe], check=True)
    report = dict(hosts={host: hashlib.sha256((args.bin / ("voxy_" + host)).read_bytes()).hexdigest()
                         for host in args.hosts}, sessions=[])
    for game in args.games:
        for host in args.hosts:
            report["sessions"].append(run_one(args, game, host, probe))
            (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
