#!/usr/bin/env python3
"""Use AT-SPI to operate the real editor Play and packaged game under isolated X11."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

# Compare rendered copy verbatim, including the spacing in each template.
TRANSITIONS = {
    "fields": ("PODIUM  >", "<  PLAY AGAIN"),
    "sky-relay": ("PODIUM  >", "<  PLAY AGAIN"),
    "river-run": ("LOOKOUT  >", "<   CROSSING"),
    "atelier": ("DETAIL   >", "<   GALLERY"),
}


def exercise(folder, binaries, packages, game, host):
    """Runs inside a disposable desktop with its own session and accessibility bus."""
    from accessibility_fixture import check_render_log
    import dbus
    from Xlib import display
    from test_editor_x11 import Session, require

    bus = dbus.SessionBus()
    obj = bus.get_object("org.a11y.Bus", "/org/a11y/bus")
    props = dbus.Interface(obj, "org.freedesktop.DBus.Properties")
    props.Set("org.a11y.Status", "ScreenReaderEnabled", dbus.Boolean(True))
    require(props.Get("org.a11y.Status", "ScreenReaderEnabled"), "screen reader disabled")
    import pyatspi
    from gi.repository import GLib

    root = pyatspi.Registry.getDesktop(0)
    context = GLib.MainContext.default()
    editor = host == "editor"
    binary = binaries / ("voxy_" + host)
    from accessibility_fixture import create
    command = create(binaries, folder, game, host, packages)

    def controls():
        while context.pending():
            context.iteration(False)
        root.clear_cache()
        for app in root:
            if app is None or app.name != binary.name:
                continue
            for window in app:
                if window is None or window.name != "Voxy UI":
                    continue
                window.clear_cache()
                return [item for item in window if item is not None]
        return None

    trace = []

    def screen(expected, absent=None):
        def check():
            # A scene change can retire a D-Bus object between enumerating it
            # and reading its name. Retry this read against the new tree only.
            try:
                nodes = controls()
                if nodes is None or any(n.name == absent for n in nodes):
                    return None
                matches = [n for n in nodes if n.name == expected and n.getRole() == pyatspi.ROLE_PUSH_BUTTON]
            except GLib.Error as error:
                if "no longer exists" not in error.message and "Unknown object" not in error.message:
                    raise
                return None
            return matches[0] if len(matches) == 1 else None

        node = session.wait(check, "button " + expected, timeout=120)
        trace.append(node.name)
        return node

    def click(node):
        action = node.queryAction()
        matches = [i for i in range(action.nActions) if action.getName(i) == "click"]
        require(len(matches) == 1 and action.doAction(matches[0]), "AT-SPI rejected " + node.name)

    def fields():
        from Xlib import X
        nodes = {item.name: item for item in controls()}
        require("Secret" not in nodes, "hidden button is public")
        locked = nodes["Locked"]
        require(not locked.getState().contains(pyatspi.STATE_ENABLED)
                and "Action" not in locked.get_interfaces(), "disabled action is exposed")
        slider, box, field = (nodes[key] for key in ("Speed", "Music", "Callsign"))
        require((slider.getRole(), box.getRole(), field.getRole()) ==
                (pyatspi.ROLE_SLIDER, pyatspi.ROLE_CHECK_BOX, pyatspi.ROLE_ENTRY),
                "wrong role")
        require(field.description == "Test Callsign", "missing description")
        value = slider.queryValue()
        text = field.queryText()
        require((value.minimumValue, value.currentValue, value.maximumValue) == (0, 2, 10),
                "slider range")
        require(not box.getState().contains(pyatspi.STATE_CHECKED) and text.getText(0, -1) == "Pilot",
                "wrong initial values")

        # Sample the middle of the slider track and the inside of the checkbox
        # outside the caption. Both change from dark to solid white.
        size = session.win.get_geometry()

        def luminance(x, y):
            picture = session.win.get_image(round(size.width*x)-1, round(size.height*y)-1,
                                            3, 3, X.ZPixmap, 0xFFFFFFFF)
            require(picture and len(picture.data) == 36, "incomplete X11 pixels")
            return sum(min(picture.data[i:i+3]) for i in range(0, 36, 4)) // 9

        def glyph_width():
            # Ignore the focus ring. Pilot is visibly wider than Pmt in the
            # packaged font. A selection highlight or blank frame is invalid.
            x, y = int(.2 * size.width), int(.41 * size.height)
            width, height = int(.1 * size.width), int(.04 * size.height)
            image = session.win.get_image(x, y, width, height, X.ZPixmap, 0xFFFFFFFF)
            require(image and len(image.data) == width*height*4, "missing input pixels")
            columns = [i % width for i in range(width*height)
                       if min(image.data[4*i:4*i+3]) > 185]
            return max(columns) - min(columns) + 1 if len(columns) >= 30 else 0

        def samples():
            return [luminance(.25, .248), luminance(.345, .33)]

        def capture(name):
            session.pixels(name, int(.08 * size.width), int(.18 * size.height),
                           int(.34 * size.width), int(.4 * size.height))

        session.wait(lambda: max(samples()) < 120 and glyph_width() >= 25, "unselected pixels")
        original_width = glyph_width()
        initial = samples()
        capture("before")
        value.currentValue = 7.0
        click(box)

        def updated():
            controls()
            box.clear_cache()
            return (value.currentValue == 7.0 and box.getState().contains(pyatspi.STATE_CHECKED)
                    and min(samples()) > 200)

        session.wait(updated, "visible and accessible control updates")
        changed = samples()
        capture("changed")
        # The check mark and the words must remain separately visible.
        # Both the glyphs and the dark background belong inside this band.
        x, y = int(.16 * size.width), int(.314 * size.height)
        width, height = int(.14 * size.width), int(.032 * size.height)
        band = session.win.get_image(x, y, width, height, X.ZPixmap, 0xFFFFFFFF)
        require(band and len(band.data) == width*height*4, "missing checkbox caption pixels")
        values = [min(band.data[i:i+3]) for i in range(0, len(band.data), 4)]
        require(sum(v > 190 for v in values) >= 10 and
                sum(v < 120 for v in values) > len(values) // 2, "unreadable checked caption")

        require(field.queryComponent().grabFocus(), "field focus")

        def focused():
            controls()
            field.clear_cache()
            return field.getState().contains(pyatspi.STATE_FOCUSED)

        session.wait(focused, "AT-SPI focus")
        require(text.addSelection(1, 4), "select part of name")
        session.wait(lambda: tuple(text.getSelection(0)) == (1, 4), "selection")
        session.key("m")
        session.wait(lambda: text.getText(0, -1) == "Pmt", "partial replacement")
        session.wait(updated, "control values persisted after editing")
        session.wait(lambda: original_width * .5 <= glyph_width() < original_width * .9,
                     "field replacement reached the window")
        capture("edited")
        return dict(before=initial, changed=changed, selection=[1, 4], result="Pmt",
                    text_width=[original_width, glyph_width()])

    x11 = display.Display()
    with (folder / "window.log").open("wb") as log, subprocess.Popen(
            command, cwd=folder, stdout=log, stderr=log) as proc:
        try:
            session = Session(x11, proc, None, folder)
            session.window("Voxy", timeout=120)
            if editor:
                session.wait(lambda: controls() == [], "inactive Play")
                session.key("F6")
            forward, back = TRANSITIONS[game]
            forward_node = screen(forward, back)
            field_checks = fields() if game == "fields" else None
            click(forward_node)
            click(screen(back, forward))
            screen(forward, back)
            if editor:
                session.key("F6")
                session.wait(lambda: controls() == [], "Stop must remove game controls")
                session.key("F6")
                screen(forward, back)
            require(proc.poll() is None, "host exited")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            x11.close()
    check_render_log(folder)
    report = dict(host=host, game=game, buttons=trace, clicks=2, stop_and_restart=editor,
                  field_checks=field_checks)
    (folder / "result.json").write_text(json.dumps(report, indent=2) + "\n")
    print(game, host, *trace, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--games", nargs="+", choices=TRANSITIONS, default=list(TRANSITIONS))
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True)
    checks = []
    for game in args.games:
        for host in ("player", "editor"):
            folder = out / f"{game}-{host}"
            folder.mkdir()
            with TemporaryDirectory(prefix="voxy-at-") as private:
                env = os.environ.copy()
                for key in ("DBUS_SESSION_BUS_ADDRESS", "AT_SPI_BUS_ADDRESS", "WAYLAND_DISPLAY",
                            "WAYLAND_SOCKET", "NO_AT_BRIDGE", "XDG_CONFIG_HOME", "XDG_DATA_HOME",
                            "XDG_STATE_HOME", "XDG_CACHE_HOME"):
                    env.pop(key, None)
                env.update(HOME=private, XDG_RUNTIME_DIR=private, GSETTINGS_BACKEND="memory",
                           WINIT_UNIX_BACKEND="x11", WGPU_BACKEND="vulkan", LC_ALL="C.UTF-8")
                # Keep the screen reader setting and synthetic keys off the user's desktop.
                subprocess.run([
                    "xvfb-run", "-a", "-s", "-screen 0 1920x1080x24", "dbus-run-session",
                    "--", sys.executable, "-c",
                    "import sys, pathlib, test_accessibility_linux as qa\n"
                    "qa.exercise(*map(pathlib.Path, sys.argv[1:4]), *sys.argv[4:])",
                    folder, args.bin.resolve(), args.reference.resolve(), game, host,
                ], cwd=Path(__file__).resolve().parent, env=env, check=True, timeout=900)
            checks.append(json.loads((folder / "result.json").read_text()))
    (out / "report.json").write_text(json.dumps(checks, indent=2) + "\n")


if __name__ == "__main__":
    main()
