#!/usr/bin/env python3
"""Exercise the real desktop chooser, Play, Stop, close, recovery and save on a private Xvfb."""
import argparse
import contextlib
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import time

from Xlib import X, XK, Xatom, display, protocol
from Xlib.ext import xtest

if __package__:
    from .qualify_desktop import GAMES, read_tape, segment, write_json
else:
    from qualify_desktop import GAMES, read_tape, segment, write_json


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def window_name(win):
    # Xlib's get_wm_name reads the first 40 bytes, then requests the rest.
    # A title shortening between those requests (resume or notice expiry)
    # can invalidate the second offset. Read the bounded title in one request.
    prop = win.get_property(Xatom.WM_NAME, Xatom.STRING, 0, 16384)
    if prop is None or prop.format != 8:
        return ""
    require(not prop.bytes_after, "unexpectedly long window title")
    return prop.value.decode("latin-1")


class Session:
    def __init__(self, x11, proc, live, output):
        self.x11, self.proc, self.live, self.output = x11, proc, live, output
        self.root = x11.screen().root

    def wait(self, check, description, *, timeout=90):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            require(self.proc.poll() is None, f"editor exited while waiting for {description}")
            result = check()
            if result:
                return result
            time.sleep(0.06)
        title = window_name(self.win) if hasattr(self, "win") else None
        raise RuntimeError(f"timeout waiting for {description}, window {title!r}")

    def window(self, prefix, child=False, *, timeout=90):
        def find():
            for win in self.root.query_tree().children:
                prop = win.get_full_property(self.x11.intern_atom("_NET_WM_PID"), X.AnyPropertyType)
                if not prop or (int(prop.value[0]) == self.proc.pid) == child:
                    continue
                if win.get_attributes().map_state != X.IsViewable:
                    continue
                if window_name(win).startswith(prefix):
                    return win
            return None
        self.win = self.wait(find, prefix, timeout=timeout)
        self.win.set_input_focus(X.RevertToParent, X.CurrentTime)
        self.x11.sync()

    def click(self, x, y):
        require(self.x11.get_input_focus().focus == self.win, "lost editor focus")
        xtest.fake_input(self.x11, X.MotionNotify, x=x, y=y)
        xtest.fake_input(self.x11, X.ButtonPress, 1)
        self.x11.sync()
        time.sleep(0.12)
        xtest.fake_input(self.x11, X.ButtonRelease, 1)
        self.x11.sync()

    def drop(self, path):
        """Offer a URI via Xdnd v5 and serve the X11 selection to the real editor."""
        source = self.root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        atom = self.x11.intern_atom
        selection, kind = atom("XdndSelection"), atom("text/uri-list")
        source.set_selection_owner(selection, X.CurrentTime)
        self.x11.sync()
        require(self.x11.get_selection_owner(selection) == source, "cannot own drop selection")

        def send(name, values):
            self.win.send_event(protocol.event.ClientMessage(
                window=self.win, client_type=atom(name), data=(32, [source.id, *values])))
            self.x11.flush()

        def requested():
            while self.x11.pending_events():
                event = self.x11.next_event()
                if event.type == X.SelectionRequest and event.selection == selection:
                    require(event.target == kind and event.requestor == self.win, "unexpected receiver")
                    data = (path.as_uri() + "\r\n").encode("ascii")
                    event.requestor.change_property(event.property, kind, 8, data)
                    event.requestor.send_event(protocol.event.SelectionNotify(
                        time=event.time, requestor=event.requestor, selection=selection,
                        target=kind, property=event.property))
                    self.x11.sync()
                    return True
            return False

        def finished():
            while self.x11.pending_events():
                event = self.x11.next_event()
                if event.type == X.ClientMessage and event.client_type == atom("XdndFinished"):
                    require(event.data[1][1] & 1, "drop rejected")
                    return True
            return False

        try:
            send("XdndEnter", [5 << 24, kind, 0, 0])
            send("XdndPosition", [0, (500 << 16) | 350, X.CurrentTime, atom("XdndActionCopy")])
            self.wait(requested, "file selection")
            send("XdndDrop", [0, X.CurrentTime, 0, 0])
            self.wait(finished, "drop confirmation")
        finally:
            source.destroy()
            self.x11.sync()

    def key(self, name, modifiers=()):
        require(self.x11.get_input_focus().focus == self.win, "lost editor focus")
        code = self.x11.keysym_to_keycode(XK.string_to_keysym(name))
        require(code != 0, "unknown key " + name)
        held = [self.x11.keysym_to_keycode(XK.string_to_keysym(key)) for key in modifiers]
        require(all(held), "unknown keyboard modifier")
        for key in held:
            xtest.fake_input(self.x11, X.KeyPress, key)
        xtest.fake_input(self.x11, X.KeyPress, code)
        xtest.fake_input(self.x11, X.KeyRelease, code)
        for key in reversed(held):
            xtest.fake_input(self.x11, X.KeyRelease, key)
        self.x11.sync()

    def notice(self, text, failed=False):
        # Read the actual 24-bit Xvfb drawable. The title alone could pass
        # with a missing overlay, an empty glyph run or stale HUD colors.
        def rendered():
            if not window_name(self.win).endswith(" - " + text):
                return None
            size = self.win.get_geometry()
            image = self.win.get_image((size.width - 256) // 2, size.height - 58,
                                      256, 40, X.ZPixmap, 0xFFFFFFFF)
            if not image or len(image.data) != 256 * 40 * 4:
                return None
            rgb = bytearray()
            background = letters = 0
            for b, g, r, _ in struct.iter_unpack("BBBB", image.data):
                rgb.extend((r, g, b))
                background += (r - max(g, b) if failed else min(g, b) - r) > 15
                letters += min(r, g, b) > 190
            if background >= 7000 and letters >= 45:
                return rgb
            return None

        rgb = self.wait(rendered, text)
        (self.output / (text.replace(" ", "-") + ".ppm")).write_bytes(b"P6\n256 40\n255\n" + rgb)

    def status(self, predicate, description):
        path = self.live / "status.json"

        def ready():
            try:
                value = json.loads(path.read_bytes())
            except FileNotFoundError:
                return None
            if value["pid"] == self.proc.pid and value["frames"] >= 2 and predicate(value):
                return value
            return None

        state = self.wait(ready, description)
        (self.output / (description + ".json")).write_text(json.dumps(state, indent=2))
        print(description, state["frames"], state["objectCount"], state["playing"], flush=True)
        return state

    def pixels(self, name, x, y, width, height):
        image = self.win.get_image(x, y, width, height, X.ZPixmap, 0xFFFFFFFF)
        require(image and len(image.data) == width * height * 4, "unexpected X11 pixel format")
        rgb = bytearray(width * height * 3)
        for i in range(3):
            rgb[i::3] = image.data[2-i::4]
        (self.output / (name + ".ppm")).write_bytes(f"P6\n{width} {height}\n255\n".encode() + rgb)
        return rgb

    def request_capture(self, name):
        requests = self.live / "requests"
        requests.mkdir(exist_ok=True)
        path = requests / (name + ".json")
        temporary = path.with_suffix(".tmp")
        temporary.write_text(json.dumps(dict(requestId=name)))
        temporary.rename(path)
        folder = self.live / "captures"
        receipt = folder / (name + ".meta.json")
        self.wait(receipt.is_file, name)
        meta = json.loads(receipt.read_bytes())
        require(meta["requestId"] == name, "incorrect capture receipt")
        return meta, folder / (name + ".png")

    def command(self, name, action, **params):
        requests = self.live / "commands"
        requests.mkdir(exist_ok=True)
        path = requests / (name + ".json")
        temporary = path.with_suffix(".tmp")
        temporary.write_text(json.dumps(dict(requestId=name, command=dict(action=action, **params))))
        temporary.rename(path)
        reply = self.live / "replies" / (name + ".reply.json")
        self.wait(reply.is_file, name)
        value = json.loads(reply.read_bytes())
        require(value["requestId"] == name, "wrong command response")
        return value

    def capture(self, name):
        meta, png = self.request_capture(name)
        require("error" not in meta and png.is_file(), f"{name} capture failed {meta}")
        return png.read_bytes()

    def request_close(self):
        message = protocol.event.ClientMessage(
            window=self.win, client_type=self.x11.intern_atom("WM_PROTOCOLS"),
            data=(32, [self.x11.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0]))
        self.win.send_event(message, event_mask=0)
        self.x11.sync()

    def close(self):
        self.request_close()
        require(self.proc.wait(timeout=90) == 0, "editor shutdown failed")


@contextlib.contextmanager
def launch(x11, binary, root, name, *args, extra_env=None):
    live = root / ("live-" + name)
    env = dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root / "data"),
               VOXY_EDITOR_LIVE_DIR=str(live),
               VOXY_AUTOSAVE_INTERVAL_MS="3600000", WINIT_UNIX_BACKEND="x11",
               WINIT_X11_SCALE_FACTOR="1", WGPU_BACKEND="vulkan")
    env.pop("WAYLAND_DISPLAY", None)
    # XTEST owns the virtual window. Never inherit passive host capture settings.
    env.pop("VOXY_UNATTENDED_WINDOW", None)
    env.pop("VOXY_TEST_DISPLAY", None)
    env.update(extra_env or {})
    with (root / (name + ".log")).open("xb") as log:
        proc = subprocess.Popen([binary, *args], cwd=root, env=env, stdout=log, stderr=log)
        try:
            yield Session(x11, proc, live, root)
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=15)


