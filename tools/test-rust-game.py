#!/usr/bin/env python3
"""Build the Rust starter out of tree and compare source and portable runs."""

import argparse
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

CREATE = Path(__file__).resolve().with_name("create-rust-game.py")
SCHEMA = "outside.move.v1"


def run(cwd, *args, reject=False):
    result = subprocess.run(args, cwd=cwd, text=True, capture_output=True, timeout=90)
    if result.returncode != (1 if reject else 0):
        raise RuntimeError(f"{args} exited {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def state(stdout):
    if "GAME CHECK PASS ticks=120 " not in stdout:
        raise RuntimeError(f"did not finish 120 ticks: {stdout}")
    line, = (line for line in stdout.splitlines() if line.startswith("GAME STATE "))
    scene = json.loads(line.removeprefix("GAME STATE "))
    triangle, = scene["objects"]
    if triangle["id"] != "triangle" or not math.isclose(triangle["translation"][0], 2, abs_tol=1e-4):
        raise RuntimeError(f"application behavior did not move the triangle: {triangle}")
    return scene


def exercise(root, project, binary):
    descriptor = project / "project.voxy"
    expected = state(run(root, binary, "--check", descriptor))
    if "HOST BEHAVIOR CHECKPOINT PASS" not in run(root, binary, "--behavior-check", descriptor):
        raise RuntimeError("application checkpoint codec was not exercised")

    portable = root / "Portable Game"
    portable.mkdir()
    package = portable / "game.vpak"
    player = portable / ("voxy_game.exe" if os.name == "nt" else "voxy_game")
    shutil.copy2(binary, player)
    run(root, binary, "--build", descriptor, package)
    saved = package.read_bytes()
    run(root, binary, "--build", descriptor, package, reject=True)
    if package.read_bytes() != saved:
        raise RuntimeError("duplicate export changed the package")
    if set(json.loads(saved)["entries"]) != {
        "__voxy_game.json", "project.voxy", "main.scene.json", "assets.json", "triangle.obj"
    }:
        raise RuntimeError("unexpected resource closure")

    mac = sys.platform == "darwin"
    bundle = root / ("Rust Player.app" if mac else "Rust Player.portable")
    run(root, binary, "--bundle", package, bundle)
    run(root, binary, "--bundle", package, bundle, reject=True)
    distribution = root / ("Moved Player.app" if mac else "Moved Player.portable")
    bundle.rename(distribution)
    exe = "voxy_player.exe" if os.name == "nt" else "voxy_player"
    runtime = (distribution / "Contents/MacOS" if mac else distribution) / exe
    game = (distribution / "Contents/Resources" if mac else distribution) / "game.vpak"
    if game.read_bytes() != saved or not runtime.is_file():
        raise RuntimeError("bundle was not built from the verified host and game package")
    if mac:
        run(root, "/usr/bin/codesign", "--verify", "--strict", distribution)
    elif runtime.read_bytes() != binary.read_bytes():
        raise RuntimeError("export used a different game host")

    scene = project / "main.scene.json"
    doc = json.loads(scene.read_text(encoding="utf-8"))
    doc["objects"][0]["components"][SCHEMA]["speed"] = 11
    scene.write_text(json.dumps(doc), encoding="utf-8")
    run(root, binary, "--check", descriptor, reject=True)
    project.rename(root / "unavailable")
    # A host built inside the project moved with it. CARGO_TARGET_DIR puts it elsewhere.
    if binary.is_relative_to(project):
        binary = root / "unavailable" / binary.relative_to(project)
    if state(run(root, runtime, "--embedded-game-check")) != expected:
        raise RuntimeError("relocated compiled host changed the application behavior")
    for args in (("--package-check", package), ("--package", package, "--game-check"),
                 ("--embedded-game-check",)):
        if state(run(root, player, *args)) != expected:
            raise RuntimeError(f"project and portable scenes differ: {args}")
    package.write_bytes(saved[:len(saved) // 2])
    run(root, player, "--embedded-game-check", reject=True)
    rejected = root / ("Broken.app" if mac else "Broken.portable")
    run(root, binary, "--bundle", package, rejected, reject=True)
    if rejected.exists():
        raise RuntimeError("invalid archive left a partial distribution")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="voxy-starter-") as tmp:
        root = Path(tmp).resolve()
        project = root / "My Game"
        run(root, sys.executable, CREATE, project)
        run(root, sys.executable, CREATE, project, reject=True)
        if os.name != "nt":
            link = root / "dangling"
            link.symlink_to(root / "absent")
            run(root, sys.executable, CREATE, link, reject=True)
            if (root / "absent").exists():
                raise RuntimeError("starter followed a dangling destination")
        # Register a type unknown to both the checkout example and the stock
        # player. The build must compile the user's copy of the Rust source.
        for path in (project / "src/main.rs", project / "main.scene.json"):
            source = path.read_text(encoding="utf-8")
            if "sample.move.v1" not in source:
                raise RuntimeError(f"expected the starter schema in {path}")
            path.write_text(source.replace("sample.move.v1", SCHEMA), encoding="utf-8")
        command = ["cargo", "build", "--locked", "--message-format=json-render-diagnostics"]
        if args.release:
            command.append("--release")
        build = subprocess.run(command, cwd=project, text=True, stdout=subprocess.PIPE, check=True)
        artifacts = (json.loads(line) for line in build.stdout.splitlines())
        binary, = (Path(item["executable"]) for item in artifacts
                   if item.get("executable") and item["target"]["name"] == "host-game")
        exercise(root, project, binary)
        print("RUST STARTER PASS: project, checkpoint, export, relocated package, rejection paths")


if __name__ == "__main__":
    main()
