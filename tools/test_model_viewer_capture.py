#!/usr/bin/env python3
"""End-to-end live Metal window qualification of surface_film + model_mcp viewer_capture_request/get."""
import argparse
import base64
import json
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class ModelMcpClient:
    def __init__(self, binary: Path, args: list[str]):
        self.proc = subprocess.Popen(
            [str(binary)] + args,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        self.seq = 0

    def request(self, method: str, params=None):
        self.seq += 1
        rid = self.seq
        msg = {"jsonrpc": "2.0", "id": rid, "method": method}
        if params is not None:
            msg["params"] = params
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()
        while True:
            line = self.proc.stdout.readline()
            assert line, f"EOF from model_mcp: {self.proc.stderr.read()}"
            parsed = json.loads(line)
            if parsed.get("id") == rid:
                return parsed

    def call(self, name: str, arguments=None):
        resp = self.request("tools/call", {"name": name, "arguments": arguments or {}})
        assert "error" not in resp, resp
        res = resp["result"]
        assert not res["isError"], res
        return res

    def close(self):
        self.proc.stdin.close()
        rc = self.proc.wait(timeout=10)
        assert rc == 0, f"model_mcp exited {rc}"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", default="release")
    args = parser.parse_args()
    suffix = ".exe" if sys.platform == "win32" else ""
    mcp_bin = ROOT / "target" / args.profile / f"model_mcp{suffix}"
    viewer_bin = ROOT / "target" / args.profile / "examples" / f"surface_film{suffix}"
    assert mcp_bin.is_file(), f"missing {mcp_bin}"
    assert viewer_bin.is_file(), f"missing {viewer_bin}"

    scratch = Path(tempfile.mkdtemp(prefix="voxy-live-viewer-mcp-"))
    try:
        body_json = scratch / "body.json"
        client = ModelMcpClient(mcp_bin, [str(body_json)])
        viewer = None
        try:
            init = client.request("initialize", {"protocolVersion": "2025-11-25"})["result"]
            assert init["protocolVersion"] == "2025-11-25"
            client.proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
            client.proc.stdin.flush()

            viewer = subprocess.Popen(
                [str(viewer_bin), str(body_json)],
                cwd=str(ROOT),
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
                text=True,
            )

            deadline = time.time() + 25.0
            fresh = False
            while time.time() < deadline:
                if viewer.poll() is not None:
                    raise RuntimeError(f"surface_film exited early: {viewer.stderr.read()}")
                st = client.call("model_status")["structuredContent"]
                if st.get("fresh") is True and st.get("liveApplied") is True:
                    fresh = True
                    break
                time.sleep(0.15)
            assert fresh, "surface_film did not publish a fresh frame within 25s"

            req = client.call("viewer_capture_request")["structuredContent"]
            req_id = req["requestId"]
            cap = client.call("viewer_capture_get", {"requestId": req_id, "timeout_ms": 8000})
            meta = cap["structuredContent"]
            assert meta["status"] == "ready", meta
            assert meta["capture"] == "live_viewer" and meta["liveViewerCapture"] is True, meta
            assert meta["width"] >= 64 and meta["height"] >= 64, meta
            img_block = next(c for c in cap["content"] if c["type"] == "image")
            png_bytes = base64.b64decode(img_block["data"])
            assert png_bytes[:8] == b"\x89PNG\r\n\x1a\n"
            w = int.from_bytes(png_bytes[16:20], "big")
            h = int.from_bytes(png_bytes[20:24], "big")
            assert (w, h) == (meta["width"], meta["height"])
            print(
                f"surface_film live_viewer MCP capture PASS frame={meta['frame']} "
                f"size={w}x{h} blake3={meta['blake3'][:12]}"
            )
        finally:
            if viewer is not None:
                viewer.terminate()
                try:
                    viewer.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    viewer.kill()
                    viewer.wait()
            client.close()
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    main()
