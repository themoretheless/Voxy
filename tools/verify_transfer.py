"""Verify independent hosts and save continuation on an immutable package."""
import json
import os
from pathlib import Path
import subprocess

if __package__:
    from .qualify_desktop import compare, digest, require, same_slot, segment, write_json
else:
    from qualify_desktop import compare, digest, require, same_slot, segment, write_json


def executable(folder, name):
    return (Path(folder) / ("voxy_" + name + (".exe" if os.name == "nt" else ""))).resolve()


def verify_transfer(bin_dir, project, package, tape, cut, output, timeout=300):
    """Both hosts drive the full scene, then exchange slots across processes."""
    output.mkdir(parents=True)
    require(0 < cut < tape["ticks"] and cut in tape["samples"], "unobserved split")
    modes = {
        "editor": [executable(bin_dir, "editor"), "--project", project.resolve()],
        "player": [executable(bin_dir, "player"), package.resolve(), "--headless"],
    }

    def run(host, name, start, end, saved=None):
        path = write_json(output / (name + ".json"), segment(tape, start, end))
        final = output / (name + ".slot")
        extra = ["--load", saved] if saved is not None else []
        command = [*modes[host], "--replay", path, *extra, "--save", final]
        process = subprocess.run(command, capture_output=True, timeout=timeout)
        if process.stderr:
            (output / (name + ".stderr")).write_bytes(process.stderr)
        require(process.returncode == 0, f"{name} exit {process.returncode} "
                + process.stderr.decode(errors="replace")[-1000:])
        report = json.loads(process.stdout)
        samples = report["replay"]
        expected = sorted(set([s for s in tape["samples"] if start <= s <= end] + [end]))
        require([s["step"] for s in samples] == [s-start for s in expected], f"{name} samples")
        if host == "editor":
            require(report["editor_play"] and report["authoring_restored"], "failed to restore Play")
        write_json(output / (name + "-samples.json"), samples)
        return samples, final

    full, final = run("player", "direct", 0, tape["ticks"])
    play, editor_slot = run("editor", "play", 0, tape["ticks"])
    compare(full, play, "player and Play")
    same_slot(final, editor_slot)
    before = [s for s in full if s["step"] <= cut]
    after = [dict(s, step=s["step"]-cut) for s in full if s["step"] >= cut]
    prefixes = {}
    for host in modes:
        rows, slot = run(host, host + "-cut", 0, cut)
        compare(before, rows, host + " before transfer")
        prefixes[host] = slot
    same_slot(prefixes["editor"], prefixes["player"])
    for host, source in [("editor", "player"), ("player", "editor")]:
        rows, slot = run(host, host + "-resumed", cut, tape["ticks"], prefixes[source])
        compare(after, rows, host + " after transfer")
        same_slot(final, slot)
    evidence = dict(ticks=tape["ticks"], observations=len(full), split=cut, directions=2,
                    package_sha256=digest(package), checkpoint_sha256=digest(prefixes["editor"]),
                    final_sha256=digest(final))
    return full, evidence

