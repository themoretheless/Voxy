#!/usr/bin/env python3
"""Assemble an offline editor and its matching runners. Never replace a prior build."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import stat
import struct
import subprocess
import sys
import tempfile
import zipfile

TOOLS = ("voxy_editor", "voxy_game", "voxy_player", "voxy_qualify")
ROOT = Path(__file__).resolve().parents[1]


def architecture(file, platform):
    """Reject a wrong host or mixed-architecture input before writing the output."""
    with file.open("rb") as source:
        header = source.read(64)
        if len(header) == 64:
            if platform == "macos" and header.startswith(b"\xcf\xfa\xed\xfe"):
                return struct.unpack_from("<I", header, 4)[0]
            if platform == "linux" and header.startswith(b"\x7fELF\x02\x01"):
                return struct.unpack_from("<H", header, 18)[0]
            if platform == "windows" and header.startswith(b"MZ"):
                source.seek(struct.unpack_from("<I", header, 60)[0])
                signature = source.read(6)
                if signature.startswith(b"PE\0\0") and len(signature) == 6:
                    return struct.unpack_from("<H", signature, 4)[0]
    raise ValueError(f"invalid {platform} executable {file}")


def collect(bin_dir, platform, with_server=False):
    suffix = ".exe" if platform == "windows" else ""
    selected = (*TOOLS, "voxy_server") if with_server else TOOLS
    binaries = [bin_dir / (tool + suffix) for tool in selected]
    if len({architecture(file, platform) for file in binaries}) != 1:
        raise ValueError("editor and game runners use different architectures")
    return binaries


def resources(notices):
    docs = {"Getting started.md": ROOT / "docs" / "desktop.md"}
    for project in ("reference-3d-action", "reference-voxel-destruction", "reference-interactive-scene"):
        docs[f"{project}-LICENSE.md"] = ROOT / "examples" / project / "LICENSE.md"
    if notices is not None:
        docs["Third party notices.txt"] = notices
    return docs


def macos(output, binaries, docs, icon):
    if sys.platform != "darwin" or output.suffix != ".app":
        raise ValueError("local macOS builds require macOS and a new .app destination")
    # Claim a fresh directory before writing anything. No pre-existing
    # destination is touched even if another export starts concurrently.
    output.mkdir()
    try:
        contents = output / "Contents"
        mac = contents / "MacOS"
        assets = contents / "Resources"
        mac.mkdir(parents=True)
        assets.mkdir()
        plist = dict(CFBundleIdentifier="io.voxy.editor", CFBundleName="Voxy",
                     CFBundleDisplayName="Voxy", CFBundleExecutable="voxy_editor",
                     CFBundlePackageType="APPL", CFBundleVersion="1",
                     CFBundleShortVersionString="0.1.0", NSHighResolutionCapable=True)
        if icon:
            shutil.copyfile(icon, assets / "voxy.icns")
            plist["CFBundleIconFile"] = "voxy.icns"
        for name, source in docs.items():
            shutil.copyfile(source, assets / name)
        (contents / "Info.plist").write_bytes(plistlib.dumps(plist))
        sign = ["/usr/bin/codesign", "--force", "--timestamp=none",
                "--options", "runtime", "--sign", "-"]
        for source in binaries:
            dest = mac / source.name
            shutil.copyfile(source, dest)
            dest.chmod(0o755)
            if dest.name != plist["CFBundleExecutable"]:
                subprocess.run([*sign, dest], check=True)
        subprocess.run([*sign, output], check=True)
        subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", output],
                       check=True)
    except BaseException:
        shutil.rmtree(output)
        raise


def desktop_zip(output, binaries, docs):
    if output.suffix.lower() != ".zip":
        raise ValueError("use a new .zip destination")
    entries = [(p.name, p, 0o755) for p in binaries]
    entries.extend((name, file, 0o644) for name, file in docs.items())
    with tempfile.TemporaryDirectory(dir=output.parent, prefix=".voxy-editor-") as tmp:
        archive = Path(tmp) / "Voxy.zip"
        with zipfile.ZipFile(archive, "x") as bundle:
            for name, file, mode in entries:
                info = zipfile.ZipInfo("Voxy/" + name)
                info.create_system = 3
                info.external_attr = (stat.S_IFREG | mode) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                with file.open("rb") as src, bundle.open(info, "w") as dest:
                    shutil.copyfileobj(src, dest, 1024 * 1024)
        with zipfile.ZipFile(archive) as bundle:
            if bundle.testzip():
                raise ValueError("ZIP integrity check failed")
        os.link(archive, output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=Path("target/release"))
    parser.add_argument("--platform", required=True, choices=("macos", "windows", "linux"))
    parser.add_argument("--with-server", action="store_true", help="include the matching session server and CLI")
    parser.add_argument("--icon", type=Path, help="macOS .icns")
    parser.add_argument("--notices", type=Path, help="include dependency licenses")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        out = args.output.absolute()
        if os.path.lexists(out):
            raise FileExistsError(f"preserving existing destination {out}")
        if args.icon and args.platform != "macos":
            raise ValueError("--icon requires macOS")
        binaries = collect(args.bin_dir, args.platform, args.with_server)
        docs = resources(args.notices)
        for file in docs.values():
            if not file.is_file():
                raise ValueError(f"missing documentation {file}")
        out.parent.mkdir(parents=True, exist_ok=True)
        if args.platform == "macos":
            macos(out, binaries, docs, args.icon)
        else:
            desktop_zip(out, binaries, docs)
            with out.open("rb") as file:
                digest = hashlib.file_digest(file, "sha256").hexdigest()
            print(f"SHA256 {digest}")
        print(out)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
