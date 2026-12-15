#!/usr/bin/env python3
"""Build a signed arm64 NativeActivity APK using explicit Android SDK/NDK paths."""
import argparse
import hashlib
import json
from xml.etree import ElementTree
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]


def run(*args, env=None):
    subprocess.run([str(arg) for arg in args], check=True, cwd=ROOT, env=env)


def validate_library(path):
    """Reject a wrong architecture or load segment layout before APK packaging."""
    data = path.read_bytes()
    if len(data) < 64 or data[:6] != b'\x7fELF\x02\x01':
        raise ValueError('Expected a little-endian ELF64 Android library')
    kind, machine = struct.unpack_from('<HH', data, 16)
    if kind != 3 or machine != 183:
        raise ValueError('Expected an AArch64 shared library')
    offset = struct.unpack_from('<Q', data, 32)[0]
    size, count = struct.unpack_from('<HH', data, 54)
    if size != 56 or not count or offset < 64 or offset + size * count > len(data):
        raise ValueError('Invalid ELF program header table')
    loads = 0
    for index in range(count):
        header = struct.unpack_from('<IIQQQQQQ', data, offset + index * size)
        tag, _, file_offset, address, _, file_size, memory_size, alignment = header
        if tag != 1:
            continue
        loads += 1
        if (alignment < 16384 or alignment & (alignment - 1)
                or file_offset % 16384 != address % 16384
                or file_size > memory_size or file_offset + file_size > len(data)):
            raise ValueError('ELF load segment is invalid or incompatible with 16 KiB pages')
    if not loads:
        raise ValueError('ELF library contains no load segments')


def select_device(adb, requested=None):
    """Select one online device before a build/install; never guess among devices."""
    output = subprocess.check_output([str(adb), 'devices'], text=True)
    devices = []
    for line in output.splitlines():
        fields = line.split()
        if len(fields) == 2 and fields[1] == 'device':
            devices.append(fields[0])
    if requested is not None:
        if requested not in devices:
            raise ValueError('Selected adb device is missing, offline or unauthorized')
        return requested
    if len(devices) != 1:
        raise ValueError('Install requires one online adb device; use --device SERIAL to select explicitly')
    return devices[0]


def check_signing_tools(tools):
    """macOS can expose java and keytool launchers even without a usable JDK."""
    for args in (['java', '-version'], ['keytool', '-help'], [str(tools / 'apksigner'), '--version']):
        try:
            result = subprocess.run(args, capture_output=True, text=True, timeout=30)
            if result.returncode == 0:
                continue
            reason = (result.stderr or result.stdout or 'startup failed').strip()[:400]
        except (OSError, subprocess.TimeoutExpired) as error:
            reason = str(error)
        raise ValueError(f'Cannot run {args[0]}. Check JAVA_HOME and PATH. {reason}')


def stage_input(source, dest, limit):
    """Freeze the exact bounded bytes examined by the host before signing."""
    source = Path(source)
    if not source.is_file() or not 0 < source.stat().st_size <= limit:
        raise ValueError(f'Expected a nonempty regular file up to {limit} bytes: {source}')
    digest = hashlib.sha256()
    count = 0
    with source.open('rb') as reader, dest.open('wb') as writer:
        while chunk := reader.read(1024 * 1024):
            count += len(chunk)
            if count > limit:
                raise ValueError(f'Input grew beyond byte budget: {source}')
            digest.update(chunk)
            writer.write(chunk)
    if not count:
        raise ValueError(f'Empty input: {source}')
    return digest.hexdigest()


