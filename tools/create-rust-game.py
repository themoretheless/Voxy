#!/usr/bin/env python3
"""Create a standalone Cargo project. Never invoke Cargo or execute project code."""

import argparse
import json
from pathlib import Path
import shutil

ENGINE = Path(__file__).resolve().parents[1]
STARTER = ENGINE / "examples" / "host-game"
FILES = (
    "Cargo.lock",
    ".gitignore",
    "src/main.rs",
    "project.voxy",
    "assets.json",
    "main.scene.json",
    "triangle.obj",
    "README.md",
)


def create(destination: Path) -> Path:
    """Copy only the tracked starter inputs into a new, exclusively created directory."""
    if not destination.name or destination.name == "..":
        raise ValueError("choose a new project directory")
    target = destination.parent.resolve(strict=True) / destination.name
    manifest = (STARTER / "Cargo.toml").read_text(encoding="utf-8")
    for dependency in ("crates/voxy_editor", "crates/voxy_scene", "vendor/wgpu", "vendor/wgpu-hal"):
        source = (ENGINE / dependency).resolve(strict=True)
        marker = f'"../../{dependency}"'
        if manifest.count(marker) != 1 or not (source / "Cargo.toml").is_file():
            raise ValueError(f"missing starter dependency: {dependency}")
        # JSON string quoting escapes quotes and backslashes in TOML basic strings.
        manifest = manifest.replace(marker, json.dumps(source.as_posix(), ensure_ascii=False))
    inputs = [(STARTER / name, name) for name in FILES]
    inputs.append((ENGINE / "rust-toolchain.toml", "rust-toolchain.toml"))
    for source, _ in inputs:
        if not source.is_file() or source.is_symlink():
            raise ValueError(f"missing or linked starter input: {source}")

    # Never merge into a pre-existing checkout, even one with a dangling symlink.
    target.mkdir(mode=0o700)
    (target / "src").mkdir()
    for source, name in inputs:
        with source.open("rb") as reader, (target / name).open("xb") as writer:
            shutil.copyfileobj(reader, writer)
    with (target / "Cargo.toml").open("x", encoding="utf-8") as output:
        output.write(manifest)
    return target


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="new directory under an existing parent")
    args = parser.parse_args()
    try:
        created = create(args.directory)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
    print(f"Created {created}. Review the source, then run cargo build --locked there.")


if __name__ == "__main__":
    main()