def profiler_hud(x11, binary, root, scale):
    """F3 must leave buttons at both edges visible and operable through scene changes."""
    name = "hud-" + str(scale).replace(".", "-")
    project = root / (name + "-project")
    subprocess.run([binary, "--create-project", project, "Game HUD", "--template", "sky-relay"],
                   cwd=root, check=True, timeout=90)
    path = project / "main.scene.json"
    doc = json.loads(path.read_bytes())
    button = next(o["components"] for o in doc["objects"] if o["id"] == "hud-advance-btn")
    # Use an independent source and logical id. The exporter must retain this
    # font even though the regular HUD has no labels referencing it.
    manifest = project / "assets.json"
    assets = json.loads(manifest.read_bytes())
    tip_font = project / "fonts/tips.ttf"
    shutil.copyfile(project / "fonts/axis.ttf", tip_font)
    assets["assets"].append(dict(asset="tooltip-font", source="fonts/tips.ttf"))
    write_json(manifest, assets)
    button["game.ui-tooltip.v1"] = dict(text="Race results", font="tooltip-font", delay=0.1)
    write_json(path, doc)
    original = path.read_bytes()
    with launch(x11, binary, root, name, "--project", project,
                extra_env=dict(WINIT_X11_SCALE_FACTOR=str(scale))) as app:
        state = app.status(lambda s: s["panelsReady"] and s["objectCount"] == 34 and
                           s["profiler"]["gpuResidentModels"] == 10, name + "-ready")
        app.window("Voxy")
        geo = app.win.get_geometry()
        width, height = state["viewportSize"]
        require([width, height] == [geo.width, geo.height], "wrong client area")
        require(width == round(1280 * scale), "unhandled test scale")
        left = round(222 * scale)
        right = round(272 * scale)
        middle = width - left - right

        def click(x, y):
            app.click(geo.x + round(x), geo.y + round(y))

        def tick(label, predicate=lambda _: True):
            first = json.loads((app.live / "status.json").read_bytes())["frames"]
            return app.status(lambda s: s["frames"] >= first + 4 and predicate(s), name + "-" + label)

        def active(s):
            return s["playing"] and s["panelsVisible"] and s["panelsReady"] and s["gameUiReady"]

        app.key("F6")
        tick("clean", lambda s: s["playing"] and not s["panelsVisible"] and s["gameUiReady"])
        app.key("F3")
        tick("rails", active)
        app.capture("rails")
        click(95 * scale, 73 * scale)
        selected = tick("inspect", lambda s: active(s) and s["inspectedObjectId"] != state["selectedObjectId"])
        require(selected["selectedObjectId"] == state["selectedObjectId"], "inspection edited the selection")
        require(selected["objectCount"] == 34, "click reached a covered game control")
        # This used to need a mouse press or release to publish the cursor.
        x, y = round(left + middle * 0.09), round(height / 15)
        xtest.fake_input(x11, X.MotionNotify, x=geo.x + x, y=geo.y + y)
        x11.sync()
        tick("hover", lambda s: active(s) and s["gameTooltipVisible"])
        app.capture("tip")
        # The tooltip is below the top button. Sample the actual X framebuffer
        # so a valid hover state with missing glyphs or no plate cannot pass.
        plate = app.pixels(name + "-tooltip", left + round(middle / 48 + 4 * scale),
                           round(height * .1 + 9 * scale), round(96 * scale), round(19 * scale))
        channels = list(zip(plate[::3], plate[1::3], plate[2::3]))
        require(sum(min(rgb) > 181 for rgb in channels) >= len(channels) * .047,
                "missing tooltip text")
        require(sum(max(rgb) < 87 for rgb in channels) >= len(channels) * .43,
                "missing high-contrast tooltip background")
        # Check the actual native pixels, independent of access to the live bridge.
        def glyph_pixels(column, size, mint):
            rgb = app.pixels(name + "-button-" + str(column), column, round(.034 * height),
                             size, round(.064 * height))
            return sum((70 < r < 160 and g > 195 and b > 180) if mint else min(r, g, b) > 175
                       for r, g, b in zip(rgb[::3], rgb[1::3], rgb[2::3]))

        require(glyph_pixels(left + round(.022 * middle), round(.135 * middle), True) >= 12,
                "Podium label is missing")
        require(glyph_pixels(left + round(.873 * middle), round(.105 * middle), False) >= 12,
                "Reset label is missing")
        click(x, y)
        tick("podium", lambda s: active(s) and s["objectCount"] == 7)
        app.capture("podium")
        click(x, y)
        tick("again", lambda s: active(s) and s["objectCount"] == 34)
        click(width - 52 * scale, 18 * scale)
        tick("hidden", lambda s: s["playing"] and not s["panelsVisible"] and s["gameUiReady"])
        click(width * .09, y)
        tick("podium-full", lambda s: s["playing"] and s["objectCount"] == 7)
        app.key("F6")
        tick("stopped", lambda s: not s["playing"] and s["panelsReady"] and s["objectCount"] == 34)
        require(path.read_bytes() == original, "profiling modified the authored scene")
        app.close()
    if scale == 1:
        package = root / "tooltips.vpak"
        subprocess.run([binary, "--build-project", project / "project.voxy", package],
                       cwd=root, check=True, timeout=90)
        project.rename(root / "Moved project with tooltip font")
        subprocess.run([binary.with_name("voxy_player"), package, "--headless", "--ticks", "1"],
                       cwd=root, check=True, timeout=90)
    print("HUD, hover, inspection and transitions passed", scale, flush=True)


def ui_layout(x11, binary, root, scale=1):
    """Use presentation, actual clicks and saved files to test the inspector."""
    name = "ui-layout-" + str(scale).replace(".", "-")
    project = root / name
    subprocess.run([binary, "--create-project", project, name, "--template", "sky-relay"],
                   cwd=root, check=True, timeout=90)
    scene = project / "main.scene.json"
    original = scene.read_bytes()
    button = "hud-advance-btn"

    def element():
        objects = json.loads(scene.read_bytes())["objects"]
        return next(o["components"]["game.ui-element.v1"] for o in objects if o["id"] == button)

    def bounds(ui):
        return [222 + ui["origin"][0] * 786, 52 + ui["origin"][1] * 748,
                ui["size"][0] * 786, ui["size"][1] * 748]

    def close_to(a, b):
        return a and len(a) == len(b) and all(abs(x - y) < 1.4 for x, y in zip(a, b))

    extra = dict(WINIT_X11_SCALE_FACTOR=str(scale))
    with launch(x11, binary, root, name + "-main", "--project", project, extra_env=extra) as app:
        app.status(lambda s: s["panelsReady"] and s["profiler"]["gpuResidentModels"] == 10,
                   name + "-open")
        app.window("Voxy")
        geo = app.win.get_geometry()
        require([geo.width, geo.height] == [round(1280 * scale), round(800 * scale)],
                "unexpected canvas dimensions")

        def point(x, y):
            return (geo.x + round(x * scale), geo.y + round(y * scale))

        def drag(start, end):
            x, y = point(*start)
            xtest.fake_input(x11, X.MotionNotify, x=x, y=y)
            xtest.fake_input(x11, X.ButtonPress, 1)
            x11.sync()
            time.sleep(.24)
            x, y = point(*end)
            xtest.fake_input(x11, X.MotionNotify, x=x, y=y)
            x11.sync()
            time.sleep(.24)
            xtest.fake_input(x11, X.ButtonRelease, 1)
            x11.sync()

        def editing(s):
            return (s["editingUi"] and s["panelsReady"] and s["gameUiReady"]
                    and not s["playing"] and not s["uiDragging"])

        def layout(label, expected):
            ready = app.status(lambda s: editing(s) and s["selectedObjectId"] == button and
                               close_to(s.get("uiSelectionRect"), expected), name + "-" + label)
            require(ready["objectCount"] == 34, "canvas click activated the scene button")
            return ready["uiSelectionRect"]

        app.click(*point(118, 26))
        app.status(editing, name + "-mode")
        first = bounds(element())
        x, y, w, h = first
        app.click(*point(x + w/2, y + h/2))
        layout("picked", first)
        app.capture("selected")
        drag((x + 29, y + 20), (x + 125, y + 122))
        moved = layout("moved", [x + 96, y + 102, w, h])
        x, y, w, h = moved
        drag((x + w - 5, y + h - 5), (x + w + 51, y + h + 15))
        resized = layout("resized", [x, y, w + 56, h + 20])
        require(scene.read_bytes() == original, "drag wrote the source before saving")
        app.key("z")
        layout("undone", moved)
        app.key("y")
        layout("redone", resized)
        app.click(*point(1140, 360))
        for c in "results":
            app.key(c)
        app.key("F5")
        app.wait(lambda: element()["text"]["content"] == "results", "saved UI text")
        ui = element()
        require(close_to(bounds(ui), resized), "serialized UI differs from its preview")
        layout("saved", resized)
        app.capture("saved")
        app.key("F6")
        app.status(lambda s: s["playing"] and not s["editingUi"] and s["gameUiReady"],
                   name + "-play")
        app.click(*point((ui["origin"][0] + ui["size"][0] / 2) * 1280,
                         (ui["origin"][1] + ui["size"][1] / 2) * 800))
        app.status(lambda s: s["playing"] and s["objectCount"] == 7, name + "-results")
        app.key("F6")
        layout("stopped", resized)
        app.click(*point(55, 26))
        app.status(lambda s: not s["editingUi"] and s["panelsReady"], name + "-scene")
        app.close()

    with launch(x11, binary, root, name + "-reload", "--project", project, extra_env=extra) as app:
        app.status(lambda s: s["panelsReady"] and s["objectCount"] == 34, name + "-reopened")
        app.window("Voxy")
        geo = app.win.get_geometry()
        app.key("u")
        app.status(editing, name + "-mode-reopened")
        app.click(*point(resized[0] + 20, resized[1] + 20))
        layout("persisted", resized)
        app.click(*point(1140, 360))
        app.key("End")
        app.key("s")
        app.key("BackSpace")
        app.key("Home")
        app.key("a")
        app.key("z", ["Control_L"])
        app.key("y", ["Control_L"])
        app.key("Tab")
        for c in "17":
            app.key(c)
        app.click(*point(1140, 360))
        app.key("F5")
        app.wait(lambda: element()["text"]["content"] == "aresults"
                 and element()["text"]["size"] == 17, "field handoff did not commit both edits")
        require(element()["action"] == ui["action"], "clipped action lost its target")
        app.close()
    print("UI design passed", scale, flush=True)


