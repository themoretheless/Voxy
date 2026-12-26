#!/usr/bin/env python3
"""Verify the four local release artifacts, including saves across relocation.

By default only inspect the distribution. Pass --run on the matching system to
execute a trusted local build from an isolated copy with a temporary user profile.
"""
import argparse
import json
import mmap
import os
from pathlib import Path
import platform
import plistlib
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile

if __package__:
    from .qualify_desktop import (GAMES, ROOT, compare, digest, gameplay, read_tape, require,
                                  same_slot, segment, write_json)
else:
    from qualify_desktop import (GAMES, ROOT, compare, digest, gameplay, read_tape, require,
                                 same_slot, segment, write_json)

NAMES = {"sky-relay": "Sky Relay", "river-run": "River Run", "atelier": "Atelier"}
TOOLS = ("voxy_editor", "voxy_game", "voxy_player", "voxy_qualify")
NOTICES = "Third party notices.txt"


def verify_rust_template(editor, root=ROOT):
    """Catch an old editor reused from another checkout in a shared target directory."""
    template = root / "examples/host-game"
    files = ["Cargo.toml", "Cargo.lock", "src/main.rs", "project.voxy",
             "main.scene.json", "assets.json", "triangle.obj", ".gitignore"]
    inputs = [root / "rust-toolchain.toml", *(template / name for name in files)]
    with editor.open("rb") as binary, mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as image:
        for path in inputs:
            content = path.read_bytes()
            require(content and image.find(content) >= 0, f"stale embedded Rust template {path.name}")


def manifest(root):
    files = {}
    for p in sorted(root.rglob("*")):
        require(not p.is_symlink(), f"unexpected symbolic link {p.name}")
        if not p.is_dir():
            require(p.is_file(), f"unexpected installation entry {p.name}")
            files[p.relative_to(root).as_posix()] = digest(p)
    return files


def unpack(archive, dest, names, executables):
    """Read only the exact relative names declared by this installer."""
    with zipfile.ZipFile(archive) as z:
        require(len(z.infolist()) == len(names) and set(z.namelist()) == names,
                f"unexpected ZIP layout in {archive.name}")
        for name in sorted(names):
            entry = z.getinfo(name)
            mode = entry.external_attr >> 16
            require(stat.S_ISREG(mode) and 0 < entry.file_size <= 512 * 1024 * 1024,
                    f"invalid member {name}")
            require(stat.S_IMODE(mode) == (0o755 if name in executables else 0o644),
                    f"invalid permissions on {name}")
            path = dest / name
            path.parent.mkdir(exist_ok=True, parents=True)
            with z.open(entry) as src, path.open("xb") as out:
                shutil.copyfileobj(src, out, 1024 * 1024)
            path.chmod(stat.S_IMODE(mode))


def verify_app(bundle):
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "--deep", "--verbose=2", bundle],
                   timeout=120, check=True)


def install(args, name, root, folder):
    mac = args.platform == "macos"
    exe = ".exe" if args.platform == "windows" else ""
    title = NAMES[name] if name else "Voxy"
    source = args.distribution / (title + (".app" if mac else ".zip"))
    install_dir = root / (title + (".app" if mac else ""))
    tools = {tool + exe for tool in (("voxy_player",) if name else TOOLS)}
    if not name and args.with_server:
        tools.add("voxy_server" + exe)
    files = {"game.vpak", "LICENSE.md"} if name else {
        "Getting started.md", *(example + "-LICENSE.md" for example, _, _ in GAMES.values())}
    files.add(NOTICES)
    if mac:
        require(not source.is_symlink(), f"unexpected bundle link {source.name}")
        original = manifest(source)
        verify_app(source)
        shutil.copytree(source, install_dir)
        verify_app(install_dir)
        require(manifest(install_dir) == original, f"bundle copy changed {title}")
        contents = install_dir / "Contents"
        binaries, assets = contents / "MacOS", contents / "Resources"
        info = plistlib.loads((contents / "Info.plist").read_bytes())
        main = "voxy_player" if name else "voxy_editor"
        require(info["CFBundleExecutable"] == main and info["CFBundleDisplayName"] == title,
                "wrong launcher or display name")
        require((assets / info["CFBundleIconFile"]).stat().st_size > 0, "missing icon")
        require(all(os.access(binaries / tool, os.X_OK) for tool in tools), "missing launcher")
    else:
        prefix = "" if name else "Voxy/"
        unpack(source, install_dir if name else root, {prefix + n for n in tools | files},
               {prefix + n for n in tools})
        assets = binaries = install_dir
    for file in files:
        require((assets / file).stat().st_size > 0, f"empty {file}")
    if name:
        expected = args.reference / name / "game.vpak"
        require(digest(assets / "game.vpak") == digest(expected), f"different package {title}")
        require(digest(assets / "LICENSE.md") == digest(ROOT / "examples" / GAMES[name][0] / "LICENSE.md"),
                f"different license {title}")
    else:
        verify_rust_template(binaries / ("voxy_editor" + exe))
        require(digest(assets / "Getting started.md") == digest(ROOT / "docs" / "desktop.md"),
                "outdated desktop instructions")
        for example, _, _ in GAMES.values():
            require(digest(assets / (example + "-LICENSE.md")) ==
                    digest(ROOT / "examples" / example / "LICENSE.md"), "wrong template license")
    record = dict(files=manifest(install_dir))
    if not mac:
        record["zip_sha256"] = digest(source)
    folder[title] = record
    return install_dir, binaries, assets


