"""Release A/B of public extinction packing and offscreen scene presentation."""
import argparse
import hashlib
import json
import math
import shutil
import statistics
import subprocess
from pathlib import Path

from transport import original

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CASES = ['1920-true', '640-true', '640-false']
VARIANTS = ['before', 'after']


def workspace(out):
    """Build only in a fresh tree. The renderer sources are independent copies."""
    work = out / 'workspace'
    (work / 'crates').mkdir(parents=True)
    for name in ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml']:
        shutil.copyfile(ROOT / name, work / name)
    for path in ROOT.iterdir():
        if path.is_dir() and path.name not in ['crates', 'target'] and not path.name.startswith('.'):
            (work / path.name).symlink_to(path, target_is_directory=True)
    for path in (ROOT / 'crates').iterdir():
        dest = work / 'crates' / path.name
        if path.name == 'voxy_render':
            shutil.copytree(path, dest, ignore=shutil.ignore_patterns('target'))
        elif path.is_dir():
            dest.symlink_to(path, target_is_directory=True)
    return work


def build(out):
    work = workspace(out)
    render = Path('crates/voxy_render/src')
    # Keep ray traversal identical in both arms. Only A builds zeroed rays
    # and colours and uses the full diagnostic readback transport.
    original(work / render)
    subprocess.run(['patch', '-s', '-p4', '-i', str(HERE / 'baseline.patch')],
                   cwd=work / render, check=True)
    for variant in VARIANTS:
        if variant == 'after':
            for name in ['droplet_extinction.rs', 'scene_fog.rs']:
                shutil.copyfile(ROOT / render / name, work / render / name)
        target = out / 'target'
        cargo = ['cargo', 'build', '--release', '--locked', '--offline', '-j2',
                 '--target-dir', str(target), '-p', 'voxy_render', '--lib', '--example', 'droplet_extinction_smoke',
                 '--message-format=json-render-diagnostics']
        deps = {}
        for line in subprocess.check_output(cargo, cwd=work).splitlines():
            artifact = json.loads(line)
            if artifact['reason'] == 'compiler-artifact':
                for path in artifact['filenames']:
                    if path.endswith('.rlib'):
                        deps[artifact['target']['name']] = path
        for prefix, source in [('', 'cpu.rs'), ('gpu-', 'gpu.rs')]:
            names = ['glam', 'voxy_render'] + (['wgpu', 'pollster'] if prefix else [])
            cmd = ['rustc', '--edition', '2024', '-O', '-L', f'dependency={target}/release/deps']
            for dep in names:
                cmd += ['--extern', f'{dep}={deps[dep]}']
            subprocess.run(cmd + [str(HERE / source), '-o', str(out / (prefix + variant))],
                           cwd=work, check=True)


def measure(out):
    for prefix in ['gpu-', '']:
        for pair in range(1, 6):
            for mode in VARIANTS[::1 if pair % 2 else -1]:
                name = prefix + mode
                with (out / f'{name}-{pair}.log').open('xb') as log:
                    subprocess.run([str(out / name)], cwd=out, stdout=log, check=True)
            if prefix:
                for case in CASES:
                    a, b = [(out / f'gpu-{mode}-{case}.rgba').read_bytes() for mode in VARIANTS]
                    if a != b:
                        raise ValueError(f'RGBA mismatch in pair {pair}, {case}')
            else:
                a, b = [(out / f'{mode}-{pair}.log').read_text().splitlines()[0] for mode in VARIANTS]
                if a != b:
                    raise ValueError(f'ABI fingerprint mismatch in pair {pair}')


def summary(out):
    report = {}
    for prefix in ['gpu-', '']:
        for mode in VARIANTS:
            label = prefix + mode
            data = {}
            for pair in range(1, 6):
                for line in (out / f'{label}-{pair}.log').read_text().splitlines():
                    case, *values = line.split()
                    if case in ['adapter', 'frame', 'bytes']:
                        continue
                    data.setdefault(case, [[] for _ in range(5)])[pair - 1].append(float(values[0]))
            report[label] = {}
            for case, runs in data.items():
                samples = sorted(v for run in runs for v in run)

                def pct(p):
                    return samples[math.ceil(len(samples) * p) - 1]

                report[label][case] = dict(n=len(samples), p50_us=statistics.median(samples),
                    p95_us=pct(.95), p99_us=pct(.99), iqr_us=pct(.75) - pct(.25),
                    medians_us=[statistics.median(run) for run in runs])
    report['rgba_sha256'] = {}
    for case in CASES:
        a, b = [(out / f'gpu-{mode}-{case}.rgba').read_bytes() for mode in VARIANTS]
        if a != b:
            raise ValueError('final RGBA mismatch')
        report['rgba_sha256'][case] = hashlib.sha256(a).hexdigest()
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('--summary-only', action='store_true')
    options = parser.parse_args()
    folder = options.out.resolve()
    if not options.summary_only:
        folder.mkdir()
        build(folder)
        measure(folder)
    print(json.dumps(summary(folder), indent=2))