def ui_blank(x11, binary, root):
    """Create the first labels and buttons in a new project without external files."""
    folder = root / "Brand new"
    subprocess.run([binary, "--create-project", folder, "First interface"],
                   cwd=root, check=True, timeout=90)
    with launch(x11, binary, root, "widgets", "--project", folder) as app:
        app.status(lambda s: s["panelsReady"] and s["objectCount"] == 0, "widgets-open")
        app.window("Voxy")
        geo = app.win.get_geometry()

        def click(x, y):
            app.click(geo.x + x, geo.y + y)

        def ready(label, count):
            return app.status(lambda s: s["editingUi"] and s["panelsReady"] and
                              s["gameUiReady"] and s["objectCount"] == count,
                              "widgets-" + label)

        click(116, 24)
        ready("empty", 0)
        for count, x in enumerate((1225, 1057, 1144), 1):
            click(x, 90)
            state = ready(str(count), count)
            require(state["selectedObjectId"] == f"ui-{count}", "wrong element added")
        click(1195, 317)
        click(1148, 360)
        for c in "play":
            app.key(c)
        app.key("F5")
        path = folder / "main.scene.json"

        def objects():
            return json.loads(path.read_bytes())["objects"]

        app.wait(lambda: len(objects()) == 3, "saved first widgets")
        ui = [o["components"]["game.ui-element.v1"] for o in objects()]
        require([e.get("text", {}).get("content") for e in ui] == [None, "TITLE", "play"],
                "new label or button not saved")
        require(ui[1]["origin"][1]+ui[1]["size"][1] < ui[2]["origin"][1],
                "default button overlaps the title")
        require(ui[-1]["action"] == "ui.button.3" and ui[-1]["color"][2] > .4,
                "action or background did not persist")
        ready("saved", 3)
        app.capture("widgets")
        app.close()
    package = root / "first-ui.vpak"
    subprocess.run([binary, "--build-project", folder / "project.voxy", package],
                   cwd=root, check=True, timeout=90)
    folder.rename(root / "Moved project with widgets")
    subprocess.run([binary.with_name("voxy_player"), package, "--headless", "--ticks", "2"],
                   cwd=root, check=True, timeout=90)
    print("First interface saved and loaded from package", flush=True)


def inspector_drafts(x11, binary, root):
    """Exercise unconfirmed edits through the same controls as a user."""
    project = root / "Fields"
    subprocess.run([binary, "--create-project", project, "Fields"], cwd=root, check=True, timeout=90)
    scene = project / "main.scene.json"

    def saved_position():
        objects = json.loads(scene.read_bytes())["objects"]
        return objects[0]["translation"] if objects else None

    with launch(x11, binary, root, "fields", "--project", project) as app:
        app.status(lambda s: s["objectCount"] == 0 and s["panelsReady"], "fields-blank")
        app.window("Voxy")
        geo = app.win.get_geometry()
        require((geo.width, geo.height) == (1280, 800), "unexpected field layout")

        def click(x, y):
            app.click(geo.x + x, geo.y + y)

        click(615, 470)
        app.status(lambda s: s["objectCount"] == 2 and s["panelsReady"] and
                   s["profiler"]["gpuResidentModels"] == 1, "fields-ready")
        click(1220, 128)
        for key in ["minus", "1", "period", "2", "5"]:
            app.key(key)
        click(284, 26)  # Save without hitting Return
        app.wait(lambda: saved_position() == [-1.25, 0, 0], "pending X not saved")
        app.status(lambda s: s["selectedTranslation"] == saved_position() and s["panelsReady"],
                   "fields-saved")
        app.capture("saved-x")
        before = scene.read_bytes()
        click(1220, 154)
        app.key("minus")
        log = root / "fields.log"
        for index, action in enumerate(["play", "save"], start=1):
            click(615 if action == "play" else 284, 26)
            app.wait(lambda: log.read_text().count("SCENE OPERATION FAILED") == index,
                     "invalid draft accepted by " + action)
            app.status(lambda s: not s["playing"] and s["panelsReady"] and
                       s["selectedTranslation"] == [-1.25, 0, 0], "fields-invalid-" + action)
            require(scene.read_bytes() == before, "invalid draft changed saved scene")
        app.capture("invalid-y")
        app.key("2")
        app.key("F5")
        app.wait(lambda: saved_position() == [-1.25, -2, 0], "corrected draft lost its sign")
        app.status(lambda s: s["selectedTranslation"] == saved_position() and s["panelsReady"],
                   "fields-corrected")
        app.capture("saved-y")
        click(1220, 180)
        app.key("3")
        app.key("F6")
        app.status(lambda s: s["playing"] and s["selectedTranslation"] == [-1.25, -2, 3],
                   "fields-play")
        app.key("F6")
        app.status(lambda s: not s["playing"] and s["panelsReady"] and
                   s["selectedTranslation"] == [-1.25, -2, 3], "fields-stop")
        require(saved_position() == [-1.25, -2, 0], "Play implicitly saved the scene")
        app.key("F5")
        app.wait(lambda: saved_position() == [-1.25, -2, 3], "missing Z after Stop")
        app.close()
    print("Inspector draft, save, validation, correction, Play and Stop passed", flush=True)


