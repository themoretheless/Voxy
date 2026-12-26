#!/usr/bin/env python3
"""Deterministic end-to-end Voxy author routes through the real debug binaries.

Uses ``voxy_mcp`` over stdio, a real live ``voxy_editor`` window bridge (no
screenshots), and the ``voxy`` OpenCLI/Code Mode runner. Every route works on a
private copy of ``examples/reference-3d-action`` under a temporary directory and
leaves no artifacts in the repository.

Covered routes
--------------
1. ``headless_manual``: UI editing with ``scene_ui_edit``/``scene_apply`` and
   ``scene_save``, Play start, manual keyboard/pointer ``play_input`` (including
   editable text, caret movement, insertion, Backspace/Delete/Home/End, Shift
   selection, Ctrl+A/C/X/V clipboard, Ctrl+word movement/deletion, click-to-caret,
   scrolled visible-boundary click-to-caret, Shift+click selection extension,
   modifier reset on focus loss/stop/start, and focus loss),
   ``debug_play_session`` prompt, ``play_snapshot`` state changes, Play UI
   inspect/click with stale tick/revision/layout rejection, stop.
2. ``component_authoring``: ``scene_apply`` component create/set/patch/remove,
   ``scene_query``, rejection of invalid descriptors and stale revisions, save.
3. ``prefab_roundtrip``: non-destructive instance add/override/apply/clear/remove
   with authored+expanded state checks and on-disk prefab update.
4. ``asset_import_settings``: audio and model ``.import.json`` get/set, sidecar
   persistence, controls reporting, and explicit rejection of invalid/unsupported
   edits.
5. ``package_play``: ``package_export_project`` then Play from the immutable
   ``.voxypkg`` with manual input and Play UI click.
6. ``opencli_headless``: ``voxy tools``/``call``/``rpc``/``play``/``codemode``/
   ``check``/``export``/``spec`` exercising author, text input, Play and UI
   commands through the generated CLI and Code Mode runner.
7. ``live_editor``: launches ``voxy_editor --project ...`` and drives it through
   the MCP live bridge: ``editor_ui_inspect`` panels/labels/game/performance,
   ``editor_ui_action`` press/replace_draft/commit_draft/cancel_draft/drag and
   Play ``game_click``, inspector ``inspect.mode``/``inspect.behavior_shortcut`` mode
   navigation with ``audio_reverb``/``audio_cone`` toggles and cleanup,
   ``editor_window_command`` play/pause/step/save/undo/redo/select/reload with
   stale-revision/tick and draft guards, followed by the OpenCLI ``voxy editor``
   route (status/select/play/pause/step/undo/redo/reload/capture) against the
   same live window.

Run with debug binaries::

    python3 tools/test_author_routes.py --profile debug
    python3 tools/test_author_routes.py --profile debug --headless  # CI: 6 headless routes, live_editor NOT RUN

Exit status is non-zero when any route fails. The live editor window route is
mandatory on hosts with a desktop session (omitted only with explicit
``--headless``, where it is reported as NOT RUN rather than passed); a connection failure is an explicit
test failure rather than a silent skip. The live window is launched always-on-top
(``VOXY_UNATTENDED_WINDOW=1`` + ``VOXY_GAME_SMOKE_KEEP_VISIBLE=1``) so host
focus/occlusion changes cannot freeze presentation; a bounded presentation-stall
diagnostic/retry is applied if the desktop session still cannot present frames.
"""

import argparse
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
from contextlib import contextmanager
from pathlib import Path

if __package__:
    from .component_schema_snapshot import assert_component_schema_snapshot
    from .test_voxy_mcp import StdioClient
else:
    from component_schema_snapshot import assert_component_schema_snapshot
    from test_voxy_mcp import StdioClient

ROOT = Path(__file__).resolve().parents[1]
SKY = ROOT / "examples/reference-3d-action"
BUTTON = "hud-advance-btn"
TEXT_INPUT = "name-input"
VIEWPORT = [1280, 720]


# ---------------------------------------------------------------------------
# Shared small helpers
# ---------------------------------------------------------------------------


def tail(path, limit=4000):
    try:
        data = Path(path).read_text(errors="replace")
    except OSError:
        return "<no log>"
    return data[-limit:] if data else "<empty log>"


class LivePresentationStall(AssertionError):
    """The live editor window stopped presenting frames (host focus/occlusion stall)."""


def activate_live_editor(editor):
    """Best-effort foreground activation for a live editor window (macOS)."""
    if sys.platform != "darwin" or editor.poll() is not None:
        return False
    try:
        result = subprocess.run(
            [
                "osascript",
                "-e",
                'tell application "System Events" to set frontmost of '
                f"(first process whose unix id is {editor.pid}) to true",
            ],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=3,
            check=False,
        )
        return result.returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


def copy_reference(root, name):
    project = root / name
    project.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(SKY, project)
    return project


@contextmanager
def mcp_client(binary):
    """Initialize a real ``voxy_mcp`` stdio server and expose call/transport."""
    transport = StdioClient(binary, [])
    try:
        init = transport.request("initialize", {"protocolVersion": "2025-11-25"})["result"]
        assert init["protocolVersion"] == "2025-11-25", init
        transport.send_raw({"jsonrpc": "2.0", "method": "notifications/initialized"})

        def call(name, arguments=None, reject=False):
            result = transport.call(name, arguments, expect_error=reject)
            assert all(item["type"] == "text" for item in result["content"]), name
            if reject:
                return result["content"][0]["text"]
            return result.get("structuredContent", result["content"])

        yield call, transport
    finally:
        transport.close()


def reject(call, name, arguments, contains=None):
    """Assert that a tool call fails and optionally inspect the error text."""
    message = call(name, arguments, reject=True)
    assert isinstance(message, str) and message.strip(), (name, message)
    if contains is not None:
        assert contains.lower() in message.lower(), (name, contains, message)
    return message


def one_node(report, node_id=None):
    nodes = report["nodes"]
    if node_id is not None:
        nodes = [node for node in nodes if node.get("id") == node_id]
    assert len(nodes) == 1, (node_id, [node.get("id") for node in report["nodes"]])
    return nodes[0]


def scene_object(snapshot, object_id):
    matches = [obj for obj in snapshot["scene"]["objects"] if obj["id"] == object_id]
    assert len(matches) == 1, (object_id, [obj["id"] for obj in snapshot["scene"]["objects"]])
    return matches[0]


def scene_object_count(path):
    """Count authored objects plus prefab instances in a scene file."""
    document = json.loads(Path(path).read_bytes())
    return len(document.get("objects", [])) + len(document.get("instances", []))


def run_cli(voxy_binary, args, expect_ok=True, timeout=180):
    proc = subprocess.run(
        [str(voxy_binary), *args], capture_output=True, text=True, timeout=timeout
    )
    try:
        payload = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise AssertionError(
            f"voxy {' '.join(args[:3])} returned non-JSON rc={proc.returncode}: "
            f"{proc.stdout[:500]!r} stderr={proc.stderr[:500]!r}"
        ) from exc
    if expect_ok:
        assert proc.returncode == 0 and payload.get("ok") is True, (
            args,
            proc.returncode,
            payload,
            proc.stderr[:500],
        )
    else:
        assert proc.returncode != 0 and payload.get("ok") is False, (
            args,
            proc.returncode,
            payload,
        )
    return payload


def live_editor_process(editor_binary, project, log_path):
    env = os.environ.copy()
    env["VOXY_EDITOR_LIVE_DIR"] = str(project / ".voxy-editor-live")
    # Keep the automation window visible above normal desktop windows so host
    # focus changes cannot freeze presentation frames. The live route drives
    # the editor through MCP/CLI commands, not native window input.
    env["VOXY_UNATTENDED_WINDOW"] = "1"
    env["VOXY_GAME_SMOKE_KEEP_VISIBLE"] = "1"
    log = log_path.open("w", encoding="utf-8")
    proc = subprocess.Popen(
        [str(editor_binary), "--project", str(project / "project.voxy")],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=log,
        text=True,
        env=env,
    )
    return proc, log


# ---------------------------------------------------------------------------
# Route 1: headless authoring + Play + manual keyboard/pointer/text input
# ---------------------------------------------------------------------------


