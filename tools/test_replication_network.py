#!/usr/bin/env python3
"""Qualify the packaged server and a second Linux process on a Docker internal bridge.

Supply a local image with Python 3, libudev, libasound and the runtime libraries
for the Linux binaries. The host needs OpenSSL. No bind mounts or host ports.
"""
import argparse
from contextlib import ExitStack
import ipaddress
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid

if __package__:
    from .test_replication_desktop import ASSEMBLY, digest, identities, require, write_json
else:
    from test_replication_desktop import ASSEMBLY, digest, identities, require, write_json

TOOLS = Path(__file__).resolve().parent
PORT = 45321
GUEST = "/tmp/voxy"
CLIENT = """
from test_replication_desktop import exercise, write_json
from pathlib import Path
import sys
folder = Path('/tmp/voxy')
out = Path('/tmp/receipt')
out.mkdir()
result = exercise(folder, folder/'game.vpak', folder, out, sys.argv[1], 'internal-bridge')
write_json(out/'report.json',result)
"""


def docker(*args, timeout=90):
    return subprocess.run(["docker", *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          check=True, timeout=timeout, text=True).stdout.strip()


def materials(keys, work, role, binaries, package):
    folder = work / role
    folder.mkdir()
    shutil.copyfile(package, folder / "game.vpak")
    for name in (["server"] if role == "host" else ["controller", "spectator", "unlisted"]):
        destination = folder / name
        destination.mkdir()
        for source in (keys / name).iterdir():
            if source.suffix in (".pem", ".key"):
                shutil.copyfile(source, destination / source.name)
    for name in (["voxy_server"] if role == "host" else
                 ["voxy_editor", "voxy_player", "voxy_server"]):
        shutil.copy(binaries / name, folder / name)
    if role == "peer":
        for script in ("qualify_desktop.py", "test_replication_desktop.py"):
            shutil.copyfile(TOOLS / script, folder / script)
    # Read-only fixture files for a single unprivileged process per container.
    # The host-side parent is private and is never mounted into either guest.
    for entry in folder.rglob("*"):
        entry.chmod(0o755 if entry.is_dir() or entry.name.startswith("voxy_") else 0o444)
    folder.chmod(0o755)
    return folder


def container(stack, image, network, folder, *command):
    name = docker("create", "--pull=never", "--network", network, "--user", "65534:65534",
                  "--cap-drop", "ALL", "--pids-limit", "128", "--security-opt", "no-new-privileges",
                  "--workdir", "/tmp", "--entrypoint", command[0], image, *command[1:])
    stack.callback(docker, "rm", "-f", name)
    docker("cp", folder, name + ":" + GUEST)
    docker("start", name)
    return name


def address(name, network):
    endpoints = json.loads(docker("inspect", "--format", "{{json .NetworkSettings.Networks}}", name))
    require(list(endpoints) == [network], "unexpected additional network")
    host = ipaddress.ip_address(endpoints[network]["IPAddress"])
    require(not host.is_loopback and host.version == 4, "expected a distinct bridge endpoint")
    return str(host)


def verify(image, binaries, package, out, work):
    keys = work / "keys"
    keys.mkdir()
    identities(keys)
    host = materials(keys, work, "host", binaries, package)
    peer = materials(keys, work, "peer", binaries, package)
    network = "voxy-tls-" + uuid.uuid4().hex
    with ExitStack() as stack:
        docker("network", "create", "--internal", "--driver", "bridge", network)
        stack.callback(docker, "network", "rm", network)
        server = container(stack, image, network, host, GUEST + "/voxy_server", GUEST + "/game.vpak",
                           f"0.0.0.0:{PORT}", "--tls", GUEST + "/server", "--allow-legacy-v1")
        deadline = time.monotonic() + 60
        while "VOXY SERVER READY" not in docker("logs", server):
            if time.monotonic() > deadline or docker("inspect", "--format", "{{.State.Running}}",
                                                      server) != "true":
                raise RuntimeError(docker("logs", server))
            time.sleep(.2)
        server_ip = address(server, network)
        client = container(stack, image, network, peer, "/usr/bin/python3", "-c",
                           "import sys; sys.path.insert(0,'/tmp/voxy')\n" + CLIENT,
                           f"{server_ip}:{PORT}")
        client_ip = address(client, network)
        require(client_ip != server_ip, "client and server shared an endpoint")
        status = docker("wait", client, timeout=300)
        (out / "server.log").write_text(docker("logs", server) + "\n")
        require(status == "0", docker("logs", client))
        require(docker("inspect", "--format", "{{.State.Running}}", server) == "true",
                "server stopped unexpectedly")
        for name in ("initial.slot", "server.slot", "player.slot", "play.slot",
                     "continue.json", "report.json"):
            docker("cp", client + ":/tmp/receipt/" + name, out / name)
        result = json.loads((out / "report.json").read_bytes())
        require(result["package"] == digest(package), "package changed")
        require(result["final_slot"] == digest(out / "server.slot"), "save transfer changed")
        result.update(server_ip=server_ip, client_ip=client_ip,
                      server_sha256=digest(binaries / "voxy_server"))
    write_json(out / "report.json", result)
    print(json.dumps(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", required=True, help="prebuilt Linux image available locally")
    parser.add_argument("--bin", type=Path, required=True, help="directory of Linux executables")
    parser.add_argument("--package", type=Path, default=ASSEMBLY)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.image.startswith("-"):
        parser.error("invalid local image name")
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="voxy-tls-") as work:
        verify(args.image, args.bin, args.package, args.output, Path(work))


if __name__ == "__main__":
    main()