def exercise(args, root, games, editor, records):
    # All games use the same profile and the same slot name. Loading happens
    # only after every game has saved and the installations have been moved.
    exe = ".exe" if args.platform == "windows" else ""
    mac = args.platform == "macos"
    profile, cwd = root / "Profile", root / "empty"
    profile.mkdir()
    cwd.mkdir()
    env = dict(os.environ, HOME=str(profile), LOCALAPPDATA=str(profile),
               XDG_DATA_HOME=str(profile), USERPROFILE=str(profile))

    def run(binary, *params):
        result = subprocess.run([binary, *params], capture_output=True, timeout=300, cwd=cwd, env=env)
        require(result.returncode == 0, f"{binary.name} failed: {result.stderr[-800:]!r}")
        require(b"MODEL FAILED" not in result.stderr + result.stdout, "model load failed")
        return result.stdout

    moved = {}
    # On a case-insensitive volume atelier.app collides with Atelier.app.
    exports = root / "Exports"
    exports.mkdir()
    for game, (installation, binaries, assets) in games.items():
        folder = args.output / game
        folder.mkdir()
        tape = read_tape(game)
        split = GAMES[game][1]
        first = write_json(folder / "first.json", segment(tape, 0, split))
        second = write_json(folder / "second.json", segment(tape, split, tape["ticks"]))
        player = binaries / ("voxy_player" + exe)
        initial = json.loads(run(player, "--replay", first, "--save-slot", "quick"))["replay"]
        reference = json.loads((args.reference / game / "player-project.json").read_bytes())["replay"]
        gameplay(game, reference, tape)
        compare([s for s in reference if s["step"] <= split], initial, "installed checkpoint")
        export = exports / (game + (".app" if mac else ".portable"))
        run(editor, "--bundle-package", assets / "game.vpak", export)
        exported = export / "Contents/Resources" if mac else export
        if mac:
            verify_app(export)
        for filename in [NOTICES, *(v[0] + "-LICENSE.md" for v in GAMES.values())]:
            require(digest(exported / filename) == digest(games_resources(editor, mac) / filename),
                    f"installed editor lost {filename} on export")
        require(digest(exported / "game.vpak") == digest(assets / "game.vpak"), "bad editor export")
        dest = installation.rename(root / ("Перенос " + installation.name))
        moved[game] = (dest, dest / player.relative_to(installation), second, reference)
    saves = sorted(profile.rglob("quick.voxyslot"))
    require(len(saves) == len(GAMES), "different games did not retain distinct saves")
    save_hashes = {p: digest(p) for p in saves}
    for game, (dest, player, second, expected) in moved.items():
        if mac:
            verify_app(dest)
        final = args.output / game / "resumed.slot"
        output = run(player, "--replay", second, "--load-slot", "quick", "--save", final)
        resumed = json.loads(output)["replay"]
        split = GAMES[game][1]
        compare([s for s in expected if s["step"] >= split],
                [dict(s, step=s["step"] + split) for s in resumed], "moved game")
        same_slot(args.reference / game / "portable.slot", final)
        item = records[NAMES[game]]
        require(manifest(dest) == item["files"], "game modified its installation")
        item.update(resumed_from=split, slot_sha256=digest(final), relocated=True,
                    retained_notices=True, distinct_saves=len(saves))
    require(save_hashes == {p: digest(p) for p in profile.rglob("quick.voxyslot")},
            "resuming a named slot modified it")
    require(not list(cwd.iterdir()), "application wrote to the launch directory")


def games_resources(editor, mac):
    return editor.parent.parent / "Resources" if mac else editor.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--distribution", type=Path, required=True)
    parser.add_argument("--platform", choices=("macos", "linux", "windows"), required=True)
    parser.add_argument("--with-server", action="store_true",
                        help="expect voxy_server and exercise TLS with --run (requires openssl)")
    parser.add_argument("--reference", type=Path, required=True, help="qualify_desktop.py output")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--run", action="store_true", help="execute the trusted local installation")
    args = parser.parse_args()
    native = {"darwin": "macos", "win32": "windows", "linux": "linux"}.get(sys.platform)
    if args.run and args.platform != native:
        parser.error("run on the target system")
    args.output = args.output.absolute()
    args.output.mkdir()
    records = {}
    report = dict(host=platform.platform(), target=args.platform, verified=False, executed=False,
                  artifacts=records)
    try:
        with tempfile.TemporaryDirectory(prefix="voxy-install-") as tmp:
            root = Path(tmp)
            editor_dir, binaries, docs = install(args, None, root, records)
            games = {name: install(args, name, root, records) for name in GAMES}
            player = "voxy_player.exe" if args.platform == "windows" else "voxy_player"
            for _, runner, assets in games.values():
                require(digest(assets / NOTICES) == digest(docs / NOTICES), "different notices")
                if args.platform != "macos":
                    require(digest(runner / player) == digest(binaries / player), "different player")
            report["verified"] = True
            if args.run:
                executable = "voxy_editor.exe" if args.platform == "windows" else "voxy_editor"
                if args.with_server:
                    if __package__:
                        from .test_replication_desktop import qualify
                    else:
                        from test_replication_desktop import qualify
                    session = args.output / "session"
                    session.mkdir()
                    with tempfile.TemporaryDirectory(prefix="voxy-install-session-") as work:
                        report["session"] = qualify(binaries, games["sky-relay"][2] / "game.vpak",
                                                    Path(work), session)
                    write_json(session / "report.json", report["session"])
                    sky = games["sky-relay"][0]
                    require(manifest(sky) == records[NAMES["sky-relay"]]["files"],
                            "server or replay modified the installed game")
                    if args.platform == "macos":
                        verify_app(sky)
                exercise(args, root, games, binaries / executable, records)
                require(manifest(editor_dir) == records["Voxy"]["files"], "editor installation changed")
                report["executed"] = True
    finally:
        write_json(args.output / "report.json", report)
    print(args.output / "report.json")


if __name__ == "__main__":
    main()
