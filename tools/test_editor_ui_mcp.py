#!/usr/bin/env python3
"""Drive the native editor through MCP. Always starts a dedicated Xvfb. No desktop input."""
import argparse
from contextlib import contextmanager
import json
import math
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile
import time

if __package__:
    from .test_ui_mcp import BUTTON, ROOT, SKY, client, execute, one
else:
    from test_ui_mcp import BUTTON, ROOT, SKY, client, execute, one


@contextmanager
def private_display():
    from Xlib import display
    read, write = os.pipe()
    try:
        server = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0",
                                   "3000x1900x24", "-nolisten", "tcp"], pass_fds=(write,))
    finally:
        os.close(write)
    try:
        if not select.select([read], [], [], 20)[0]:
            raise TimeoutError("Xvfb startup")
        number = os.read(read, 32).strip().decode()
        if not number.isdecimal():
            raise RuntimeError("No private Xvfb display")
        name = ":" + number
        x11 = display.Display(name)
        try:
            yield x11, name
        finally:
            x11.close()
    finally:
        os.close(read)
        server.terminate()
        server.wait(timeout=20)


def exercise(binary, x11, screen, folder, scale):
    if __package__:
        from .test_editor_x11 import launch
    else:
        from test_editor_x11 import launch
    project = folder / "Sky Relay"
    shutil.copytree(SKY, project)
    scene = project / "main.scene.json"
    original = scene.read_bytes()
    mcp = binary.with_name("voxy_mcp")
    env = dict(DISPLAY=screen, WINIT_X11_SCALE_FACTOR=str(scale))
    with launch(x11, binary, folder, "studio", "--project", project, extra_env=env) as app, client(mcp) as call:
        app.status(lambda s: s["panelsReady"], "started")
        app.window("Voxy")
        base = {"live_dir": str(app.live), "timeout_ms": 12000}
        stats = {"scale": scale, "presses": 0, "reads": 0, "rejected": 0}

        def read(surface="panels", node=None, point=None, after=None):
            query = {"limit": 64}
            if node:
                query["node_id"] = node
            if point:
                query["point"] = point
            deadline = time.monotonic() + 45
            while time.monotonic() < deadline:
                report = call("editor_ui_inspect", dict(base, surface=surface, query=query))
                stats["reads"] += 1
                if report["ready"] and (after is None or report["frames"] > after):
                    return report
                time.sleep(0.025)
            raise TimeoutError((surface, node, str(report)[:300]))

        def action(state, kind, reject=False, **params):
            args = dict(base, expected_revision=state["revision"], operation=dict(kind=kind, **params))
            reply = call("editor_ui_action", args, reject=reject)
            if reject:
                stats["rejected"] += 1
                return reply
            assert reply["data"]["applied"], reply
            return reply

        def command(verb, reject=False, **params):
            return call("editor_window_command", dict(base, command=dict(action=verb, **params)), reject=reject)

        def press(control):
            state = read(node=control)
            if not state["nodes"]:
                raise AssertionError((control, [node["id"] for node in read()["nodes"]]))
            node = one(state)
            assert node["canInvoke"] and node["enabled"] and node["clickPoint"], node
            check = read(node=control, point=node["clickPoint"])
            assert check["hitId"] == control and check["revision"] == state["revision"], check
            reply = action(check, "press", id=control)
            stats["presses"] += 1
            return reply

        def game(id_, after=None):
            return read("game", id_, after=after)

        def check_caption(expected):
            view = read(node="ui.field.label")
            assert one(view)["value"] == expected, view
            return view

        initial = read()
        assert initial["scale"] == scale
        assert initial["windowPx"] == [round(scale*1280), round(scale*800)]
        assert initial["editorMode"] == "transform", initial["editorMode"]
        controls = [n["id"] for n in initial["nodes"]]
        assert len(controls) == len(set(controls)) and "ui.toggle" in controls
        assert not initial["playing"]
        stats["initialControls"] = len(controls)
        timing = read("performance")
        assert "presentation" in timing["profiler"] and "p99" in timing["frameAttribution"]
        assert not timing["profiler"]["presentation"]["displayClock"]
        with client(mcp, True) as code:
            search = code("voxy_code_search", {"domain": "ui", "read_only_only": True})
            assert {t["name"] for t in search["tools"]} == {
                "scene_ui_inspect", "editor_ui_inspect", "play_ui_inspect"}
            script = 'let r = mcp_call("editor_ui_inspect", ' + json.dumps(json.dumps(base)) + ')\n'
            script += '{ mode: json_get(r, "/editorMode"), ready: json_bool(r, "/ready") }'
            observed = execute(code, script, language="rush", readonly=True)
            assert observed == {"ready": True, "mode": initial["editorMode"]}, observed
            rejected = execute(code, 'mcp_call("editor_ui_action", "{}")', language="rush",
                               readonly=True, reject=True)
            assert "read_only" in str(rejected)
        call("editor_ui_inspect", dict(base, command={"action": "set_play", "playing": True}), reject=True)
        press("ui.toggle")
        action(initial, "press", id="ui.toggle", reject=True)
        command("select", object_ids=[BUTTON])
        active = check_caption("PODIUM  >")
        assert active["selectedId"] == BUTTON and active["editorMode"] == "ui"
        stats["visibleField"] = one(active)["caption"]
        raw_action = one(read(node="ui.field.action"))
        assert raw_action["value"] == "voxy.scene.load:victory.scene.json"
        assert "Load" in raw_action["caption"], raw_action
        labels = read("labels")
        assert all(item["width"] <= item["maxWidth"] + 0.01 for item in labels["nodes"])
        assert any("PODIUM" in item["text"] for item in labels["nodes"])
        press("ui.field.width")
        invalid = action(read(), "replace_draft", text="-10")
        draft = read(after=invalid["frames"])
        assert draft["draft"]["text"] == "-10"
        action(draft, "commit_draft", reject=True)
        for verb, args in [("save_scene", {}), ("set_play", {"playing": True}), ("undo", {}),
                           ("select", {"object_ids": ["sun"]})]:
            command(verb, reject=True, **args)
            state = read()
            assert state["draft"] == draft["draft"] and not state["playing"]
            assert scene.read_bytes() == original
        action(read(), "cancel_draft")
        assert read()["draft"] is None
        press("ui.field.label")
        selected = read()
        assert selected["draft"]["selectionBytes"] == [0, len("PODIUM  >")], selected["draft"]
        action(selected, "replace_draft", text="Готово")
        modified = read()
        assert modified["draft"]["caretByte"] == len("Готово".encode())
        assert modified["draft"]["selectionBytes"] is None
        action(modified, "replace_draft", text="bad\nline", reject=True)
        assert read()["draft"] == modified["draft"]
        action(modified, "cancel_draft")
        check_caption("PODIUM  >")
        press("ui.field.label")
        action(read(), "replace_draft", text="GO")
        action(read(), "commit_draft")
        changed = check_caption("GO")
        assert changed["draft"] is None and scene.read_bytes() == original
        assert one(game(BUTTON))["label"] == "GO"
        command("undo")
        check_caption("PODIUM  >")
        command("redo")
        check_caption("GO")
        canvas = read()["canvas"]
        assert canvas["canMove"] and canvas["canResize"]
        x, y, w, h = canvas["rect"]
        state = read()
        action(state, "drag", node_id="reset", **{"from": [x+w/2, y+h/2], "to": [x+60, y+40]}, reject=True)
        assert state["selectedId"] == read()["selectedId"]
        action(state, "drag", node_id=BUTTON,
               **{"from": [x+w/2, y+h/2], "to": [x+w/2+20, y+h/2+10]})
        moved = read()
        mx, my, mw, mh = moved["canvas"]["rect"]
        assert math.isclose(mx, x+20, abs_tol=0.01) and math.isclose(my, y+10, abs_tol=0.01)
        corner = [mx+mw-4, my+mh-4]
        action(moved, "drag", node_id=BUTTON, **{"from": corner, "to": [corner[0]+12, corner[1]+8]})
        wide = read()
        assert math.isclose(wide["canvas"]["rect"][2], mw+12, abs_tol=0.01)
        command("undo")
        assert read()["canvas"]["rect"] == moved["canvas"]["rect"]
        command("undo")
        check_caption("GO")
        for kind in ["panel", "label", "button"]:
            press("ui.add." + kind)
            created = read()
            assert created["selectedId"].startswith("ui-"), created["selectedId"]
            assert one(game(created["selectedId"]))["visible"]
            command("undo")
        command("select", object_ids=[BUTTON])
        check_caption("GO")
        press("project.save")
        saved = json.loads(scene.read_bytes())
        button = next(o for o in saved["objects"] if o["id"] == BUTTON)
        assert button["components"]["game.ui-element.v1"]["text"]["content"] == "GO"
        last = press("project.play")
        play = game(BUTTON, after=last["frames"])
        assert play["playing"] and one(play)["label"] == "GO"
        action(play, "game_click", node_id=BUTTON, expected_layout_id="outdated", reject=True)
        action(play, "game_click", node_id=BUTTON, expected_layout_id=play["layoutId"])
        app.status(lambda s: s["playing"] and s["gameUiReady"] and s["objectCount"] != len(saved["objects"]),
                   "transition")
        result = game("play-again")
        assert result["activeScenePath"] == "victory.scene.json" and one(result)["acceptsPress"]
        command("set_play", playing=False)
        restored = check_caption("GO")
        assert not restored["playing"] and restored["selectedId"] == BUTTON
        stats.update(scene=result["activeScenePath"], restored=restored["selectedId"],
                     frame=restored["frames"], mode=restored["editorMode"])
        assert not (app.live / "captures").exists()
        app.close()
        return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "target/release")
    parser.add_argument("--scales", type=float, nargs="+", default=[1., 1.25, 2.])
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    editor = (args.bin_dir / "voxy_editor").resolve(strict=True)
    out = args.output.resolve()
    out.mkdir(parents=True)
    report = []
    with private_display() as (x11, screen):
        for scale in args.scales:
            folder = out / str(scale)
            folder.mkdir(mode=0o700)
            stats = exercise(editor, x11, screen, folder, scale)
            report.append(stats)
            print(json.dumps(stats), flush=True)
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
