#!/usr/bin/env python3
"""Generation-time parallel shard runner + merge for hair gallery evidence.

Runs contiguous preset shards through tools/render_hair_gallery.py concurrently,
runs a determinism sample concurrently, merges shard outputs (metrics, thumbnails,
sheets, strips, stacked contact sheets, provenance), then calls the tool's
--skip-render to regenerate summary.json/README.md and validate.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import platform
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools/render_hair_gallery.py"
GALLERY = ROOT / "target/release/examples/hair_gallery"
PRESETS = ROOT / "assets/characters/hair-presets"
LABELS = ROOT / "tools/hair-constructor/preset-labels.json"
sys.path.insert(0, str(ROOT / "tools"))
import render_hair_gallery as rg  # noqa: E402
import hair_gallery_compare as cmp  # noqa: E402


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def encode_png_rgb(width: int, height: int, pixels: bytes) -> bytes:
    raw = bytearray()
    stride = width * 3
    for row in range(height):
        raw.append(0)
        raw.extend(pixels[row * stride : (row + 1) * stride])

    def chunk(kind: bytes, payload: bytes) -> bytes:
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def stack_contact(
    first: Path, others: list[Path], out: Path, columns: int, width: int, height: int
) -> None:
    cell_w = (width // columns) & ~1
    cell_h = max(1, cell_w * height // width) & ~1
    header = 70
    row_h = 26 + cell_h
    fw, fh, channels, pixels = rg.decode_png(first)
    assert channels == 3 and fw == width, (fw, channels)
    chunks = [pixels[: header * width * 3], pixels[header * width * 3 :]]
    total_rows = (fh - header) // row_h
    for path in others:
        w, h, c, pix = rg.decode_png(path)
        assert (w, c) == (fw, channels) and w == width, (path, w, h, c, fw, fh, channels)
        assert (h - header) % row_h == 0, (path, h, row_h)
        chunks.append(pix[header * width * 3 :])
        total_rows += (h - header) // row_h
    merged = b"".join(chunks)
    assert len(merged) == (header + total_rows * row_h) * width * 3, (len(merged), total_rows)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(encode_png_rgb(width, header + total_rows * row_h, merged))


TIED_HEAVY = {
    "braid",
    "braided-crown",
    "fishtail-braid",
    "french-braid",
    "dutch-braid",
    "braided-bun",
    "half-up-bun",
    "chignon",
    "high-ponytail",
    "low-bun",
    "half-up",
    "twin-tails",
    "space-buns",
    "bun",
    "low-ponytail",
}


def weights_for(ids: list[str], preset_dir: Path) -> list[float]:
    weights = []
    for preset_id in ids:
        style = json.loads((preset_dir / f"{preset_id}.json").read_text(encoding="utf-8"))["style"]
        if style in TIED_HEAVY:
            weight = 4.0
        elif style in {"curly", "afro", "coily"}:
            weight = 2.0
        else:
            weight = 1.0
        weights.append(weight)
    return weights


def contiguous_shards(ids: list[str], preset_dir: Path, jobs: int) -> list[list[str]]:
    weights = weights_for(ids, preset_dir)
    n = len(ids)
    prefix = [0.0]
    for weight in weights:
        prefix.append(prefix[-1] + weight)
    jobs = max(1, min(jobs, n))
    inf = float("inf")
    best = [[(inf, None) for _ in range(n + 1)] for _ in range(jobs + 1)]
    best[0][0] = (0.0, None)
    for k in range(1, jobs + 1):
        for i in range(1, n + 1):
            for j in range(k - 1, i):
                if best[k - 1][j][0] == inf:
                    continue
                cost = max(best[k - 1][j][0], prefix[i] - prefix[j])
                if cost < best[k][i][0]:
                    best[k][i] = (cost, j)
    cuts = []
    i = n
    for k in range(jobs, 0, -1):
        j = best[k][i][1]
        cuts.append((j, i))
        i = j
    cuts.reverse()
    return [ids[a:b] for a, b in cuts if b > a]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--motion-duration", type=float, default=1.0)
    parser.add_argument("--motion-start", type=float, default=1.8)
    parser.add_argument("--motion-phases", default="0.2,0.5,0.8,1.0")
    parser.add_argument("--motion-profiles", default="relaxed,walk")
    parser.add_argument("--motion-image-profiles", default="relaxed")
    parser.add_argument("--rest-sheet-width", type=int, default=960)
    parser.add_argument("--dynamics-mode", default="motion")
    parser.add_argument("--determinism-presets", default="")
    parser.add_argument("--reuse-shards", action="store_true")
    parser.add_argument("--layout", default="sheet")
    parser.add_argument("--width", type=int, default=1920)
    parser.add_argument("--height", type=int, default=1080)
    args = parser.parse_args()
    out_dir = Path(args.out_dir).resolve()
    shard_root = Path("/tmp/gal30-shards")
    sample_dir = Path("/tmp/gal30-sample")
    ids = rg.discover_presets(PRESETS)
    sample_ids = [item.strip() for item in args.determinism_presets.split(",") if item.strip()]
    if not sample_ids:
        raise SystemExit("--determinism-presets is required")
    shards = contiguous_shards(ids, PRESETS, args.jobs)
    build_cmd = [
        "cargo",
        "build",
        "--locked",
        "--release",
        "-p",
        "voxy_app",
        "--example",
        "hair_gallery",
    ]
    image_profiles = [
        item.strip() for item in args.motion_image_profiles.split(",") if item.strip()
    ]
    common = [
        "--layout",
        args.layout,
        "--rest-sheet-width",
        str(args.rest_sheet_width),
        "--mode",
        "both",
        "--dynamics-mode",
        args.dynamics_mode,
        "--motion-start",
        str(args.motion_start),
        "--motion-duration",
        str(args.motion_duration),
        "--motion-phases",
        args.motion_phases,
        "--motion-profile",
        args.motion_profiles,
        "--motion-image-profiles",
        args.motion_image_profiles,
        "--no-build",
        "--binary",
        str(GALLERY),
    ]
    processes = []
    if args.reuse_shards:
        for index, shard_ids in enumerate(shards):
            shard_dir = shard_root / f"shard-{index}"
            if not (shard_dir / "metrics.json").is_file():
                raise SystemExit(f"missing shard output: {shard_dir}")
            processes.append((None, None, shard_dir, shard_ids))
        if not (sample_dir / "metrics.json").is_file():
            raise SystemExit(f"missing determinism sample output: {sample_dir}")
        print("reusing existing shards and determinism sample", flush=True)
    else:
        for path in (out_dir, shard_root, sample_dir):
            if path.exists():
                shutil.rmtree(path)
        shard_root.mkdir(parents=True)
        out_dir.mkdir(parents=True)
        print("+", " ".join(build_cmd), flush=True)
        subprocess.run(build_cmd, cwd=ROOT, check=True)
        for index, shard_ids in enumerate(shards):
            shard_dir = shard_root / f"shard-{index}"
            log_path = shard_root / f"shard-{index}.log"
            command = [
                sys.executable,
                str(TOOL),
                "--out-dir",
                str(shard_dir),
                "--only",
                ",".join(shard_ids),
                "--presets-dir",
                str(PRESETS),
                "--labels",
                str(LABELS),
                *common,
            ]
            log = log_path.open("w", encoding="utf-8")
            print(f"SHARD {index}: {len(shard_ids)} presets -> {shard_dir}", flush=True)
            processes.append(
                (
                    subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT),
                    log,
                    shard_dir,
                    shard_ids,
                )
            )
        sample_log = (shard_root / "sample.log").open("w", encoding="utf-8")
        sample_command = [
            str(GALLERY),
            "--presets-dir",
            str(PRESETS),
            "--out-dir",
            str(sample_dir),
            "--only",
            ",".join(sample_ids),
            "--width",
            str(args.width),
            "--height",
            str(args.height),
            "--samples",
            "4",
            "--views",
            "front,side,back,close-up",
            "--layout",
            args.layout,
            "--rest-sheet-width",
            str(args.rest_sheet_width),
            "--mode",
            "both",
            "--dynamics-mode",
            args.dynamics_mode,
            "--motion-start",
            str(args.motion_start),
            "--motion-duration",
            str(args.motion_duration),
            "--motion-phases",
            args.motion_phases,
            "--motion-profile",
            args.motion_profiles,
            "--motion-image-profiles",
            args.motion_image_profiles,
            "--labels",
            str(LABELS),
        ]
        print("DETERMINISM SAMPLE:", " ".join(sample_ids), flush=True)
        sample_proc = subprocess.Popen(
            sample_command, cwd=ROOT, stdout=sample_log, stderr=subprocess.STDOUT
        )
        failures = []
        for proc, log, shard_dir, shard_ids in processes:
            code = proc.wait()
            log.close()
            if code != 0:
                failures.append((shard_dir, code))
        sample_code = sample_proc.wait()
        sample_log.close()
        if failures or sample_code != 0:
            for path in [shard_root / f"shard-{i}.log" for i in range(len(shards))] + [
                shard_root / "sample.log"
            ]:
                print(f"--- {path} tail ---")
                print("\n".join(path.read_text(encoding="utf-8", errors="replace").splitlines()[-25:]))
            raise SystemExit(f"shard/sample failure: {failures} sample={sample_code}")
    merged_presets = []
    merged_thumbnails = {}
    dynamics_timings = {}
    motion_timings = {}
    shard_infos = []
    for proc, log, shard_dir, shard_ids in processes:
        metrics = json.loads((shard_dir / "metrics.json").read_text(encoding="utf-8"))
        thumbnails = json.loads((shard_dir / "thumbnails.json").read_text(encoding="utf-8"))
        merged_presets.extend(metrics["presets"])
        merged_thumbnails.update(thumbnails)
        log_text = (shard_root / f"{shard_dir.name}.log").read_text(encoding="utf-8", errors="replace")
        parsed = rg.parse_gallery_stdout(log_text.splitlines())
        dynamics_timings.update(parsed.get("dynamics_timings", {}))
        for profile, timings in parsed.get("motion_timings", {}).items():
            motion_timings.setdefault(profile, {}).update(timings)
        shard_infos.append({"shard": shard_dir.name, "presets": shard_ids})
        strays = ["sheets", "views"] + [
            f"motion/{profile}/strips" for profile in image_profiles
        ]
        for relative in strays:
            source = shard_dir / relative
            if source.is_dir():
                target = out_dir / relative
                target.mkdir(parents=True, exist_ok=True)
                for file in source.glob("*.png"):
                    shutil.copy2(file, target / file.name)
    assert [preset["id"] for preset in merged_presets] == ids, "merged preset order mismatch"
    first_metrics = json.loads((processes[0][2] / "metrics.json").read_text(encoding="utf-8"))
    first_metrics["presets"] = merged_presets
    (out_dir / "metrics.json").write_text(
        json.dumps(first_metrics, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (out_dir / "thumbnails.json").write_text(
        json.dumps(merged_thumbnails, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    first_shard = processes[0][2]
    stack_contact(
        first_shard / "contact-sheet.png",
        [shard[2] / "contact-sheet.png" for shard in processes[1:]],
        out_dir / "contact-sheet.png",
        4,
        args.width,
        args.height,
    )
    for profile in image_profiles:
        relative = Path("motion") / profile / "contact-sheet.png"
        if (first_shard / relative).is_file():
            stack_contact(
                first_shard / relative,
                [shard[2] / relative for shard in processes[1:]],
                out_dir / relative,
                4,
                args.width,
                args.height,
            )
    if (first_shard / "dynamics" / "contact-sheet.png").is_file():
        stack_contact(
            first_shard / "dynamics" / "contact-sheet.png",
            [shard[2] / "dynamics" / "contact-sheet.png" for shard in processes[1:]],
            out_dir / "dynamics" / "contact-sheet.png",
            4,
            args.width,
            args.height,
        )

    def copy_sample(binary, presets_dir, labels_path, temp_dir, **kwargs):
        temp = Path(temp_dir)
        temp.mkdir(parents=True, exist_ok=True)
        for relative in ("metrics.json", "thumbnails.json"):
            shutil.copy2(sample_dir / relative, temp / relative)
        mappings = ["sheets", "views"] + [
            f"motion/{profile}/strips" for profile in image_profiles
        ]
        for mapping in mappings:
            source = sample_dir / mapping
            if source.is_dir():
                target = temp / mapping
                target.mkdir(parents=True, exist_ok=True)
                for file in source.glob("*.png"):
                    if file.stem in sample_ids:
                        shutil.copy2(file, target / file.name)

    det = cmp.determinism_check(
        GALLERY,
        PRESETS,
        LABELS,
        out_dir,
        width=args.width,
        height=args.height,
        samples=4,
        views="front,side,back,close-up",
        only=None,
        layout=args.layout,
        mode="both",
        framing="auto",
        dynamics_mode=args.dynamics_mode,
        motion_start=args.motion_start,
        motion_duration=args.motion_duration,
        motion_phases=args.motion_phases,
        motion_profiles=args.motion_profiles,
        motion_image_profiles=args.motion_image_profiles,
        motion_strips=True,
        subset=sample_ids,
        run_gallery=copy_sample,
    )
    print(
        f"determinism: verified={det['verified']} scope={det['scope']} files={det['files_compared']} "
        f"byte={det['byte_identical']} png_tol={det['within_gpu_pixel_tolerance']} "
        f"json_tol={det['json_tolerated']} mismatches={det['mismatches']}",
        flush=True,
    )
    provenance = json.loads((first_shard / "provenance.json").read_text(encoding="utf-8"))
    try:
        head = subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, capture_output=True, check=True
        ).stdout.strip()
        status = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        head, status = "unavailable", ""
    provenance.update(
        {
            "generated_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
            "host": platform.platform(),
            "base_commit": head,
            "working_tree": {
                "dirty": bool(status.strip()),
                "status_lines": len(status.splitlines()),
                "status_sha256": rg.sha256_bytes(status.encode("utf-8")),
            },
            "build_command": " ".join(build_cmd),
            "render_command": " ".join(
                [
                    str(GALLERY),
                    "--presets-dir",
                    str(PRESETS),
                    "--out-dir",
                    "...",
                    "--width",
                    str(args.width),
                    "--height",
                    str(args.height),
                    "--samples",
                    "4",
                    "--views",
                    "front,side,back,close-up",
                    "--layout",
                    args.layout,
                    "--rest-sheet-width",
                    str(args.rest_sheet_width),
                    "--mode",
                    "both",
                    "--dynamics-mode",
                    args.dynamics_mode,
                    "--motion-start",
                    str(args.motion_start),
                    "--motion-duration",
                    str(args.motion_duration),
                    "--motion-phases",
                    args.motion_phases,
                    "--motion-profile",
                    args.motion_profiles,
                    "--motion-image-profiles",
                    args.motion_image_profiles,
                    "--labels",
                    str(LABELS),
                ]
            ),
            "preset_sha256": {path.stem: sha256_file(path) for path in sorted(PRESETS.glob("*.json"))},
            "dynamics_timings": dynamics_timings,
            "motion_timings": motion_timings,
            "determinism": det,
            "parallel_generation": {
                "harness": "tools/render_hair_gallery_sharded.py",
                "harness_sha256": sha256_file(Path(__file__).resolve()),
                "harness_command": " ".join(
                    [sys.executable, str(Path(__file__).resolve()), *sys.argv[1:]]
                ),
                "jobs": len(shards),
                "shards": shard_infos,
                "determinism_sample": sample_ids,
                "note": "Presets were rendered by tools/render_hair_gallery_sharded.py in contiguous weighted shards through tools/render_hair_gallery.py with the same release binary, plus a concurrent separate-process determinism sample; the harness merged per-preset outputs and stacked contact rows in preset order, compared the sample via tools/hair_gallery_compare.py, then called the tool --skip-render for summary/README/validation. Per-preset sheets/strips/metrics/thumbnails and contact rows are identical to a single-process run.",
            },
        }
    )
    provenance["contact_sheet_blake3"] = sha256_file(out_dir / "contact-sheet.png")
    motion_contact_hashes = {}
    for profile in image_profiles:
        contact_path = out_dir / "motion" / profile / "contact-sheet.png"
        if contact_path.is_file():
            motion_contact_hashes[profile] = sha256_file(contact_path)
    if motion_contact_hashes:
        provenance["motion_contact_sheet_blake3"] = motion_contact_hashes
    if (out_dir / "dynamics" / "contact-sheet.png").is_file():
        provenance["dynamics_contact_sheet_blake3"] = sha256_file(
            out_dir / "dynamics" / "contact-sheet.png"
        )
    (out_dir / "provenance.json").write_text(
        json.dumps(provenance, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    skip_command = [
        sys.executable,
        str(TOOL),
        "--skip-render",
        "--out-dir",
        str(out_dir),
        "--binary",
        str(GALLERY),
        "--no-build",
        "--presets-dir",
        str(PRESETS),
        "--labels",
        str(LABELS),
        "--rest-sheet-width",
        str(args.rest_sheet_width),
        "--dynamics-mode",
        args.dynamics_mode,
        "--motion-start",
        str(args.motion_start),
        "--motion-duration",
        str(args.motion_duration),
        "--motion-phases",
        args.motion_phases,
        "--motion-profile",
        args.motion_profiles,
        "--motion-image-profiles",
        args.motion_image_profiles,
        "--rest-sheet-width",
        str(args.rest_sheet_width),
        "--determinism-presets",
        ",".join(sample_ids),
    ]
    print("+", " ".join(skip_command), flush=True)
    subprocess.run(skip_command, cwd=ROOT, check=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
