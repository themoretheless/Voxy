#!/usr/bin/env python3
"""Exercise semantic UI through the real stdio and Code Mode transports, without a display."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import shutil
import tempfile

if __package__:
    from .test_voxy_mcp import StdioClient
else:
    from test_voxy_mcp import StdioClient

ROOT = Path(__file__).resolve().parents[1]
SKY = ROOT / "examples/reference-3d-action"
BUTTON = "hud-advance-btn"
CASES = [
    (SKY, BUTTON, "victory.scene.json"),
    (ROOT / "examples/reference-voxel-destruction", "detonate-ui", "aftermath.scene.json"),
    (ROOT / "examples/reference-interactive-scene", "ui-closeup-btn", "closeup.scene.json"),
]


@contextmanager
def client(binary, code=False):
    c = StdioClient(binary, ["--codemode"] if code else [])
    try:
        init = c.request("initialize", {"protocolVersion": "2025-11-25"})["result"]
        assert init["protocolVersion"] == "2025-11-25"
        c.send_raw({"jsonrpc": "2.0", "method": "notifications/initialized"})

        def invoke(name, arguments=None, reject=False):
            result = c.call(name, arguments, expect_error=reject)
            assert all(item["type"] == "text" for item in result["content"]), name
            return result.get("structuredContent", result["content"])

        yield invoke
    finally:
        c.close()


def one(record):
    assert record["total"] == len(record["nodes"]) == 1, record
    return record["nodes"][0]


def transaction(binary, root):
    project = root / "draft"
    shutil.copytree(SKY, project)
    scene = project / "main.scene.json"
    original = scene.read_bytes()
    with client(binary) as call:
        call("project_open", {"path": str(project / "project.voxy")})
        before = call("scene_get")
        initial = call("scene_ui_inspect")
        revision = initial["revision"]
        initial_button = next(node for node in initial["nodes"] if node["id"] == BUTTON)
        assert initial_button["role"] == "button" and initial_button["issues"] == []
        assert initial_button["textMetrics"]["glyphs"] > 0
        assert any(node.get("hiddenReason") == "inactive" for node in initial["nodes"])
        for args in ({"viewport": [0, 900]}, {"viewport": [16800, 10]},
                     {"query": {"limit": 65}}, {"query": {"action": "delete"}}):
            call("scene_ui_inspect", args, reject=True)
        for bad in ({"node_id": "absent", "label": "x"}, {"node_id": BUTTON, "font": "absent"},
                    {"node_id": BUTTON, "size": [0, 1]}, {"node_id": BUTTON, "create": "label"}):
            call("scene_ui_edit", {"expected_revision": revision, "edits": [
                {"node_id": BUTTON, "label": "unchanged"}, bad]}, reject=True)
            assert call("scene_get") == before
        assert scene.read_bytes() == original
        changed = call("scene_ui_edit", {"expected_revision": revision, "edits": [
            {"node_id": BUTTON, "origin": [0.2, 0.3], "size": [0.6, 0.2],
             "layer": 9, "label": "DONE", "tooltip": "Go to results"},
            {"node_id": "cover", "create": "panel", "origin": [0.3, 0.2], "size": [0.5, 0.4],
             "layer": 11, "enabled": False},
            {"node_id": "child", "create": "label", "parent_id": "cover",
             "label": "A very long label for a box", "origin": [0.8, 0.1],
             "size": [0.3, 0.05], "text_size": 35, "layer": 12},
        ]})
        assert changed["revision"] == revision + 1 and changed["dirty"]
        assert scene.read_bytes() == original
        call("scene_ui_edit", {"expected_revision": revision, "edits": [
            {"node_id": BUTTON, "enabled": False}]}, reject=True)
        args = {"viewport": [1000, 1000], "query": {"node_id": BUTTON, "point": [500, 400]}}
        current = call("scene_ui_inspect", args)
        target = one(current)
        assert current["hit"]["id"] == target["centerTarget"] == "cover"
        assert not current["hit"]["acceptsPress"]
        assert 0.15 < target["exposedFraction"] < 0.18
        assert target["tooltip"]["text"] == "Go to results"
        assert 200 < target["clickPoint"][0] < 300
        args["query"]["point"] = target["clickPoint"]
        assert call("scene_ui_inspect", args)["hit"]["id"] == BUTTON
        child = one(call("scene_ui_inspect", {"query": {"node_id": "child"}}))
        assert child["parent"] == "cover" and not child["enabled"]
        assert child["clip"][2] < child["rect"][2] and "text_clipped" in child["issues"]
        entire = call("scene_ui_inspect", {"query": {"measure_text": False}})
        seen, offset = [], 0
        while offset is not None:
            page = call("scene_ui_inspect", {"query": {"measure_text": False, "limit": 2, "offset": offset}})
            assert page["layoutId"] == entire["layoutId"]
            seen.extend(page["nodes"])
            offset = page["nextOffset"]
        assert seen == entire["nodes"]
        undone = call("scene_undo", {"expected_revision": changed["revision"]})
        assert undone["sceneHash"] == before["sceneHash"] and not undone["dirty"]
        restored = call("scene_redo", {"expected_revision": undone["revision"]})
        assert restored["sceneHash"] == changed["sceneHash"]
        call("scene_save", {"expected_revision": restored["revision"]})
        call("play_start")
        ui = call("play_ui_inspect", args)
        point = one(ui)["clickPoint"]
        assert point == target["clickPoint"]
        press = dict(node_id=BUTTON, expected_layout_id=ui["layoutId"], expected_tick=ui["fixedTicks"],
                     viewport=ui["viewport"], expected_revision=ui["revision"])
        for bad in (dict(point=[500, 400]), dict(expected_layout_id="stale"), dict(expected_tick=5),
                    dict(expected_revision=3), dict(viewport=[300, 300]), dict(node_id="cover")):
            call("play_ui_click", dict(press, **bad), reject=True)
            assert call("play_ui_inspect", args) == ui
        assert call("play_ui_click", press)["point"] == point
        call("play_ui_click", press, reject=True)
        call("play_step", {"ticks": 2})
        assert call("play_ui_inspect")["activeScenePath"] == "victory.scene.json"
        call("play_stop")
    return {"undo": True, "stale_rejections": 7, "cropped": True, "overlap": point}


def execute(call, code, inputs=None, *, readonly=False, language="typescript", reject=False):
    result = call("voxy_code_execute", dict(code=code, input=inputs or {}, language=language,
                  read_only=readonly, timeout_ms=30000), reject=reject)
    if reject:
        return result
    assert not result["attachments"]
    assert all(step["ok"] for step in result["tool_calls"]), result["tool_calls"]
    return result["result"]


def scripted(binary, root):
    results = []
    for source, button, expected in CASES:
        project = root / source.name
        shutil.copytree(source, project)
        path = str(project / "project.voxy")
        with client(binary, True) as call:
            unique = call("voxy_code_search", {"domain": "ui", "include_typescript": True, "include_schemas": True})
            tools = {tool["name"]: tool for tool in unique["tools"]}
            assert set(tools) == {"scene_ui_inspect", "scene_ui_edit", "play_ui_inspect",
                                  "play_ui_click", "editor_ui_inspect", "editor_ui_action"}
            for name, tool in tools.items():
                assert tool["read_only"] == name.endswith("_inspect")
                assert tool["output_schema"]["type"] == "object"
                assert f"function {name}" in unique["typescript"]
            for field in ["clickPoint", "fixedTicks", "layoutId", "caretByte", "displayClock"]:
                assert field in unique["typescript"], field
            execute(call, "await tools.project_open({path: String(input.path)}); return true;", {"path": path})
            rush = execute(call, """
                let state = mcp_call("scene_ui_inspect", "{}")
                { source: json_get(state, "/source"), revision: json_get(state, "/revision") }
            """, language="rush", readonly=True)
            assert rush == {"source": "scene", "revision": "0"}, rush
            err = execute(call, """
                return await tools.scene_ui_edit({expected_revision:0,edits:[{node_id:String(input.node),label:"X"}]});
            """, {"node": button}, readonly=True, reject=True)
            assert "read_only" in str(err), err
            report = execute(call, """
                const node_id=String(input.node), query={node_id}, viewport=[1920,1080];
                const a = await tools.scene_ui_inspect({viewport,query});
                const edit = await tools.scene_ui_edit({expected_revision:a.revision,edits:[{node_id,label:"GO"}]});
                await tools.scene_save({expected_revision:edit.revision});
                await tools.play_start({});
                const ui = await tools.play_ui_inspect({viewport,query});
                const hit = await tools.play_ui_click({node_id,viewport,expected_layout_id:ui.layoutId,
                    expected_revision:ui.revision,expected_tick:ui.fixedTicks});
                await tools.play_step({ticks:2});
                const next = await tools.play_ui_inspect({viewport});
                await tools.play_stop({});
                return {source:a.nodes[0].label,label:ui.nodes[0].label,point:hit.point,issues:ui.nodes[0].issues,
                        scene:next.activeScenePath,ticks:next.fixedTicks};
            """, {"node": button})
            assert report["scene"] == expected and report["label"] == "GO" and report["source"] != "X", report
            assert report["issues"] == [], report
            results.append(report)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", default="debug", help="Build profile under target/ (default: debug)")
    parser.add_argument("--binary", type=Path, default=None, help="Explicit voxy_mcp binary path")
    args = parser.parse_args()
    binary = (args.binary or ROOT / "target" / args.profile / "voxy_mcp").resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="voxy-ui-mcp-") as folder:
        root = Path(folder)
        result = {"transaction": transaction(binary, root), "code_mode": scripted(binary, root)}
        print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    main()
