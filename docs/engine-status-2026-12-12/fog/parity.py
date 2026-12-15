"""Run the same native view with fog and with zero extinction on a clean project."""
import argparse
import hashlib
import json
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "examples/reference-voxel-destruction"
SIZE = [960, 540]


def fixture(path, sigma):
    (path / "models").mkdir(parents=True)
    scene = json.loads((SOURCE / "main.scene.json").read_text())
    ids = {"outpost-env", "valley", "outpost-cam"}
    scene["objects"] = [obj for obj in scene["objects"] if obj["id"] in ids]
    scene["instances"] = []
    env = next(obj for obj in scene["objects"] if obj["id"] == "outpost-env")
    env["components"]["scene.fog.v1"]["extinction_m_inverse"] = sigma
    assets = json.loads((SOURCE / "assets.json").read_text())
    assets["assets"] = [item for item in assets["assets"] if item["asset"] == "valley"]
    (path / "main.scene.json").write_text(json.dumps(scene))
    (path / "assets.json").write_text(json.dumps(assets))
    for name in ("project.voxy", "models/valley.glb"):
        shutil.copyfile(SOURCE / name, path / name)


def capture(out, editor, player, sigma):
    source = out / "project"
    fixture(source, sigma)
    tape = out / "input.json"
    tape.write_text(json.dumps(dict(version=1, ticks=2, viewport=SIZE, events=[], samples=[0, 2])))
    package = out / "game.vpak"

    def run(*cmd):
        subprocess.run(cmd, cwd=out, check=True, timeout=180, stdout=subprocess.DEVNULL)

    run(editor, "--build-project", source / "project.voxy", package)
    run(player, package, "--replay", tape, "--capture", "offscreen.png")
    reference = (out / "offscreen.png").read_bytes()
    if not reference.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("invalid capture")
    for name, cmd, options in (
        ("play", [editor, "--project", source / "project.voxy"], ["--msaa4"]),
        ("package", [editor, "--package", package], ["--msaa4"]),
        ("player", [player, package], ["--warmup", "1"]),
    ):
        report = out / f"{name}.json"
        png = out / f"{name}.png"
        run(*cmd, "--replay", tape, "--frame-report", report, *options, "--frame-png", png)
        state = json.loads(report.read_text())
        if state["world_samples"] != 4 or state["viewport"] != SIZE:
            raise ValueError(f"{name} unexpected sampling or dimensions")
        if name == "play" and not (state["editor_play"] and state["authoring_restored"]):
            raise ValueError("editor did not restore the scene")
        if png.read_bytes() != reference:
            raise ValueError(f"capture differs for {name}, sigma={sigma}")
    return hashlib.sha256(reference).hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "target/release")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir()
    bins = args.bin_dir.resolve()
    results = {name: capture(out / name, bins / "voxy_editor", bins / "voxy_player", sigma)
               for name, sigma in (("dense", 0.08), ("clear", 0.0))}
    if results["dense"] == results["clear"]:
        raise ValueError("changing extinction had no effect")
    print(json.dumps(results, indent=2))
