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


@contextmanager
def serving(server, package, work, log):
    with log.open("xb") as handle, subprocess.Popen(
            [server, package, "127.0.0.1:0", "--tls", work / "server", "--allow-legacy-v1"], cwd=work,
            stdout=subprocess.PIPE, stderr=handle) as process:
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


def qualify(binaries, package, work, out):
    identities(work)
    server = binaries / ("voxy_server.exe" if os.name == "nt" else "voxy_server")
    with serving(server, package, work, out / "server.log") as endpoint:
        return exercise(binaries, package, work, out, endpoint, "loopback")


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
