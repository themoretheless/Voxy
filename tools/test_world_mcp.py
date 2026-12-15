#!/usr/bin/env python3
"""Run the real terrain toolset in separate processes. Never opens a window."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import time

if __package__:
    from .test_ui_mcp import ROOT, client, execute
else:
    from test_ui_mcp import ROOT, client, execute

ROUTE = ROOT / "tools/code-mode/world-route.ts"


def open_project(call, project):
    execute(call, "return await tools.project_open({path: String(input.path)});",
            {"path": str(project / "project.voxy")})


def verify_result(a, b, radius):
    visible = (radius * 2 + 1) ** 2
    resident = 3 * (radius * 2 + 3) ** 2
    for view in [a["before"], a["pit"], a["placed"], a["far"], b["far"], b["restored"]]:
        assert view["visibleChunks"] == view["verifiedChunks"] == visible, view
        assert view["residentChunks"] == resident and view["residentVoxels"] == resident * 32**3
        assert view["lightBytes"] == visible * 32**3
    assert [s["change"]["changedVoxels"] for s in a["digs"]] == [108, 108]
    assert [s["change"]["changedChunks"] for s in a["digs"]] == [4, 4]
    assert a["block"]["change"]["changedVoxels"] == 1
    assert a["away"]["change"]["evicted"] == b["near"]["change"]["restored"] == 4
    assert a["far"]["center"] == b["loaded"]["center"] == [-radius - 3, 0]
    assert b["origin"]["center"] == [0, 0]
    assert a["saved"]["commits"] == b["restored"]["commits"] == 3
    assert not a["saved"]["dirty"] and not b["loaded"]["dirty"]
    assert a["saved"]["revision"] != b["loaded"]["revision"]
    assert a["far"]["geometryLightHash"] == b["far"]["geometryLightHash"]
    assert a["placed"]["geometryLightHash"] == b["restored"]["geometryLightHash"]
    assert len({a[k]["geometryLightHash"] for k in ["before", "pit", "placed", "far"]}) == 4
    for view, y in [(a["before"], 10), (a["pit"], 4), (a["placed"], 5), (b["restored"], 5)]:
        probe = view["columns"][0]
        assert probe["sameBlock"] and probe["ray"] == probe["contact"] == [-1, y, -1]
        assert abs(probe["feetY"] - y - 1) < 1e-5 and 0 < probe["ticks"] <= 300
    assert a["placed"]["columns"] == b["restored"]["columns"]
    assert a["pit"]["cells"][0]["sky"] == 15 and a["placed"]["cells"][0]["sky"] == 0
    for old, new in zip(a["placed"]["cells"], b["restored"]["cells"], strict=True):
        assert new["chunkRevision"] > old["chunkRevision"]
        assert all(old[k] == new[k] for k in ("pos", "block", "sky", "light"))
    assert [c["block"] for c in b["restored"]["cells"]] == ["voxy:stone", "voxy:air", "voxy:air"]


def run_route(binary, root, radius):
    project = root / "level"
    shutil.copytree(ROOT / "examples/empty-project", project)
    code = ROUTE.read_text(encoding="utf-8")
    start = time.monotonic()
    with client(binary, True) as call:
        catalog = call("voxy_code_search", {"domain": "world", "include_typescript": True, "include_schemas": True})
        assert {t["name"] for t in catalog["tools"]} == {
            "world_create", "world_open", "world_inspect", "world_profile", "world_edit", "world_travel", "world_save", "world_close"}
        for t in catalog["tools"]:
            assert t["read_only"] == (t["name"] in ("world_inspect","world_profile"))
            assert t["output_schema"]["type"] == "object"
        open_project(call, project)
        a = execute(call, code, {"phase": "save", "radius": radius})
    # Reopen only the saved bytes, in an unrelated project and a new server.
    destination = root / "moved"
    shutil.copytree(ROOT / "examples/empty-project", destination)
    data = (project / "terrain.vxt").read_bytes()
    assert len(data) == a["saved"]["bytes"]
    (destination / "terrain.vxt").write_bytes(data)
    with client(binary, True) as call:
        open_project(call, destination)
        b = execute(call, code, {"phase": "restore"})
        probe = execute(call, """
            let state = mcp_call("world_inspect", "{\\"columns\\":[[-1,-1]]}")
            { contact: json_get(state, "/columns/0/contact/1"), revision: json_get(state, "/revision") }
        """, language="rush", readonly=True)
        assert probe == {"contact": "5", "revision": b["restored"]["revision"]}, probe
        err = execute(call, """
            return await tools.world_close({expected_revision:String(input.rev), discard:true});
        """, {"rev": probe["revision"]}, readonly=True, reject=True)
        assert "read_only" in str(err), err
    verify_result(a, b, radius)
    return {"save": a, "restore": b, "sha256": hashlib.sha256(data).hexdigest(),
            "durationSec": round(time.monotonic() - start, 3), "rush": probe["contact"]}


def check_failures(binary, root):
    path = root / "moved"
    original = (path / "terrain.vxt").read_bytes()
    (path / "short.vxt").write_bytes(original[:-1])
    corrupt = bytearray(original)
    corrupt[len(original) // 2] ^= 1
    (path / "corrupt.vxt").write_bytes(corrupt)
    rejected = 0
    with client(binary) as call:
        def refuse(name, **args):
            nonlocal rejected
            call(name, args, reject=True)
            rejected += 1
        call("project_open", {"path": str(path / "project.voxy")})
        for file in ["short.vxt", "corrupt.vxt", "../level/terrain.vxt", "project.voxy"]:
            refuse("world_open", file=file)
        for radius in [-1, 9]:
            refuse("world_create", seed=19, radius=radius)
        doc = call("world_create", {"seed": 19, "radius": 1})
        rev = doc["revision"]
        before = call("world_inspect", {"fingerprint": True})
        refuse("project_open", path=str(path / "project.voxy"))
        refuse("world_open", file="terrain.vxt")
        refuse("world_close", expected_revision=rev)
        refuse("world_inspect", columns=[[0, 0]] * 17)
        refuse("world_inspect", cells=[[0, 0, 0]] * 129)
        refuse("world_travel", expected_revision=rev, center=[10**12, 0])
        for file in ["../escape.vxt", "project.voxy", "terrain.vxt"]:
            refuse("world_save", expected_revision=rev, file=file)
        edit = dict(expected_revision=rev, min=[-1, 10, -1], max=[-1, 10, -1], block="voxy:air")
        for params in [{"expected_revision": "stale"}, {"block": "voxy:nosuch"}, {"max": [64, 20, 70]},
                       {"min": [-33, 10, -1]}, {"max": [-2, 10, -1]}]:
            refuse("world_edit", **{**edit, **params})
        assert call("world_inspect", {"fingerprint": True}) == before
        changed = call("world_edit", edit)
        refuse("world_edit", **edit)
        refuse("world_close", expected_revision=rev, discard=True)
        call("world_close", {"expected_revision": changed["revision"], "discard": True})
        refuse("world_inspect")
        assert not list(path.glob("*.pending")) and not (root / "escape.vxt").exists()
        assert (path / "terrain.vxt").read_bytes() == original
    return rejected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/voxy_mcp")
    parser.add_argument("--radius", type=int, choices=range(1, 9), default=1)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="voxy-world-") as folder:
        root = Path(folder)
        evidence = run_route(binary, root, args.radius)
        evidence["rejections"] = check_failures(binary, root)
    if args.report:
        with args.report.open("x", encoding="utf-8") as f:
            json.dump(evidence, f, indent=2, sort_keys=True)
            f.write("\n")
    restored = evidence["restore"]["restored"]
    print(json.dumps({"radius": args.radius, "verified": restored["verifiedChunks"], "ground": restored["columns"],
                      "bytes": evidence["save"]["saved"]["bytes"], "sha256": evidence["sha256"],
                      "rejections": evidence["rejections"], "durationSec": evidence["durationSec"]}))


if __name__ == "__main__":
    main()
