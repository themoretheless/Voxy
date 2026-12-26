#!/usr/bin/env python3
"""Build and play the CC0 projects with both hosts, including standalone slot resume.

The default runs without a GPU. Optional --capture and --window add real rendering.
Window intervals end at submission and alone cannot certify display refresh or GPU time.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# Split in the middle of a jump, crossing, or keyboard press, not at scene load.
GAMES = {
    "sky-relay": ("reference-3d-action", 18, 185),
    "river-run": ("reference-voxel-destruction", 74, 81),
    "atelier": ("reference-interactive-scene", 73, 25),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as reader:
        for chunk in iter(lambda: reader.read(256 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def write_json(path, value):
    # Project files enter the saved project identity, so every OS writes the same bytes.
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    return path


def fingerprint(root):
    return {p.relative_to(root).as_posix(): digest(p) for p in root.rglob("*")
            if p.is_file() and ".voxy-cache" not in p.parts}


def read_tape(name):
    file = ROOT / "tools" / "reference_games" / (name + ".json")
    return json.loads(file.read_text(encoding="utf-8"))


VIEWPORT = [1920, 1080]
WARMUP = 60
FRAMES = 300


def workload(game):
    tape = read_tape(game)
    require(tape["viewport"] == [960, 540], f"{game} needs a reviewed coordinate conversion")
    require(tape["ticks"] <= WARMUP + FRAMES, "input exceeds sample window")
    for event in tape["events"]:
        action = event["action"]
        if "click" in action:
            action["click"] = [n * 2 for n in action["click"]]
    tape["viewport"] = VIEWPORT
    tape["samples"] = sorted(set([*tape["samples"], tape["ticks"]]))
    tape["ticks"] = WARMUP + FRAMES
    return tape


def segment(tape, start, end):
    events = [dict(event, tick=event["tick"] - start) for event in tape["events"]
              if start <= event["tick"] < end]
    samples = [n - start for n in tape["samples"] if start <= n <= end]
    return dict(tape, ticks=end-start, events=events, samples=samples)


def compare(expected, actual, label):
    require(len(expected) == len(actual), f"{label}: got {len(actual)} of {len(expected)} samples")
    for left, right in zip(expected, actual):
        if left != right:
            diff = {k: (left.get(k), right.get(k)) for k in sorted(left.keys() | right.keys())
                    if left.get(k) != right.get(k)}
            raise ValueError(f"{label}: tick {left['tick']}: {diff}")


def same_slot(left, right):
    if digest(left) == digest(right):
        return
    # The checksum covers the exact payload. List distinct participants for
    # triage without printing the full project, imported assets or save state.
    a, b = slot_fields(left), slot_fields(right)
    changed = sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k))
    raise ValueError(f"checkpoint differs: {left.name} vs {right.name}: {changed or ['encoding']}")


def slot_fields(path):
    blob = path.read_bytes()
    require(blob.startswith(b"VOXYSAV1"), f"invalid game slot: {path.name}")
    return json.loads(blob[40:])


def verify_audio_rms(report, slot, label="portable audio"):
    """Require the portable slot's saved RMS to match the native player report.

    The slot stores the accumulated f64 RMS bits. Editor Play, the native player
    and portable offline Play must share fixed-step elapsed-time Doppler and
    atmosphere, so a mismatch here means the portable host rendered a different
    audio stream even when replay observations happen to agree.
    """
    native = report.get("audioRms")
    require(type(native) in (int, float) and math.isfinite(native) and native >= 0,
            f"{label}: missing or invalid native audioRms")
    bits = slot_fields(slot).get("rms")
    require(type(bits) is int and 0 <= bits < 1 << 64,
            f"{label}: missing or invalid saved audio RMS")
    saved = struct.unpack("<d", struct.pack("<Q", bits))[0]
    require(math.isfinite(saved) and saved >= 0, f"{label}: nonfinite saved audio RMS")
    require(math.isclose(native, saved, rel_tol=1e-9, abs_tol=1e-12),
            f"{label}: audio RMS mismatch: native {native} vs portable {saved}")
    return saved


def gameplay(name, states, tape):
    """Independently check game outcomes so four equally broken hosts cannot pass."""
    expected = sorted(set(tape["samples"] + [tape["ticks"]]))
    require([s["step"] for s in states] == [s["tick"] for s in states] == expected,
            f"{name}: replay clock or sampled steps differ")
    samples = {s["step"]: s for s in states}

    def obj(step, key):
        value = samples[step]["watch"][key]
        require(value is not None, f"{name} step {step}: missing {key}")
        return value

    def active(step, key, wanted=True):
        require(obj(step, key)["active"] is wanted, f"{name} step {step}: {key} active != {wanted}")

    def position(step, key):
        return obj(step, key)["translation"]

    def scene(step, key):
        require(samples[step]["scene"] == key + ".scene.json",
                f"{name} step {step}: expected {key}, got {samples[step]['scene']}")

    scene(0, "main")
    if name == "sky-relay":
        require(position(18, "hero")[1] > 1.0, "Space failed to jump")
        require(position(37, "hero")[2] < 1.5, "failed to clear hurdle")
        for step, enabled in [(0, "goal-beacon"), (53, "goal-2"), (109, "goal-3"),
                              (185, "relay-ready"), (201, "goal-beacon")]:
            for key in ("goal-beacon", "goal-2", "goal-3", "relay-ready"):
                active(step, key, key == enabled)
        require(position(185, "arena-scout")[0] > 2.8, "scout did not reach the far pad")
        scene(196, "victory")
        active(196, "victory-trophy")
        scene(201, "main")
        require(position(205, "hero")[2] < position(206, "hero")[2] >
                position(214, "hero")[2], "reset or held W lost")
    elif name == "river-run":
        require(1.28 <= position(43, "sapper")[2] <= 1.33, "solid wall did not stop player")
        for step in (43, 44, 55, 84, 141, 157, 163, 169):
            for x in (2, 3):
                for y in (0, 1):
                    active(step, f"wall-{x}-{y}", step in (43, 84, 141, 157, 169))
                    active(step, f"bridge-{x-2}-{y}", step in (55, 84, 141))
            active(step, "wall-4-1")
        require(position(110, "sapper")[1] >= .49, "fell through the bridge")
        require(position(141, "sapper")[2] < -4, "failed to cross the river")
        active(84, "complete", False)
        active(141, "complete")
        scene(149, "aftermath")
        active(149, "keeper")
        scene(157, "main")
        active(157, "complete", False)
    else:
        for step, tint in [(0, "jade"), (7, "copper"), (25, "pearl"), (35, "jade"),
                           (51, "pearl"), (61, "jade")]:
            for key in ("jade", "copper", "pearl"):
                active(step, key+"-loop", key == tint)
        active(6, "ui-welcome-banner")
        active(17, "ui-welcome-banner", False)
        scene(43, "closeup")
        scene(61, "main")
        scene(73, "main")
        scene(74, "closeup")
        scene(92, "closeup")
        scene(95, "main")
        require(obj(35, "turntable")["rotation"] != obj(0, "turntable")["rotation"],
                "turntable stopped")
        require(position(35, "pendant-lamp") != position(0, "pendant-lamp"), "spring is static")


def png_identity(path, viewport):
    with path.open("rb") as reader:
        header = reader.read(24)
    require(header[:8] == b"\x89PNG\r\n\x1a\n" and
            list(struct.unpack(">II", header[16:24])) == viewport, "invalid PNG dimensions")
    return digest(path)


def qualify_game(name, args, folder, player, editor, result):
    example, split, preview = GAMES[name]
    tape = read_tape(name)
    folder.mkdir()
    tape_file = write_json(folder / "replay.json", tape)
    package = folder / "game.vpak"
    result["calls"] = []
    with tempfile.TemporaryDirectory(prefix="voxy-desktop-") as temporary:
        root = Path(temporary)
        source = root / "Игра с пробелами"
        cwd = root / "empty"
        cwd.mkdir()
        descriptor = source / "project.voxy"

        def run(label, *command, output_json=False, reject=False):
            proc = subprocess.run(list(map(str, command)), cwd=cwd, timeout=args.timeout,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            result["calls"].append(dict(label=label, code=proc.returncode))
            if proc.stderr:
                (folder / (label + ".stderr.log")).write_bytes(proc.stderr)
            if proc.stdout:
                (folder / (label + (".json" if output_json else ".log"))).write_bytes(proc.stdout)
            if reject:
                require(0 < proc.returncode < 128, f"{label}: expected clean rejection")
                return None
            require(proc.returncode == 0, f"{label}: exit {proc.returncode}: "
                    + proc.stderr.decode(errors="replace")[-1400:])
            for log in (proc.stdout, proc.stderr):
                failure = next((line for line in log.splitlines()
                                if line.startswith(b"MODEL FAILED ")), None)
                if failure:
                    raise ValueError(f"{label}: {failure.decode(errors='replace')[:400]}")
            return json.loads(proc.stdout) if output_json else None

        def play(label, *command, tape_path=tape_file, extra=()):
            return run(label, *command, "--replay", tape_path, *extra, output_json=True)

        original = ROOT / "examples" / example
        project = json.loads((original / "project.voxy").read_text(encoding="utf-8"))
        run("create-template", editor, "--create-project", source, project["name"],
            "--template", name)
        before = fingerprint(source)
        require("CC0-1.0" in (source / "LICENSE.md").read_text(encoding="utf-8"), "missing license")
        require(json.loads(descriptor.read_text(encoding="utf-8")) == project,
                "the built-in template descriptor differs from the example")
        expected_files = {"assets.json", project["startup_scene"], "README.md", "LICENSE.md"}
        assets = json.loads((original / "assets.json").read_text(encoding="utf-8"))
        for item in assets["assets"]:
            expected_files.add(item["source"])
            sidecar = item["source"] + ".import.json"
            if (original / sidecar).is_file():
                expected_files.add(sidecar)
        require(set(before) == expected_files | {"project.voxy"}, "unexpected or missing template file")
        for file in expected_files:
            require(before[file] == digest(original / file), f"stale or modified template file: {file}")
        run("refuse-overwrite", editor, "--create-project", source, "Other", "--template", name,
            reject=True)
        require(before == fingerprint(source), "duplicate create changed the existing project")
        run("validate", editor, "--validate-project", descriptor)
        run("build", editor, "--build-project", descriptor, package)
        repeat = root / "second.vpak"
        run("rebuild", editor, "--build-project", descriptor, repeat)
        result["package_sha256"] = digest(package)
        require(digest(repeat) == result["package_sha256"], "export is not reproducible")
        project = play("editor-project", editor, "--project", source)
        require(project["editor_play"] and project["authoring_restored"],
                "headless Play did not restore the authoring document")
        full = folder / "uninterrupted.slot"
        direct = play("player-project", player, source, extra=("--save", full))
        part1 = write_json(folder / "part1.json", segment(tape, 0, split))
        part2 = write_json(folder / "part2.json", segment(tape, split, tape["ticks"]))
        paused = folder / "pause.slot"
        first = play("checkpoint", player, descriptor, tape_path=part1, extra=("--save", paused))
        # The installed player's F5 path wraps the game checkpoint in a named
        # envelope. Verify copied files as well as the private slot directory.
        saves = root / "Quick saves"
        quick = play("quick-save", player, descriptor, tape_path=part1,
                     extra=("--slot-dir", saves, "--save-slot", "quick"))
        compare(first["replay"], quick["replay"], "named save")
        copied = root / "Сохранение 1.voxyslot"
        shutil.copyfile(saves / "quick.voxyslot", copied)
        copied_hash = digest(copied)
        named_archive = root / "F5.voxyedr"
        run("import-named", editor, "--project", descriptor, "--import-slot", copied, named_archive)
        broken = root / "broken.voxyslot"
        damaged_named = bytearray(copied.read_bytes())
        damaged_named[-1] ^= 1
        broken.write_bytes(damaged_named)
        rejected = root / "invalid.voxyedr"
        run("reject-named", editor, "--project", descriptor, "--import-slot", broken,
            rejected, reject=True)
        require(not rejected.exists(), "damaged F5 save created an editor archive")
        edit_pause = folder / "play-paused.slot"
        edit_full = folder / "play-resumed.slot"
        played = play("play-checkpoint", editor, "--project", descriptor, tape_path=part1,
                      extra=("--save", edit_pause))
        resumed_edit = play("play-resume", editor, "--project", source, tape_path=part2,
                            extra=("--load", paused, "--save", edit_full))
        for state in played, resumed_edit:
            require(state["editor_play"] and state["authoring_restored"],
                    "portable Play changed the authoring document")
        compare(first["replay"], played["replay"], "Play checkpoint")
        archive = root / "Снимок.voxyedr"
        run("import-slot", editor, "--project", descriptor, "--import-slot", paused, archive)
        archive_digest = digest(archive)
        run("reject-overwrite-archive", editor, "--project", descriptor, "--import-slot",
            paused, archive, reject=True)
        require(digest(archive) == archive_digest, "duplicate import changed the editor snapshot")
        still = write_json(folder / "preview.json", segment(tape, 0, preview))
        if args.capture:
            play("capture-project", player, descriptor, tape_path=still,
                 extra=("--capture", folder / "project.png"))
        if args.window:
            run("window-play", editor, "--project", descriptor, "--replay", tape_file,
                "--frame-report", folder / "play.json", "--msaa4", "--frame-png", folder / "play.png")
            result["play_png_sha256"] = png_identity(folder / "play.png", tape["viewport"])
            native = json.loads((folder / "play.json").read_text(encoding="utf-8"))
            compare(direct["replay"], native["replay"], "editor window")
            require(native["editor_play"] and native["authoring_restored"],
                    "native Play did not restore the authoring document")
            require(native["visible_states"] == tape["ticks"] + 1 and
                    native["presented"] >= native["visible_states"] and
                    native["viewport"] == tape["viewport"], "incomplete Play presentation")
            if args.require_hardware:
                require(native["device_type"] in ("IntegratedGpu", "DiscreteGpu"),
                        "editor needs a physical GPU")
            result["play"] = {k: native[k] for k in ("adapter", "backend", "device_type",
                               "world_samples", "viewport", "visible_states", "presented",
                               "editor_play", "authoring_restored")}
        require(before == fingerprint(source), "playing or exporting changed authoring files")
        result["sources"] = before
        shutil.rmtree(source)
        repeat.unlink()
        require(not source.exists(), "source still present")
        round_trip = folder / "exported.slot"
        run("export-slot", editor, "--package", package, "--export-slot", archive, round_trip)
        same_slot(paused, round_trip)
        named_return = folder / "named-return.slot"
        run("export-named", editor, "--package", package, "--export-slot", named_archive, named_return)
        same_slot(paused, named_return)
        run("reject-named-player", player, package, "--headless", "--load", broken, reject=True)
        require(archive_digest == digest(archive), "export changed the editor snapshot")
        result["editor_archive"] = dict(bytes=archive.stat().st_size, slot_sha256=digest(round_trip))
        damaged = root / "damaged.voxyedr"
        with archive.open("rb") as stream:
            damaged.write_bytes(stream.read(256))
        refused_archive = root / "rejected.slot"
        run("reject-truncated-archive", editor, "--package", package, "--export-slot",
            damaged, refused_archive, reject=True)
        require(not refused_archive.exists(), "damaged editor snapshot published a slot")
        packaged = play("editor-package", editor, "--package", package)
        player_slot = folder / "packaged.slot"
        standalone = play("player-package", player, package, extra=("--save", player_slot))
        final = folder / "resumed.slot"
        resumed = play("resume", player, package, tape_path=part2,
                       extra=("--load", paused, "--save", final))
        for label, host, options in (
                ("copied-player", (player, package), ("--load", copied)),
                ("copied-editor", (editor, "--package", package), ("--load", copied)),
                ("named-player", (player, package), ("--slot-dir", saves, "--load-slot", "quick"))):
            output = folder / (label + ".slot")
            continuation = play(label, *host, tape_path=part2, extra=(*options, "--save", output))
            compare(resumed["replay"], continuation["replay"], label)
            same_slot(full, output)
        require(copied_hash == digest(copied) == digest(saves / "quick.voxyslot"),
                "opening the F5 save changed its bytes")
        result["quick_save"] = dict(bytes=copied.stat().st_size, payload_sha256=digest(named_return),
                                    resumed_sha256=digest(full))
        transferred = folder / "from-play.slot"
        from_play = play("player-from-play", player, package, tape_path=part2,
                         extra=("--load", edit_pause, "--save", transferred))
        editor_package = folder / "play-package.slot"
        from_player = play("package-from-player", editor, "--package", package, tape_path=part2,
                           extra=("--load", paused, "--save", editor_package))
        for label, state in [("editor from player", resumed_edit), ("player from editor", from_play),
                             ("package from player", from_player)]:
            compare(resumed["replay"], state["replay"], label)
        same_slot(paused, edit_pause)
        for slot in (edit_full, transferred, editor_package):
            same_slot(full, slot)
        result["portable_checkpoint"] = dict(sha256=digest(paused), tick=split,
                                             resumed_samples=len(resumed["replay"]))
        if args.window:
            # Exercise reconstruction of model bindings, animation, UI focus
            # and camera state on a fresh GPU with the source tree gone.
            run("window-resume", editor, "--package", package, "--replay", part2,
                "--load", archive, "--save", folder / "play-window.slot",
                "--frame-report", folder / "play-window.json", "--msaa4",
                "--frame-png", folder / "play-window.png")
            restored = json.loads((folder / "play-window.json").read_text(encoding="utf-8"))
            compare(resumed["replay"], restored["replay"], "resumed game window")
            require(not restored["editor_play"] and
                    restored["visible_states"] == tape["ticks"] - split + 1 and
                    restored["presented"] >= restored["visible_states"] and
                    restored["viewport"] == tape["viewport"] and restored["world_samples"] == 4,
                    "incomplete restored game presentation")
            if args.require_hardware:
                require(restored["device_type"] in ("IntegratedGpu", "DiscreteGpu"),
                        "restored game needs a physical GPU")
            same_slot(full, folder / "play-window.slot")
            png = png_identity(folder / "play-window.png", tape["viewport"])
            require(png == result["play_png_sha256"], "resumed game image differs from Play")
            result["portable_checkpoint"].update(visible_states=restored["visible_states"],
                                                 window_png_sha256=png)
        bad = root / "bad.slot"
        payload = bytearray(paused.read_bytes())
        payload[-1] ^= 1
        bad.write_bytes(payload)
        run("corrupt-slot", player, package, "--headless", "--load", bad, reject=True)
        refused = folder / "invalid-restore.slot"
        run("corrupt-play-slot", editor, "--package", package, "--replay", part2,
            "--load", bad, "--save", refused, reject=True)
        require(not refused.exists(), "corrupt slot published a saved game")
        run("refuse-overwrite-slot", editor, "--package", package, "--replay", part1,
            "--save", edit_full, reject=True)
        same_slot(full, edit_full)
        broken = root / "truncated.vpak"
        broken.write_bytes(package.read_bytes()[:-5])
        run("corrupt-package", player, broken, "--headless", reject=True)
        suffix = ".app" if sys.platform == "darwin" else ".portable"
        built = root / ("Export" + suffix)
        run("reject-damaged-export", editor, "--bundle-package", broken, built, reject=True)
        require(not built.exists(), "invalid game left a partial bundle")
        run("export", editor, "--bundle-package", package, built)
        contents = Path("Contents") if sys.platform == "darwin" else Path()
        executable = contents / ("MacOS" if sys.platform == "darwin" else "") / player.name
        assets = contents / ("Resources" if sys.platform == "darwin" else "") / "game.vpak"
        before_export = fingerprint(built)
        run("reject-overwrite", editor, "--bundle-package", package, built, reject=True)
        require(fingerprint(built) == before_export, "export overwrote an existing game")
        moved = built.rename(root / ("Готовая игра" + suffix))
        require(digest(moved / assets) == result["package_sha256"], "embedded game changed")
        installed = player.parent
        if sys.platform == "darwin":
            installed = installed.parent / "Resources"
        licenses = {}
        for entry in ("Third party notices.txt", "reference-3d-action-LICENSE.md",
                      "reference-voxel-destruction-LICENSE.md",
                      "reference-interactive-scene-LICENSE.md"):
            if (installed / entry).is_file():
                licenses[entry] = digest(installed / entry)
                require(digest(moved / assets.parent / entry) == licenses[entry],
                        f"missing or changed export resource {entry}")
        if sys.platform == "darwin":
            run("signature", "/usr/bin/codesign", "--verify", "--strict", moved)
        else:
            require(digest(moved / executable) == digest(player), "wrong player")
        portable_slot = folder / "portable.slot"
        portable = play("portable", moved / executable, extra=("--save", portable_slot))
        portable_rms = verify_audio_rms(direct, portable_slot, "relocated portable audio")
        result["audio_rms"] = dict(native=direct.get("audioRms"), portable=portable_rms)
        require(fingerprint(moved) == before_export, "playing changed the installed game")
        result["relocated_game"] = dict(executable=executable.as_posix(),
                                        licenses_sha256=licenses,
                                        player_sha256=digest(moved / executable))
        expected = direct["replay"]
        for label, state in [("editor project", project), ("editor package", packaged),
                             ("standalone package", standalone), ("relocated game", portable)]:
            compare(expected, state["replay"], label)
        compare([s for s in expected if s["step"] <= split], first["replay"], "first part")
        compare([s for s in expected if s["step"] >= split],
                [dict(s, step=s["step"] + split) for s in resumed["replay"]], "resumed")
        result["slot_sha256"] = digest(full)
        for slot in [player_slot, portable_slot, final]:
            same_slot(full, slot)
        gameplay(name, expected, tape)
        result["ticks"] = tape["ticks"]
        result["observations"] = len(expected)
        result["transitions"] = standalone["sceneTransitions"]
        result["resume_step"] = split
        result["source_free"] = True
        if args.capture:
            play("capture-package", player, package, tape_path=still,
                 extra=("--capture", folder / "package.png"))
            result["png_sha256"] = png_identity(folder / "package.png", tape["viewport"])
            require(png_identity(folder / "project.png", tape["viewport"]) == result["png_sha256"],
                    "packaged frame does not match the project")
        if args.window:
            window_slot = folder / "window.slot"
            run("window", player, package, "--replay", tape_file, "--frame-report",
                folder / "window.json", "--warmup", 5, "--slot-dir", root / "saves",
                "--frame-png", folder / "window.png", "--save", window_slot)
            report = json.loads((folder / "window.json").read_text(encoding="utf-8"))
            compare(expected, report["replay"], "window")
            require(report["capture"]["png_blake3"], "missing final window readback")
            result["window_png_sha256"] = png_identity(folder / "window.png", tape["viewport"])
            result["play_window_identical"] = result["play_png_sha256"] == result["window_png_sha256"]
            if args.capture:
                play("capture-final", player, package, extra=("--capture", folder / "final.png"))
                result["final_png_sha256"] = png_identity(folder / "final.png", tape["viewport"])
                require(result["window_png_sha256"] == result["final_png_sha256"],
                        "presented pixels differ from the offscreen capture at the same tick")
            require(digest(window_slot) == result["slot_sha256"], "window checkpoint differs")
            require(result["play_window_identical"], "editor Play and standalone final captures differ")
            require(report["world_samples"] == native["world_samples"] == 4,
                    "editor and player must both use four world samples")
            require(report["presented"] == tape["ticks"] and report["viewport"] == tape["viewport"],
                    "window output frame count or resolution changed")
            if args.require_hardware:
                require(report["device_type"] in ("IntegratedGpu", "DiscreteGpu"),
                        "player needs a physical GPU")
            if args.benchmark:
                profile = workload(name)
                benchmark_tape = write_json(folder / "benchmark-replay.json", profile)
                run("benchmark", player, package, "--frame-report", folder / "benchmark.json",
                    "--warmup", WARMUP, "--frames", FRAMES, "--replay", benchmark_tape,
                    "--unthrottled", "--slot-dir", root / "saves",
                    *(["--gpu-timing"] if args.gpu_timing else []))
                report = json.loads((folder / "benchmark.json").read_text(encoding="utf-8"))
                require(report["presented"] == WARMUP + FRAMES and report["viewport"] == VIEWPORT
                        and report["world_samples"] == 4 and report["warmup"] == WARMUP
                        and len(report["intervals_ms"]) == report["samples"] == FRAMES
                        and report["present_mode"] in ("Immediate", "Mailbox")
                        and report["audio_output"] == "offline" and report["capture"] is None,
                        "unexpected benchmark workload")
                gameplay(name, report["replay"], profile)
                verify_intervals(report["intervals_ms"], report["interval_ms"])
                result["submissions_per_second"] = 1000 / report["interval_ms"]["mean"]
                result["submission_budget_met"] = within_frame_budget(report, "interval_ms")
                if args.gpu_timing:
                    verify_intervals(report["gpu_scene_samples_ms"], report["gpu_scene_ms"])
                    result["gpu_scene_ms"] = report["gpu_scene_ms"]
                    result["gpu_budget_met"] = within_frame_budget(report, "gpu_scene_ms")
                    result["display"] = display_result(report)
                    result["display_budget_met"] = result["display"]["budget_met"]
            result["window"] = {k: report[k] for k in ("adapter", "device_type", "backend",
                              "world_samples", "viewport", "samples", "present_mode", "interval_ms",
                              "surface_retries", "measured_retries", "cpu_prepare_ms", "cpu_update_ms",
                              "cpu_submit_ms", "surface_acquire_ms", "cpu_submit_excluding_acquire_ms")}
            if args.require_hardware:
                require(report["device_type"] in ("IntegratedGpu", "DiscreteGpu"), "no physical GPU")
        require(digest(package) == result["package_sha256"], "game package changed during Play")
        require(not (folder / ".voxy-cache").exists(), "Play wrote an import cache beside a package")
        result["package_cache_absent"] = True


def verify_intervals(samples, summary, *, frames=FRAMES):
    require(type(frames) is int and frames >= FRAMES, "frame trace too short")
    require(isinstance(samples, list) and len(samples) == frames
            and all(type(v) in (int, float) and math.isfinite(v) and v > 0 for v in samples),
            "missing, invalid or incomplete frame timing samples")
    ordered = sorted(samples)
    require(math.isclose(summary["mean"], math.fsum(ordered) / frames, rel_tol=1e-12),
            "mean differs from the recorded workload")
    for rank in (50, 95, 99, 100):
        name = "max" if rank == 100 else f"p{rank}"
        require(ordered[(rank * frames + 99) // 100 - 1] == summary[name],
                f"{name} differs from the recorded workload")


def within_frame_budget(report, metric):
    # A missed drawable in the top 1% can disappear from p99 and still
    # prevent sustained 120 Hz service. Keep all samples and reject that run.
    return (report["device_type"] in ("IntegratedGpu", "DiscreteGpu")
            and report["measured_retries"] == 0
            and 0 < report[metric]["mean"] <= 1000 / 120
            and 0 < report[metric]["p99"] <= 8.33)


def display_result(report, *, frames=FRAMES):
    """A submitted frame or a GPU timestamp alone cannot prove presentation."""
    require(type(frames) is int and frames >= FRAMES, "frame trace too short")
    clock = report.get("display")
    if clock is None:
        return dict(source=None, budget_met=False, reason="no display clock")
    require(isinstance(clock, dict) and clock.get("source") == "MTLDrawable.presentedTime"
            and report.get("backend") == "Metal", "unexpected presentation clock")
    # The last warmup frame precedes interval 0. Missing, skipped, duplicated or
    # reordered frames must not disappear through filtering or sorting.
    times = clock.get("seconds_including_anchor")
    require(isinstance(times, list) and len(times) == frames + 1 and all(
        v is None or type(v) in (int, float) and math.isfinite(v) and v >= 0 for v in times),
        "malformed display timestamps")
    result = dict(source=clock["source"], budget_met=False,
                  missing=times[1:].count(None), skipped=times[1:].count(0),
                  anchor_visible=bool(times[0]), visible=sum(bool(t) for t in times[1:]))
    result["non_increasing"] = sum(1 for a, b in zip(times, times[1:]) if a and b and a >= b)
    if not result["anchor_visible"] or result["visible"] != frames or result["non_increasing"]:
        require(clock.get("interval_ms") is None, "incomplete trace claims a timing result")
        return result
    samples = [(b - a) * 1000 for a, b in zip(times, times[1:])]
    summary = clock.get("interval_ms")
    require(isinstance(summary, dict), "missing display interval statistics")
    verify_intervals(samples, summary, frames=frames)
    result.update(interval_ms=summary, frames_per_second=1000 / summary["mean"],
                  budget_met=within_frame_budget({**report, "display_ms": summary}, "display_ms"))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "target" / "debug")
    parser.add_argument("--output", type=Path, required=True, help="a new directory")
    parser.add_argument("--capture", action="store_true", help="compare real offscreen frames")
    parser.add_argument("--window", action="store_true", help="play each tape in a real window")
    parser.add_argument("--benchmark", action="store_true", help="also measure 300 frames at 1080p")
    parser.add_argument("--gpu-timing", action="store_true",
                        help="time the GPU passes with hardware timestamp queries")
    parser.add_argument("--require-frame-budget", action="store_true",
                        help="require 1080p submission, GPU and display p99 <= 8.33 ms, no drops")
    parser.add_argument("--require-hardware", action="store_true", help="require a physical adapter")
    parser.add_argument("--timeout", type=int, default=180, help="per process, in seconds")
    args = parser.parse_args()
    args.gpu_timing |= args.require_frame_budget
    args.benchmark |= args.gpu_timing
    args.require_hardware |= args.require_frame_budget
    args.window |= args.benchmark or args.require_hardware
    suffix = ".exe" if os.name == "nt" else ""
    player, editor = [(args.bin_dir / (name + suffix)).resolve(strict=True)
                      for name in ("voxy_player", "voxy_editor")]
    output = args.output.resolve()
    output.mkdir(exist_ok=False, parents=True)
    path = output / "report.json"
    report = dict(passed=False, host=platform.platform(), editor_sha256=digest(editor),
                  player_sha256=digest(player), capture=args.capture, window=args.window,
                  benchmark=args.benchmark, gpu_timing=args.gpu_timing, projects={})
    write_json(path, report)
    for name in GAMES:
        result = report["projects"][name] = dict(passed=False)
        try:
            qualify_game(name, args, output / name, player, editor, result)
            result["passed"] = True
            print(f"{name}: passed, {result['observations']} matching states", flush=True)
        except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
            result["error"] = str(error)
            print(f"{name}: {error}", file=sys.stderr, flush=True)
        write_json(path, report)
    report["stable_binaries"] = (report["editor_sha256"] == digest(editor) and
                                 report["player_sha256"] == digest(player))
    report["passed"] = report["stable_binaries"] and all(r["passed"] for r in report["projects"].values())
    if args.benchmark:
        report["submission_budget_met"] = report["passed"] and all(
            result.get("submission_budget_met") for result in report["projects"].values())
        if args.gpu_timing:
            report["gpu_budget_met"] = report["passed"] and all(
                result.get("gpu_budget_met") for result in report["projects"].values())
            report["display_budget_met"] = report["passed"] and all(
                result.get("display_budget_met") for result in report["projects"].values())
        if args.require_frame_budget:
            report["passed"] &= (report["submission_budget_met"] and report["gpu_budget_met"]
                                 and report["display_budget_met"])
    write_json(path, report)
    print(path)
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