def import_and_export(x11, binary, root):
    """Create a cube with a real click, drop a file, save and launch the built game."""
    project = root / "Моя сцена"
    subprocess.run([binary, "--create-project", project, "My Scene"], cwd=root, check=True, timeout=90)
    file = root / "Проверка модели.obj"
    file.write_text("v -0.4 -0.4 0\nv 0.4 -0.4 0\nv 0 0.4 0\nf 1 2 3\n", encoding="utf-8")
    manifest = project / "assets.json"
    initial_assets = json.loads(manifest.read_bytes())["assets"]
    require(initial_assets == [dict(asset="interface", source="fonts/axis.ttf")],
            "unexpected starter assets")
    font = project / initial_assets[0]["source"]
    initial_font = font.read_bytes()
    require(initial_font[:4] == b"\x00\x01\x00\x00", "missing starter TrueType font")
    scene = project / "main.scene.json"
    bundle = project / "game.portable"
    with launch(x11, binary, root, "build", "--project", project) as app:
        state = app.status(lambda s: s["objectCount"] == 0, "blank")
        app.window("Voxy")
        geo = app.win.get_geometry()
        require(state["viewportSize"] == [1280, 800], "unexpected editor dimensions")
        app.capture("empty-scene")
        app.click(geo.x + 615, geo.y + 470)
        app.status(lambda s: s["objectCount"] == 2 and
                   s["profiler"]["gpuResidentModels"] == 1, "cube-ready")
        initial = app.status(lambda s: not s["camera"]["legacy"] and s["panelsVisible"]
                             and s["gridVisible"], "camera")
        grid = app.capture("cube")
        def tool(x, y):
            app.click(geo.x + x, geo.y + y)

        tool(1200, 423)
        app.status(lambda s: not s["gridVisible"], "no-grid")
        require(app.capture("no-grid") != grid, "grid toggle did not change the frame")
        tool(1200, 423)
        app.status(lambda s: s["gridVisible"], "grid")
        tool(1144, 394)
        app.status(lambda s: s["gizmoMode"] == "Rotate", "rotation")
        tool(1060, 423)
        app.status(lambda s: s["gizmoSnap"]["enabled"], "snap")
        tool(1230, 394)
        app.status(lambda s: s["gizmoMode"] == "Scale", "scaling")
        tool(1055, 394)
        app.status(lambda s: s["gizmoMode"] == "Translate", "translation")
        tool(1200, 452)
        changed = app.status(lambda s: s["camera"]["perspective"] !=
                             initial["camera"]["perspective"], "changed-view")
        tool(1120, 481)
        app.status(lambda s: s["frames"] > changed["frames"] + 3, "view-selected")
        app.capture("perspective")
        app.drop(file)
        app.status(lambda s: s["objectCount"] == 3 and
                   s["profiler"]["gpuResidentModels"] == 2, "dropped")
        app.capture("dropped-model")
        assets = json.loads(manifest.read_bytes())["assets"]
        require(all(assets.count(a) == 1 for a in initial_assets)
                and font.read_bytes() == initial_font, "import replaced the interface font")
        added = [a for a in assets if a not in initial_assets]
        require(len(added) == 2 and len({a["asset"] for a in added}) == 2,
                "wrong number of model assets")
        added_files = {Path(a["source"]).suffix: project / a["source"] for a in added}
        require(set(added_files) == {".glb", ".obj"} and
                added_files[".obj"].read_bytes() == file.read_bytes() and
                added_files[".glb"].read_bytes()[:4] == b"glTF",
                "missing generated cube or incorrect dropped model")
        file.unlink()
        app.key("z")
        app.status(lambda s: s["objectCount"] == 2, "undo")
        app.key("y")
        app.status(lambda s: s["objectCount"] == 3, "redo")
        # Cover both command shortcuts above and their clickable history counterparts.
        tool(53, 726)
        app.status(lambda s: s["objectCount"] == 2 and s["panelsReady"], "undo-button")
        tool(165, 726)
        app.status(lambda s: s["objectCount"] == 3 and s["panelsReady"], "redo-button")
        app.capture("modified")
        tool(284, 26)  # Save
        app.wait(lambda: len(json.loads(scene.read_bytes())["objects"]) == 3, "save imported model")
        objects = json.loads(scene.read_bytes())["objects"]
        require([o["name"] for o in objects] == ["Cube", "Camera", file.stem], "scene lost the model names")
        # Status serializes camera fields directly as f32, the scene stores JSON
        # values promoted to f64. Require all six f32 bit patterns to match.
        def camera_bits(camera):
            require(set(camera) == {"legacy", "perspective", "target", "distance", "yaw", "pitch"},
                    "unexpected camera schema")
            return (camera["legacy"], camera["perspective"],
                    struct.pack("<6f", *camera["target"], camera["distance"], camera["yaw"],
                                camera["pitch"]))

        require(camera_bits(objects[1]["components"]["editor.camera.v1"]) ==
                camera_bits(changed["camera"]), "button did not update the game camera")
        app.status(lambda s: s["panelsReady"], "saved-ready")
        app.capture("saved-scene")
        tool(615, 26)  # Play
        app.status(lambda s: s["playing"] and not s["panelsVisible"] and not s["gridVisible"]
                   and s["simulationTicks"] >= 3, "playing-model")
        clean = app.capture("playing-model")
        # With a static scene, toggling the profiler twice should restore the
        # entire game image, down to the four corners covered by the editor.
        for name in ("playing-profiler", "playing-clean"):
            frames = app.status(lambda s: s["playing"], name + "-before")["frames"]
            app.key("F3")
            app.status(lambda s: s["playing"] and s["frames"] >= frames + 4
                       and s["panelsVisible"] == (name == "playing-profiler")
                       and not s["gridVisible"], name)
            picture = app.capture(name)
            require((picture == clean) == (name == "playing-clean"), "profiler coverage " + name)
        app.key("F6")
        app.status(lambda s: not s["playing"] and s["panelsReady"] and s["objectCount"] == 3, "stopped-model")
        app.click(geo.x + 806, geo.y + 26)  # Build saved game
        app.wait(lambda: (bundle / "voxy_player").is_file() and (bundle / "game.vpak").is_file(),
                 "build portable game")
        app.wait(lambda: "EDITOR GAME BUILT" in (root / "build.log").read_text(), "export finished")
        frames = app.status(lambda _: True, "built")["frames"]
        app.status(lambda s: s["frames"] > frames + 2, "run-ready")
        app.capture("built")
        app.click(geo.x + 948, geo.y + 26)  # Run built game
        editor = app.win
        app.window("Voxy Player - My Scene", child=True)
        app.key("F5")
        slot = app.wait(lambda: next((root / "data/Voxy").glob("*/saves/*.voxyslot"), None),
                        "player quick save")
        saved = slot.read_bytes()
        require(saved.startswith(b"VOXYSLOT"), "bad quick slot")
        app.notice("Game saved")
        app.key("F9")
        app.notice("No startup save", failed=True)
        slot.write_bytes(saved[:-1] + bytes([saved[-1] ^ 1]))
        app.key("F6")
        app.notice("Load failed", failed=True)
        require((root / "build.log").read_text().count("quickload failed") == 1,
                "missing corrupt save diagnostic")
        slot.write_bytes(saved)
        app.key("F6")
        app.notice("Game loaded")
        app.key("F12")
        app.wait(lambda: next(slot.parent.rglob("*.png"), None), "player screenshot")
        app.notice("Screenshot saved")
        app.wait(lambda: "Screenshot saved" not in window_name(app.win), "notice expiry")
        require(slot.read_bytes() == saved, "loading altered the original save")
        app.key("Escape")
        app.wait(lambda: app.win not in app.root.query_tree().children, "player shutdown")
        require((root / "build.log").read_text().count("quickload failed") == 1,
                "valid player reload failed")
        app.win = editor
        app.close()
    installed = root / "Ready Game"
    bundle.rename(installed)
    project.rename(root / "Moved Project")
    subprocess.run([installed / "voxy_player", "--headless", "--ticks", "60",
                    "--save", root / "built.slot", "--load-slot", "quick"],
                   cwd=root, env=dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root / "data")),
                   stdout=(root / "built-report.json").open("xb"), timeout=90, check=True)
    require((root / "built.slot").stat().st_size > 0, "standalone game did not save")
    print("portable game passed", installed)
    reload_moved_game(x11, installed, root, slot)


def reload_moved_game(x11, installed, root, named):
    """F6 must not replace F9's launch slot, even after a failed F9."""
    saves = root / "additional-saves"
    saves.mkdir()
    # These are disposable copies. Keep the player's original F5 file untouched.
    for option, target in (("--load", root / "startup.slot"),
                           ("--load-slot", saves / named.name)):
        saved = (root / "built.slot" if option == "--load" else named).read_bytes()
        target.write_bytes(saved)
        source = target if option == "--load" else named.stem
        name = "relocated" + option
        with launch(x11, installed / "voxy_player", root, name, "--paused", option, source,
                    "--slot-dir", saves, "--quick-slot", name) as app:
            app.window("Voxy Player - My Scene")
            app.wait(lambda: "[paused]" in window_name(app.win), "paused launch")
            app.key("F5")
            app.notice("Game saved")
            quick = saves / (name + ".voxyslot")
            contents = quick.read_bytes()
            app.key("F6")
            app.notice("Game loaded")
            target.write_bytes(saved[:-1])
            app.key("F9")
            app.notice("Reload failed", failed=True)
            require(quick.read_bytes() == contents, "failed F9 changed the quick save")
            target.write_bytes(saved)
            app.key("F9")
            app.notice("Game reloaded")
            require("[paused]" in window_name(app.win), "reload lost pause")
            app.key("p")
            app.wait(lambda: "[paused]" not in window_name(app.win), "resume")
            app.key("p")
            app.wait(lambda: "[paused]" in window_name(app.win), "pause")
            app.key("Escape")
            require(app.proc.wait(timeout=90) == 0, "relocated player failed")
        require(target.read_bytes() == saved and quick.read_bytes() == contents,
                "loading or shutting down changed a slot")
        print("relocated F9", option, "passed", flush=True)