def prepare_game(staging, source, player, title, qa, replay, orientation=None, watch=None):
    if watch and (not qa or replay):
        raise ValueError('--watch requires live --qa mode')
    if orientation not in (None, 'landscape', 'portrait'):
        raise ValueError('Invalid game orientation')
    if replay and not qa:
        raise ValueError('--replay requires --qa')
    package = staging / 'game.vpak'
    identity = stage_input(source, package, 256 * 1024 * 1024)
    app_id = 'dev.voxy.game.g' + identity[:20]
    if qa:
        app_id += '.replay' if replay else '.qa'
    command = ([str(Path(player).resolve())] if player else
               ['cargo', 'run', '--locked', '--release', '-p', 'voxy_app', '--bin', 'voxy_player', '--'])
    command += [str(package), '--headless']
    if replay:
        tape = staging / 'replay.json'
        stage_input(replay, tape, 256 * 1024)
        command += ['--replay', str(tape)]
    elif watch:
        # Use the same bounds and identifier validation as desktop replay.
        sample = staging / 'watch.json'
        sample.write_text(json.dumps(dict(version=1, viewport=[960, 540], ticks=1,
                                          samples=[0], watch=watch)))
        command += ['--replay', str(sample)]
    else:
        command += ['--ticks', '1']
    result = subprocess.run(command, check=True, cwd=ROOT, stdout=subprocess.PIPE, text=True, timeout=1800)
    report = json.loads(result.stdout)
    label = title if title is not None else report['name']
    if (not isinstance(label, str) or not 1 <= len(label.strip()) <= 64
            or not label.isprintable() or label.strip().startswith(('@', '?'))):
        raise ValueError('Use --title with 1 to 64 printable characters and a literal label')
    schema = 'http://schemas.android.com/apk/res/android'
    ElementTree.register_namespace('android', schema)
    manifest = ElementTree.parse(ROOT / 'mobile/android/AndroidManifest.xml')
    manifest.getroot().set('package', app_id)
    app = manifest.getroot().find('application')
    app.set(f'{{{schema}}}label', label.strip())
    app.set(f'{{{schema}}}theme', '@android:style/Theme.Material.NoActionBar.Fullscreen')
    if orientation:
        activity = app.find('activity')
        activity.set(f'{{{schema}}}screenOrientation',
                     'sensorLandscape' if orientation == 'landscape' else 'sensorPortrait')
    if qa:
        app.set(f'{{{schema}}}debuggable', 'true')
    manifest.write(staging / 'AndroidManifest.xml', encoding='utf-8', xml_declaration=True)
    return app_id


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Check prerequisites without building')
    parser.add_argument('--install', action='store_true', help='Install on the selected adb device')
    parser.add_argument('--device', help='Explicit adb serial for --install')
    parser.add_argument('--game', type=Path, help='Embed a standalone .vpak instead of the demo')
    parser.add_argument('--player', type=Path, help='Host voxy_player binary used for game validation')
    parser.add_argument('--orientation', choices=('portrait', 'landscape'),
                        help='Optional preferred axis for a game. Otherwise follow the device')
    parser.add_argument('--title', help='Android launcher label, defaults to the game name')
    parser.add_argument('--qa', action='store_true', help='Separate debuggable diagnostics package')
    parser.add_argument('--replay', type=Path, help='Sandboxed fixed input run, requires --game and --qa')
    parser.add_argument('--watch', action='append', help='Observe an object ID in live QA. Repeat for multiple IDs')
    args = parser.parse_args()
    if args.watch and (not args.game or not args.qa or args.replay):
        parser.error('--watch requires --game and --qa without --replay')
    if not args.game and (args.qa or args.player or args.title is not None or args.replay or args.orientation):
        parser.error('--qa, --player, --title, --orientation and --replay require --game')
    if args.replay and not args.qa:
        parser.error('--replay requires --qa')
    if args.device is not None and not args.install:
        parser.error('--device requires --install')
    sdk = os.environ.get('ANDROID_HOME') or os.environ.get('ANDROID_SDK_ROOT')
    ndk = os.environ.get('ANDROID_NDK_HOME')
    if not sdk or not ndk:
        raise ValueError('Set ANDROID_HOME and ANDROID_NDK_HOME to installed SDK and NDK directories')
    sdk, ndk = Path(sdk).resolve(), Path(ndk).resolve()
    host = {'Darwin': 'darwin-x86_64', 'Linux': 'linux-x86_64'}.get(platform.system())
    if host is None:
        raise ValueError('This packaging script currently supports macOS/Linux hosts')
    tools = sdk / 'build-tools' / os.environ.get('VOXY_ANDROID_BUILD_TOOLS', '35.0.0')
    toolchain = ndk / 'toolchains/llvm/prebuilt' / host / 'bin'
    linker = toolchain / 'aarch64-linux-android26-clang'
    android_jar = sdk / 'platforms/android-35/android.jar'
    for path in [linker, toolchain / 'aarch64-linux-android26-clang++',
                 toolchain / 'llvm-ar', android_jar,
                 tools / 'aapt2', tools / 'zipalign', tools / 'apksigner']:
        if not path.is_file():
            raise ValueError(f'Missing Android prerequisite: {path}')
    check_signing_tools(tools)
    for name in ['cargo', 'rustup']:
        if not shutil.which(name):
            raise ValueError(f'Missing executable: {name}')
    installed = subprocess.check_output(['rustup', 'target', 'list', '--installed'], text=True)
    if 'aarch64-linux-android' not in installed.splitlines():
        raise ValueError('Install Rust target: rustup target add aarch64-linux-android')
    adb = sdk / 'platform-tools/adb'
    if args.install and not adb.is_file():
        raise ValueError(f'Missing adb: {adb}')
    selected_device = select_device(adb, args.device) if args.install else None
    if args.check:
        print('Android packaging prerequisites available; no compilation or device proof performed')
        return
    env = os.environ.copy()
    env['CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER'] = str(linker)
    env['CC_aarch64_linux_android'] = str(linker)
    env['CXX_aarch64_linux_android'] = str(toolchain / 'aarch64-linux-android26-clang++')
    env['AR_aarch64_linux_android'] = str(toolchain / 'llvm-ar')
    # Required for Android devices using 16 KiB memory pages.
    env['CARGO_ENCODED_RUSTFLAGS'] = env.get('CARGO_ENCODED_RUSTFLAGS', '') + (
        '\x1f' if env.get('CARGO_ENCODED_RUSTFLAGS') else '') + (
        '-Clink-arg=-Wl,-z,max-page-size=16384')
    output = ROOT / 'target/android'
    output.mkdir(parents=True, exist_ok=True)
    # Cargo publishes the demo, game and diagnostic cdylibs to the same path.
    # Serialize through the copy and signing steps, including first key creation.
    import fcntl
    target = Path(env.get('CARGO_TARGET_DIR', ROOT / 'target'))
    if not target.is_absolute():
        target = ROOT / target
    target.mkdir(exist_ok=True, parents=True)
    with (output / '.packaging.lock').open('ab') as signing, (
            target / '.voxy-mobile.lock').open('ab') as linking:
        fcntl.flock(signing, fcntl.LOCK_EX)
        fcntl.flock(linking, fcntl.LOCK_EX)
        package(args, env, output, target, tools, android_jar, adb, selected_device)


