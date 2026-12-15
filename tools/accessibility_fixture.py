"""Isolated test game with labelled values, a partial font, hidden and disabled controls."""
import subprocess

def extend(project):
    import copy
    import json
    path = project / "main.scene.json"
    document = json.loads(path.read_text())
    items = document["objects"]
    prefab = next(node for node in items if node["id"] == "reset")
    for index, (name, role, enabled, hidden) in enumerate((
            ("Speed", "slider", True, False),
            ("Music", "checkbox", True, False),
            ("Callsign", "text_input", True, False),
            ("Locked", "button", False, False),
            ("Secret", "button", True, True))):
        item = copy.deepcopy(prefab)
        item.update(id="qa-" + name.lower(), name=name)
        components = item["components"]
        control = components["game.ui-element.v1"]
        control.update(origin=[0.1, 0.2 + index * 0.1], size=[0.3, 0.06], enabled=enabled)
        if role != "button":
            control.pop("action")
        control["text"]["content"] = name
        components["game.ui-accessibility.v1"] = dict(role=role, label=name,
                                                        description="Test " + name, hidden=hidden)
        if role == "slider":
            components["game.ui-control.v1"] = dict(kind=role, value=2.0, step=1.0, max=10.0)
        if role == "checkbox":
            components["game.ui-control.v1"] = dict(kind=role, checked=False)
        if role == "text_input":
            components["game.ui-text-input.v1"] = dict(text="Pilot", max_bytes=4096)
            control["text"]["content"] = "Pilot"
        items.append(item)
    path.write_text(json.dumps(document, indent=2))


def create(binaries, folder, game, host, reference=None):
    editor = binaries / "voxy_editor"
    if game != "fields" and host == "player" and reference is not None:
        return [binaries / "voxy_player", reference / game / "game.vpak",
                "--width", "1024", "--height", "768"]
    project = folder / "project"
    template = "sky-relay" if game == "fields" else game
    subprocess.run([editor, "--create-project", project, "QA", "--template", template],
                   cwd=folder, timeout=120, check=True)
    if game == "fields":
        extend(project)
    if host == "editor":
        return [editor, "--project", project]
    package = folder / "game.vpak"
    subprocess.run([editor, "--build-project", project / "project.voxy", package],
                   cwd=folder, check=True, timeout=120)
    return [binaries / "voxy_player", package, "--width", "1024", "--height", "768"]


def check_render_log(folder):
    rows = (folder / "window.log").read_text(errors="replace").splitlines()
    faults = ("GAME UI RUNTIME FRAME", "GAME UI publication retained", "UI text overlay unavailable",
              "GAME UI TEXT OVERLAY", "panicked at", "voxy_player error")
    errors = [line for line in rows if any(reason in line for reason in faults)]
    if errors:
        raise RuntimeError(f"{len(errors)} rendering failures in {folder.name} including {errors[0]}")