def lighting_settings(x11, binary, root):
    """Edit two owners by pointer. Verify the saved light, caster and co-owned fog."""
    project = root / "Light and fog"
    subprocess.run([binary, "--create-project", project, "Studio"], cwd=root, check=True, timeout=90)
    scene = project / "main.scene.json"
    (project / "card.obj").write_text("v -0.6 -0.6 0\nv 0.6 -0.6 0\nv 0 0.6 0\nf 1 2 3\n")
    write_json(project / "assets.json", {
        "version": 1, "assets": [{"asset": "card", "source": "card.obj"}]})
    node = dict(parent=None, active=True, translation=[0, 0, 0], rotation=[0, 0, 0, 1], scale=[1, 1, 1])
    fog = dict(enabled=True, size=[4, 4, 4], extinction_m_inverse=0.06,
               single_scattering_albedo=0.5, asymmetry=0.0, samples=8)
    write_json(scene, {"version": 1, "objects": [
        dict(node, id="card", name="Card", components={"editor.model.v1": "card"}),
        dict(node, id="sun", name="Sun", components={
            "editor.light.v1": dict(direction=[0.4, 0.7, 1], intensity=0.8),
            "scene.fog.v1": fog}),
        dict(node, id="camera", name="Camera", components={"editor.camera.v1": dict(
            legacy=False, perspective=True, target=[0, 0, 0], distance=3.0, yaw=0.1, pitch=0.2)})]})
    with launch(x11, binary, root, "studio", "--project", project) as app:
        state = app.status(lambda s: s["selectedObjectId"] == "card" and
                           s["profiler"]["gpuResidentModels"] == 1, "studio-open")
        require(state["viewportSize"] == [1280, 800], "unexpected studio dimensions")
        app.window("Voxy")
        geo = app.win.get_geometry()

        def edit(x, y, name, number=""):
            app.click(geo.x + x, geo.y + y)
            if number:
                for key in number:
                    app.key("period" if key == "." else key)
                app.key("Return")
            frame = json.loads((app.live / "status.json").read_bytes())["frames"]
            return app.status(lambda s: s["frames"] >= frame + 3, name)

        edit(1060, 538, "material")
        edit(1200, 265, "caster")
        edit(1150, 305, "palette")
        app.capture("material")
        state = edit(1200, 538, "lighting")
        require(state["selectedObjectId"] == "sun", "Lighting did not select the scene light")
        edit(1050, 281, "sun-left")
        edit(1120, 311, "map-added")
        edit(1220, 341, "pcf5")
        edit(1090, 186, "brighter", "2")
        edit(1090, 206, "map-size", "512")
        edit(1090, 226, "bias", "0.02")
        app.capture("lighting")
        app.key("F5")
        app.wait(lambda: "editor.directional-shadow.v1" in
                 json.loads(scene.read_bytes())["objects"][1]["components"], "save lighting")
        app.close()
    card, sun, camera = [obj["components"] for obj in json.loads(scene.read_bytes())["objects"]]
    require(camera["editor.camera.v1"]["legacy"] is False, "lost 3D camera")
    require(card["editor.opaque-shadow-caster.v1"]["enabled"], "missing caster")
    require(card["editor.material.v1"]["tint"] != [1, 1, 1, 1], "unchanged material")
    require(sun["scene.fog.v1"] == fog and "editor.material.v1" not in sun, "fog was changed")
    light, shadow = sun["editor.light.v1"], sun["editor.directional-shadow.v1"]
    require(light["direction"][0] == -1 and light["intensity"] == 2, "incorrect lighting")
    require(shadow["enabled"] and shadow["filter"] == "pcf5x5"
            and shadow["resolution"] == 512 and abs(shadow["bias"] - 0.02) < 1e-8,
            "incorrect shadow settings")
    with launch(x11, binary, root, "studio-reopened", "--project", project) as app:
        app.status(lambda s: s["objectCount"] == 3 and
                   s["profiler"]["gpuResidentModels"] == 1, "reopen-lighting")
        app.window("Voxy")
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] >= 3, "lighting-play")
        app.capture("lighting-play")
        app.key("F6")
        app.status(lambda s: not s["playing"], "lighting-stop")
        app.close()

    # Editing a legacy file with a medium and no camera used to exit on the first frame.
    legacy = json.loads(scene.read_bytes())
    legacy["objects"].pop()
    write_json(scene, legacy)
    untouched = scene.read_bytes()
    with launch(x11, binary, root, "volume-legacy", "--project", project) as app:
        app.status(lambda s: s["objectCount"] == 2 and not s["camera"]["legacy"] and
                   s["profiler"]["gpuResidentModels"] == 1, "volume-view")
        app.window("Voxy")
        app.key("F4")
        app.status(lambda s: s["splitView"] and s["panelsReady"], "volume-split-view")
        app.capture("volume-split")
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] >= 3, "volume-play")
        app.key("F6")
        app.status(lambda s: not s["playing"], "volume-stop")
        app.close()
    require(scene.read_bytes() == untouched, "inferred camera escaped into the user's scene")

    # An unsupported second active medium should be repairable in the editor.
    legacy["objects"].insert(0, dict(node, id="mist", name="Mist", components={"scene.fog.v1": fog}))
    write_json(scene, legacy)
    with launch(x11, binary, root, "volume-repair", "--project", project) as app:
        opened = app.status(lambda s: s["selectedObjectId"] == "mist" and
                            s["profiler"]["gpuResidentModels"] == 1, "volume-issue")
        app.window("Voxy")
        # Read the actual warning. Offscreen export intentionally rejects
        # two active volumes instead of producing the editor's fallback.
        pixels = app.pixels("volume-issue", 180, 60, 740, 68)
        colors = list(struct.iter_unpack("BBB", pixels))
        require(sum(r > g > b and r - b > 22 for r, g, b in colors) > 35000 and
                sum(min(rgb) > 165 for rgb in colors) > 200, "missing fog repair warning")
        meta, png = app.request_capture("reject-two-volumes")
        require("Enable only one fog volume" in opened["fogPreviewIssue"] and
                opened["fogPreviewIssue"] in meta.get("error", "") and not png.exists(),
                "invalid scene silently exported or no error receipt")
        geo = app.win.get_geometry()
        app.key("F6")
        app.status(lambda s: s["frames"] > opened["frames"] + 3 and not s["playing"] and
                   s["panelsReady"] and s.get("fogPreviewIssue"), "volume-rejected")
        app.key("Escape")
        app.click(geo.x + 1060, geo.y + 538)
        frame = json.loads((app.live / "status.json").read_bytes())["frames"]
        app.status(lambda s: s["frames"] >= frame + 3, "volume-edit")
        app.click(geo.x + 1100, geo.y + 124)
        app.key("0")
        app.key("Return")
        app.key("F5")
        app.wait(lambda: not json.loads(scene.read_bytes())["objects"][0]["components"]
                 ["scene.fog.v1"]["enabled"], "repair the extra fog volume")
        app.status(lambda s: not s.get("fogPreviewIssue") and s["panelsReady"], "volume-fixed")
        app.capture("volume-ready")
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] >= 3, "volume-repaired")
        app.key("F6")
        app.status(lambda s: not s["playing"], "volume-repaired-stop")
        app.close()


def animated_texture_settings(x11, binary, root):
    """Edit Fox's sampler through visible fields, Tab and F5 in the real editor."""
    project = root / "Fox textures"
    subprocess.run([binary, "--create-project", project, "Fox"], cwd=root, check=True, timeout=90)
    fixture = Path(__file__).resolve().parents[1] / "crates/voxy_render/examples/assets/fox/Fox.glb"
    (project / "fox.glb").write_bytes(fixture.read_bytes())
    write_json(project / "assets.json", {
        "version": 1, "assets": [{"asset": "fox", "source": "fox.glb"}]})
    scene = project / "main.scene.json"
    write_json(scene, {"version": 1, "objects": [{
        "id": "fox", "parent": None, "name": "Fox", "active": True,
        "translation": [0, 0, 0], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
        "components": {"editor.model.v1": "fox"}}]})
    original_scene = scene.read_bytes()
    sidecar = project / "fox.glb.import.json"
    original = dict(version=1, uniform_scale=3.0, swap_yz=True, flip_v=True, normals="calculate",
                    texture_linear=True, texture_mips=True, texture_wrap="clamp", texture_anisotropy=1)
    write_json(sidecar, original)
    with launch(x11, binary, root, "fox-settings", "--project", project) as app:
        state = app.status(lambda s: s["selectedObjectId"] == "fox" and
                           s["profiler"]["gpuResidentModels"] == 1, "fox-imported")
        require(state["viewportSize"] == [1280, 800], "unexpected sampler inspector dimensions")
        app.window("Voxy")
        geo = app.win.get_geometry()

        def settle(name):
            frame = json.loads((app.live / "status.json").read_bytes())["frames"]
            app.status(lambda s: s["frames"] >= frame + 3, name)

        app.click(geo.x + 1060, geo.y + 625)  # Import options
        settle("fox-controls")
        app.capture("fox-controls")
        app.click(geo.x + 1130, geo.y + 180)  # Wrap
        app.key("2")
        app.key("Return")
        settle("fox-wrap")
        app.key("Tab")  # Anisotropy
        app.key("Return")
        app.key("4")
        app.key("Return")
        settle("fox-anisotropy")
        require(json.loads(sidecar.read_bytes()) == original, "texture draft escaped before save")
        app.key("F5")
        expected = dict(original, texture_wrap="mirror", texture_anisotropy=4)
        app.wait(lambda: json.loads(sidecar.read_bytes()) == expected, "save only sampler fields")
        app.key("F9")
        settle("fox-reloaded")
        app.capture("fox-reloaded")
        app.close()
    require(scene.read_bytes() == original_scene, "sampler edit rewrote the scene")
    require(json.loads(sidecar.read_bytes()) == expected, "sampler edit lost on close")


