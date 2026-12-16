#!/usr/bin/env python3
"""Run a packaged game over the Voxy TLS session and replay the complete save.

Only ephemeral local test certificates are generated, in a private temporary tree.
Both the client and the background server run from --bin.
"""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import queue
import shutil
import socket
import ssl
import struct
import subprocess
import tempfile
import threading
import time

if __package__:
    from .qualify_desktop import digest, require, same_slot, write_json
else:
    from qualify_desktop import digest, require, same_slot, write_json

ROOT = Path(__file__).resolve().parents[1]
ASSEMBLY = ROOT / "docs/engine-status-2026-12-12/dynamics/assembly.vpak"


def run(*command, reject=False):
    result = subprocess.run(command, capture_output=True, timeout=60)
    if reject:
        require(result.returncode != 0 and not result.stdout, "unexpected successful response")
    elif result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace")[-1024:])
    return result.stdout


def identities(work):
    """Generate independent short-lived identities with one issuer for the test."""
    ca, ca_key = work / "ca.pem", work / "ca.key"
    run("openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
        "-nodes", "-days", "1", "-subj", "/CN=Voxy session fixture", "-keyout", ca_key, "-out", ca,
        "-addext", "subjectKeyIdentifier=hash", "-addext", "basicConstraints=critical,CA:TRUE",
         "-addext", "keyUsage=critical,keyCertSign,cRLSign")
    for index, name in enumerate(("server", "controller", "spectator", "unlisted"), 1):
        folder = work / name
        folder.mkdir()
        shutil.copyfile(ca, folder / "ca.pem")
        role = "server" if name == "server" else "client"
        cert, key = folder / (role + ".pem"), folder / (role + ".key")
        request, settings = folder / "request.csr", folder / "extensions.conf"
        settings.write_text("subjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always\n"
                            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\n"
                            f"extendedKeyUsage={role}Auth\nsubjectAltName=DNS:{name}.test\n")
        run("openssl", "req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
            "-nodes", "-subj", "/CN=" + name, "-keyout", key, "-out", request)
        run("openssl", "x509", "-req", "-in", request, "-CA", ca, "-CAkey", ca_key,
            "-set_serial", str(index), "-days", "1", "-extfile", settings, "-out", cert)
    for name, out in (("controller", "controller"), ("spectator", "spectators")):
        shutil.copyfile(work / name / "client.pem", work / "server" / (out + ".pem"))


def identity_setup(work):
    """Create named per-client identities and a strict server identity config."""
    folder = work / "identities"
    folder.mkdir()
    for name, seed in (("alice", 0xa1), ("bob", 0xb2), ("carol", 0xc3)):
        (folder / f"{name}.key").write_text(f"{seed:02x}" * 32)
    roles = {
        "controller": ["watch", "save", "send", "applied", "checkpoint", "character", "prediction", "input"],
        "spectator": ["watch", "applied", "character", "prediction"],
        "observer": ["watch"],
    }
    write_identity_config(work, roles, "controller", [])


def write_identity_config(work, roles, alice_role, revoked):
    config = {
        "version": 1,
        "roles": roles,
        "revoked": revoked,
        "identities": [
            {"name": "alice", "role": alice_role, "key_file": "identities/alice.key"},
            {"name": "bob", "role": "spectator", "key_file": "identities/bob.key"},
            {"name": "carol", "role": "observer", "key_file": "identities/carol.key"},
        ],
    }
    temporary = work / "identities.json.tmp"
    write_json(temporary, config)
    temporary.replace(work / "identities.json")


@contextmanager
def serving(server, package, work, log, extra=()):
    with log.open("xb") as handle, subprocess.Popen(
            [server, package, "127.0.0.1:0", "--tls", work / "server", "--allow-legacy-v1", *extra],
            cwd=work, stdout=subprocess.PIPE, stderr=handle) as process:
        try:
            ready = queue.Queue(maxsize=1)

            def address():
                for line in process.stdout:
                    if line.startswith(b"VOXY SERVER READY "):
                        ready.put(line.split()[-1].decode())
                        return
                ready.put(None)

            threading.Thread(target=address, daemon=True).start()
            endpoint = ready.get(timeout=60)
            require(endpoint and endpoint.startswith("127.0.0.1:"), f"server startup failed, see {log}")
            yield endpoint
            require(process.poll() is None, "server stopped unexpectedly")
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=8)


