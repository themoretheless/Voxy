"""Four-step scene-liquid replay. Run on a POSIX host with Python 3.10+."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import resource
import shutil
import statistics
import subprocess
import time


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CRATE = ROOT / "crates/voxy_gameplay"
CASES = {"spin": 1, "control": 5}


def sources(work):
    """Copy just the gameplay source. Never apply a patch to the checkout."""
    for arm in "ab":
        shutil.copytree(CRATE / "src", work / arm / "src")
    patch = ["git", "apply", str(HERE / "supported.patch")]
    if subprocess.run(patch + ["--check"], cwd=work / "b", stderr=subprocess.DEVNULL).returncode:
        subprocess.run(patch + ["--reverse"], cwd=work / "a", check=True)
    else:
        subprocess.run(patch, cwd=work / "b", check=True)


def artifacts(target):
    cmd = ["cargo", "build", "--offline", "--locked", "--release", "-j2",
           "--target-dir", str(target), "-p", "voxy_gameplay", "--lib",
           "--message-format=json-render-diagnostics"]
    tree = ["cargo", "tree", "--offline", "--locked", "--prefix", "none",
            "--depth", "1", "-e", "normal", "-p", "voxy_gameplay"]
    direct = subprocess.check_output(tree, cwd=ROOT, text=True).splitlines()[1:]
    required = {line.split()[0]: line.split()[1].removeprefix("v") for line in direct}
    paths = {}
    for line in subprocess.check_output(cmd, cwd=ROOT).splitlines():
        row = json.loads(line)
        if row["reason"] == "compiler-artifact":
            name = row["target"]["name"]
            version = row["package_id"].split("#")[-1].split("@")[-1]
            if required.get(name) != version:
                continue
            for path in row["filenames"]:
                if path.endswith(".rlib") and name in required:
                    paths.setdefault(name, set()).add(path)
    result = {}
    for name in required:
        (result[name],) = paths[name]
    return result


def build(work, libraries):
    deps = Path(libraries["voxy_scene"]).parent
    # Cargo also emits the public copy of each rlib one directory above deps.
    if deps.name != "deps":
        deps = deps / "deps"
    compiler = ["rustc", "--edition=2024", "-O", "-L", f"dependency={deps}"]
    for arm in "ab":
        lib = work / f"libvoxy_gameplay-{arm}.rlib"
        cmd = compiler + ["--crate-name", "voxy_gameplay", "--crate-type=lib",
                          "-Ccodegen-units=3", "-o", str(lib), str(work / arm / "src/lib.rs")]
        for name, path in libraries.items():
            cmd.extend(["--extern", f"{name}={path}"])
        subprocess.run(cmd, cwd=ROOT, check=True)
        cmd = compiler + ["-o", str(work / (arm + "measure")), str(HERE / "measure.rs"),
                          "--extern", f"voxy_gameplay={lib}"]
        for name in ["glam", "physics", "voxy_scene", "blake3"]:
            cmd.extend(["--extern", f"{name}={libraries[name]}"])
        subprocess.run(cmd, cwd=ROOT, check=True)


def run(work, arm, case, reps, expected):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.perf_counter()
    data = subprocess.check_output([work / (arm + "measure"), case, str(reps)])
    wall = time.perf_counter() - start
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if not data or data != expected.setdefault(case, data):
        raise RuntimeError(f"State mismatch for {case} ({arm})")
    cpu = after.ru_utime - before.ru_utime + (after.ru_stime - before.ru_stime)
    return dict(arm=arm, case=case, n=reps, wall=wall / reps, cpu=cpu / reps,
                bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def schedule():
    for block in range(5):
        for sample in range(20):
            for case in CASES:
                for arm in ("ab" if (block + sample) % 2 == 0 else "ba"):
                    yield block, sample, case, arm


def measure(work):
    expected = {}
    with (work / "runs.jsonl").open("x") as log:
        for arm in "ab":
            for case in CASES:
                print("warmup", run(work, arm, case, 1, expected), flush=True)
        for block, sample, case, arm in schedule():
            row = run(work, arm, case, CASES[case], expected)
            print(json.dumps(dict(row, block=block, sample=sample)), file=log, flush=True)


def report(work):
    rows = [json.loads(line) for line in (work / "runs.jsonl").read_text().splitlines()]
    for row, key in zip(rows, schedule(), strict=True):
        if (row["block"], row["sample"], row["case"], row["arm"]) != key or row["n"] != CASES[key[2]]:
            raise ValueError("Unexpected arm, order or sample count")
    for case in CASES:
        records = [r for r in rows if r["case"] == case]
        (digest,) = {(r["bytes"], r["sha256"]) for r in records}
        print(case, digest)
        for arm in "ab":
            for metric in ["cpu", "wall"]:
                values = sorted(1000 * r[metric] for r in records if r["arm"] == arm)
                if not all(math.isfinite(v) and v > 0 for v in values):
                    raise ValueError("Invalid duration")
                def pct(p):
                    return values[math.ceil(len(values) * p / 100) - 1]
                print(f"{arm} {metric:4} n={len(values)} p50={statistics.median(values):.3f} "
                      f"p95={pct(95):.3f} p99={pct(99):.3f} IQR={pct(75)-pct(25):.3f} ms")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--summary-only", action="store_true")
    opts = parser.parse_args()
    work = opts.work.resolve()
    if not opts.summary_only:
        if work.is_relative_to(ROOT):
            parser.error("Choose a new temporary directory outside the checkout")
        work.mkdir()
        sources(work)
        build(work, artifacts(work / "target"))
        measure(work)
    report(work)