def animation_graph(x11, binary, root):
    """Open the native graph from the inspector, edit, preview and reopen."""
    project = root / "Animation test"
    subprocess.run([binary, "--create-project", project, "Animation"], cwd=root, check=True, timeout=90)
    fixture = Path(__file__).resolve().parents[1] / "crates/voxy_render/examples/assets/fox/Fox.glb"
    (project / "fox.glb").write_bytes(fixture.read_bytes())
    write_json(project / "assets.json", {
        "version": 1, "assets": [{"asset": "fox", "source": "fox.glb"}]})
    scene = project / "main.scene.json"
    write_json(scene, {"version": 1, "objects": [{
        "id": "fox", "parent": None, "name": "Fox", "active": True,
        "translation": [0, 0, 0], "rotation": [0, 0, 0, 1], "scale": [1, 1, 1],
        "components": {"editor.model.v1": "fox"}}]})
    original = scene.read_bytes()
    path = project / "animations" / "player.vxsm.json"
    with launch(x11, binary, root, "animation", "--project", project) as app:
        app.status(lambda s: s["selectedObjectId"] == "fox" and s["panelsReady"] and
                   s["profiler"]["gpuResidentModels"] == 1, "graph-project")
        app.window("Voxy")
        geo = app.win.get_geometry()
        app.capture("animation-rail")
        app.click(geo.x + 1140, geo.y + 710)
        app.window("Voxy Animation", child=True)
        graph = app.win
        geo = graph.get_geometry()
        require((geo.width, geo.height) == (1120, 720), "unexpected graph window size")

        def click(x, y):
            app.click(geo.x + x, geo.y + y)
            time.sleep(0.31)

        def grab(name):
            return app.pixels(name, 0, 0, 1120, 720)

        def painted():
            image = graph.get_image(1045, 16, 44, 6, X.ZPixmap, 0xFFFFFFFF)
            return image and sum(g > 210 and g > r + 40 and b > r for b, g, r, _ in
                                 struct.iter_unpack("BBBB", image.data)) > 40

        def patch(x, y, w, h):
            return graph.get_image(x, y, w, h, X.ZPixmap, 0xFFFFFFFF).data

        def active(x):
            # The highlighted runtime weight bar reaches full width after the fade.
            pixels = struct.iter_unpack("BBBB", patch(x, 426, 150, 4))
            return sum(r > 210 and 165 < g < 221 and b < 155 for b, g, r, _ in pixels) >= 250

        def fox():
            pixels = patch(828, 174, 270, 169)
            color = sum(r > 145 and 70 < g < 175 and b < 88
                        for b, g, r, _ in struct.iter_unpack("BBBB", pixels))
            return pixels if color > 1200 else None

        app.wait(painted, "graph controls")
        require(not path.exists(), "opening the graph implicitly saved a file")
        grab("graph-blank")
        click(65, 78)
        click(882, 211)
        app.key("a", ["Control_L"])
        app.key("2")
        app.key("Return")
        time.sleep(0.25)
        click(255, 395)
        click(165, 78)
        click(555, 395)
        grab("graph-edge")
        app.key("s", ["Control_L"])
        app.wait(path.is_file, "graph save from keyboard")
        saved = json.loads(path.read_bytes())
        require([s["name"] for s in saved["states"]] == ["Idle", "Run"], "state creation")
        require([s["node"] for s in saved["states"]] == [0, 2], "clip index edit")
        t = saved["transitions"][0]
        require(t["from"] == 0 and t["to"] == 1 and t["condition"]["param"] == "speed",
                "wire endpoints or condition")
        click(255, 395)
        grab("graph-state")
        click(1007, 484)
        grab("graph-sources")
        click(915, 529)
        click(1040, 78)
        idle = app.wait(lambda: active(178) and fox(), "Idle clip on the actual model")
        grab("graph-preview")
        click(890, 442)
        app.key("a", ["Control_L"])
        app.key("1")
        app.key("Return")
        running = app.wait(lambda: active(478) and fox(), "Run clip and completed fade")
        require(idle != running, "preview mesh stayed at the idle pose")
        grab("graph-running")
        app.wait(lambda: (sample := fox()) and sample != running, "animated Run mesh")
        click(834, 382)
        grab("graph-rig")
        joints = struct.iter_unpack("BBBB", patch(828, 174, 270, 169))
        require(sum(g > r + 48 and b > r + 34 for b, g, r, _ in joints) > 110 and not fox(),
                "skeleton switch did not display the articulated rig")
        click(53, 78)
        paused = patch(828, 174, 270, 169)
        click(145, 78)
        app.wait(lambda: patch(828, 174, 270, 169) != paused, "single-step rig movement")
        click(1040, 78)
        click(65, 78)
        app.request_close()
        time.sleep(0.8)
        grab("graph-confirm")
        require(not painted(), "dirty graph closed without a confirmation overlay")
        app.key("Escape")
        time.sleep(0.5)
        click(340, 78)
        click(1060, 28)
        require(json.loads(path.read_bytes()) == saved, "undo restored the wrong revision")
        app.request_close()
        app.wait(lambda: graph.id not in [w.id for w in app.root.query_tree().children], "graph close")
        app.window("Voxy")
        app.close()
    require(scene.read_bytes() == original, "graph editor changed the project scene")
    with launch(x11, binary, root, "graph-reopen", "--animation-graph", project,
                "--capture", root / "graph-reopen.png") as app:
        require(app.proc.wait(timeout=90) == 0, "reopened graph failed to render")
    require((root / "graph-reopen.png").stat().st_size > 9000, "empty reopened graph")
    with launch(x11, binary, root, "graph-cli", "--animation-graph", project,
                "--machine", "animations/player.vxsm.json", "--preview", "fox",
                "--capture", root / "graph-model.png") as app:
        require(app.proc.wait(timeout=90) == 0, "model preview CLI failed")
    require((root / "graph-model.png").stat().st_size > 9000, "empty model capture")
    require(json.loads(path.read_bytes()) == saved and scene.read_bytes() == original,
            "preview or capture changed an authored file")
    print("animation graph round trip passed")
    bind_model_graph(x11, binary, root, project, path, saved)


def bind_model_graph(x11, binary, root, project, path, saved):
    """An explicit graph binding survives undo, close and packaging."""
    scene = project / "main.scene.json"
    codec = "editor.model-animation-graph.v1"
    invalid = path.with_name("outside-clips.vxsm.json")
    altered = json.loads(path.read_bytes())
    altered["states"][0]["node"] = 48
    write_json(invalid, altered)

    def components():
        return json.loads(scene.read_bytes())["objects"][0]["components"]

    def bound(s):
        return (s.get("animationGraph") or {}).get("states") == 2

    with launch(x11, binary, root, "binding", "--project", project) as app:
        app.status(lambda s: s["panelsReady"] and s["profiler"]["gpuResidentModels"] == 1,
                   "binding-start")
        app.window("Voxy")
        app.drop(path)
        app.status(bound, "binding-accepted")
        app.capture("binding-inspector")
        app.key("z", ["Control_L"])
        app.status(lambda s: not bound(s), "binding-undo")
        app.key("y", ["Control_L"])
        app.status(bound, "binding-redo")
        app.key("F5")
        app.wait(lambda: codec in components(), "graph binding on disk")
        before = scene.read_bytes()
        # StateMachineDocument stores f32. The scene encodes via Value (f64)
        # while the graph file prints the shortest f32 round trip.
        document = json.loads(path.read_bytes(), parse_float=lambda s: struct.unpack(
            "<f", struct.pack("<f", float(s)))[0])
        require(components()[codec]["document"] == document and "clock" not in components()[codec],
                "binding captured another graph or a running clock")
        app.drop(invalid)
        app.wait(lambda: "Animation graph failed" in window_name(app.win),
                 "missing clip rejected")
        app.key("F5")
        app.status(bound, "binding-bad")
        require(scene.read_bytes() == before, "bad clip replaced saved graph")
        app.close()

    with launch(x11, binary, root, "bound", "--project", project) as app:
        app.status(lambda s: bound(s) and s["panelsReady"] and
                   s["profiler"]["gpuResidentModels"] == 1, "binding-reopened")
        app.window("Voxy")
        geo = app.win.get_geometry()
        app.key("F6")
        app.status(lambda s: s["playing"] and bound(s) and s["simulationTicks"] > 1
                   and s["animationGraph"]["state"] == "Idle", "binding-playing")
        app.key("p", ["Control_L"])
        paused = app.status(lambda s: s["playPaused"], "binding-paused")
        tick = paused["simulationTicks"]
        reply = app.command("graph-step", "step_play", expected_tick=tick)
        require(reply["ok"] and reply["simulationTicks"] == tick + 1, f"graph step {reply}")
        now = reply["data"]["animationGraph"]
        require(now["target"][0] == 0 and now["target"] != paused["animationGraph"]["target"],
                "graph clock did not advance")
        app.key("F6")
        app.status(lambda s: not s["playing"] and s["panelsReady"] and bound(s)
                   and s["animationGraph"]["target"] is None, "binding-stopped")
        app.click(geo.x + 1205, geo.y + 739)
        app.status(lambda s: not bound(s), "binding-detached")
        app.key("z", ["Control_L"])
        app.status(bound, "binding-restored")
        app.key("F5")
        app.close()
    require(json.loads(path.read_bytes()) == saved and scene.read_bytes() == before,
            "Play, Stop or undo changed authored inputs")
    print("animation graph scene binding passed")
    resume_graph_archive(x11, binary, root, project, codec)


def resume_graph_archive(x11, binary, root, source, codec):
    """Open an actual player save as an editor archive with live GPU assets."""
    project = root / "Running Fox"
    shutil.copytree(source, project, ignore=shutil.ignore_patterns(".voxy-cache"))
    scene = project / "main.scene.json"
    data = json.loads(scene.read_bytes())
    binding = data["objects"][0]["components"][codec]
    binding["parameters"]["speed"]["float"] = 1.
    write_json(scene, data)
    before = scene.read_bytes()
    slot = root / "running-fox.slot"
    archive = scene.with_suffix(".voxyedr")
    subprocess.run([binary.with_name("voxy_player"), project, "--headless", "--ticks", "17",
                    "--save", slot], check=True, timeout=120)
    subprocess.run([binary, "--project", project, "--import-slot", slot, archive],
                   check=True, timeout=180)

    def active(s):
        graph = s.get("animationGraph") or {}
        return (s["playing"] and s["simulationTicks"] > 17 and graph.get("state") == "Run"
                and graph.get("target") and graph["target"][0] == 2)

    with launch(x11, binary, root, "running-archive", "--project", project) as app:
        app.status(lambda s: s["panelsReady"] and s["profiler"]["gpuResidentModels"] == 1,
                   "running-start")
        app.window("Voxy")
        app.key("o", ("Control_L", "Shift_L"))
        app.wait(lambda: "snapshot" in window_name(app.win).lower(), "Open graph snapshot")
        app.key("Return")
        app.status(active, "running-loaded")
        app.capture("running-loaded")
        app.key("F6")
        app.status(lambda s: not s["playing"] and s.get("animationGraph")
                   and s["animationGraph"]["target"] is None, "running-stop")
        app.close()
    require(scene.read_bytes() == before, "restoring a running graph changed authoring")
    require("EDITOR SNAPSHOT LOADED" in (root / "running-archive.log").read_text(),
            "no graph archive publication")
    print("animation graph archive recovery passed")