@contextmanager
def session(endpoint, identity):
    context = ssl.create_default_context(cafile=str(identity / "ca.pem"))
    context.minimum_version = ssl.TLSVersion.TLSv1_3
    context.set_alpn_protocols(["voxy-game/1"])
    context.load_cert_chain(identity / "client.pem", identity / "client.key")
    host, port = endpoint.rsplit(":", 1)
    with socket.create_connection((host, int(port)), timeout=5) as raw:
        with context.wrap_socket(raw, server_hostname="server.test") as conn:
            require(conn.version() == "TLSv1.3" and conn.selected_alpn_protocol() == "voxy-game/1",
                    "wrong protocol")
            yield conn


def receive(conn, size):
    data = bytearray()
    while len(data) < size:
        part = conn.recv(size - len(data))
        require(part, "truncated session")
        data.extend(part)
    return bytes(data)


def delayed_snapshot(endpoint, identity, previous, delay):
    with session(endpoint, identity) as conn:
        request = b"VXSB\1" + (struct.pack(">BQI", 1, *previous) if previous else bytes(13))
        at = time.monotonic()
        for part in (request[:3], request[3:6], request[6:]):
            conn.sendall(part)
            time.sleep(delay)
        length, = struct.unpack(">I", receive(conn, 4))
        require(5 <= length <= 16*1024*1024, "bad frame length")
        data = receive(conn, length)
        require(data.startswith(b"VXSS\1"), "expected a full image after eviction")
        state = json.loads(data[5:])
        return dict(tick=state["tick"], crc32c=state["state_crc32c"],
                    elapsed_ms=1000*(time.monotonic()-at), fragments=3)


def check_inputs(client, endpoint, work):
    with session(endpoint, work / "controller") as conn:
        # Simulate a lost acknowledgement after the server receives the command.
        conn.sendall(b"VXSI\2" + struct.pack(">QB", 1, 1))
        require(receive(conn, 1) == b"V", "missing acceptance frame")
    accepted = client("send", "1", "right")
    require(accepted == [{"accepted": 1}], "input retry lost its sequence")
    client("send", "1", "left", reject=True)
    client("send", "3", "left", reject=True)
    deadline = time.monotonic()+10
    while True:
        applied, = client("applied")
        if applied["sequence"] == 1:
            break
        require(time.monotonic() < deadline, "input never applied")
    client("send", "1", "right")
    require(client("applied") == [applied], "duplicate input advanced simulation")
    return applied


def continued(binary, player, package, folder, elapsed, start, finish):
    tape = write_json(folder / "continue.json", dict(version=1, ticks=elapsed,
                       samples=[0, elapsed], viewport=[1280, 720], watch=[]))
    for name, cmd in [("play", [binary, "--package"]), ("player", [player])]:
        final = folder / (name + ".slot")
        result = json.loads(run(*cmd, package, "--replay", tape, "--load", start, "--save", final))
        require(result["replay"][-1]["step"] == elapsed, "resume missed requested ticks")
        same_slot(finish, final)