def package(args, env, output, target, tools, android_jar, adb, selected_device):
    key = output / 'debug.keystore'
    if not key.exists():
        run('keytool', '-genkeypair', '-keystore', key, '-storepass', 'android',
            '-keypass', 'android', '-alias', 'androiddebugkey', '-keyalg', 'RSA',
            '-keysize', '2048', '-validity', '10000', '-dname', 'CN=Voxy Development')
    # Development signing only. Never reuse this key for production distribution.
    with tempfile.TemporaryDirectory(prefix='voxy-apk-', dir=output) as staging:
        staging = Path(staging)
        manifest = ROOT / 'mobile/android/AndroidManifest.xml'
        app_id = 'dev.voxy.engine'
        extra = []
        if args.game:
            app_id = prepare_game(staging, args.game, args.player, args.title, args.qa, args.replay,
                                  args.orientation, args.watch)
            manifest = staging / 'AndroidManifest.xml'
            extra = ['--features', 'game-qa' if args.qa else 'game']
        run('cargo', 'build', '--locked', '-p', 'voxy_mobile', '--release',
            '--target', 'aarch64-linux-android', *extra, env=env)
        library = staging / 'libvoxy_mobile.so'
        shutil.copyfile(target/'aarch64-linux-android/release/libvoxy_mobile.so', library)
        validate_library(library)
        raw, aligned = staging / 'raw.apk', staging / 'aligned.apk'
        run(tools / 'aapt2', 'link', '-o', raw, '--manifest',
            manifest, '-I', android_jar,
            '--version-code', '1', '--version-name', '0.1.0')
        with zipfile.ZipFile(raw, 'a') as archive:
            archive.write(library, 'lib/arm64-v8a/libvoxy_mobile.so',
                          compress_type=zipfile.ZIP_STORED)
            if args.game:
                archive.write(staging/'game.vpak', 'assets/voxy/game.vpak', zipfile.ZIP_STORED)
            if args.replay:
                archive.write(staging/'replay.json', 'assets/voxy/replay.json', zipfile.ZIP_STORED)
            if args.watch:
                archive.write(staging/'watch.json', 'assets/voxy/watch.json', zipfile.ZIP_STORED)
        run(tools / 'zipalign', '-P', '16', '-f', '4', raw, aligned)
        apk = staging / 'signed.apk'
        run(tools / 'apksigner', 'sign', '--ks', key, '--ks-key-alias',
            'androiddebugkey', '--ks-pass', 'pass:android', '--key-pass',
            'pass:android', '--out', apk, aligned)
        run(tools / 'apksigner', 'verify', '--verbose', apk)
        run(tools / 'zipalign', '-c', '-P', '16', '4', apk)
        destination = output / (app_id + '-debug.apk' if args.game else 'voxy-debug.apk')
        os.replace(apk, destination)
        apk = destination
    print(f'Application ID: {app_id}')
    print(f'Built and verified development APK: {apk}')
    if args.install:
        run(adb, '-s', selected_device, 'install', '-r', apk)
        run(adb, '-s', selected_device, 'shell', 'am', 'start', '-W', '-n', f'{app_id}/android.app.NativeActivity')


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f'Android build failed: {error}', file=sys.stderr)
        sys.exit(1)