def open_player_save(x11, binary, root):
    """Use the normal editor shortcut to open the full converted archive."""
    project = root / "Player Save"
    slot = root / "active.slot"
    player = binary.with_name("voxy_player")
    subprocess.run([binary, "--create-project", project, "Saved Game", "--template", "sky-relay"],
                   check=True, timeout=120)
    scene = project / "main.scene.json"
    initial = scene.read_bytes()
    snapshot = scene.with_suffix(".voxyedr")
    subprocess.run([player, project, "--headless", "--ticks", "17", "--save", slot],
                   check=True, timeout=120)
    subprocess.run([binary, "--project", project, "--import-slot", slot, snapshot],
                   check=True, timeout=180)
    with launch(x11, binary, root, "open-slot", "--project", project / "project.voxy") as app:
        first = app.status(lambda s: not s["playing"], "before-imported-play")
        app.window("Voxy")
        app.key("o", ("Control_L", "Shift_L"))
        app.wait(lambda: "snapshot" in window_name(app.win).lower(), "Open full snapshot")
        app.key("Return")
        active = app.status(lambda s: s["playing"] and s["simulationTicks"] > 17, "imported-play")
        require(active["objectCount"] == first["objectCount"], "restored object count changed")
        app.capture("imported-play")
        app.key("F6")
        app.status(lambda s: not s["playing"] and s["objectCount"] == first["objectCount"],
                   "stop-imported-play")
        # Start the same audio-bearing project without a snapshot. A machine
        # with no default device must be able to author, play and save, too.
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] > 1, "live-audio-play")
        app.key("F6")
        app.status(lambda s: not s["playing"] and s["objectCount"] == first["objectCount"],
                   "stop-live-audio-play")
        app.close()
    require(scene.read_bytes() == initial, "loading the player save changed the project")
    require("EDITOR SNAPSHOT LOADED" in (root / "open-slot.log").read_text(),
            "missing snapshot publication evidence")


def open_quick_saves(x11, binary, root):
    """Drag actual standalone F5 saves into an editable project and return to Edit."""
    player = binary.with_name("voxy_player")
    previous = None
    for name, (_, split, _) in GAMES.items():
        data = root / ("save-" + name)
        data.mkdir()
        project = data / "My Project"
        subprocess.run([binary, "--create-project", project, name, "--template", name],
                       check=True, timeout=120)
        scene = project / "main.scene.json"
        saved = scene.read_bytes()
        tape = write_json(data / "start.json", segment(read_tape(name), 0, split))
        slots = data / "saves"
        with (data / "reference.json").open("xb") as stdout:
            subprocess.run([player, project, "--replay", tape, "--slot-dir", slots,
                            "--save-slot", "quick"], stdout=stdout, check=True, timeout=120)
        source = slots / "quick.voxyslot"
        slot = data / "Копия 1.voxyslot"
        contents = source.read_bytes()
        slot.write_bytes(contents)
        corrupt = data / "broken.voxyslot"
        corrupt.write_bytes(contents[:-1])
        log = data / "resume.log"
        with launch(x11, binary, data, "resume", "--project", project / "project.voxy") as app:
            initial = app.status(lambda s: not s["playing"], "before-drop")
            count = initial["objectCount"]
            app.window("Voxy")

            def prompt(file):
                app.drop(file)
                app.wait(lambda: "Enter confirms" in window_name(app.win), "drop prompt")

            def reject(file, description):
                prompt(file)
                app.key("Return")
                app.wait(lambda: "snapshot:" in window_name(app.win), description)
                app.status(lambda s: not s["playing"] and s["objectCount"] == count, description)
                app.key("Escape")
                app.wait(lambda: "snapshot:" not in window_name(app.win), "dismiss error")

            prompt(slot)
            app.key("Escape")
            app.wait(lambda: "Enter confirms" not in window_name(app.win), "cancel drop")
            reject(corrupt, "bad-slot")
            if previous:
                reject(previous, "different-project")
            # The first item owns a unique audio bus. Its duplicate must
            # roll back, keep the selection and leave this editor alive.
            app.key("d")
            app.wait(lambda: "audio bus" in window_name(app.win), "invalid duplicate")
            app.status(lambda s: s["objectCount"] == count and
                       s["selectedObjectId"] == initial["selectedObjectId"], "duplicate-rejected")
            app.key("Escape")
            app.wait(lambda: "audio bus" not in window_name(app.win), "dismiss warning")
            geo = app.win.get_geometry()
            app.click(geo.x + 46, geo.y + 137)  # Second scene object
            app.status(lambda s: s["selectedObjectId"] != initial["selectedObjectId"],
                       "select-static-model")
            app.key("d")
            app.status(lambda s: s["objectCount"] == count + 1, "unsaved")
            app.drop(slot)
            app.wait(lambda: "scene edits" in window_name(app.win), "dirty project guard")
            app.key("Escape")
            app.key("z")
            app.status(lambda s: s["objectCount"] == count, "undone")
            prompt(slot)
            app.key("Return")
            resumed = app.status(lambda s: s["playing"] and s["simulationTicks"] > split, "resumed")
            app.capture("resumed")
            app.key("F6")
            app.status(lambda s: not s["playing"] and s["objectCount"] == count, "stopped")
            app.key("y")
            app.status(lambda s: s["objectCount"] == count + 1, "redo-after-stop")
            app.key("z")
            app.status(lambda s: s["objectCount"] == count, "undo-after-stop")
            app.close()
        text = log.read_text()
        require(text.count("EDITOR SNAPSHOT LOADED") == 1 and str(slot) in text,
                "missing or duplicate F5 publication")
        require("MODEL FAILED " not in text, "model failure during F5 resume")
        require(scene.read_bytes() == saved and source.read_bytes() == slot.read_bytes() == contents,
                "opening F5 mutated authoring inputs")
        require(not list(project.glob("*.voxy-autosave.json")), "unexpected recovery on clean Stop")
        print("opened F5", name, split, resumed["simulationTicks"], flush=True)
        previous = slot


def debug_rust_game(app, geo):
    """Check actual fixed updates from a custom component, not just the tick label."""
    def verify(state, tick):
        require(state["playPaused"] and state["simulationTicks"] == tick, "unexpected step count")
        position = min(tick % 240, 240 - tick % 240) / 60.
        require(state["selectedObjectId"] == "triangle" and
                math.isclose(state["selectedTranslation"][0], position, abs_tol=1e-4),
                "unexpected Rust component position")

    app.key("p", ["Control_L"])
    paused = app.status(lambda s: s["playPaused"], "rust-paused")
    tick = paused["simulationTicks"]
    verify(paused, tick)
    still = app.status(lambda s: s["frames"] >= paused["frames"] + 4, "rust-still")
    verify(still, tick)
    app.key("period", ["Control_L"])
    one = app.status(lambda s: s["simulationTicks"] > tick, "rust-one")
    verify(one, tick + 1)
    app.key("F3")
    app.status(lambda s: s["panelsReady"] and s["panelsVisible"] and s.get("profiler")
               and s["profiler"]["playPaused"], "rust-profiler")
    app.click(geo.x + geo.width - 65, geo.y + 362)
    two = app.status(lambda s: s["simulationTicks"] > tick + 1, "rust-two")
    verify(two, tick + 2)
    app.pixels("rust-paused", 0, 0, geo.width, geo.height)
    reply = app.command("rust-next", "step_play", expected_tick=tick + 2)
    require(reply["ok"], f"live step failed {reply}")
    verify(reply["data"], tick + 3)
    stale = app.command("rust-stale", "step_play", expected_tick=tick + 2)
    require(not stale["ok"] and stale["simulationTicks"] == tick + 3 and
            "tick changed" in stale["error"], f"stale step accepted {stale}")
    app.click(geo.x + geo.width - 200, geo.y + 362)
    app.status(lambda s: not s["playPaused"] and s["simulationTicks"] > tick + 3, "rust-resumed")
    app.key("F3")
    app.status(lambda s: not s["panelsVisible"], "rust-no-profiler")
    final = app.command("rust-pause", "set_play_paused", paused=True)
    require(final["ok"], "live pause failed")
    verify(final["data"], final["simulationTicks"])


