#!/usr/bin/env python3
"""Compare a mapped rigid trajectory with the same animation authored on the target."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import subprocess

if __package__:
    from .qualify_desktop import digest, png_identity, same_slot
    from .verify_transfer import verify_transfer, require, executable
else:
    from qualify_desktop import digest, png_identity, same_slot
    from verify_transfer import verify_transfer, require, executable


ROOT = Path(__file__).resolve().parents[1]
ANIMATIONS = ROOT/'docs/engine-status-2026-11-11/web-project-package/animation'


def package(relative):
    return {name: bytes(v['bytes']) for name, v in json.loads((ANIMATIONS/relative).read_bytes())['entries'].items()}


def extract(glb):
    length, = struct.unpack_from("<I", glb, 12)
    return json.loads(glb[20:20+length]), bytearray(glb[28+length:])


def fixture(relative='root-motion/rigid/rigid-root.vpak'):
    files = package(relative)
    other = package('retarget/root-motion/retarget-root.vpak')
    scene = json.loads(files['main.scene.json'])
    player, = [obj for obj in scene['objects'] if obj['id'] == 'player']
    components = player['components']
    components['editor.model-animation.v1']['root_motion_bone'] = 'sourceHip'
    # An exact quarter turn sends source X into target Z. Preserve Y rotation.
    basis = [0, -(0.5**0.5), 0, 0.5**0.5]
    components['editor.model-retarget.v1'] = {
        'source':'motion-source',
        'joints':[dict(source='sourceHip', target='pelvis', rotation_basis=basis,
                       translation_basis=basis, translation_scale=2.0)]
    }
    source, data = extract(files['root.glb'])
    source['buffers'][0]['uri'] = 'motion.bin'
    source['nodes'][0]['name'] = 'sourceHip'
    # Inverse map the target translations, including the alternate clip.
    # A shared accessor is rewritten exactly once.
    visited = set()
    for animation in source['animations']:
        for channel in animation['channels']:
            if channel['target']['path'] != 'translation':
                continue
            output = animation['samplers'][channel['sampler']]['output']
            if output in visited:
                continue
            visited.add(output)
            accessor = source['accessors'][output]
            view = source['bufferViews'][accessor['bufferView']]
            require(accessor["componentType"] == 5126 and accessor["type"] == "VEC3"
                    and channel['target']['node'] == 0, "unexpected root vector storage")
            offset = view.get('byteOffset', 0) + accessor.get('byteOffset', 0)
            for i in range(accessor['count']):
                at = offset + i * view.get('byteStride', 12)
                x, y, z = struct.unpack_from('<3f', data, at)
                struct.pack_into('<3f', data, at, z / 2, y / 2, -x / 2 if x else 0)
    files['main.scene.json'] = json.dumps(scene).encode()
    files['assets.json'] = other['assets.json']
    files['motion.gltf'] = json.dumps(source).encode()
    files['motion.bin'] = data
    files['root.glb'] = other['root.glb']
    return files


def write(files, dest):
    dest.mkdir()
    for name, contents in files.items():
        if name == '__voxy_game.json':
            continue
        if Path(name).name != name or name in ('.','..'):
            raise ValueError("not a flat fixture")
        (dest/name).write_bytes(contents)


def check_wall(rows):
    # The source moves 10 cm/s and turns a quarter turn each second.
    # The box first touches the wall between ticks 23 and 24. A purely
    # visual animation, a full unblocked tick or a second extraction fails.
    trace = {}
    for row in rows:
        body = row["watch"]["player"]
        t = row["step"]
        x, y, z = body["translation"]
        rx, ry, rz, rw = body["rotation"]
        height = max(0.2, 0.4 - 9.8 * t * (t+1) / (2 * 60**2))
        require(body["active"] and x == 0 and abs(y - height) <= 1e-7, f"wrong actor height at {t}")
        require(rx == rz == 0 and abs(math.hypot(ry, rw) - 1) <= 2**-23, f"invalid rotation at {t}")
        if t <= 23:
            require(abs(z - t/600) < 1e-7 and abs(ry - math.sin(math.pi*t/240)) < 2e-7,
                    f"unconstrained root differs at {t}")
        else:
            require(abs(z - 0.03950578346848488) < 1e-7
                    and abs(ry - 0.3053230941295624) < 2e-7, f"wrong contact pose at {t}")
        trace[t] = (body["translation"], body["rotation"])
    require(trace[24] == trace[30] == trace[60] == trace[120], "post-contact drift")
    return trace


def motion_cases():
    for name, idle, falling, rising, key in (
        ("step", "move", "move", "move", "D"),
        ("jump", "move", "alternate", "alternate", "Space"),
        ("landing", "alternate", "move", "move", None),
    ):
        controller = dict(idle=idle, moving="alternate" if name != "jump" else "move",
                          rising=rising, falling=falling, speed_threshold=0.001, transition_seconds=0.5)
        events = [] if key is None else [
            dict(tick=12, action={"press": key}), dict(tick=13, action={"release": key})]
        tape = dict(version=1, ticks=120, viewport=[960, 540], watch=["player"], events=events,
                    samples=[0, 1, 2, 12, 13, 14, 18, 20, 24, 30, 40, 41, 42, 45, 46, 47, 60, 96, 120])
        yield name, controller, tape


def verify_body_rotation(slot):
    # The exact solver orientation is normalized in f64. Publishing the pose
    # must round it once, with no architecture-dependent SIMD normalization.
    _, body = slot["physics"]["bodies"][0]
    q = struct.unpack("<4d", struct.pack("<4Q", *body["orientation"]))
    words = struct.unpack("<4I", struct.pack("<4f", *q))
    require(tuple(body["rotation"]) == words, "published rotation differs from the solver")


def check_fade(folder, scenario, rows):
    def state(key):
        slot = json.loads((folder / (key + ".slot")).read_bytes()[40:])
        verify_body_rotation(slot)
        runtime = json.loads(slot["animation_3d"])
        owner, = runtime["owners"]
        return owner

    def number(fmt, bits):
        return struct.unpack("<" + fmt, bits.to_bytes(struct.calcsize("<" + fmt), "little"))[0]

    cut = state("player-cut")
    clip = "move" if scenario == "step" else "alternate"
    weight = number("f", cut["frame"]["transition_weight"])
    require(cut["settings"]["clip_name"] == clip and 0 < weight < 1,
            f"{scenario} did not exchange a live fade")
    positions = {r["step"]: r["watch"]["player"] for r in rows}
    final = positions[120]
    require(final == positions[60] == positions[96], f"{scenario} drifted after contact")
    require(final["active"] and abs(final["translation"][1] - 0.2) < 1e-7, "missed floor")
    require(0.26 < final["rotation"][1] < 0.31, f"{scenario} missed the wall")
    if scenario == "jump":
        require(positions[20]["translation"][1] > 0.5, "jump input did not reach physics")
    if scenario == "step":
        require(positions[14]["translation"][0] > 0.03, "lateral motion was lost")
    owner = state("direct")
    reference = owner["reference"]
    require(reference["version"] == 2 and "authored_to_world" in reference, "no fixed world anchor")
    widths = [number("d", hi) - number("d", lo)
              for lo, hi in reference["authored_to_body"]["translation"]]
    require(all(0 <= width < 1e-10 for width in widths), "root enclosure widened at rest")
    return dict(cut_clip=clip, cut_weight=weight, width_m=max(widths))


def verify_portable_turn(path):
    """A last step across the loop seam used to depend on system sincos."""
    slot = json.loads(path.read_bytes()[40:])
    animation = json.loads(slot["animation_3d"])
    motion = animation["owners"][0]["playback"]["root_motion"]
    words = motion["path"]["words"]
    require(motion["version"] == 2, "missing portable root motion receipt")
    require((motion["start"], motion["end"]) == (0x3FEF777777777791, 0x3FF000000000000D),
            "loop seam fixture changed")
    require(words[6:10] == [0, 0x3F8ACEB7C72CA05B, 0, 0x3FEFFF4C54F76E1D],
            "root turn differs from the portable quaternion")
    require(animation["rotations"][0]["path"] == words, "changed queued root motion")


def pose_errors(original, mapped):
    position = angle = 0
    require(len(original) == len(mapped) and original, "missing motion observations")
    for a, b in zip(original, mapped):
        require(a["step"] == b["step"], "unaligned motion observations")
        x, y = [row["watch"]["player"] for row in (a, b)]
        position = max(position, math.dist(x["translation"], y["translation"]))
        qa, qb = x["rotation"], y["rotation"]
        qa = [v / math.hypot(*qa) for v in qa]
        qb = [v / math.hypot(*qb) for v in qb]
        chord = min(math.dist(qa, qb), math.dist(qa, [-v for v in qb]))
        angle = max(angle, 4 * math.asin(chord / 2))
    require(position <= 1e-4 and angle <= 1e-4, f"motion mismatch {position} m, {angle} rad")
    return dict(max_position_m=position, max_angle_rad=angle)


def exercise_locomotion(bins, root, results):
    for scenario, controller, tape in motion_cases():
        comparison = []
        for variant, read in (("authored", package), ("retarget", fixture)):
            name = scenario + "-" + variant
            project = root / name
            files = read("root-motion/fade/rigid-fade.vpak")
            scene = json.loads(files["main.scene.json"])
            player, = [obj for obj in scene["objects"] if obj["id"] == "player"]
            player["components"]["editor.model-locomotion.v1"] = controller
            files["main.scene.json"] = json.dumps(scene).encode()
            write(files, project)
            built = root / (name + ".vpak")
            subprocess.run([executable(bins, "editor"), "--build-project", project / "project.voxy", built],
                           check=True, timeout=180)
            dest = root / (name + "-transfer")
            rows, report = verify_transfer(bins, project, built, tape, 20, dest, timeout=600)
            report.update(check_fade(dest, scenario, rows))
            results[name] = report
            comparison.append(rows)
            print("passed", name, flush=True)
        results[scenario + "-retarget"].update(pose_errors(*comparison))


def exercise_catalogue(bins, root, results):
    for file in sorted(ANIMATIONS.rglob("*.vpak")):
        name = "catalogue-" + file.stem
        files = package(file.relative_to(ANIMATIONS))
        scene = json.loads(files["main.scene.json"])
        watch = [obj["id"] for obj in scene["objects"]
                 if "editor.model-animation.v1" in obj["components"]][:4]
        require(watch, f"no animated owner in {file.name}")
        tape = dict(version=1, ticks=120, viewport=[960, 540], samples=[0, 1, 12, 20, 23, 24, 30, 60, 120],
                    watch=watch, events=[])
        project = root / name
        write(files, project)
        dest = root / (name + "-transfer")
        _, results[name] = verify_transfer(bins, project, file, tape, 20, dest)
        for key in ("player-cut", "direct"):
            slot = json.loads((dest / (key + ".slot")).read_bytes()[40:])
            owners = json.loads(slot["animation_3d"])["owners"]
            require(owners, f"no retained playback in {file.name}")
        print("passed", name, flush=True)
    require(sum(k.startswith("catalogue-") for k in results) >= 13, "incomplete animation package set")


def qualify_archive(bins, project, package_path, dest):
    """Round-trip the portable state through the full editor restore barrier."""
    editor = executable(bins, "editor")
    slot = dest / "player-cut.slot"
    archive = dest / "paused.voxyedr"
    restored = dest / "archive.slot"
    for command in (
        ["--project", project / "project.voxy", "--import-slot", slot, archive],
        ["--package", package_path, "--export-slot", archive, restored],
    ):
        run = subprocess.run([editor, *command], capture_output=True, timeout=180)
        require(run.returncode == 0, f"{project.name} {command[2]} " + run.stderr.decode(errors="replace")[-500:])
    same_slot(slot, restored)
    return digest(restored)


def capture_frames(bins, project, package_path, dest):
    """Exercise the displayed frame in separate processes on the same adapter."""
    frames = {}
    for label in ("direct", "pause", "resume", "play", "cpu"):
        resumed = label in ("resume", "cpu")
        path = dest / (label + ".png")
        tape = dest / ("player-resumed.json" if resumed else "player-cut.json" if label == "pause" else "direct.json")
        if label == "play":
            command = [executable(bins, "editor"), "--project", project, "--replay", tape,
                       "--frame-report", dest / "frame.json", "--msaa4", "--frame-png", path]
        else:
            command = [executable(bins, "player"), package_path, "--replay", tape, "--capture", path]
        if resumed:
            command.extend(["--load", dest / "editor-cut.slot"])
        env = dict(os.environ, VOXY_PLAYER_SKINNING="cpu" if label == "cpu" else "auto")
        run = subprocess.run(command, capture_output=True, timeout=300, env=env)
        (dest / (label + "-window.stderr")).write_bytes(run.stderr)
        require(run.returncode == 0, f"{project.name} {label} " + run.stderr.decode(errors="replace")[-500:])
        frames[label] = png_identity(path, [960, 540])
    require(frames["pause"] != frames["direct"], f"{project.name} frozen pose")
    for label in ("play", "resume", "cpu"):
        require(frames[label] == frames["direct"], f"{project.name} {label} frame mismatch")
    return frames


def verify_outputs(bins, root, results, capture):
    capture_cases = {"retarget-rigid", "step-retarget", "catalogue-animated-gltf",
                     "catalogue-retarget", "catalogue-morph", "catalogue-skin"}
    catalogue = {"catalogue-" + p.stem: p for p in ANIMATIONS.rglob("*.vpak")}
    for name, result in results.items():
        package_path = catalogue.get(name, root / (name + ".vpak"))
        project, dest = root / name, root / (name + "-transfer")
        result["archive_slot_sha256"] = qualify_archive(bins, project, package_path, dest)
        if capture and name in capture_cases:
            result["frames"] = capture_frames(bins, project, package_path, dest)
        print("verified", name, "archive and frames" if "frames" in result else "archive", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--editor', type=Path)
    group.add_argument('--bin', type=Path)
    parser.add_argument('--capture', action='store_true', help='compare Play, resumed and CPU poses on one adapter')
    parser.add_argument('--catalogue', action='store_true')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True)
    args.editor = args.editor or executable(args.bin, "editor")
    bins = args.editor.resolve().parent
    require(args.editor.resolve() == executable(bins, "editor"), "expected the editor build path")
    def call(*cmd):
        return subprocess.run([args.editor.resolve(), *cmd], check=True, timeout=180, capture_output=True)
    results = {}
    traces = {}
    tape = root/'tape.json'
    tape.write_text(json.dumps(dict(version=1, ticks=120, samples=[0,1,12,20,23,24,30,60,120],
                                    viewport=[960,540],watch=['player'],events=[])))
    for name,files in [('rigid-root', package('root-motion/rigid/rigid-root.vpak')),
                       ('retarget-rigid',fixture())]:
        dest=root/name
        write(files,dest)
        try:
            call('--validate-project',dest/'project.voxy')
            call('--build-project',dest/'project.voxy',root/(name+'.vpak'))
            rows, results[name] = verify_transfer(
                bins, dest, root/(name+'.vpak'), json.loads(tape.read_bytes()), 20, root/(name+'-transfer'))
            traces[name] = check_wall(rows)
            (root/(name+'.json')).write_text(json.dumps(dict(replay=rows),indent=2)+'\n')
        except subprocess.CalledProcessError as failure:
            print(failure.stderr.decode(errors='replace')[-1400:])
            raise
        print(name,hashlib.sha256((root/(name+'.vpak')).read_bytes()).hexdigest())
    require(traces["rigid-root"] == traces["retarget-rigid"], "mapped and authored motion differ")
    verify_portable_turn(root / "rigid-root-transfer" / "direct.slot")
    for suffix in ("", "-free"):
        name = "retarget-fade" + suffix
        dest = root / name
        write(fixture("root-motion/fade/rigid-fade" + suffix + ".vpak"), dest)
        call("--build-project", dest / "project.voxy", root / (name + ".vpak"))
    exercise_locomotion(bins, root, results)
    if args.catalogue:
        exercise_catalogue(bins, root, results)
    verify_outputs(bins, root, results, args.capture)
    (root/'summary.json').write_text(json.dumps(results, indent=2)+'\n')


if __name__ == "__main__":
    main()