def route_headless_manual(mcp_binary, root):
    project = copy_reference(root, "headless/Sky Relay")
    scene_file = project / "main.scene.json"
    original_bytes = scene_file.read_bytes()
    evidence = {"stale_rejections": 0}

    def sticky(message):
        evidence["stale_rejections"] += 1
        return message

    with mcp_client(mcp_binary) as (call, transport):
        opened = call("project_open", {"path": str(project / "project.voxy")})
        assert opened["activeScene"] == "main.scene.json" and opened["revision"] == 0, opened
        assert call("project_validate")["valid"] is True

        # --- Semantic UI inspect (no display) ---
        initial = call("scene_ui_inspect", {"viewport": VIEWPORT, "query": {"limit": 64}})
        assert initial["source"] == "scene" and initial["revision"] == 0, initial
        assert not initial["dirty"] and initial["viewport"] == VIEWPORT, initial
        button = one_node(initial, BUTTON)
        assert button["role"] == "button" and button["issues"] == [], button
        assert button["label"] == "PODIUM  >" and button["textMetrics"]["glyphs"] > 0, button
        assert button["clickPoint"] and button["acceptsPress"], button
        assert any(node.get("hiddenReason") == "inactive" for node in initial["nodes"])
        before = call("scene_get")
        for arguments, needle in (
            ({"viewport": [0, 900]}, None),
            ({"viewport": [16800, 10]}, None),
            ({"query": {"limit": 65}}, "Expected limit"),
            ({"query": {"action": "delete"}}, "unknown field"),
        ):
            sticky(reject(call, "scene_ui_inspect", arguments, needle))
            assert call("scene_get") == before

        # --- scene_ui_edit: text edit, create, atomic rejection, stale revision ---
        for bad in (
            {"node_id": "absent", "label": "x"},
            {"node_id": BUTTON, "font": "absent"},
            {"node_id": BUTTON, "size": [0, 1]},
            {"node_id": BUTTON, "create": "label"},
        ):
            sticky(
                reject(
                    call,
                    "scene_ui_edit",
                    {"expected_revision": 0, "edits": [{"node_id": BUTTON, "label": "unchanged"}, bad]},
                )
            )
            assert call("scene_get") == before
        assert scene_file.read_bytes() == original_bytes

        created = call(
            "scene_ui_edit",
            {
                "expected_revision": 0,
                "edits": [
                    {"node_id": BUTTON, "tooltip": "Advance to podium"},
                    {
                        "node_id": TEXT_INPUT,
                        "create": "label",
                        "origin": [0.3, 0.75],
                        "size": [0.4, 0.08],
                        "layer": 9,
                        "label": "PLAYER",
                        "text_size": 18,
                    },
                ],
            },
        )
        assert created["revision"] == 1 and created["dirty"], created
        assert set(created["nodeIds"]) == {BUTTON, TEXT_INPUT}, created
        assert scene_file.read_bytes() == original_bytes
        sticky(
            reject(
                call,
                "scene_ui_edit",
                {"expected_revision": 0, "edits": [{"node_id": BUTTON, "label": "stale"}]},
                "stale revision",
            )
        )
        renamed = call(
            "scene_ui_edit",
            {"expected_revision": 1, "edits": [{"node_id": BUTTON, "label": "READY"}]},
        )
        assert renamed["revision"] == 2 and renamed["dirty"], renamed
        edited_button = one_node(call("scene_ui_inspect", {"query": {"node_id": BUTTON}}), BUTTON)
        assert edited_button["label"] == "READY", edited_button
        assert edited_button["tooltip"]["text"] == "Advance to podium", edited_button

        # --- scene_apply: editable text field component with atomic rejection ---
        sticky(
            reject(
                call,
                "scene_apply",
                {
                    "expected_revision": 2,
                    "edits": [
                        {
                            "op": "component_set",
                            "node_id": TEXT_INPUT,
                            "schema": "game.ui-text-input.v1",
                            "value": {"text": "x", "max_bytes": 0},
                        }
                    ],
                },
                "game.ui-text-input.v1",
            )
        )
        assert call("scene_get")["revision"] == 2
        applied = call(
            "scene_apply",
            {
                "expected_revision": 2,
                "edits": [
                    {
                        "op": "component_set",
                        "node_id": TEXT_INPUT,
                        "schema": "game.ui-text-input.v1",
                        "value": {"text": "AB", "max_bytes": 64},
                    },
                    {
                        "op": "component_set",
                        "node_id": TEXT_INPUT,
                        "schema": "game.ui-text-alignment.v1",
                        "value": {"align": "start", "vertical": "center"},
                    },
                    {
                        "op": "component_set",
                        "node_id": TEXT_INPUT,
                        "schema": "game.ui-accessibility.v1",
                        "value": {
                            "role": "text_input",
                            "label": "Player name",
                            "description": "Enter the relay runner name",
                        },
                    },
                ],
            },
        )
        assert applied["revision"] == 3 and applied["dirty"], applied
        assert scene_file.read_bytes() == original_bytes
        field_scene = one_node(
            call("scene_ui_inspect", {"query": {"node_id": TEXT_INPUT}}), TEXT_INPUT
        )
        assert field_scene["role"] == "text_input", field_scene
        assert field_scene["label"] == "Player name", field_scene
        assert field_scene["description"] == "Enter the relay runner name", field_scene
        assert field_scene["text"]["content"] == "AB", field_scene
        assert field_scene["textMetrics"]["editable"] is True, field_scene
        assert field_scene["issues"] == [], field_scene
        saved = call("scene_save", {"expected_revision": 3})
        assert saved["dirty"] is False and saved["revision"] == 3, saved
        disk = json.loads(scene_file.read_bytes())
        disk_objects = {obj["id"]: obj for obj in disk["objects"]}
        assert (
            disk_objects[BUTTON]["components"]["game.ui-element.v1"]["text"]["content"] == "READY"
        ), disk_objects[BUTTON]
        assert disk_objects[BUTTON]["components"]["game.ui-tooltip.v1"]["text"] == "Advance to podium"
        assert disk_objects[TEXT_INPUT]["components"]["game.ui-text-input.v1"]["text"] == "AB"
        assert (
            disk_objects[TEXT_INPUT]["components"]["game.ui-accessibility.v1"]["label"]
            == "Player name"
        )
        assert scene_file.read_bytes() != original_bytes

        # --- Prompt route for Play debugging ---
        prompt = transport.request(
            "prompts/get", {"name": "debug_play_session", "arguments": {"ticks": "8"}}
        )["result"]["messages"][0]["content"]["text"]
        for needle in ("play_start", "play_input", "play_step", "play_snapshot", "play_stop"):
            assert needle in prompt, (needle, prompt)
        assert "8" in prompt, prompt

        # --- Play start + manual keyboard input + stepping + snapshot ---
        started = call("play_start")
        assert started["running"] and started["fixedTicks"] == 0, started
        assert started["activeScenePath"] == "main.scene.json", started
        baseline = call("play_snapshot")
        hero_before = scene_object(baseline, "hero")["translation"]
        call("play_input", {"focused": True})
        call("play_input", {"key": "ArrowRight", "pressed": True})
        stepped = call("play_step", {"ticks": 8})
        assert stepped["stepped"] == 8 and stepped["fixedTicks"] == 8, stepped
        attribution = stepped["frameAttribution"]
        assert attribution["framesRecorded"] >= 8, attribution
        assert attribution["dominantDomain"] != "idle", attribution
        call("play_input", {"key": "ArrowRight", "pressed": False})
        moved = call("play_snapshot")
        assert moved["fixedTicks"] == 8, moved
        hero_after = scene_object(moved, "hero")["translation"]
        assert hero_after[0] - hero_before[0] > 0.1, (hero_before, hero_after)
        evidence["hero_delta_x"] = round(hero_after[0] - hero_before[0], 3)
        sticky(reject(call, "play_input", {"key": "NotAKey", "pressed": True}, "unsupported key code"))
        sticky(reject(call, "play_step", {"ticks": 0}, "1..=3600"))

        # --- Manual pointer press/release focuses an editable UI text field ---
        field_report = call(
            "play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}}
        )
        field = one_node(field_report, TEXT_INPUT)
        assert field["role"] == "text_input" and field["text"]["content"] == "AB", field
        assert field["focused"] is False and field_report["focusedId"] is None, field_report
        point = field["clickPoint"]
        assert point, field
        revision = field_report["revision"]
        call("play_input", {"pointer": {"point": point, "viewport": VIEWPORT, "pressed": True}})
        held = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
        held_node = one_node(held, TEXT_INPUT)
        assert held["pointerHeld"] is True and held["revision"] == revision + 1, held
        assert held_node["focused"] is True and held["focusedId"] == TEXT_INPUT, held
        assert held_node["textCursorByte"] == 2, held_node
        sticky(
            reject(
                call,
                "play_ui_click",
                {
                    "node_id": TEXT_INPUT,
                    "expected_layout_id": held["layoutId"],
                    "expected_tick": held["fixedTicks"],
                    "expected_revision": held["revision"],
                    "viewport": held["viewport"],
                },
                "Release the active pointer",
            )
        )
        assert call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}}) == held
        call("play_input", {"pointer": {"point": point, "viewport": VIEWPORT, "pressed": False}})
        released = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
        assert released["pointerHeld"] is False and one_node(released, TEXT_INPUT)["focused"] is True

        # --- Manual text input, caret editing and editing keys ---
        def field_state(expected_tick=8):
            report = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
            node = one_node(report, TEXT_INPUT)
            assert report["fixedTicks"] == expected_tick, report
            return report, node

        # Keyless text uses the native IME insertion path at the caret.
        call("play_input", {"text": "!"})
        report, node = field_state()
        assert node["text"]["content"] == "AB!" and node["textCursorByte"] == 3, node
        assert report["revision"] == released["revision"] + 1, report
        # A key carrying native event text inserts at the caret too.
        call("play_input", {"key": "KeyA", "pressed": True, "text": "x"})
        call("play_input", {"key": "KeyA", "pressed": False, "text": "x"})
        report, node = field_state()
        assert node["text"]["content"] == "AB!x" and node["textCursorByte"] == 4, node
        for key, expected_text, expected_cursor in (
            ("Home", "AB!x", 0),
            ("ArrowRight", "AB!x", 1),
            ("Delete", "A!x", 1),
            ("End", "A!x", 3),
            ("Backspace", "A!", 2),
        ):
            call("play_input", {"key": key, "pressed": True})
            call("play_input", {"key": key, "pressed": False})
            report, node = field_state()
            assert node["text"]["content"] == expected_text, (key, node)
            assert node["textCursorByte"] == expected_cursor, (key, node)
        text_before = field_state()
        for bad, needle in (
            ({"text": ""}, "1..=256"),
            ({"text": "bad\nline"}, "control"),
            ({"text": "a" * 257}, "1..=256"),
            ({"key": "NotAKey", "pressed": True}, "unsupported key code"),
            ({"modifiers": ["shift", "shift"]}, "duplicate modifier"),
            ({"modifiers": ["alt"]}, "unsupported modifier"),
            ({"modifiers": ["shift", "ctrl", "shift"]}, "at most two"),
            ({"modifiers": "shift"}, "invalid type"),
        ):
            sticky(reject(call, "play_input", bad, needle))
        assert field_state() == text_before
        final_field = field_state()[1]
        assert final_field["text"]["content"] == "A!" and final_field["textCursorByte"] == 2
        assert final_field["label"] == "Player name", final_field
        assert final_field["issues"] == [], final_field
        # Over-budget text is rejected explicitly (field max_bytes=64) instead
        # of being misreported as no focus, and a key+text overflow must not
        # leak the key press into gameplay.
        oversized = "q" * 70
        before_overflow = field_state()
        sticky(reject(call, "play_input", {"text": oversized}, "budget"))
        after_overflow = field_state()
        assert after_overflow[1]["text"] == before_overflow[1]["text"], after_overflow[1]
        assert after_overflow[1]["textCursorByte"] == 2, after_overflow[1]
        sticky(
            reject(
                call,
                "play_input",
                {"key": "KeyA", "pressed": True, "text": oversized},
                "budget",
            )
        )
        after_key_text_overflow = field_state()
        assert after_key_text_overflow[1]["text"] == before_overflow[1]["text"]
        assert after_key_text_overflow[1]["textCursorByte"] == 2
        hero_before_overflow = scene_object(call("play_snapshot"), "hero")["translation"]
        call("play_input", {"key": "KeyA", "pressed": False})
        call("play_step", {"ticks": 2})
        hero_after_overflow = scene_object(call("play_snapshot"), "hero")["translation"]
        assert abs(hero_after_overflow[0] - hero_before_overflow[0]) < 0.01, (
            hero_before_overflow,
            hero_after_overflow,
        )
        assert abs(hero_after_overflow[2] - hero_before_overflow[2]) < 0.01, (
            hero_before_overflow,
            hero_after_overflow,
        )
        # A gameplay key pressed while the text field is focused falls through
        # on press; its release must also fall through so movement stops.
        focused_after_overflow = field_state(expected_tick=10)
        assert one_node(focused_after_overflow[0], TEXT_INPUT)["focused"] is True
        hero_before_keyw = scene_object(call("play_snapshot"), "hero")["translation"]
        call("play_input", {"key": "KeyW", "pressed": True})
        call("play_step", {"ticks": 2})
        hero_moving = scene_object(call("play_snapshot"), "hero")["translation"]
        travelled = math.hypot(
            hero_moving[0] - hero_before_keyw[0], hero_moving[2] - hero_before_keyw[2]
        )
        assert travelled > 0.05, (hero_before_keyw, hero_moving)
        call("play_input", {"key": "KeyW", "pressed": False})
        call("play_step", {"ticks": 2})
        hero_stopped = scene_object(call("play_snapshot"), "hero")["translation"]
        coast = math.hypot(
            hero_stopped[0] - hero_moving[0], hero_stopped[2] - hero_moving[2]
        )
        assert coast < 0.01, (
            "KeyW release was swallowed under text focus",
            hero_moving,
            hero_stopped,
        )
        still_focused = field_state(expected_tick=14)
        assert one_node(still_focused[0], TEXT_INPUT)["focused"] is True
        assert still_focused[1]["text"]["content"] == "A!", still_focused[1]

        # --- Shift selection, Ctrl clipboard, click-to-caret and modifiers ---
        call("play_input", {"modifiers": ["shift"]})
        call("play_input", {"key": "ArrowLeft", "pressed": True})
        call("play_input", {"key": "ArrowLeft", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [1, 2] and node["textCursorByte"] == 1, node
        call("play_input", {"key": "Home", "pressed": True})
        call("play_input", {"key": "Home", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 2] and node["textCursorByte"] == 0, node
        call("play_input", {"modifiers": []})
        call("play_input", {"key": "Home", "pressed": True})
        call("play_input", {"key": "Home", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] is None and node["textCursorByte"] == 0, node
        call("play_input", {"modifiers": ["shift"]})
        call("play_input", {"key": "End", "pressed": True})
        call("play_input", {"key": "End", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 2] and node["textCursorByte"] == 2, node
        call("play_input", {"modifiers": ["ctrl"]})
        call("play_input", {"key": "KeyA", "pressed": True})
        call("play_input", {"key": "KeyA", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 2] and node["textCursorByte"] == 2, node
        call("play_input", {"text": "ABCD"})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABCD" and node["textCursorByte"] == 4, node
        assert node["selectionBytes"] is None, node
        call("play_input", {"modifiers": []})

        # Click-to-caret: clicking the middle of the rendered text places the
        # caret at the middle character boundary and collapses a selection;
        # typing then inserts there.
        report, node = field_state(expected_tick=14)
        call("play_input", {"modifiers": ["ctrl"]})
        call("play_input", {"key": "KeyA", "pressed": True})
        call("play_input", {"key": "KeyA", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 4] and node["textCursorByte"] == 4, node
        call("play_input", {"modifiers": []})
        report, node = field_state(expected_tick=14)
        rect = node["rect"]
        advance = node["textMetrics"]["advance"][0]
        assert advance > 0, node["textMetrics"]
        click_point = [rect[0] + advance * 0.5, rect[1] + rect[3] * 0.5]
        call("play_input", {"pointer": {"point": click_point, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": click_point, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["focused"] is True and node["selectionBytes"] is None, node
        assert node["textCursorByte"] == 2, (click_point, advance, node)
        call("play_input", {"key": "KeyX", "pressed": True, "text": "x"})
        call("play_input", {"key": "KeyX", "pressed": False, "text": "x"})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCD" and node["textCursorByte"] == 3, node

        # Shift+Arrow extends a selection; Ctrl+C copies without changing it.
        call("play_input", {"modifiers": ["shift"]})
        for expected_selection, expected_cursor in (([2, 3], 2), ([1, 3], 1)):
            call("play_input", {"key": "ArrowLeft", "pressed": True})
            call("play_input", {"key": "ArrowLeft", "pressed": False})
            report, node = field_state(expected_tick=14)
            assert node["selectionBytes"] == expected_selection, node
            assert node["textCursorByte"] == expected_cursor, node
        call("play_input", {"modifiers": ["ctrl"]})
        call("play_input", {"key": "KeyC", "pressed": True})
        call("play_input", {"key": "KeyC", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCD", node
        assert node["selectionBytes"] == [1, 3], node
        call("play_input", {"key": "End", "pressed": True})
        call("play_input", {"key": "End", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["textCursorByte"] == 5, node
        assert node["selectionBytes"] is None, node
        # Pasting after copy with no cut in between proves Ctrl+C updated the
        # internal headless clipboard.
        call("play_input", {"key": "KeyV", "pressed": True})
        call("play_input", {"key": "KeyV", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCDBx" and node["textCursorByte"] == 7, node
        assert node["selectionBytes"] is None, node
        call("play_input", {"key": "KeyA", "pressed": True})
        call("play_input", {"key": "KeyA", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 7], node
        call("play_input", {"text": "ABxCD"})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCD" and node["textCursorByte"] == 5, node
        assert node["selectionBytes"] is None, node
        for key, expected_text, expected_cursor, expected_selection in (
            ("KeyA", "ABxCD", 5, [0, 5]),
            ("KeyX", "", 0, None),
            ("KeyV", "ABxCD", 5, None),
        ):
            call("play_input", {"key": key, "pressed": True})
            call("play_input", {"key": key, "pressed": False})
            report, node = field_state(expected_tick=14)
            assert node["text"]["content"] == expected_text, (key, node)
            assert node["textCursorByte"] == expected_cursor, (key, node)
            assert node["selectionBytes"] == expected_selection, (key, node)
        # Ctrl+Left/Right move by words; Ctrl+Backspace deletes a word.
        for key, expected_cursor in (("ArrowLeft", 0), ("ArrowRight", 5)):
            call("play_input", {"key": key, "pressed": True})
            call("play_input", {"key": key, "pressed": False})
            report, node = field_state(expected_tick=14)
            assert node["textCursorByte"] == expected_cursor, (key, node)
            assert node["selectionBytes"] is None, (key, node)
        call("play_input", {"key": "Backspace", "pressed": True})
        call("play_input", {"key": "Backspace", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "" and node["textCursorByte"] == 0, node
        call("play_input", {"key": "KeyV", "pressed": True})
        call("play_input", {"key": "KeyV", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCD" and node["textCursorByte"] == 5, node

        # Focus loss clears modifiers: Shift before blur must not turn Home
        # into a selection afterwards.
        call("play_input", {"modifiers": ["shift"]})
        call("play_input", {"focused": False})
        call("play_input", {"focused": True})
        report, node = field_state(expected_tick=14)
        assert node["focused"] is False and node["text"]["content"] == "ABxCD", node
        field_point = node["clickPoint"]
        call("play_input", {"pointer": {"point": field_point, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": field_point, "viewport": VIEWPORT, "pressed": False}})
        call("play_input", {"key": "Home", "pressed": True})
        call("play_input", {"key": "Home", "pressed": False})
        report, node = field_state(expected_tick=14)
        assert node["focused"] is True and node["textCursorByte"] == 0, node
        assert node["selectionBytes"] is None, node

        # --- Scrolled field: left-edge clicks pick the first visible boundary ---
        call("play_input", {"modifiers": ["ctrl"]})
        call("play_input", {"key": "KeyA", "pressed": True})
        call("play_input", {"key": "KeyA", "pressed": False})
        call("play_input", {"modifiers": []})
        long_text = "M" * 50
        call("play_input", {"text": long_text})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == long_text and node["textCursorByte"] == 50, node
        rect = node["rect"]
        right_edge = [rect[0] + rect[2] - 1, rect[1] + rect[3] * 0.5]
        call(
            "play_input",
            {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": True}},
        )
        call(
            "play_input",
            {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": False}},
        )
        report, node = field_state(expected_tick=14)
        assert node["textCursorByte"] == 50, (right_edge, node)
        edge = [rect[0] + 0.5, rect[1] + rect[3] * 0.5]
        call("play_input", {"pointer": {"point": edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        scrolled_caret = node["textCursorByte"]
        # At the end-scrolled window, byte 21 sits hidden off-clip at about
        # -5 px while byte 22 is the first visible boundary at about 13 px.
        # Clicking the left edge must select 22, never the hidden 21.
        assert scrolled_caret == 22, (edge, node)
        assert node["text"]["content"] == long_text, node
        assert node["selectionBytes"] is None, node
        # Restore the main-flow text and selection state.
        call("play_input", {"modifiers": ["ctrl"]})
        call("play_input", {"key": "KeyA", "pressed": True})
        call("play_input", {"key": "KeyA", "pressed": False})
        call("play_input", {"modifiers": []})
        call("play_input", {"text": "ABxCD"})
        report, node = field_state(expected_tick=14)
        assert node["text"]["content"] == "ABxCD" and node["textCursorByte"] == 5, node
        assert node["selectionBytes"] is None, node

        # --- Shift+click extends selection from the current anchor/caret ---
        rect = node["rect"]
        left_edge = [rect[0] + 1, rect[1] + rect[3] * 0.5]
        right_edge = [rect[0] + rect[2] - 1, rect[1] + rect[3] * 0.5]
        call("play_input", {"modifiers": []})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["textCursorByte"] == 0 and node["selectionBytes"] is None, node
        call("play_input", {"modifiers": ["shift"]})
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        shift_selection = node["selectionBytes"]
        assert shift_selection == [0, 5] and node["textCursorByte"] == 5, node
        assert node["text"]["content"] == "ABxCD", node
        # Plain click collapses the selection at the clicked boundary.
        call("play_input", {"modifiers": []})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] is None and node["textCursorByte"] == 0, node
        # Reverse extension from a caret at the end keeps the new anchor there.
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["textCursorByte"] == 5 and node["selectionBytes"] is None, node
        call("play_input", {"modifiers": ["shift"]})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": left_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["selectionBytes"] == [0, 5] and node["textCursorByte"] == 0, node
        call("play_input", {"modifiers": []})
        # Collapse back to a caret at the end for the pointer-away flow.
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": right_edge, "viewport": VIEWPORT, "pressed": False}})
        report, node = field_state(expected_tick=14)
        assert node["textCursorByte"] == 5 and node["selectionBytes"] is None, node

        # Pointer-away and focus loss stop text editing focus.
        call("play_input", {"pointer": {"point": [5, 5], "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": [5, 5], "viewport": VIEWPORT, "pressed": False}})
        away = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
        assert away["focusedId"] is None, away
        assert one_node(away, TEXT_INPUT)["focused"] is False, away
        sticky(reject(call, "play_input", {"text": "q"}, "no focused editable UI text field"))
        field_point = one_node(away, TEXT_INPUT)["clickPoint"]
        call("play_input", {"pointer": {"point": field_point, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": field_point, "viewport": VIEWPORT, "pressed": False}})
        refocused = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
        assert one_node(refocused, TEXT_INPUT)["focused"] is True, refocused
        call("play_input", {"focused": False})
        lost = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}})
        assert one_node(lost, TEXT_INPUT)["focused"] is False, lost
        assert "ABxCD" == one_node(lost, TEXT_INPUT)["text"]["content"], lost
        sticky(reject(call, "play_input", {"text": "q"}, "no focused editable UI text field"))
        call("play_input", {"focused": True})
        # Losing focus cancels a held UI press instead of clicking on release.
        held_button = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}})
        button_point = one_node(held_button, BUTTON)["clickPoint"]
        call("play_input", {"pointer": {"point": button_point, "viewport": VIEWPORT, "pressed": True}})
        pressed_button = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}})
        assert pressed_button["pointerHeld"] is True, pressed_button
        call("play_input", {"focused": False})
        call("play_input", {"pointer": {"point": button_point, "viewport": VIEWPORT, "pressed": False}})
        call("play_input", {"focused": True})
        call("play_step", {"ticks": 1})
        after_focus_loss = call("play_ui_inspect", {"viewport": VIEWPORT})
        assert after_focus_loss["activeScenePath"] == "main.scene.json", after_focus_loss
        assert after_focus_loss["pointerHeld"] is False, after_focus_loss

        # --- Play UI inspect/click with stale tick/revision/layout rejection ---
        ui = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}})
        target = one_node(ui, BUTTON)
        assert target["label"] == "READY" and target["role"] == "button", target
        assert target["acceptsPress"] and target["clickPoint"], target
        click_tick = after_focus_loss["fixedTicks"]
        assert click_tick == 15, after_focus_loss
        assert ui["fixedTicks"] == click_tick and ui["activeScenePath"] == "main.scene.json", ui
        click = {
            "node_id": BUTTON,
            "expected_layout_id": ui["layoutId"],
            "expected_tick": ui["fixedTicks"],
            "expected_revision": ui["revision"],
            "viewport": ui["viewport"],
        }
        for bad, needle in (
            ({"expected_tick": ui["fixedTicks"] - 1}, "Stale Play tick"),
            ({"expected_revision": ui["revision"] - 1}, "Stale Play tick"),
            ({"expected_layout_id": "stale-layout"}, "Stale UI layout"),
            ({"viewport": [300, 300]}, "Stale UI layout"),
            ({"node_id": "absent-node"}, "absent or hidden"),
            ({"point": [5, 5]}, "does not accept a press"),
        ):
            click_args = {**click, **bad}
            sticky(reject(call, "play_ui_click", click_args, needle))
            assert call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}}) == ui
        clicked = call("play_ui_click", click)
        assert clicked["clicked"] == BUTTON and clicked["fixedTicks"] == click_tick, clicked
        assert clicked["point"] == target["clickPoint"], clicked
        assert clicked["revision"] == ui["revision"] + 1, clicked
        sticky(reject(call, "play_ui_click", click, "Stale Play tick"))
        stepped = call("play_step", {"ticks": 2})
        assert stepped["fixedTicks"] == click_tick + 2, stepped
        after_scene = call("play_ui_inspect", {"viewport": VIEWPORT})
        assert after_scene["activeScenePath"] == "victory.scene.json", after_scene
        assert after_scene["fixedTicks"] == click_tick + 2, after_scene
        assert any(node["id"] == "play-again" for node in after_scene["nodes"]), [
            node["id"] for node in after_scene["nodes"]
        ]
        sticky(
            reject(
                call,
                "play_ui_click",
                {**click, "expected_tick": after_scene["fixedTicks"]},
                "Stale Play tick",
            )
        )

        # --- Stop and closed-session rejections ---
        # Set Shift before stopping: the next Play start must clear modifiers.
        call("play_input", {"modifiers": ["shift"]})
        stopped = call("play_stop")
        assert stopped["stopped"] is True and stopped["finalTicks"] == click_tick + 2, stopped
        for tool, arguments in (
            ("play_stop", {}),
            ("play_step", {"ticks": 1}),
            ("play_input", {"key": "ArrowRight", "pressed": True}),
            ("play_ui_inspect", {}),
        ):
            sticky(reject(call, tool, arguments, "no play session"))

        # --- Restart clears modifiers: Home must not extend a selection ---
        restarted = call("play_start")
        assert restarted["running"] and restarted["fixedTicks"] == 0, restarted
        call("play_input", {"focused": True})
        restart_report = call(
            "play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}}
        )
        restart_node = one_node(restart_report, TEXT_INPUT)
        assert restart_node["focused"] is False, restart_node
        assert restart_node["text"]["content"] == "AB", restart_node
        restart_point = restart_node["clickPoint"]
        call("play_input", {"pointer": {"point": restart_point, "viewport": VIEWPORT, "pressed": True}})
        call("play_input", {"pointer": {"point": restart_point, "viewport": VIEWPORT, "pressed": False}})
        call("play_input", {"key": "Home", "pressed": True})
        call("play_input", {"key": "Home", "pressed": False})
        restart_state = call(
            "play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": TEXT_INPUT}}
        )
        restart_field = one_node(restart_state, TEXT_INPUT)
        assert restart_field["focused"] is True, restart_field
        assert restart_field["textCursorByte"] == 0, restart_field
        assert restart_field["selectionBytes"] is None, restart_field
        restarted_stop = call("play_stop")
        assert restarted_stop["stopped"] is True, restarted_stop

        evidence.update(
            edit_revision=saved["revision"],
            text=final_field["text"]["content"],
            cursor=final_field["textCursorByte"],
            play_scene=after_scene["activeScenePath"],
            final_ticks=stopped["finalTicks"],
            clicked_point=clicked["point"],
            play_button_issues=target["issues"],
            text_input_issues=final_field["issues"],
            keyw_travel=round(travelled, 3),
            keyw_coast=round(coast, 4),
            click_caret=2,
            selection_text="ABxCD",
            restart_cursor=restart_field["textCursorByte"],
            restart_selection=restart_field["selectionBytes"],
            modifiers_reset=True,
            scrolled_caret=scrolled_caret,
            shift_selection=shift_selection,
        )
    return evidence


# ---------------------------------------------------------------------------
# Route 2: component authoring through scene_apply / scene_save
# ---------------------------------------------------------------------------


def route_component_authoring(mcp_binary, root):
    project = copy_reference(root, "components/Sky Relay")
    scene_file = project / "main.scene.json"
    evidence = {}
    with mcp_client(mcp_binary) as (call, _transport):
        call("project_open", {"path": str(project / "project.voxy")})
        schemas = call("component_schemas")
        assert_component_schema_snapshot(schemas)
        evidence["schema_count"] = schemas["count"]

        applied = call(
            "scene_apply",
            {
                "expected_revision": 0,
                "edits": [
                    {
                        "op": "create",
                        "object": {
                            "id": "author-test",
                            "parent": None,
                            "name": "Author Test",
                            "active": True,
                            "translation": [1.0, 0.5, 2.0],
                            "rotation": [0.0, 0.0, 0.0, 1.0],
                            "scale": [1.0, 1.0, 1.0],
                            "components": {"editor.model.v1": "pillar-mesh"},
                        },
                    },
                    {
                        "op": "component_set",
                        "node_id": "author-test",
                        "schema": "game.character.v1",
                        "value": {
                            "half_extents": [0.2, 0.4, 0.2],
                            "speed": 2.0,
                            "gravity": -9.8,
                            "jump_speed": 3.0,
                        },
                    },
                    {
                        "op": "component_patch",
                        "node_id": "author-test",
                        "schema": "game.character.v1",
                        "patch": {"speed": 3.0},
                    },
                ],
            },
        )
        assert applied["revision"] == 1 and applied["dirty"], applied
        node = scene_object(applied, "author-test")
        character = node["components"]["game.character.v1"]
        assert character["speed"] == 3.0 and character["gravity"] == -9.8, character
        assert node["components"]["editor.model.v1"] == "pillar-mesh", node

        query = call("scene_query", {"schema": "game.character.v1"})
        assert query["count"] == 3, query
        ids = {entry["id"] for entry in query["objects"]}
        assert ids == {"hero", "arena-scout", "author-test"}, ids
        author_query = next(entry for entry in query["objects"] if entry["id"] == "author-test")
        assert author_query["worldPosition"] == [1.0, 0.5, 2.0], author_query

        before = call("scene_get")
        for invalid in (
            {
                "op": "component_set",
                "node_id": "author-test",
                "schema": "game.ui-text-input.v1",
                "value": {"text": "x", "max_bytes": 0},
            },
            {
                "op": "component_set",
                "node_id": "author-test",
                "schema": "game.decal-3d.v1",
                "value": {"size": [0.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": True},
            },
        ):
            reject(
                call,
                "scene_apply",
                {"expected_revision": 1, "edits": [invalid]},
                "game.",
            )
            assert call("scene_get") == before

        patched = call(
            "scene_apply",
            {
                "expected_revision": 1,
                "edits": [
                    {
                        "op": "component_set",
                        "node_id": "author-test",
                        "schema": "game.angular-motion.v1",
                        "value": {"axis": [0.0, 1.0, 0.0], "radians_per_second": 2.0},
                    }
                ],
            },
        )
        assert patched["revision"] == 2, patched
        patched = call(
            "scene_apply",
            {
                "expected_revision": 2,
                "edits": [
                    {
                        "op": "component_patch",
                        "node_id": "author-test",
                        "schema": "game.angular-motion.v1",
                        "patch": {"radians_per_second": 1.0},
                    }
                ],
            },
        )
        assert patched["revision"] == 3, patched
        assert (
            scene_object(patched, "author-test")["components"]["game.angular-motion.v1"][
                "radians_per_second"
            ]
            == 1.0
        )
        removed = call(
            "scene_apply",
            {
                "expected_revision": 3,
                "edits": [
                    {
                        "op": "component_remove",
                        "node_id": "author-test",
                        "schema": "game.angular-motion.v1",
                    }
                ],
            },
        )
        assert removed["revision"] == 4, removed
        assert "game.angular-motion.v1" not in scene_object(removed, "author-test")["components"]

        reject(
            call,
            "scene_apply",
            {"expected_revision": 3, "edits": [{"op": "rename", "node_id": "author-test", "name": "Stale"}]},
            "stale revision",
        )
        assert call("scene_get") == removed
        saved = call("scene_save", {"expected_revision": 4})
        assert saved["dirty"] is False and saved["revision"] == 4, saved
        disk = {obj["id"]: obj for obj in json.loads(scene_file.read_bytes())["objects"]}
        assert disk["author-test"]["components"]["game.character.v1"]["speed"] == 3.0
        assert "game.angular-motion.v1" not in disk["author-test"]["components"]
        evidence.update(revision=saved["revision"], character_speed=3.0, author_test=True)
    return evidence


# ---------------------------------------------------------------------------
# Route 3: prefab instance / override roundtrip
# ---------------------------------------------------------------------------


def route_prefab_roundtrip(mcp_binary, root):
    project = copy_reference(root, "prefabs/Sky Relay")
    prefab_file = project / "prefabs/obstacle.prefab"
    evidence = {}
    with mcp_client(mcp_binary) as (call, _transport):
        call("project_open", {"path": str(project / "project.voxy")})
        (project / "prefab_host.scene.json").write_text('{"version":1,"objects":[]}')
        opened = call("scene_open_file", {"scene_path": "prefab_host.scene.json"})
        assert opened["scenePath"] == "prefab_host.scene.json", opened

        first = call("prefab_instance_add", {"id": "inst-1", "asset": "obstacle-prefab"})
        assert first["addedInstance"] == "inst-1" and first["instanceCount"] == 1, first
        second = call("prefab_instance_add", {"id": "inst-2", "asset": "obstacle-prefab"})
        assert second["addedInstance"] == "inst-2" and second["instanceCount"] == 2, second
        override = call(
            "prefab_override_set",
            {"instance_id": "inst-1", "target_id": "pillar", "override": {"translation": [3.0, 0.0, 0.0]}},
        )
        assert override["instanceId"] == "inst-1" and override["targetId"] == "pillar", override
        reject(
            call,
            "prefab_override_set",
            {"instance_id": "inst-1", "target_id": "absent", "override": {"translation": [0.0, 0.0, 0.0]}},
        )

        state = call("prefab_scene_get")
        assert Path(state["scenePath"]).name == "prefab_host.scene.json", state
        instances = {entry["id"]: entry for entry in state["authored"]["instances"]}
        assert set(instances) == {"inst-1", "inst-2"}, instances
        assert instances["inst-1"]["overrides"]["pillar"]["translation"] == [3.0, 0.0, 0.0]
        expanded = state["expanded"]["objects"]
        assert len(expanded) == 2, expanded
        assert any(obj["translation"] == [3.0, 0.0, 0.0] for obj in expanded), expanded
        composed = call("scene_get")
        assert composed["isPrefabComposed"] is True, composed
        assert len(composed["scene"]["objects"]) == 2, composed
        assert any(
            obj["translation"] == [3.0, 0.0, 0.0] for obj in composed["scene"]["objects"]
        ), composed

        applied = call("prefab_instance_apply", {"instance_id": "inst-1"})
        assert applied["appliedInstance"] == "inst-1", applied
        assert applied["retainedOverrides"] == 0, applied
        assert json.loads(prefab_file.read_bytes())["objects"][0]["translation"] == [3.0, 0.0, 0.0]
        cleared = call("prefab_override_clear", {"instance_id": "inst-2"})
        assert cleared["clearedInstance"] == "inst-2" and cleared["targetId"] is None, cleared
        removed = call("prefab_instance_remove", {"id": "inst-2"})
        assert removed["removedInstance"] == "inst-2" and removed["instanceCount"] == 1, removed
        final = call("prefab_scene_get")
        assert [entry["id"] for entry in final["authored"]["instances"]] == ["inst-1"], final
        assert len(final["expanded"]["objects"]) == 1, final
        assert final["expanded"]["objects"][0]["translation"] == [3.0, 0.0, 0.0], final
        reopened = call("scene_open_file", {"scene_path": "main.scene.json"})
        assert reopened["scenePath"] == "main.scene.json", reopened
        evidence.update(
            authored_instances=1,
            prefab_translation=[3.0, 0.0, 0.0],
            composed=True,
        )
    return evidence


# ---------------------------------------------------------------------------
# Route 4: asset import settings get/set
# ---------------------------------------------------------------------------


def route_asset_import_settings(mcp_binary, root):
    project = copy_reference(root, "assets/Sky Relay")
    evidence = {}
    with mcp_client(mcp_binary) as (call, _transport):
        call("project_open", {"path": str(project / "project.voxy")})

        # --- Audio recipe sidecar ---
        audio = call("asset_import_settings_get", {"asset": "pulse-sfx"})
        assert audio["kind"] == "audio", audio
        assert audio["sidecar"] == "audio/pulse.wav.import.json", audio
        assert audio["sidecarExists"] is False and audio["controls"] is None, audio
        assert audio["settings"] == {
            "version": 1,
            "max_input_bytes": 8 * 1024 * 1024,
            "max_frames": 480_000,
            "max_filter_evaluations": 480_000 * 65,
        }, audio["settings"]
        audio_sidecar = project / audio["sidecar"]
        new_audio = {
            "version": 1,
            "max_input_bytes": 8 * 1024 * 1024,
            "max_frames": 240_000,
            "max_filter_evaluations": 240_000 * 65,
        }
        written = call("asset_import_settings_set", {"asset": "pulse-sfx", "settings": new_audio})
        assert written["sidecar"] == audio["sidecar"], written
        assert written["settings"] == new_audio, written
        assert audio_sidecar.is_file(), audio_sidecar
        assert json.loads(audio_sidecar.read_bytes()) == new_audio
        reread = call("asset_import_settings_get", {"asset": "pulse-sfx"})
        assert reread["sidecarExists"] is True and reread["settings"] == new_audio, reread
        audio_sentinel = audio_sidecar.read_bytes()
        for bad, needle in (
            ({"version": 1, "max_input_bytes": 0, "max_frames": 10, "max_filter_evaluations": 650}, None),
            ({"version": 1, "max_input_bytes": 1, "max_frames": 0, "max_filter_evaluations": 650}, None),
            ({"version": 2, "max_input_bytes": 1, "max_frames": 10, "max_filter_evaluations": 650}, None),
            ({"version": 1, "unknown": 1}, None),
            ({"max_frames": 240_000}, "max_input_bytes"),
        ):
            reject(call, "asset_import_settings_set", {"asset": "pulse-sfx", "settings": bad}, needle)
            assert audio_sidecar.read_bytes() == audio_sentinel

        # --- Model sidecar with controls and material keys ---
        model = call("asset_import_settings_get", {"asset": "relay"})
        assert model["kind"] == "model", model
        assert model["sidecar"] == "models/relay.glb.import.json", model
        assert model["sidecarExists"] is False, model
        assert model["controls"] == {
            "geometry": True,
            "texture": False,
            "materials": ["material#default"],
            "material_limit": 32,
            "reason": None,
        }, model["controls"]
        assert model["settings"]["version"] == 1 and model["settings"]["uniform_scale"] == 1.0
        model_sidecar = project / model["sidecar"]
        patched = call("asset_import_settings_set", {"asset": "relay", "settings": {"uniform_scale": 1.25}})
        assert patched["settings"]["uniform_scale"] == 1.25, patched
        assert patched["settings"]["flip_v"] is False and patched["settings"]["swap_yz"] is False, patched
        assert model_sidecar.is_file(), model_sidecar
        reread_model = call("asset_import_settings_get", {"asset": "relay"})
        assert reread_model["sidecarExists"] is True, reread_model
        assert reread_model["settings"]["uniform_scale"] == 1.25, reread_model
        assert reread_model["controls"] == model["controls"], reread_model
        model_sentinel = model_sidecar.read_bytes()
        for bad in (
            {"materials": {"nope": {"texture_wrap": "mirror"}}},
            {"uniform_scale": -1.0},
            {"flip_v": "yes"},
            {"unknown": 1},
        ):
            reject(call, "asset_import_settings_set", {"asset": "relay", "settings": bad})
            assert model_sidecar.read_bytes() == model_sentinel
        reject(
            call,
            "asset_import_settings_get",
            {"asset": "obstacle-prefab"},
            "does not use model/audio import settings",
        )
        evidence.update(audio_max_frames=240_000, model_uniform_scale=1.25, material_keys=1)
    return evidence


# ---------------------------------------------------------------------------
# Route 5: package export and Play from the immutable package
# ---------------------------------------------------------------------------


def route_package_play(mcp_binary, root):
    project = copy_reference(root, "package/Sky Relay")
    package = root / "package/Sky.voxypkg"
    evidence = {}
    with mcp_client(mcp_binary) as (call, _transport):
        call("project_open", {"path": str(project / "project.voxy")})
        edited = call(
            "scene_ui_edit",
            {
                "expected_revision": 0,
                "edits": [{"node_id": BUTTON, "label": "PACK"}],
            },
        )
        assert edited["revision"] == 1, edited
        created = call(
            "scene_apply",
            {
                "expected_revision": 1,
                "edits": [
                    {
                        "op": "create",
                        "object": {
                            "id": "pack-marker",
                            "parent": None,
                            "name": "Pack Marker",
                            "active": True,
                            "translation": [2.0, 0.5, 1.0],
                            "rotation": [0.0, 0.0, 0.0, 1.0],
                            "scale": [1.0, 1.0, 1.0],
                            "components": {},
                        },
                    }
                ],
            },
        )
        assert created["revision"] == 2, created
        call("scene_save", {"expected_revision": 2})

        exported = call("package_export_project", {"output_path": str(package)})
        assert exported["exported"] is True, exported
        assert Path(exported["outputPath"]) == package, exported
        assert package.is_file() and package.stat().st_size == exported["bytes"] > 0, exported
        assert len(exported["blake3"]) == 64, exported

        started = call("play_start", {"package_path": str(package)})
        assert started["sourceKind"] == "package" and started["running"], started
        assert started["fixedTicks"] == 0, started
        assert started["objectCount"] == len(created["scene"]["objects"]), started
        snapshot = call("play_snapshot")
        assert any(obj["id"] == "pack-marker" for obj in snapshot["scene"]["objects"]), snapshot
        assert scene_object(snapshot, BUTTON)["components"]["game.ui-element.v1"]["text"]["content"] == "PACK"
        ui = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}})
        assert one_node(ui, BUTTON)["label"] == "PACK", ui
        call("play_input", {"focused": True, "key": "ArrowRight", "pressed": True})
        stepped = call("play_step", {"ticks": 4})
        assert stepped["fixedTicks"] == 4, stepped
        call("play_input", {"key": "ArrowRight", "pressed": False})
        stale_tick = {
            "node_id": BUTTON,
            "expected_layout_id": ui["layoutId"],
            "expected_tick": ui["fixedTicks"],
            "expected_revision": ui["revision"],
            "viewport": ui["viewport"],
        }
        reject(call, "play_ui_click", stale_tick, "Stale Play tick")
        ui = call("play_ui_inspect", {"viewport": VIEWPORT, "query": {"node_id": BUTTON}})
        clicked = call(
            "play_ui_click",
            {
                "node_id": BUTTON,
                "expected_layout_id": ui["layoutId"],
                "expected_tick": ui["fixedTicks"],
                "expected_revision": ui["revision"],
                "viewport": ui["viewport"],
            },
        )
        assert clicked["clicked"] == BUTTON, clicked
        call("play_step", {"ticks": 2})
        after = call("play_ui_inspect", {"viewport": VIEWPORT})
        assert after["activeScenePath"] == "victory.scene.json", after
        assert any(node["id"] == "play-again" for node in after["nodes"]), after["nodes"]
        stopped = call("play_stop")
        assert stopped["stopped"] is True and stopped["finalTicks"] == 6, stopped
        evidence.update(
            package_bytes=exported["bytes"],
            package_objects=started["objectCount"],
            final_scene=after["activeScenePath"],
            final_ticks=stopped["finalTicks"],
        )
    return evidence


# ---------------------------------------------------------------------------
# Route 6: OpenCLI / Code Mode headless author route
# ---------------------------------------------------------------------------


def route_opencli_headless(voxy_binary, root):
    project = copy_reference(root, "opencli/Sky Relay")
    project_file = project / "project.voxy"
    evidence = {}

    discovery = run_cli(
        voxy_binary,
        ["tools", "--domain", "play", "--dts", "--schemas", "--compact"],
    )
    play_tools = {tool["name"]: tool for tool in discovery["tools"]}
    assert "play_input" in play_tools, list(play_tools)
    assert "text" in play_tools["play_input"]["input_schema"]["properties"], play_tools["play_input"]
    assert "function play_input" in discovery.get("typescript", ""), "missing TypeScript SDK"
    evidence["play_arg_names"] = play_tools["play_input"]["arg_names"]

    called = run_cli(
        voxy_binary,
        [
            "call",
            "scene_ui_inspect",
            "--project",
            str(project_file),
            "--set",
            "query.node_id=hud-advance-btn",
            "--compact",
        ],
    )
    assert called["tool"] == "scene_ui_inspect", called
    assert called["data"]["nodes"][0]["label"] == "PODIUM  >", called["data"]
    assert called["data"]["revision"] == 0, called["data"]

    rpc = run_cli(
        voxy_binary,
        [
            "rpc",
            "scene",
            "ui_inspect",
            "--project",
            str(project_file),
            "--query",
            '{"node_id":"hud-advance-btn"}',
            "--compact",
        ],
    )
    assert rpc["data"]["nodes"][0]["id"] == BUTTON and rpc["data"]["nodes"][0]["label"] == "PODIUM  >", rpc

    played = run_cli(
        voxy_binary,
        ["play", str(project), "--ticks", "6", "--key", "ArrowRight", "--compact"],
    )
    assert played["step"]["fixedTicks"] == 6 and played["snapshot"]["fixedTicks"] == 6, played
    hero = next(obj for obj in played["snapshot"]["scene"]["objects"] if obj["id"] == "hero")
    assert hero["translation"][0] > 0.1, hero
    evidence["cli_play_hero_x"] = round(hero["translation"][0], 3)

    failed = run_cli(
        voxy_binary,
        ["play", str(project), "--ticks", "1", "--key", "NotAKey", "--compact"],
        expect_ok=False,
    )
    assert failed["error"]["code"] == "EXECUTION_ERROR", failed
    assert "unsupported key code" in failed["error"]["message"], failed

    script = r"""
        const viewport = [1280, 720];
        const initial = await tools.scene_ui_inspect({viewport, query: {node_id: 'hud-advance-btn'}});
        const edit = await tools.scene_ui_edit({expected_revision: initial.revision, edits: [
            {node_id: 'hud-advance-btn', label: 'RUN'},
            {node_id: 'cli-input', create: 'label', origin: [0.3, 0.75], size: [0.4, 0.08],
             layer: 9, label: 'PLAYER', text_size: 18}
        ]});
        const component = await tools.scene_apply({expected_revision: edit.revision, edits: [
            {op: 'component_set', node_id: 'cli-input', schema: 'game.ui-text-input.v1',
             value: {text: 'AB', max_bytes: 64}},
            {op: 'component_set', node_id: 'cli-input', schema: 'game.ui-text-alignment.v1',
             value: {align: 'start', vertical: 'center'}}
        ]});
        await tools.scene_save({expected_revision: component.revision});
        await tools.play_start({project_path: String(input.proj)});
        await tools.play_input({focused: true, key: 'ArrowRight', pressed: true});
        const step = await tools.play_step({ticks: 6});
        await tools.play_input({key: 'ArrowRight', pressed: false});
        const field = await tools.play_ui_inspect({viewport, query: {node_id: 'cli-input'}});
        const point = field.nodes[0].clickPoint;
        await tools.play_input({pointer: {point, viewport, pressed: true}});
        await tools.play_input({pointer: {point, viewport, pressed: false}});
        await tools.play_input({text: '!'});
        await tools.play_input({key: 'End', pressed: true});
        await tools.play_input({key: 'End', pressed: false});
        const typed = await tools.play_ui_inspect({viewport, query: {node_id: 'cli-input'}});
        const node = typed.nodes[0];
        const ui = await tools.play_ui_inspect({viewport, query: {node_id: 'hud-advance-btn'}});
        let stale = false;
        try {
            await tools.play_ui_click({node_id: 'hud-advance-btn', viewport,
                expected_layout_id: ui.layoutId, expected_tick: -1, expected_revision: ui.revision});
        } catch (error) {
            stale = true;
        }
        const click = await tools.play_ui_click({node_id: 'hud-advance-btn', viewport,
            expected_layout_id: ui.layoutId, expected_tick: ui.fixedTicks, expected_revision: ui.revision});
        await tools.play_step({ticks: 2});
        const after = await tools.play_ui_inspect({viewport});
        await tools.play_stop({});
        return {
            text: node.text.content,
            cursor: node.textCursorByte,
            focused: node.focused,
            ticks: step.fixedTicks,
            scene: after.activeScenePath,
            point: click.point,
            stale
        };
    """
    executed = run_cli(
        voxy_binary,
        [
            "codemode",
            "--project",
            str(project_file),
            "--input",
            json.dumps({"proj": str(project_file)}),
            "--max-calls",
            "40",
            "-e",
            script,
            "--compact",
        ],
    )
    result = executed["result"]
    assert result["text"] == "AB!" and result["cursor"] == 3, result
    assert result["focused"] is True, result
    assert result["ticks"] == 6 and result["scene"] == "victory.scene.json", result
    assert result["stale"] is True and len(result["point"]) == 2, result
    evidence["codemode"] = result

    checked = run_cli(voxy_binary, ["check", str(project), "--compact"])
    assert checked["data"]["valid"] is True, checked

    cli_package = root / "opencli/Sky.voxypkg"
    exported = run_cli(
        voxy_binary,
        ["export", str(project), "-o", str(cli_package), "--compact"],
    )
    assert exported["data"]["bytes"] > 0 and cli_package.is_file(), exported
    packaged = run_cli(
        voxy_binary,
        ["play", str(cli_package), "--ticks", "3", "--compact"],
    )
    assert packaged["snapshot"]["fixedTicks"] == 3, packaged
    assert packaged["snapshot"]["activeScenePath"] == "main.scene.json", packaged

    spec_path = root / "opencli/spec.json"
    generated = run_cli(voxy_binary, ["spec", "-o", str(spec_path), "--compact"])
    assert generated["ok"] is True and spec_path.is_file(), generated
    spec = json.loads(spec_path.read_bytes())
    options = []

    def walk(node):
        if isinstance(node, dict):
            if node.get("name") == "input" and "play_input" in (node.get("aliases") or []):
                options.extend(option["name"] for option in node.get("options", []))
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)

    walk(spec)
    assert "text" in options and "key" in options, options
    evidence.update(spec_play_input_options=sorted(set(options)))
    return evidence


# ---------------------------------------------------------------------------
# Route 7: real live editor window through MCP + OpenCLI editor commands
# ---------------------------------------------------------------------------


def route_live_editor(mcp_binary, editor_binary, voxy_binary, root):
    attempts = 2
    last_stall = None
    for attempt in range(1, attempts + 1):
        project = root / "live/Sky Relay"
        if project.exists():
            shutil.rmtree(project)
        project = copy_reference(root, "live/Sky Relay")
        scene_file = project / "main.scene.json"
        original_bytes = scene_file.read_bytes()
        live_dir = project / ".voxy-editor-live"
        log_path = root / "live/voxy_editor.log"
        log_path.parent.mkdir(parents=True, exist_ok=True)
        victory_count = scene_object_count(project / "victory.scene.json")
        main_count = scene_object_count(scene_file)
        evidence = {"stale_rejections": 0, "live_editor_attempts": attempt}
        editor, log = live_editor_process(editor_binary, project, log_path)
        failure = None
        try:
            with mcp_client(mcp_binary) as (call, _transport):
                evidence = _live_editor_body(
                    call, project, scene_file, original_bytes, live_dir, editor, log_path,
                    victory_count, main_count, voxy_binary, root, evidence,
                )
        except Exception as exc:
            failure = exc
        finally:
            if editor.poll() is None:
                editor.terminate()
                try:
                    editor.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    editor.kill()
                    editor.wait(timeout=5)
            log.close()
        if failure is not None:
            if isinstance(failure, LivePresentationStall) and attempt < attempts:
                last_stall = failure
                print(
                    f"RETRY live_editor after presentation stall "
                    f"(attempt {attempt}/{attempts}): {failure}",
                    flush=True,
                )
                continue
            raise AssertionError(
                f"{type(failure).__name__}: {failure}\n--- voxy_editor log tail ---\n{tail(log_path)}"
            ) from failure
        assert editor.returncode is not None, "voxy_editor did not terminate"
        assert editor.returncode in (0, -15) or os.name == "nt", editor.returncode
        evidence["editor_exit"] = editor.returncode
        return evidence
    raise AssertionError(f"live_editor failed after {attempts} attempts: {last_stall}")


def _live_editor_body(
    call,
    project,
    scene_file,
    original_bytes,
    live_dir,
    editor,
    log_path,
    victory_count,
    main_count,
    voxy_binary,
    root,
    evidence,
):
    base = {"live_dir": str(live_dir), "timeout_ms": 12000}
    foreground_activations = 0

    def activate_editor():
        nonlocal foreground_activations
        if activate_live_editor(editor):
            foreground_activations += 1
            return True
        return False

    def live_inspect(surface="panels", node=None, point=None, limit=64):
        query = {"limit": limit}
        if node is not None:
            query["node_id"] = node
        if point is not None:
            query["point"] = point
        return call("editor_ui_inspect", dict(base, surface=surface, query=query))

    def await_live(predicate, surface="panels", node=None, point=None, after=None,
                   timeout=30.0, what="live UI"):
        deadline = time.monotonic() + timeout
        started = time.monotonic()
        activated = False
        last = None
        while time.monotonic() < deadline:
            if editor.poll() is not None:
                raise AssertionError(
                    f"voxy_editor exited {editor.returncode} while waiting for {what}: {tail(log_path)}"
                )
            last = live_inspect(surface, node, point)
            if last.get("ready") and (after is None or last["frames"] > after) and predicate(last):
                return last
            if not activated and time.monotonic() - started >= 2.0:
                activated = True
                activate_editor()
            time.sleep(0.02)
        frames = last.get("frames", 0) if isinstance(last, dict) else 0
        stalled = (
            not isinstance(last, dict)
            or not last.get("ready")
            or frames == 0
            or (after is not None and frames <= after)
        )
        diagnostic = (
            f"timed out waiting for {what}; last ready={last and last.get('ready')} "
            f"frames={last and last.get('frames')} revision={last and last.get('revision')}"
        )
        if stalled:
            raise LivePresentationStall(
                f"{diagnostic}; live editor presentation stalled (window occluded/backgrounded "
                f"or no foreground desktop surface available); "
                f"foreground activations={foreground_activations}"
            )
        raise AssertionError(diagnostic)

    def stable_live(predicate, surface="panels", node=None, point=None, after=None,
                    timeout=30.0, what="stable live UI"):
        deadline = time.monotonic() + timeout
        started = time.monotonic()
        activated = False
        previous = await_live(predicate, surface, node, point, after, timeout, what)
        latest_frames = previous["frames"]
        while time.monotonic() < deadline:
            current = live_inspect(surface, node, point)
            latest_frames = max(latest_frames, current.get("frames", latest_frames))
            if current.get("ready") and current["frames"] > previous["frames"]:
                if current["revision"] == previous["revision"] and predicate(current):
                    return current
                previous = await_live(
                    predicate, surface, node, point, current["frames"],
                    max(0.5, deadline - time.monotonic()), what,
                )
                latest_frames = max(latest_frames, previous["frames"])
            if not activated and time.monotonic() - started >= 2.0:
                activated = True
                activate_editor()
            time.sleep(0.02)
        if latest_frames <= previous["frames"]:
            raise LivePresentationStall(
                f"live revision did not settle for {what}; frames stayed at "
                f"{latest_frames}; foreground activations={foreground_activations}"
            )
        raise AssertionError(f"live revision did not settle for {what}")

    def reject_action(revision, kind, contains=None, **operation):
        evidence["stale_rejections"] += 1
        return reject(
            call,
            "editor_ui_action",
            dict(base, expected_revision=revision, operation={"kind": kind, **operation}),
            contains,
        )

    def live_action(state, kind, **operation):
        reply = call(
            "editor_ui_action",
            dict(base, expected_revision=state["revision"], operation={"kind": kind, **operation}),
        )
        assert reply.get("ok") is True and reply["data"].get("applied") is True, reply
        return reply

    def live_command(verb, **params):
        reply = call("editor_window_command", dict(base, command={"action": verb, **params}))
        assert reply.get("ok") is True, (verb, reply)
        return reply

    def reject_command(verb, contains=None, **params):
        evidence["stale_rejections"] += 1
        return reject(
            call, "editor_window_command", dict(base, command={"action": verb, **params}), contains
        )

    def window_status():
        status = call("editor_window_status", {"live_dir": str(live_dir)})
        assert status["liveWindowConnected"] is True, status
        return status["status"]

    def live_press(control):
        state = stable_live(
            lambda r: any(node["id"] == control for node in r["nodes"]),
            node=control,
            what=f"panel control {control}",
        )
        node = one_node(state, control)
        assert node["canInvoke"] and node["enabled"] and node["clickPoint"], node
        check = await_live(
            lambda r: r.get("hitId") == control and r["revision"] == state["revision"],
            node=control,
            point=node["clickPoint"],
            after=state["frames"],
            what=f"reachable control {control}",
        )
        return live_action(check, "press", id=control)

    # --- Connect and bound startup ---
    deadline = time.monotonic() + 35
    connected = None
    while time.monotonic() < deadline:
        if editor.poll() is not None:
            raise AssertionError(
                f"voxy_editor exited {editor.returncode} before connecting: {tail(log_path)}"
            )
        status = call("editor_window_status", {"live_dir": str(live_dir)})
        if status.get("liveWindowConnected"):
            connected = status
            break
        time.sleep(0.2)
    assert connected is not None, f"live window did not connect in 35s: {tail(log_path)}"
    assert connected["status"]["playing"] is False, connected["status"]
    assert connected["status"]["projectPath"], connected["status"]

    initial = stable_live(
        lambda r: r["editorMode"] == "transform" and any(n["id"] == "ui.toggle" for n in r["nodes"]),
        what="ready transform-mode panels",
    )
    assert initial["source"] == "editor" and initial["surface"] == "panels", initial
    assert initial["windowPx"][0] > 0 and initial["windowPx"][1] > 0 and initial["scale"] > 0
    assert not initial["playing"] and initial["draft"] is None, initial
    ids = [node["id"] for node in initial["nodes"]]
    assert len(ids) == len(set(ids)), "duplicate panel control IDs"
    for control in ("ui.toggle", "project.play", "project.save", "object.sun"):
        assert control in ids, (control, ids)

    labels = await_live(
        lambda r: r["total"] > 0 and any("Scene" in n.get("text", "") for n in r["nodes"]),
        surface="labels",
        what="panel labels",
    )
    assert all(node["width"] <= node["maxWidth"] + 0.01 for node in labels["nodes"]), labels
    assert all(isinstance(node["ellipsis"], bool) for node in labels["nodes"]), labels
    assert all(isinstance(node["fallbackCharacters"], str) for node in labels["nodes"]), labels
    assert any(node["text"] == "UI" for node in labels["nodes"]), [
        node["text"] for node in labels["nodes"][:20]
    ]

    performance = await_live(lambda r: True, surface="performance", what="performance")
    presentation = performance["profiler"]["presentation"]
    attribution = performance["frameAttribution"]
    assert "displayClock" in presentation and "intervals" in presentation, presentation
    assert "dominantDomain" in attribution and "p99" in attribution, attribution

    game_off = live_inspect("game")
    assert game_off["ready"] is False and game_off["visible"] is False, game_off

    # --- Invalid live queries and UI actions ---
    for arguments, needle in (
        (dict(base, query={"limit": 65}), "Expected limit"),
        (dict(base, query={"node_id": ""}), "Invalid point or node_id"),
        (dict(base, surface="bogus"), "unknown variant"),
        (dict(base, command={"action": "set_play", "playing": True}), "unknown field"),
        ({"live_dir": str(project / "missing-live"), "timeout_ms": 100}, "no live voxy_editor window"),
    ):
        evidence["stale_rejections"] += 1
        reject(call, "editor_ui_inspect", arguments, needle)
    unscripted = next((node["id"] for node in initial["nodes"] if node["id"].startswith("widget.")), None)
    assert unscripted, ids
    reject_action(initial["revision"], "press", "Control not available for automation", id=unscripted)
    reject_action(initial["revision"], "press", "Control not in presented panel", id="absent-control")
    assert live_inspect()["revision"] == initial["revision"], "rejected actions must not bump revision"

    # --- Enter UI editor, select the button, inspect fields/game ---
    toggled = live_press("ui.toggle")
    active = await_live(
        lambda r: r["editorMode"] == "ui",
        after=toggled["frames"],
        what="UI editor panels",
    )
    assert active["playing"] is False, active
    selected_reply = live_command("select", object_ids=[BUTTON])
    assert selected_reply["data"]["selectedObjectIds"] == [BUTTON], selected_reply
    caption = await_live(
        lambda r: r["selectedId"] == BUTTON and r["nodes"] and r["nodes"][0].get("value") == "PODIUM  >",
        node="ui.field.label",
        after=selected_reply["frames"],
        what="selected UI label field",
    )
    label_node = one_node(caption, "ui.field.label")
    assert label_node["caption"] == "PODIUM  >" and label_node["canInvoke"], label_node
    action_node = await_live(lambda r: r["nodes"], node="ui.field.action", what="UI action field")
    assert one_node(action_node, "ui.field.action")["value"] == "voxy.scene.load:victory.scene.json"
    game_design = await_live(
        lambda r: r["ready"] and r["visible"] and not r["playing"]
        and any(n["id"] == BUTTON for n in r["nodes"]),
        surface="game",
        what="designing UI presented game surface",
    )
    assert one_node(game_design, BUTTON)["label"] == "PODIUM  >", game_design
    assert one_node(game_design, BUTTON)["clickPoint"], game_design

    # --- Width draft: invalid commit, draft guards, cancel ---
    width_press = live_press("ui.field.width")
    width_field = await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") not in (None, ""),
        node="ui.field.width",
        after=width_press["frames"],
        what="width field",
    )
    width_value = one_node(width_field, "ui.field.width")["value"]
    draft = await_live(
        lambda r: r["draft"] and r["draft"]["field"] == "width",
        after=width_press["frames"],
        what="width draft",
    )
    assert draft["draft"]["text"] == width_value, draft["draft"]
    assert draft["draft"]["selectionBytes"] == [0, len(width_value)], draft["draft"]
    invalid = live_action(draft, "replace_draft", text="-10")
    bad_draft = await_live(
        lambda r: r["draft"] and r["draft"]["text"] == "-10",
        after=invalid["frames"],
        what="invalid width draft",
    )
    assert bad_draft["draft"]["caretByte"] == 3 and bad_draft["draft"]["selectionBytes"] is None
    reject_action(bad_draft["revision"], "commit_draft", "Value outside the UI field range")
    for verb, needle, params in (
        ("select", "Finish or cancel", {"object_ids": ["reset"]}),
        ("undo", "Finish or cancel", {}),
        ("save_scene", "Value outside the UI field range", {}),
        ("set_play", "Value outside the UI field range", {"playing": True}),
    ):
        reject_command(verb, needle, **params)
    guarded = await_live(
        lambda r: r["draft"] == bad_draft["draft"] and not r["playing"],
        after=bad_draft["frames"],
        what="guarded invalid draft",
    )
    assert one_node(guarded, "ui.field.width")["value"] == width_value
    assert scene_file.read_bytes() == original_bytes
    cancelled = live_action(guarded, "cancel_draft")
    after_cancel = await_live(
        lambda r: r["draft"] is None and r["nodes"]
        and r["nodes"][0].get("value") == width_value,
        node="ui.field.width",
        after=cancelled["frames"],
        what="cancelled width draft",
    )
    assert after_cancel["selectedId"] == BUTTON, after_cancel

    # --- Label draft: replace, newline rejection, commit, presented game label ---
    label_press = live_press("ui.field.label")
    label_draft = await_live(
        lambda r: r["draft"] and r["draft"]["field"] == "label",
        after=label_press["frames"],
        what="label draft",
    )
    assert label_draft["draft"]["text"] == "PODIUM  >", label_draft["draft"]
    assert label_draft["draft"]["selectionBytes"] == [0, len("PODIUM  >")], label_draft["draft"]
    replaced = live_action(label_draft, "replace_draft", text="GO")
    modified = await_live(
        lambda r: r["draft"] and r["draft"]["text"] == "GO",
        after=replaced["frames"],
        what="modified label draft",
    )
    assert modified["draft"]["caretByte"] == 2 and modified["draft"]["selectionBytes"] is None
    reject_action(modified["revision"], "replace_draft", "single-line", text="bad\nline")
    unchanged_draft = live_inspect(node="ui.field.label")
    assert unchanged_draft["draft"] == modified["draft"], unchanged_draft["draft"]
    committed = live_action(modified, "commit_draft")
    committed_ui = await_live(
        lambda r: r["draft"] is None and r["nodes"] and r["nodes"][0].get("value") == "GO",
        node="ui.field.label",
        after=committed["frames"],
        what="committed label",
    )
    assert one_node(committed_ui, "ui.field.label")["caption"] == "GO"
    assert scene_file.read_bytes() == original_bytes, "commit must not write the scene file"
    game_go = await_live(
        lambda r: r["ready"] and any(n["id"] == BUTTON for n in r["nodes"]),
        surface="game",
        after=committed["frames"],
        what="presented GO label",
    )
    assert one_node(game_go, BUTTON)["label"] == "GO", game_go

    # --- Window undo/redo (MCP) ---
    undone = live_command("undo")
    assert undone["data"]["changed"] is True, undone
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "PODIUM  >",
        node="ui.field.label",
        after=undone["frames"],
        what="undo label",
    )
    redone = live_command("redo")
    assert redone["data"]["changed"] is True, redone
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "GO",
        node="ui.field.label",
        after=redone["frames"],
        what="redo label",
    )

    # --- Drag authoring with wrong-node rejection and undo/redo ---
    drag_state = stable_live(
        lambda r: r["canvas"] and r["canvas"]["rect"][2] > 0, what="UI canvas"
    )
    canvas = drag_state["canvas"]
    assert canvas["canMove"] and canvas["canResize"], canvas
    x, y, w, h = canvas["rect"]
    center = [x + w / 2, y + h / 2]
    target_point = [x + w / 2 + 20, y + h / 2 + 10]
    reject_action(
        drag_state["revision"],
        "drag",
        "Drag must start",
        node_id="reset",
        **{"from": center, "to": target_point},
    )
    assert live_inspect()["canvas"] == canvas
    dragged = live_action(
        drag_state, "drag", node_id=BUTTON, **{"from": center, "to": target_point}
    )
    moved = await_live(
        lambda r: r["canvas"] and r["canvas"]["rect"][0] > x + 10,
        after=dragged["frames"],
        what="dragged canvas",
    )
    mx, my, mw, mh = moved["canvas"]["rect"]
    assert math.isclose(mx, x + 20, abs_tol=0.05), (x, mx)
    assert math.isclose(my, y + 10, abs_tol=0.05), (y, my)
    assert math.isclose(mw, w, abs_tol=0.05) and math.isclose(mh, h, abs_tol=0.05), (w, mw, h, mh)
    drag_undo = live_command("undo")
    assert drag_undo["data"]["changed"] is True, drag_undo
    restored = await_live(
        lambda r: r["canvas"] and math.isclose(r["canvas"]["rect"][0], x, abs_tol=0.05),
        after=drag_undo["frames"],
        what="restored canvas",
    )
    assert all(math.isclose(a, b, abs_tol=0.05) for a, b in zip(restored["canvas"]["rect"], canvas["rect"]))
    drag_redo = live_command("redo")
    assert drag_redo["data"]["changed"] is True, drag_redo
    await_live(
        lambda r: r["canvas"] and math.isclose(r["canvas"]["rect"][0], x + 20, abs_tol=0.05),
        after=drag_redo["frames"],
        what="redone canvas",
    )
    drag_undo2 = live_command("undo")
    assert drag_undo2["data"]["changed"] is True, drag_undo2
    await_live(
        lambda r: r["canvas"] and math.isclose(r["canvas"]["rect"][0], x, abs_tol=0.05),
        after=drag_undo2["frames"],
        what="restored canvas after redo",
    )
    assert one_node(live_inspect(node="ui.field.label"), "ui.field.label")["value"] == "GO"

    # --- Save authoring scene ---
    saved = live_command("save_scene")
    assert saved["data"]["saved"] is True, saved
    assert saved["data"]["scenePath"].endswith("main.scene.json"), saved
    on_disk = json.loads(scene_file.read_bytes())
    disk_button = next(obj for obj in on_disk["objects"] if obj["id"] == BUTTON)
    assert disk_button["components"]["game.ui-element.v1"]["text"]["content"] == "GO"
    assert scene_file.read_bytes() != original_bytes

    # --- Play commands rejected before Play starts ---
    saved_state = stable_live(
        lambda r: r["draft"] is None, after=saved["frames"], what="saved panels"
    )
    reject_command("set_play_paused", "Start Play", paused=True)
    reject_command("step_play", "Start Play")
    reject_action(
        saved_state["revision"],
        "game_click",
        "Game UI input requires running Play",
        node_id=BUTTON,
        expected_layout_id="x",
    )

    # --- Start Play (may prepare audio first), pause/step/resume, game_click ---
    play = live_command("set_play", playing=True)
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        if editor.poll() is not None:
            raise AssertionError(
                f"voxy_editor exited {editor.returncode} during Play start: {tail(log_path)}"
            )
        status = window_status()
        if status["playing"]:
            break
        time.sleep(0.05)
    else:
        raise AssertionError(f"Play did not start within 35s: {window_status()}")
    game_running = await_live(
        lambda r: r["ready"] and r["playing"] and not r["paused"]
        and any(n["id"] == BUTTON for n in r["nodes"]),
        surface="game",
        after=play["frames"],
        timeout=35,
        what="Play game surface",
    )
    game_running = stable_live(
        lambda r: r["ready"] and r["playing"] and not r["paused"],
        surface="game",
        node=BUTTON,
        after=game_running["frames"],
        what="stable Play game surface",
    )
    play_button = one_node(game_running, BUTTON)
    assert play_button["label"] == "GO" and play_button["acceptsPress"], play_button
    assert play_button["clickPoint"] and game_running["activeScenePath"] == "main.scene.json", game_running
    assert game_running["hudPx"][2] > 0 and game_running["hudPx"][3] > 0, game_running

    reject_command("step_play", "Pause Play before stepping.")
    paused = live_command("set_play_paused", paused=True)
    assert paused["data"]["playPaused"] is True and paused["data"]["playing"] is True, paused
    tick = paused["data"]["simulationTicks"]
    assert tick > 0, paused
    paused_game = await_live(
        lambda r: r["ready"] and r["paused"] and r["playing"] and r["simulationTicks"] == tick,
        surface="game",
        node=BUTTON,
        after=paused["frames"],
        what="paused game",
    )
    paused_game = stable_live(
        lambda r: r["ready"] and r["paused"] and r["playing"] and r["simulationTicks"] == tick,
        surface="game",
        node=BUTTON,
        after=paused_game["frames"],
        what="stable paused game",
    )
    assert paused_game["simulationTicks"] == tick, paused_game
    reject_action(
        paused_game["revision"],
        "game_click",
        "Game UI input requires running Play",
        node_id=BUTTON,
        expected_layout_id=paused_game["layoutId"],
    )
    for verb, needle in (
        ("save_scene", "stop Play before saving"),
        ("undo", "cannot undo authoring while Play is active"),
        ("redo", "cannot redo authoring while Play is active"),
        ("reload_scene", "stop Play before reloading"),
    ):
        reject_command(verb, needle)

    stepped_play = live_command("step_play", expected_tick=tick)
    assert stepped_play["data"]["playPaused"] is True, stepped_play
    assert stepped_play["data"]["simulationTicks"] == tick + 1, stepped_play
    stepped_game = await_live(
        lambda r: r["ready"] and r["paused"] and r["simulationTicks"] == tick + 1,
        surface="game",
        node=BUTTON,
        after=stepped_play["frames"],
        what="stepped game",
    )
    reject_command("step_play", "Play tick changed", expected_tick=tick)
    await_live(
        lambda r: r["simulationTicks"] == tick + 1,
        surface="game",
        after=stepped_game["frames"],
        what="unchanged tick after stale step",
    )
    resumed = live_command("set_play_paused", paused=False)
    assert resumed["data"]["playPaused"] is False and resumed["data"]["playing"] is True, resumed
    running = await_live(
        lambda r: r["ready"] and r["playing"] and not r["paused"]
        and r["simulationTicks"] >= tick + 1,
        surface="game",
        node=BUTTON,
        after=resumed["frames"],
        what="resumed game",
    )
    running = stable_live(
        lambda r: r["ready"] and r["playing"] and not r["paused"],
        surface="game",
        node=BUTTON,
        after=running["frames"],
        what="stable resumed game",
    )
    click_node = one_node(running, BUTTON)
    assert click_node["label"] == "GO" and click_node["clickPoint"], click_node
    reject_action(
        running["revision"],
        "game_click",
        "Stale UI layout",
        node_id=BUTTON,
        expected_layout_id="stale-layout",
    )
    reject_action(
        "stale-editor-revision",
        "game_click",
        "Stale editor revision",
        node_id=BUTTON,
        expected_layout_id=running["layoutId"],
    )
    unchanged = stable_live(
        lambda r: r["ready"] and r["playing"],
        surface="game",
        node=BUTTON,
        after=running["frames"],
        what="unchanged state after rejected game clicks",
    )
    assert unchanged["revision"] == running["revision"], unchanged
    assert unchanged["activeScenePath"] == "main.scene.json", unchanged
    clicked = live_action(
        running, "game_click", node_id=BUTTON, expected_layout_id=running["layoutId"]
    )
    assert clicked["data"]["applied"] is True and clicked["playing"] is True, clicked
    victory = await_live(
        lambda r: r["ready"] and r["playing"]
        and r["activeScenePath"] == "victory.scene.json" and r["nodes"],
        surface="game",
        after=clicked["frames"],
        timeout=35,
        what="victory scene after live game click",
    )
    assert any(node["id"] == "play-again" for node in victory["nodes"]), [
        node["id"] for node in victory["nodes"]
    ]
    assert victory["frames"] > clicked["frames"], (victory["frames"], clicked["frames"])

    stopped = live_command("set_play", playing=False)
    assert stopped["data"]["playing"] is False, stopped
    restored_ui = await_live(
        lambda r: r["editorMode"] == "ui" and not r["playing"] and r["selectedId"] == BUTTON
        and r["draft"] is None and r["nodes"] and r["nodes"][0].get("value") == "GO",
        node="ui.field.label",
        after=stopped["frames"],
        timeout=35,
        what="restored authoring UI after Play",
    )
    assert restored_ui["playing"] is False and restored_ui["draft"] is None
    game_restored = await_live(
        lambda r: r["ready"] and r["visible"] and not r["playing"]
        and any(n["id"] == BUTTON for n in r["nodes"]),
        surface="game",
        after=stopped["frames"],
        what="designing UI after Play stop",
    )
    assert one_node(game_restored, BUTTON)["label"] == "GO", game_restored
    reject_command("set_play_paused", "Start Play", paused=True)

    # --- Post-Play undo/redo/save/select through MCP ---
    post_undo = live_command("undo")
    assert post_undo["data"]["changed"] is True, post_undo
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "PODIUM  >",
        node="ui.field.label",
        after=post_undo["frames"],
        what="post-Play undo",
    )
    disk_after_undo = json.loads(scene_file.read_bytes())
    assert next(
        obj for obj in disk_after_undo["objects"] if obj["id"] == BUTTON
    )["components"]["game.ui-element.v1"]["text"]["content"] == "GO", "unsaved undo wrote disk"
    post_redo = live_command("redo")
    assert post_redo["data"]["changed"] is True, post_redo
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "GO",
        node="ui.field.label",
        after=post_redo["frames"],
        what="post-Play redo",
    )
    resaved = live_command("save_scene")
    assert resaved["data"]["saved"] is True, resaved
    disk_resaved = json.loads(scene_file.read_bytes())
    assert next(
        obj for obj in disk_resaved["objects"] if obj["id"] == BUTTON
    )["components"]["game.ui-element.v1"]["text"]["content"] == "GO"
    selected_reset = live_command("select", object_ids=["reset"])
    assert selected_reset["data"]["selectedObjectIds"] == ["reset"], selected_reset
    await_live(
        lambda r: r["selectedId"] == "reset",
        after=selected_reset["frames"],
        what="selected reset object",
    )
    selected_button = live_command("select", object_ids=[BUTTON])
    assert selected_button["data"]["selectedObjectIds"] == [BUTTON], selected_button
    await_live(
        lambda r: r["selectedId"] == BUTTON,
        after=selected_button["frames"],
        what="selected button object",
    )

    # --- OpenCLI `voxy editor` route against the same live window ---
    cli_live = ["--live-dir", str(live_dir), "--compact"]

    def cli(args, expect_ok=True):
        return run_cli(voxy_binary, ["editor", *args, *cli_live], expect_ok=expect_ok)

    cli_status = cli(["status"])
    cli_inner = cli_status["data"]["status"]
    assert cli_status["data"]["liveWindowConnected"] is True, cli_status
    assert cli_inner["playing"] is False and cli_inner["scenePath"].endswith("main.scene.json"), cli_inner
    cli_undo = cli(["undo"])
    assert cli_undo["data"]["data"]["changed"] is True, cli_undo
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "PODIUM  >",
        node="ui.field.label",
        after=cli_undo["data"]["frames"],
        what="CLI undo label",
    )
    cli_redo = cli(["redo"])
    assert cli_redo["data"]["data"]["changed"] is True, cli_redo
    await_live(
        lambda r: r["nodes"] and r["nodes"][0].get("value") == "GO",
        node="ui.field.label",
        after=cli_redo["data"]["frames"],
        what="CLI redo label",
    )
    cli_select = cli(["select", "reset"])
    assert cli_select["data"]["data"]["selectedObjectIds"] == ["reset"], cli_select
    await_live(
        lambda r: r["selectedId"] == "reset",
        after=cli_select["data"]["frames"],
        what="CLI selected reset",
    )
    cli(["select", BUTTON])
    await_live(lambda r: r["selectedId"] == BUTTON, what="CLI selected button")

    cli(["play", "on"])
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        if editor.poll() is not None:
            raise AssertionError(
                f"voxy_editor exited {editor.returncode} during CLI Play start: {tail(log_path)}"
            )
        inner = cli(["status"])["data"]["status"]
        if inner["playing"]:
            break
        time.sleep(0.1)
    else:
        raise AssertionError("CLI Play did not start within 35s")
    cli_pause = cli(
        ["command", "--json", json.dumps({"action": "set_play_paused", "paused": True})]
    )
    pause_data = cli_pause["data"]["data"]
    assert pause_data["playPaused"] is True and pause_data["playing"] is True, pause_data
    cli_tick = pause_data["simulationTicks"]
    cli_step = cli(
        ["command", "--json", json.dumps({"action": "step_play", "expected_tick": cli_tick})]
    )
    assert cli_step["data"]["data"]["simulationTicks"] == cli_tick + 1, cli_step
    cli_stale = cli(
        ["command", "--json", json.dumps({"action": "step_play", "expected_tick": cli_tick})],
        expect_ok=False,
    )
    assert "Play tick changed" in cli_stale["error"]["message"], cli_stale
    cli(
        ["command", "--json", json.dumps({"action": "set_play_paused", "paused": False})]
    )
    cli(["play", "off"])
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline:
        inner = cli(["status"])["data"]["status"]
        if not inner["playing"]:
            break
        time.sleep(0.1)
    else:
        raise AssertionError("CLI Play did not stop within 35s")
    cli_reload = cli(["reload", "--scene", "victory.scene.json"])
    assert cli_reload["data"]["data"]["objectCount"] == victory_count, cli_reload
    cli_reload = cli(["reload", "--scene", "main.scene.json"])
    assert cli_reload["data"]["data"]["objectCount"] == main_count, cli_reload
    shot = root / "live/cli-live.png"
    captured = cli(["capture", "-o", str(shot)])
    assert shot.is_file() and shot.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n", captured
    assert captured["data"]["capture"] == "live_window", captured["data"]

    # --- MCP reload scene/error checks ---
    reloaded = live_command("reload_scene", scene_path="victory.scene.json")
    assert reloaded["data"]["reloaded"] is True, reloaded
    assert reloaded["data"]["objectCount"] == victory_count, (reloaded["data"], victory_count)
    assert reloaded["data"]["scenePath"].endswith("victory.scene.json"), reloaded
    await_live(
        lambda r: (r.get("scenePath") or "").endswith("victory.scene.json"),
        after=reloaded["frames"],
        what="reloaded victory scene",
    )
    status = window_status()
    assert status["scenePath"].endswith("victory.scene.json"), status
    assert status["objectCount"] == victory_count, status
    reloaded_main = live_command("reload_scene", scene_path="main.scene.json")
    assert reloaded_main["data"]["reloaded"] is True, reloaded_main
    assert reloaded_main["data"]["objectCount"] == main_count, (reloaded_main["data"], main_count)
    await_live(
        lambda r: (r.get("scenePath") or "").endswith("main.scene.json"),
        after=reloaded_main["frames"],
        what="reloaded main scene",
    )
    reject_command("reload_scene", "missing.scene.json", scene_path="missing.scene.json")
    assert window_status()["scenePath"].endswith("main.scene.json")

    # --- Inspector mode cycle and live audio component toggles ---
    selected_audio = live_command("select", object_ids=[BUTTON])
    assert selected_audio["data"]["selectedObjectIds"] == [BUTTON], selected_audio
    await_live(
        lambda r: r["selectedId"] == BUTTON,
        after=selected_audio["frames"],
        what="selected object for audio controls",
    )

    def audio_press(control):
        # Live inspection and action are separate round-trips; a frame can slip
        # between them under load, so retry only transient revision errors.
        for attempt in range(4):
            try:
                return live_press(control)
            except AssertionError as error:
                message = str(error)
                transient = (
                    "Stale editor revision" in message
                    or "Control not available for automation" in message
                )
                if attempt == 3 or not transient:
                    raise
                time.sleep(0.05)
        raise AssertionError("unreachable")

    audio_navigation = []

    def reach_audio_mode():
        state = stable_live(lambda r: bool(r["editorMode"]), what="inspector mode state")
        visited = [state["editorMode"]]
        for _ in range(12):
            if state["editorMode"] == "audio":
                return state
            previous = state["editorMode"]
            if any(node["id"] == "inspect.mode" for node in state["nodes"]):
                control = "inspect.mode"
            elif any(node["id"] == "inspect.behavior_shortcut" for node in state["nodes"]):
                control = "inspect.behavior_shortcut"
            elif any(node["id"] == "ui.toggle" for node in state["nodes"]):
                control = "ui.toggle"
            else:
                raise AssertionError(f"no mode control in {previous}: {state['nodes']}")
            pressed = audio_press(control)
            audio_navigation.append(control)
            state = stable_live(
                lambda r: r["editorMode"] != previous,
                after=pressed["frames"],
                what=f"mode cycle after {previous}",
            )
            visited.append(state["editorMode"])
        raise AssertionError(f"could not reach audio mode from {state['editorMode']}: {visited}")

    audio_state = reach_audio_mode()
    assert audio_state["editorMode"] == "audio", audio_state
    assert "inspect.mode" in audio_navigation, (
        f"audio route must exercise the inspector mode cycle: {audio_navigation}"
    )
    audio_state = stable_live(
        lambda r: any(node["id"] == "audio_reverb" for node in r["nodes"])
        and any(node["id"] == "audio_cone" for node in r["nodes"]),
        what="audio inspector controls",
    )

    def await_audio_labels(expected_any, after=None, what="audio footer label"):
        deadline = time.monotonic() + 30.0
        started = time.monotonic()
        activated = False
        last = None
        while time.monotonic() < deadline:
            if editor.poll() is not None:
                raise AssertionError(
                    f"voxy_editor exited {editor.returncode} while waiting for {what}: {tail(log_path)}"
                )
            first = call(
                "editor_ui_inspect",
                dict(base, surface="labels", query={"limit": 64}),
            )
            last = first
            nodes = first.get("nodes", [])
            total = first.get("total", 0)
            if first.get("ready") and total > len(nodes):
                # Footer labels sit at the tail of the label projection (>64).
                tail = call(
                    "editor_ui_inspect",
                    dict(
                        base,
                        surface="labels",
                        query={"limit": 64, "offset": max(0, total - 64)},
                    ),
                )
                if tail.get("ready"):
                    last = tail
                    nodes = tail.get("nodes", [])
            if (
                last.get("ready")
                and (after is None or last["frames"] > after)
                and any(node.get("text") in expected_any for node in nodes)
            ):
                return last
            if not activated and time.monotonic() - started >= 2.0:
                activated = True
                activate_editor()
            time.sleep(0.02)
        frames = last.get("frames", 0) if isinstance(last, dict) else 0
        stalled = (
            not isinstance(last, dict)
            or not last.get("ready")
            or (after is not None and frames <= after)
        )
        diagnostic = (
            f"timed out waiting for {what}: "
            f"{[node.get('text') for node in (last or {}).get('nodes', [])]}"
        )
        if stalled:
            raise LivePresentationStall(
                f"{diagnostic}; live editor presentation stalled; "
                f"foreground activations={foreground_activations}"
            )
        raise AssertionError(diagnostic)

    for control, add_caption, remove_caption in (
        ("audio_reverb", "Add audio reverb", "Remove audio reverb"),
        ("audio_cone", "Add audio cone", "Remove audio cone"),
    ):
        node = one_node(audio_state, control)
        assert node["canInvoke"] and node["enabled"] and node["clickPoint"], node
        labels_state = await_audio_labels(
            (add_caption, remove_caption), what=f"{control} footer label"
        )
        initial_caption = next(
            item["text"]
            for item in labels_state["nodes"]
            if item.get("text") in (add_caption, remove_caption)
        )
        toggled_caption = remove_caption if initial_caption == add_caption else add_caption
        pressed = audio_press(control)
        await_audio_labels(
            (toggled_caption,),
            after=pressed["frames"],
            what=f"{control} toggled",
        )
        restored = audio_press(control)
        await_audio_labels(
            (initial_caption,),
            after=restored["frames"],
            what=f"{control} restored",
        )
        audio_state = stable_live(
            lambda r: any(node["id"] == "audio_reverb" for node in r["nodes"])
            and any(node["id"] == "audio_cone" for node in r["nodes"]),
            what="audio inspector controls after toggle",
        )
    restore_ui = audio_press("ui.toggle")
    await_live(
        lambda r: r["editorMode"] == "ui",
        after=restore_ui["frames"],
        what="restored UI editor mode after audio checks",
    )

    evidence.update(
        stale_rejections=evidence["stale_rejections"],
        labels=labels["total"],
        controls=len(ids),
        tick_after_step=cli_tick + 1,
        actions=[
            "inspect:panels/labels/game/performance",
            "press",
            "replace_draft",
            "commit_draft",
            "cancel_draft",
            "drag",
            "game_click",
            "play",
            "pause",
            "step",
            "save",
            "undo",
            "redo",
            "select",
            "reload",
            "capture",
            "inspect.mode",
            "inspect.behavior_shortcut",
            "audio_reverb",
            "audio_cone",
        ],
        victory_objects=victory_count,
        main_objects=main_count,
        audio_controls=["audio_reverb", "audio_cone"],
        audio_navigation=audio_navigation,
        audio_toggles=["audio_reverb", "audio_cone"],
        live_editor_presentation="unattended-keep-visible",
        foreground_activations=foreground_activations,
    )
    return evidence


# ---------------------------------------------------------------------------
# Runner
# ---------------------------------------------------------------------------


def resolve_binary(explicit, profile, name, suffix):
    path = Path(explicit) if explicit else ROOT / "target" / profile / f"{name}{suffix}"
    assert path.is_file(), f"missing binary {path}; build with `cargo build --profile {profile}`"
    return path.resolve(strict=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--profile", default="debug", help="Build profile under target/ (default: debug)")
    parser.add_argument("--binary", type=Path, default=None, help="Explicit voxy_mcp binary path")
    parser.add_argument("--editor", type=Path, default=None, help="Explicit voxy_editor binary path")
    parser.add_argument("--voxy", type=Path, default=None, help="Explicit voxy CLI binary path")
    parser.add_argument(
        "--headless",
        action="store_true",
        help="Run only the six headless routes; live_editor is reported as NOT RUN and never counted as passed",
    )
    args = parser.parse_args()
    suffix = ".exe" if sys.platform == "win32" else ""
    mcp_binary = resolve_binary(args.binary, args.profile, "voxy_mcp", suffix)
    voxy_binary = resolve_binary(args.voxy, args.profile, "voxy", suffix)
    editor_binary = None
    if not args.headless:
        editor_binary = resolve_binary(args.editor, args.profile, "voxy_editor", suffix)

    scratch = Path(tempfile.mkdtemp(prefix="voxy-author-routes-"))
    results = {}
    failures = []
    routes = [
        ("headless_manual", lambda: route_headless_manual(mcp_binary, scratch)),
        ("component_authoring", lambda: route_component_authoring(mcp_binary, scratch)),
        ("prefab_roundtrip", lambda: route_prefab_roundtrip(mcp_binary, scratch)),
        ("asset_import_settings", lambda: route_asset_import_settings(mcp_binary, scratch)),
        ("package_play", lambda: route_package_play(mcp_binary, scratch)),
        ("opencli_headless", lambda: route_opencli_headless(voxy_binary, scratch)),
    ]
    not_run = []
    if args.headless:
        not_run.append("live_editor")
    else:
        routes.append(
            (
                "live_editor",
                lambda: route_live_editor(mcp_binary, editor_binary, voxy_binary, scratch),
            )
        )
    for name in not_run:
        print(f"NOT RUN {name} (--headless: live-editor requires separate desktop/Xvfb run)", flush=True)
    try:
        for name, run in routes:
            print(f"RUN  {name}", flush=True)
            started = time.monotonic()
            try:
                evidence = run()
            except Exception as exc:  # noqa: BLE001 - report every route before exit
                traceback.print_exc()
                failures.append(name)
                print(f"FAIL {name}: {type(exc).__name__}: {exc}", flush=True)
            else:
                results[name] = evidence
                elapsed = time.monotonic() - started
                print(
                    f"PASS {name} ({elapsed:.1f}s) {json.dumps(evidence, ensure_ascii=False)}",
                    flush=True,
                )
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
    print(f"SUMMARY: {len(results)} passed, {len(failures)} failed, {len(not_run)} not run", flush=True)
    if failures:
        print("FAILED: " + ", ".join(failures), flush=True)
        return 1
    print("ALL AUTHOR ROUTES PASS", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