def rust_game(x11, binary, root):
    """Play a Rust component, export it, run from the editor and relocate the game."""
    host = binary.with_name("host-game").resolve(strict=True)
    source = Path(__file__).resolve().parents[1] / "examples" / "host-game"
    project = root / "Моя игра Rust"
    project.mkdir()
    for name in ("assets.json", "main.scene.json", "project.voxy", "triangle.obj"):
        shutil.copyfile(source / name, project / name)
    original = (project / "main.scene.json").read_bytes()
    bundle = project / "game.portable"
    log = root / "rust-owner.log"
    with launch(x11, host, root, "rust-owner", "--editor", project / "project.voxy") as app:
        app.status(lambda s: s["panelsReady"] and s["objectCount"] == 1, "rust-ready")
        app.window("Voxy")
        geo = app.win.get_geometry()
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] >= 3, "rust-playing")
        debug_rust_game(app, geo)
        app.key("F6")
        stopped = app.status(lambda s: not s["playing"] and s["panelsReady"], "rust-stopped")
        require(not stopped["playPaused"] and stopped["selectedTranslation"] == [0., 0., 0.],
                "Stop did not restore the authoring transform")
        app.click(geo.x + 806, geo.y + 26)  # Build saved game
        app.wait(lambda: "EDITOR GAME BUILT" in log.read_text(), "Rust game export")
        require((bundle / "voxy_player").is_file() and (bundle / "game.vpak").is_file(),
                "missing Rust game")
        frames = app.status(lambda _: True, "rust-built")["frames"]
        app.status(lambda s: s["frames"] > frames + 2, "rust-run-ready")
        app.click(geo.x + 948, geo.y + 26)  # Run built game
        editor = app.win
        app.window("Voxy Game", child=True)
        first = app.status(lambda s: not s["playing"], "rust-owner-alive")
        app.status(lambda s: not s["playing"] and s["frames"] > first["frames"] + 5,
                   "rust-owner-redraw")
        app.request_close()
        app.wait(lambda: app.win not in app.root.query_tree().children, "Rust game shutdown")
        app.win = editor
        app.close()
    require((project / "main.scene.json").read_bytes() == original, "Play altered the scene")
    results = [line for line in log.read_text().splitlines()
               if line.startswith("HOST MOVE END fixed=") and not line.startswith("HOST MOVE END fixed=0 ")]
    require(len(results) >= 2, f"expected behavior in Play and Run, got {results}")
    installed = root / "Moved Rust Game"
    bundle.rename(installed)
    project.rename(root / "Moved Rust Project")
    output = subprocess.check_output([installed / "voxy_player", "--embedded-game-check"],
                                     cwd=root, timeout=90, text=True)
    (root / "rust-embedded.log").write_text(output)
    line, = (line for line in output.splitlines() if line.startswith("GAME STATE "))
    obj, = json.loads(line.removeprefix("GAME STATE "))["objects"]
    require("GAME CHECK PASS ticks=120 " in output and obj["id"] == "triangle" and
            math.isclose(obj["translation"][0], 2., abs_tol=1e-4),
            "relocated player lost Rust behavior")
    print("rust game passed", results, flush=True)


def rust_workspace(x11, binary, root):
    """Build only the embedded starter of this trusted local editor."""
    docs = root / "Documents"
    docs.mkdir(exist_ok=True)
    project = docs / "My Rust Game"
    source = project / "src/main.rs"
    engine = Path(__file__).resolve().parents[1]
    extra = dict(VOXY_ENGINE_DIR=str(engine), CARGO_NET_OFFLINE="true")
    with launch(x11, binary, root, "rust-workspace", "--projects", extra_env=extra) as app:
        app.window("Voxy Projects")
        geo = app.win.get_geometry()
        time.sleep(1)
        app.click(geo.x + 713, geo.y + 57)
        app.window("Voxy Rust")
        time.sleep(.5)
        app.pixels("rust-new", 0, 0, geo.width, geo.height)
        app.click(geo.x + 770, geo.y + 408)
        app.wait(source.is_file, "created Rust project")
        app.wait((project / "README.md").is_file, "completed project")
        original = source.read_text()
        require(original == (engine / "examples/host-game/src/main.rs").read_text(),
                "wrong starter source")
        time.sleep(.5)
        app.pixels("rust-source", 0, 0, geo.width, geo.height)
        app.click(geo.x + 164, geo.y + 132)
        app.key("Home", ["Control_L"])
        line, = (i for i, text in enumerate(original.splitlines()) if "pose.translation.x +=" in text)
        for _ in range(line):
            app.key("Down")
        app.key("End")
        app.key("Left")
        app.key("space")
        app.key("8", ["Shift_L"])
        app.key("space")
        app.key("0")
        app.key("period")
        app.key("5")
        # The final keystroke and Save can arrive before the next redraw.
        app.key("s", ["Control_L"])
        app.wait(lambda: source.read_text() != original, "Rust source save")
        edited = source.read_text()
        require(edited == original.replace("dt as f32;", "dt as f32 * 0.5;"),
                f"wrong source edit {edited.splitlines()[line]}")
        app.pixels("rust-edit", 0, 0, geo.width, geo.height)
        app.key("Return", ["Control_L"])
        time.sleep(.6)
        app.pixels("rust-trust", 0, 0, geo.width, geo.height)
        app.key("Escape")
        time.sleep(.3)
        require(not (project / ".voxy-editor-live").exists(), "dismissed build started the game")
        app.key("Return", ["Control_L"])
        time.sleep(.5)
        app.click(geo.x + 376, geo.y + 416)
        time.sleep(1.)
        app.pixels("rust-cargo", 0, 0, geo.width, geo.height)
        studio = app.win
        app.window("Voxy", child=True, timeout=1200)
        path = project / ".voxy-editor-live" / "status.json"

        def status(check):
            if path.exists():
                value = json.loads(path.read_bytes())
                if value["pid"] != app.proc.pid and check(value):
                    return value
            return None

        app.wait(lambda: status(lambda s: s["panelsReady"]), "compiled game editor")
        app.key("F6")
        app.wait(lambda: status(lambda s: s["playing"] and s["simulationTicks"] > 2), "Play game")
        app.key("p", ["Control_L"])
        paused = app.wait(lambda: status(lambda s: s["playPaused"]), "Pause game")
        tick = paused["simulationTicks"]
        app.key("period", ["Control_L"])
        stepped = app.wait(lambda: status(lambda s: s["simulationTicks"] > tick), "Step game")
        require(stepped["simulationTicks"] == tick + 1 and stepped["playPaused"], "unexpected step")
        delta = stepped["selectedTranslation"][0] - paused["selectedTranslation"][0]
        require(math.isclose(abs(delta), .5 / 60., abs_tol=1e-6), "edited Rust code missing")
        write_json(root / "rust-compiled.json", {"paused": paused, "stepped": stepped})
        app.key("F6")
        app.wait(lambda: status(lambda s: not s["playing"]), "Stop modified game")
        app.request_close()
        app.wait(lambda: app.win not in app.root.query_tree().children, "game editor closed")
        app.win = studio
        app.close()
        print("Rust edit, save, compile and launch passed", tick, delta, flush=True)


def exercise(binary, root, rust_host=False, rust_editor=False):
    root.mkdir(parents=True)
    docs = root / "Documents"
    docs.mkdir()
    game = docs / "My Game"
    scene = game / "main.scene.json"
    x11 = display.Display()
    require(x11.has_extension("XTEST"), "XTEST required")
    with launch(x11, binary, root, "create") as app:
        app.window("Voxy Projects")
        geo = app.win.get_geometry()
        require((geo.width, geo.height) == (976, 650), "unexpected root window size")
        # Exercise template choice in both directions. egui needs a layout
        # pass before its first hit test.
        time.sleep(1)
        app.pixels("chooser", 0, 0, geo.width, geo.height)
        app.click(geo.x + 371, geo.y + 280)
        time.sleep(.3)
        app.click(geo.x + 150, geo.y + 280)
        time.sleep(.3)
        app.click(geo.x + 842, geo.y + 545)
        app.wait(scene.is_file, "new project from the chooser")
        initial = scene.read_bytes()
        before = app.status(lambda _: True, "created")
        app.window("Voxy")
        app.capture("authoring")
        app.key("F6")
        app.status(lambda s: s["playing"] and s["simulationTicks"] >= 2, "play")
        app.key("F6")
        app.status(lambda s: not s["playing"], "stop")
        app.key("d")
        app.status(lambda s: s["objectCount"] == before["objectCount"] + 1, "added")
        app.close()
    require(scene.read_bytes() == initial, "close overwrote the saved project")
    journals = list(game.glob("*.voxy-autosave.json"))
    require(len(journals) == 1, "close lost the latest edit before the autosave timer fired")
    with launch(x11, binary, root, "recover", "--project", game) as app:
        app.status(lambda s: s["objectCount"] == before["objectCount"], "reopened")
        app.window("Voxy")
        app.capture("recovery")
        app.key("F11")
        app.status(lambda s: s["objectCount"] == before["objectCount"] + 1, "recovered")
        app.capture("object")
        app.key("F5")
        app.wait(lambda: not journals[0].exists() and scene.read_bytes() != initial, "scene save")
        app.close()
    with launch(x11, binary, root, "verify", "--project", game / "project.voxy") as app:
        app.status(lambda s: s["objectCount"] == before["objectCount"] + 1, "saved")
        app.window("Voxy")
        app.close()
    require(not journals[0].exists(), "clean shutdown wrote an unnecessary recovery file")
    for scale in [1, 1.25]:
        profiler_hud(x11, binary, root, scale)
    ui_layout(x11, binary, root)
    ui_blank(x11, binary, root)
    inspector_drafts(x11, binary, root)
    import_and_export(x11, binary, root)
    animated_texture_settings(x11, binary, root)
    lighting_settings(x11, binary, root)
    animation_graph(x11, binary, root)
    if rust_host:
        rust_game(x11, binary, root)
    if rust_editor:
        rust_workspace(x11, binary, root)
    open_player_save(x11, binary, root)
    open_quick_saves(x11, binary, root)
    print("passed", root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rust-host", action="store_true",
                        help="also exercise the host-game executable next to the editor")
    parser.add_argument("--rust-editor", action="store_true",
                        help="build and run the editor's trusted embedded Rust starter, offline")
    args = parser.parse_args()
    # XTEST must only run under the virtual display created for this invocation.
    if os.environ.get("VOXY_ISOLATED_XVFB") != "editor-test":
        sys.exit(subprocess.call(["xvfb-run", "-a", "-s", "-screen 0 1920x1080x24",
                                  sys.executable, *sys.argv],
                                 env=dict(os.environ, VOXY_ISOLATED_XVFB="editor-test")))
    exercise(args.binary.resolve(strict=True), args.output.absolute(),
             args.rust_host, args.rust_editor)