def exercise(binaries, package, work, out, endpoint, transport):
    suffix = ".exe" if os.name == "nt" else ""
    server, editor, player = (binaries / (n+suffix) for n in ("voxy_server", "voxy_editor", "voxy_player"))
    def client(*args, identity="controller", host="server.test", reject=False):
        raw = run(server, "--connect", endpoint, host, work / identity, *args, reject=reject)
        return [json.loads(x) for x in raw.splitlines()]

    snapshots = client("watch", "3", "85", identity="spectator")
    require(snapshots[0]["kind"] == "full" and any(s["kind"] == "delta" for s in snapshots[1:]),
            "no live full-to-delta transition")
    client("watch", "1", "0", identity="unlisted", reject=True)
    client("watch", "1", "0", host="wrong.test", reject=True)
    client("send", "1", "right", identity="spectator", reject=True)
    denied = out / "denied.slot"
    client("save", denied, identity="spectator", reject=True)
    require(not denied.exists(), "spectator published a game save")
    require(client("applied") == [{"sequence": 0, "applied": 0}], "unexpected input")
    ack = check_inputs(client, endpoint, work)
    first, last = out / "initial.slot", out / "server.slot"
    a, = client("save", first)
    before = digest(first)
    client("save", first, reject=True)
    require(digest(first) == before, "receive replaced an existing file")
    early = delayed_snapshot(endpoint, work/"spectator", None, .025)
    deadline = time.monotonic()+30
    while client("watch", "1", "0")[0]["tick"]-early["tick"] < 120:
        require(time.monotonic() < deadline, "history did not advance")
        time.sleep(.2)
    late = delayed_snapshot(endpoint, work/"spectator", (early["tick"], early["crc32c"]), .06)
    require(late["tick"] - early["tick"] >= 120, "baseline was not evicted")
    b, = client("save", last)
    require(all(s["sequence"] == 1 and s["applied"] == ack["applied"] for s in (a, b)),
            "wrong acknowledgement on game checkpoint")
    ticks = b["tick"] - a["tick"]
    continued(editor, player, package, out, ticks, first, last)
    return dict(package=digest(package), tls="TLSv1.3", transport=transport,
                snapshots=snapshots, rejected=["unlisted", "wrong_host", "spectator_input",
                    "spectator_save", "changed_retry", "sequence_gap", "overwrite"],
                dropped_ack=ack, delays=[early, late], saves=[a, b],
                ticks_replayed=ticks, final_slot=digest(last), same_slot_in_both_hosts=True)


