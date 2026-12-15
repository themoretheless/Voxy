"""Native acceptance test. Build asset_window before running this script."""
import argparse
import json
import pathlib
import re
import os
import queue
import threading
import subprocess
import tempfile
import time


if __package__:
    from .reload_timing import grid_obj, require, summarize
else:
    from reload_timing import grid_obj, require, summarize


def read_lines(process, lines):
    # A native Windows pipe is not selectable. Drain while the driver waits
    # for a file scan so logging cannot block the renderer during a frame.
    try:
        for line in process.stdout:
            lines.put_nowait(line)
    except queue.Full:
        process.kill()
    finally:
        lines.put(None)


def main():
    repo = pathlib.Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=repo / "target/debug/examples/asset_window")
    parser.add_argument("--fixture", type=pathlib.Path, default=repo / "crates/voxy_render/examples/assets/quad.obj",
                        help="OBJ fixture with first vertex x=-0.5 for reload assertions")
    parser.add_argument("--manifest", action="store_true", help="Verify stable logical identity across source rename")
    parser.add_argument("--app", action="store_true", help="Exercise the standalone voxy_editor model modes (--model / --model-manifest)")
    parser.add_argument("--editor-checks", action="store_true", help="Require native authoring deletion and instance acceptance checks")
    parser.add_argument("--scene-test", action="store_true", help="Verify standalone editor scene file round trip")
    parser.add_argument("--grid", type=int, help="Generate a translated N by N quad grid (1..180)")
    parser.add_argument("--report", type=pathlib.Path,
                        help="Trace editor hot reload at 1920x1080 and write JSON")
    parser.add_argument("--warmup-frames", type=int, default=0,
                        help="Delay the edit by 1..600 frames after initial publication and report both traces")
    parser.add_argument("--require-frame-budget", action="store_true")
    args = parser.parse_args()
    if args.warmup_frames and (not args.report or not 1 <= args.warmup_frames <= 600):
        parser.error("--warmup-frames requires --report and 1..600 frames")
    if args.report and not args.app:
        parser.error("--report requires --app")
    if args.require_frame_budget and not args.report:
        parser.error("--require-frame-budget requires --report")
    if args.app and args.binary == repo / "target/debug/examples/asset_window":
        args.binary = repo / "target/debug/voxy_editor"
    original = grid_obj(args.grid) if args.grid is not None else args.fixture.read_text()
    edits = [grid_obj(args.grid, left) if args.grid else
             original.replace("v -0.5", f"v {left}").replace("v 0.5", f"v {right}")
             for left, right in [(-0.25, 0.75), (-0.1, 0.9), (0.0, 1.0)]]
    env = os.environ.copy()
    if args.report:
        env["VOXY_EDITOR_RELOAD_BENCHMARK"] = "1"
    with tempfile.TemporaryDirectory(prefix="voxy-window-reload-") as directory:
        model = pathlib.Path(directory) / "quad.obj"
        model.write_text(original)
        manifest = pathlib.Path(directory) / "assets.json"
        if args.manifest:
            manifest.write_text(json.dumps({"version": 1, "assets": [{"asset": "logical-quad", "source": model.name}]}))
            command = [str(args.binary), "--model-manifest" if args.app else "--manifest", str(manifest), "logical-quad", "--smoke"]
        else:
            command = [str(args.binary), *(["--model"] if args.app else []), str(model), "--smoke"]
        if args.scene_test:
            command.extend(["--scene", str(pathlib.Path(directory) / "saved.scene.json")])
        process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                   text=True, errors="replace", bufsize=1, env=env)
        lines = queue.Queue(maxsize=65536)
        reader = threading.Thread(target=read_lines, args=(process, lines), daemon=True)
        reader.start()
        stage = 0
        edit_after = None
        failed_frame = None
        recovered_frame = None
        transcript = []
        deadline = time.monotonic() + 25
        try:
            while True:
                remaining = deadline - time.monotonic()
                require(remaining > 0, "native editor timed out")
                try:
                    line = lines.get(timeout=remaining)
                except queue.Empty as error:
                    raise TimeoutError("no result from native editor") from error
                if line is None:
                    break
                require(len(transcript) < 65536, "unexpected native transcript size")
                print(line, end="", flush=True)
                transcript.append(line)
                if "MODEL FAILED" in line and stage >= 1:
                    require("last_good=true" in line, "relocation failure lost previous geometry")
                if args.manifest and "MODEL PUBLISHED" in line:
                    require("asset=logical-quad" in line, "logical identity changed during relocation")
                if "MODEL PUBLISHED" in line and stage == 0 and edit_after is None:
                    edit_after = int(re.search(r"frames=(\d+)", line)[1]) + 1 + args.warmup_frames
                if stage == 0 and edit_after is not None:
                    if args.warmup_frames:
                        observed = re.match(r"MODEL FRAME frame=(\d+) ", line)
                        if not observed or int(observed[1]) < edit_after:
                            continue
                    model.write_text("not valid OBJ")
                    stage = 1
                elif "MODEL FAILED" in line and stage == 1:
                    require("last_good=true" in line, "failed reload lost last-good model")
                    failed_frame = int(re.search(r"frames=(\d+)", line)[1])
                    time.sleep(0.3)  # Leave the window rendering while the source is invalid.
                    if args.manifest:
                        renamed = model.with_name("renamed-quad.obj")
                        model.rename(renamed)
                        model = renamed
                        replacement = manifest.with_suffix(".next.json")
                        replacement.write_text(json.dumps({"version": 1, "assets": [{"asset": "logical-quad", "source": model.name}]}))
                        replacement.replace(manifest)
                        time.sleep(0.35)  # The newly mapped source is still invalid during this scan.
                    for changed in edits:
                        model.write_text(changed)
                        time.sleep(0.03)
                    stage = 2
                elif "MODEL PUBLISHED" in line and stage >= 2:
                    left = float(re.search(r"first_x=([^\s]+)", line)[1])
                    if stage == 3:
                        require(left == 0.0, "late completion replaced the final geometry")
                    if left == 0.0:
                        recovered_frame = int(re.search(r"frames=(\d+)", line)[1])
                        stage = 3
            process.wait(timeout=5)
            require(process.returncode == 0, f"native process exited {process.returncode}")
            require(stage == 3 and recovered_frame > failed_frame, "edit burst did not recover while native frames advanced")
            require("ASSET WINDOW PASS" in "".join(transcript), "native acceptance checks did not complete")
            if args.scene_test:
                require("MODEL SCENE PASS" in "".join(transcript), "scene persistence acceptance checks missing")
                saved = json.loads((pathlib.Path(directory) / "saved.scene.json").read_text())
                require(len(saved["objects"]) == 2, "saved instance count changed")
            if args.editor_checks:
                require("MODEL PLAY PASS" in "".join(transcript), "native fixed-step Play/Stop checks missing")
                require("MODEL DRAG PASS" in "".join(transcript), "drag transaction checks missing")
                require("MODEL DELETE PASS" in "".join(transcript), "deletion/undo checks missing")
                require("MODEL INSTANCES PASS: 2" in "".join(transcript), "instance checks missing")
            if args.report:
                report = summarize("".join(transcript), original, args.grid, args.warmup_frames)
                args.report.parent.mkdir(parents=True, exist_ok=True)
                with args.report.open("x") as dest:
                    json.dump(report, dest, indent=2, allow_nan=False)
                if args.require_frame_budget:
                    require(report["reload_budget_passed"], "reload frame budget not verified")
            print("NATIVE RELOAD TEST PASS: corrupt source retained model, rapid edits converged to final geometry, rendering continued")
            if args.manifest:
                print("MANIFEST RELOCATION PASS: native resource identity stayed logical-quad after real rename and manifest replacement")
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)
            reader.join(timeout=5)
            process.stdout.close()


if __name__ == "__main__":
    main()