def exercise_identity(binaries, package, work, out, endpoint):
    """Exercise identity-mode remote CLI policy, certificate binding, hot reload and revocation."""
    suffix = ".exe" if os.name == "nt" else ""
    server = binaries / ("voxy_server" + suffix)
    alice_dir, spectator_dir = work / "controller", work / "spectator"
    fresh_dir = work / "identity-fresh"
    fresh_dir.mkdir()
    for name in ("ca.pem", "client.pem", "client.key"):
        shutil.copyfile(alice_dir / name, fresh_dir / name)
    keys = work / "identities"
    roles = {
        "controller": ["watch", "save", "send", "applied", "checkpoint", "character", "prediction", "input"],
        "spectator": ["watch", "applied", "character", "prediction"],
        "observer": ["watch"],
    }

    def client(identity, identity_dir, *args, reject=False, env=None, key_name=None):
        environment = os.environ.copy()
        if env:
            environment.update(env)
        command = [server, "--connect", endpoint, "server.test", identity_dir,
                   "--identity", identity,
                   "--identity-key", keys / ((key_name or identity) + ".key"), *args]
        result = subprocess.run(command, capture_output=True, timeout=60, env=environment)
        if reject:
            require(result.returncode != 0 and not result.stdout,
                    f"identity {identity} unexpectedly succeeded: {result.stdout!r}")
            return result.stderr.decode(errors="replace")
        require(result.returncode == 0, result.stderr.decode(errors="replace")[-1024:])
        return [json.loads(line) for line in result.stdout.splitlines()]

    # Controller identity: watch/save/send/applied.
    snapshots = client("alice", alice_dir, "watch", "2", "20")
    require(snapshots[0]["kind"] == "full" and snapshots[1]["tick"] >= snapshots[0]["tick"],
            "identity watch did not produce snapshots")
    slot = out / "identity-alice.slot"
    client("alice", alice_dir, "save", slot)
    require(slot.exists(), "identity save did not write a slot")
    client("alice", alice_dir, "send", "1", "right")
    deadline = time.monotonic() + 10
    while client("alice", alice_dir, "applied")[0]["sequence"] != 1:
        require(time.monotonic() < deadline, "identity input was not applied")
        time.sleep(0.05)

    # Spectator identity over a spectator certificate: watch/applied allowed,
    # save/send rejected before slot/watermark/input state.
    client("bob", spectator_dir, "watch", "1", "0")
    bob_slot = out / "identity-bob.slot"
    denied = client("bob", spectator_dir, "save", bob_slot, reject=True)
    require("lacks capability" in denied and "save" in denied, f"unexpected bob save denial: {denied}")
    require(not bob_slot.exists(), "unauthorized identity save wrote a slot")
    denied = client("bob", spectator_dir, "send", "2", "left", reject=True)
    require("lacks capability" in denied and "send" in denied, f"unexpected bob send denial: {denied}")
    require(client("bob", spectator_dir, "applied")[0]["sequence"] == 1,
            "unauthorized identity send advanced input")
    carol_slot = out / "identity-carol.slot"
    denied = client("carol", spectator_dir, "save", carol_slot, reject=True)
    require("lacks capability" in denied, f"unexpected carol denial: {denied}")
    require(not carol_slot.exists(), "observer identity save wrote a slot")

    # Spoofed and unknown identities are rejected server-side.
    denied = client("bob", fresh_dir, "watch", "1", "0", reject=True, key_name="alice")
    require("request authentication failed" in denied, f"unexpected spoof error: {denied}")
    denied = client("mallory", fresh_dir, "watch", "1", "0", reject=True, key_name="alice")
    require("unknown identity" in denied, f"unexpected unknown-identity error: {denied}")

    # Explicit session registered as controller; downgrade alice to observer on
    # disk and verify session/epoch invalidation, then fresh observer sessions.
    client("alice", alice_dir, "watch", "1", "0", env={"VOXY_CLIENT_SESSION": "777"})
    epoch_path = alice_dir / "identity.alice.epoch"
    epoch_before = epoch_path.read_bytes()
    write_identity_config(work, roles, "observer", [])
    denied = client("alice", alice_dir, "watch", "1", "0", reject=True,
                    env={"VOXY_CLIENT_SESSION": "777"})
    require("invalidated" in denied or "session" in denied, f"unexpected downgrade error: {denied}")
    require(epoch_path.read_bytes() == epoch_before, "failed downgrade watch changed client epoch")
    client("alice", alice_dir, "watch", "1", "0")
    observer_slot = out / "identity-observer.slot"
    denied = client("alice", alice_dir, "save", observer_slot, reject=True)
    require("lacks capability" in denied and "save" in denied, f"unexpected observer save denial: {denied}")
    require(not observer_slot.exists(), "observer save wrote a slot")

    # Revocation of bob; alice remains usable. Unrevoking does not resurrect the
    # invalidated explicit session.
    write_identity_config(work, roles, "observer", ["bob"])
    denied = client("bob", spectator_dir, "watch", "1", "0", reject=True)
    require("revoked" in denied, f"unexpected revoked error: {denied}")
    write_identity_config(work, roles, "observer", [])
    denied = client("alice", alice_dir, "watch", "1", "0", reject=True,
                    env={"VOXY_CLIENT_SESSION": "777"})
    require("invalidated" in denied or "session" in denied, f"unexpected stale session: {denied}")
    client("alice", alice_dir, "watch", "1", "0")

    # Malformed reload fails closed until the config is fixed.
    config_path = work / "identities.json"
    valid_config = config_path.read_bytes()
    config_path.write_text("{broken identity config")
    denied = client("alice", alice_dir, "watch", "1", "0", reject=True)
    require("config reload failed" in denied, f"unexpected malformed reload error: {denied}")
    config_path.write_bytes(valid_config)
    client("alice", alice_dir, "watch", "1", "0")

    audit = json.loads((work / "identities.json.audit.json").read_text())
    for reason in ("capability_denied", "session_invalidated", "revoked_identity",
                   "spoofed_identity", "unknown_identity", "config_reload_failed"):
        require(audit["denied_by_reason"].get(reason, 0) >= 1, f"missing audit reason {reason}")
    require(audit["reloads_ok"] >= 3 and audit["reloads_failed"] >= 1, "missing reload audit")
    return dict(identity="alice/bob/carol", denied=["spectator_save", "spectator_send",
                "observer_save", "spoofed_identity", "unknown_identity", "downgrade_session",
                "revoked_identity", "malformed_reload"], audit=audit,
                slots=[digest(slot)])


def qualify(binaries, package, work, out):
    identities(work)
    identity_setup(work)
    server = binaries / ("voxy_server.exe" if os.name == "nt" else "voxy_server")
    with serving(server, package, work, out / "server.log") as endpoint:
        result = exercise(binaries, package, work, out, endpoint, "loopback")
    with serving(server, package, work, out / "identity-server.log",
                 ("--identities", str(work / "identities.json"))) as endpoint:
        result["identity"] = exercise_identity(binaries, package, work, out, endpoint)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--package", type=Path, default=ASSEMBLY)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="voxy-peer-") as tmp:
        result = qualify(args.bin.resolve(), args.package.resolve(), Path(tmp), args.output.resolve())
    write_json(args.output / "report.json", result)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
