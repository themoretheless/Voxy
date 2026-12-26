"""Tests for the local hair constructor (tools/hair-constructor/server.py)."""
from __future__ import annotations

import importlib.util
import json
import os
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools/hair-constructor"
SERVER = TOOL / "server.py"
INDEX = TOOL / "index.html"


def load_module():
    spec = importlib.util.spec_from_file_location("hair_constructor_server", SERVER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SCHEMA = [
    {
        "key": "style",
        "group": "Форма",
        "label": "Архетип",
        "kind": "enum",
        "options": ["short-layered", "bob", "soft-waves"],
        "default": "short-layered",
    },
    {
        "key": "hair_length",
        "group": "Форма",
        "label": "Длина",
        "default": 0.5,
        "min": 0.1,
        "max": 1.0,
        "step": 0.01,
        "unit": "×",
    },
    {
        "key": "wave_amplitude",
        "group": "Волна",
        "label": "Амплитуда волны",
        "default": 0.2,
        "min": 0.0,
        "max": 1.0,
        "step": 0.01,
        "unit": "×",
    },
    {
        "key": "curl_radius",
        "group": "Кудри",
        "label": "Радиус кудри",
        "default": 0.4,
        "min": 0.05,
        "max": 1.0,
        "step": 0.01,
        "unit": "×",
    },
    {
        "key": "updo_hold",
        "group": "Укладка",
        "label": "Фиксация укладки",
        "default": 0.0,
        "min": 0.0,
        "max": 1.0,
        "step": 0.05,
        "unit": "×",
    },
]

DEFAULTS = {entry["key"]: entry["default"] for entry in SCHEMA}
LABELS = {
    "sleek-long": {"title": "Гладкие длинные", "description": "Прямые волосы до лопаток."},
    "soft-waves": {"title": "Мягкие волны", "description": "Крупная волна средней длины."},
}


def write_json(path: Path, payload: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


class ServerProcess:
    """Starts the constructor on an ephemeral loopback port and waits for READY."""

    def __init__(
        self,
        workdir: Path,
        schema=None,
        presets=None,
        labels=None,
        max_payload=262144,
        use_default_preset=False,
    ):
        self.root = Path(workdir)
        self.schema = self.root / "hair-controls.json"
        self.use_default_preset = use_default_preset
        self.preset = None if use_default_preset else self.root / "work" / "hair-current.json"
        self.presets_dir = self.root / "presets"
        self.labels = self.root / "labels.json"
        write_json(self.schema, SCHEMA if schema is None else schema)
        self.presets_dir.mkdir(parents=True, exist_ok=True)
        presets = presets or {}
        for name, payload in presets.items():
            write_json(self.presets_dir / f"{name}.json", payload)
        if labels is None:
            write_json(self.labels, LABELS)
        else:
            write_json(self.labels, labels)
        self.max_payload = max_payload
        self.process = None
        self.base = None

    def start(self):
        command = [sys.executable, str(SERVER), "--schema", str(self.schema)]
        if self.preset is not None:
            command += ["--preset", str(self.preset)]
        command += [
            "--presets-dir",
            str(self.presets_dir),
            "--labels",
            str(self.labels),
            "--port",
            "0",
            "--max-payload",
            str(self.max_payload),
        ]
        env = os.environ.copy()
        if self.use_default_preset:
            env["TMPDIR"] = str(self.root)
        self.process = subprocess.Popen(
            command,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            cwd=str(ROOT),
            env=env,
        )
        deadline = time.monotonic() + 15.0
        line = ""
        while time.monotonic() < deadline:
            ready, _, _ = select.select([self.process.stdout], [], [], 0.2)
            if ready:
                line = self.process.stdout.readline()
                if line.startswith("Constructor: "):
                    break
                if not line and self.process.poll() is not None:
                    stderr = self.process.stderr.read()
                    raise RuntimeError(f"server exited early: {stderr}")
            elif self.process.poll() is not None:
                stderr = self.process.stderr.read()
                raise RuntimeError(f"server exited early: {stderr}")
        else:
            self.stop()
            raise RuntimeError("server did not report readiness")
        parts = line.strip().split()
        self.base = parts[1].rstrip(";")
        if not self.base.startswith("http://127.0.0.1:"):
            raise AssertionError(f"unexpected server address: {self.base}")
        self.preset = Path(line.strip().split("; preset: ", 1)[1])
        return self

    def raw_request(self, payload: bytes, timeout: float = 5.0) -> bytes:
        host, _, port = self.base.removeprefix("http://").partition(":")
        with socket.create_connection((host, int(port)), timeout=timeout) as connection:
            connection.sendall(payload)
            chunks = []
            while True:
                try:
                    chunk = connection.recv(4096)
                except socket.timeout:
                    break
                if not chunk:
                    break
                chunks.append(chunk)
        return b"".join(chunks)

    def stop(self):
        if self.process is not None and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=5)
        if self.process is not None:
            for stream in (self.process.stdout, self.process.stderr):
                if stream is not None:
                    stream.close()

    def request(self, method, path, body=None, headers=None, raw=False, timeout=10):
        if body is None:
            data = None
        elif raw:
            data = body
        else:
            data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        request_headers = {}
        if data is not None:
            request_headers["Content-Type"] = "application/json"
        request_headers.update(headers or {})
        request = urllib.request.Request(
            self.base + path, data=data, method=method, headers=request_headers
        )
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return response.status, dict(response.headers), response.read()
        except urllib.error.HTTPError as error:
            payload = error.read()
            error.close()
            return error.code, dict(error.headers), payload

    def json(self, method, path, body=None, headers=None, raw=False):
        status, response_headers, payload = self.request(
            method, path, body, headers, raw=raw
        )
        return status, response_headers, json.loads(payload.decode("utf-8"))


class UnitTests(unittest.TestCase):
    def setUp(self):
        self.module = load_module()
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)

    def test_schema_load_accepts_contract_shape(self):
        path = self.root / "schema.json"
        write_json(path, SCHEMA)
        schema = self.module.load_schema(path)
        self.assertEqual([entry["key"] for entry in schema], [e["key"] for e in SCHEMA])
        self.assertEqual(schema[0]["kind"], "enum")
        self.assertEqual(schema[0]["options"], ["short-layered", "bob", "soft-waves"])
        self.assertTrue(all(entry["step"] > 0 for entry in schema if entry["kind"] == "number"))
        self.assertTrue(all("unit" in entry for entry in schema))

    def test_schema_rejects_malformed_entries(self):
        numeric = SCHEMA[1]
        cases = {
            "not-list": {},
            "empty": [],
            "duplicate": [SCHEMA[0], SCHEMA[0]],
            "missing-label": [{k: v for k, v in SCHEMA[0].items() if k != "label"}],
            "empty-key": [{**SCHEMA[0], "key": " "}],
            "min-gt-max": [{**numeric, "min": 2.0, "max": 1.0, "default": 1.5}],
            "default-outside": [{**numeric, "default": 5.0}],
            "bool-default": [{**numeric, "default": True}],
            "bad-step": [{**numeric, "step": 0}],
            "bad-unit": [{**numeric, "unit": 3}],
            "bad-kind": [{**SCHEMA[0], "kind": "color"}],
            "enum-no-options": [{"key": "style", "group": "Форма", "label": "Архетип", "kind": "enum", "default": "bob"}],
            "enum-empty-options": [{"key": "style", "group": "Форма", "label": "Архетип", "kind": "enum", "default": "bob", "options": []}],
            "enum-bad-default": [{"key": "style", "group": "Форма", "label": "Архетип", "kind": "enum", "default": "nope", "options": ["bob"]}],
            "enum-dup-options": [{"key": "style", "group": "Форма", "label": "Архетип", "kind": "enum", "default": "bob", "options": ["bob", "bob"]}],
            "enum-non-string-option": [{"key": "style", "group": "Форма", "label": "Архетип", "kind": "enum", "default": "bob", "options": ["bob", 3]}],
        }
        for name, payload in cases.items():
            path = self.root / f"bad-{name}.json"
            write_json(path, payload)
            with self.subTest(case=name), self.assertRaises(ValueError):
                self.module.load_schema(path)

    def test_validate_payload_fills_defaults_and_rejects_invalid_values(self):
        validate = self.module.validate_payload
        self.assertEqual(validate({}, SCHEMA), DEFAULTS)
        self.assertEqual(
            validate({"hair_length": 1, "updo_hold": 0.5}, SCHEMA),
            {**DEFAULTS, "hair_length": 1, "updo_hold": 0.5},
        )
        self.assertEqual(validate({"style": "bob"}, SCHEMA)["style"], "bob")
        self.assertEqual(validate({"hair_length": 0.1}, SCHEMA)["hair_length"], 0.1)
        self.assertEqual(validate({"hair_length": 1.0}, SCHEMA)["hair_length"], 1.0)
        invalid = [
            {"unknown": 1},
            {"style": "nope"},
            {"style": 1},
            {"style": None},
            {"hair_length": True},
            {"hair_length": "0.5"},
            {"hair_length": None},
            {"hair_length": 0.09},
            {"hair_length": 1.01},
            {"hair_length": float("nan")},
            {"hair_length": float("inf")},
            [],
            "text",
            None,
        ]
        for payload in invalid:
            name = repr(payload)
            with self.subTest(payload=name):
                with self.assertRaises(ValueError) as raised:
                    validate(payload, SCHEMA)
                if isinstance(payload, dict) and set(payload) & set(DEFAULTS):
                    self.assertIsInstance(raised.exception, self.module.ValidationError)
                    self.assertIn(next(iter(set(payload) & set(DEFAULTS))), str(raised.exception))

    def test_labels_load_and_validation(self):
        valid = self.root / "labels.json"
        write_json(valid, LABELS)
        labels = self.module.load_labels(valid)
        self.assertEqual(labels["soft-waves"]["title"], "Мягкие волны")
        self.assertEqual(self.module.load_labels(self.root / "missing.json"), {})
        for name, payload in {
            "list": [],
            "bad-id": {"Bad Id": {"title": "x"}},
            "non-string": {"sleek-long": {"title": 3}},
        }.items():
            path = self.root / f"labels-{name}.json"
            write_json(path, payload)
            with self.subTest(case=name), self.assertRaises(ValueError):
                self.module.load_labels(path)

    def test_finite_number_rejects_huge_integers_and_non_numbers(self):
        finite = self.module._finite_number
        self.assertTrue(finite(0))
        self.assertTrue(finite(10**15))
        self.assertTrue(finite(0.5))
        self.assertFalse(finite(10**400))
        self.assertFalse(finite(-(10**400)))
        self.assertFalse(finite(True))
        self.assertFalse(finite("1"))
        self.assertFalse(finite(None))
        self.assertFalse(finite(float("inf")))
        self.assertFalse(finite(float("nan")))
        with self.assertRaises(ValueError) as raised:
            self.module.validate_payload({"hair_length": 10**400}, SCHEMA)
        self.assertIsInstance(raised.exception, self.module.ValidationError)
        self.assertEqual(raised.exception.field, "hair_length")

    def test_labels_reject_trailing_newline_identifier(self):
        path = self.root / "labels-newline.json"
        write_json(path, {"sleek-long\n": {"title": "x"}})
        with self.assertRaises(ValueError):
            self.module.load_labels(path)

    def test_atomic_write_temp_prefix_matches_documented_pattern(self):
        target = self.root / "preset.json"
        calls = []
        original = self.module.tempfile.mkstemp

        def recording(*args, **kwargs):
            calls.append((kwargs.get("prefix"), kwargs.get("suffix")))
            return original(*args, **kwargs)

        self.module.tempfile.mkstemp = recording
        try:
            self.module.atomic_write_json(target, {"a": 1})
        finally:
            self.module.tempfile.mkstemp = original
        self.assertEqual(calls, [(".preset.json.", ".tmp")])
        self.assertEqual([p.name for p in target.parent.iterdir()], ["preset.json"])

    def test_atomic_write_replaces_and_leaves_no_temporary_files(self):
        target = self.root / "nested" / "preset.json"
        self.module.atomic_write_json(target, {"a": 1})
        self.assertEqual(json.loads(target.read_text(encoding="utf-8")), {"a": 1})
        self.module.atomic_write_json(target, {"a": 2, "b": 3})
        self.assertEqual(json.loads(target.read_text(encoding="utf-8")), {"a": 2, "b": 3})
        self.assertEqual([p.name for p in target.parent.iterdir()], ["preset.json"])
        self.assertTrue(target.read_text(encoding="utf-8").endswith("\n"))

    def test_preset_id_contract(self):
        pattern = self.module.PRESET_ID
        for accepted in ("sleek-long", "soft_waves", "a", "style-2"):
            self.assertRegex(accepted, pattern)
        for rejected in (
            "",
            "Upper",
            "has space",
            "../evil",
            "a/b",
            "-dash",
            "x" * 49,
            "abc\n",
            "sleek-long\n",
            "abc\r\n",
            "abc\nxyz",
        ):
            self.assertNotRegex(rejected, pattern)


class ServerTests(unittest.TestCase):
    def setUp(self):
        self.tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tempdir.cleanup)
        self.root = Path(self.tempdir.name)
        self.server = ServerProcess(
            self.root,
            presets={
                "sleek-long": {"hair_length": 0.9, "wave_amplitude": 0.0},
                "soft-waves": {
                    "hair_length": 0.65,
                    "wave_amplitude": 0.55,
                    "curl_radius": 0.35,
                    "updo_hold": 0.0,
                },
            },
        )
        self.server.start()
        self.addCleanup(self.server.stop)

    def test_static_ui_is_self_contained_and_has_expected_controls(self):
        status, headers, payload = self.server.request("GET", "/")
        self.assertEqual(status, 200)
        html = payload.decode("utf-8")
        self.assertIn("text/html", headers["Content-Type"])
        self.assertIn("default-src 'self'", headers["Content-Security-Policy"])
        for marker in (
            'id="search"',
            'id="presets"',
            'id="reset"',
            'id="save-preset"',
            'id="export"',
            'id="import"',
            'id="file"',
            'id="error"',
            'id="groups"',
            'id="save-dialog"',
            'id="preset-id"',
        ):
            self.assertIn(marker, html)
        self.assertIn('type="range"', html)
        self.assertIn('type="number"', html)
        self.assertIn("buildSelectRow", html)
        self.assertIn("optionLabel", html)
        self.assertIn("Короткая слоистая", html)
        self.assertIn("Авто (по стилю)", html)
        self.assertIn("Коса-рыбка", html)
        self.assertIn("Два пучка", html)
        self.assertIn("Французская коса", html)
        self.assertIn("Голландская коса", html)
        self.assertIn("Коса-пучок", html)
        self.assertIn("Полусобранный пучок", html)
        self.assertIn("Шиньон", html)
        self.assertIn("clearErrorIfClean", html)
        self.assertIn("renderGroup", html)
        self.assertIn("Сбросить группу", html)
        self.assertIn("loadPreset", html)
        self.assertIn("savePresetToLibrary", html)
        self.assertNotRegex(html, r"https?://")
        self.assertNotRegex(html, r"<script[^>]+src=")
        self.assertNotRegex(html, r"<link[^>]+href=")
        self.assertNotIn("@import", html)
        # The on-disk UI matches what the server serves.
        self.assertEqual(html, INDEX.read_text(encoding="utf-8"))

    def test_ui_script_parses_with_node_when_available(self):
        node = shutil.which("node")
        if node is None:
            self.skipTest("node not installed")
        html = INDEX.read_text(encoding="utf-8")
        script = html.split("<script>", 1)[1].split("</script>", 1)[0]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "index.js"
            path.write_text(script, encoding="utf-8")
            result = subprocess.run(
                [node, "--check", str(path)], capture_output=True, text=True, timeout=30
            )
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_initial_preset_defaults_created_atomically(self):
        self.assertTrue(self.server.preset.exists())
        self.assertEqual(json.loads(self.server.preset.read_text(encoding="utf-8")), DEFAULTS)
        status, _, preset = self.server.json("GET", "/preset")
        self.assertEqual(status, 200)
        self.assertEqual(preset, DEFAULTS)
        status, _, info = self.server.json("GET", "/status")
        self.assertEqual(status, 200)
        self.assertEqual(info["schema_parameters"], len(SCHEMA))
        self.assertEqual(info["presets"], 2)

    def test_schema_endpoint_matches_asset_contract(self):
        status, headers, payload = self.server.request("GET", "/schema")
        self.assertEqual(status, 200)
        self.assertIn("application/json", headers["Content-Type"])
        schema = json.loads(payload.decode("utf-8"))
        self.assertEqual([entry["key"] for entry in schema], [e["key"] for e in SCHEMA])
        self.assertEqual(schema[0]["kind"], "enum")
        self.assertIn("options", schema[0])
        self.assertIn("default", schema[0])
        for entry in schema:
            for field in ("key", "group", "label", "default"):
                self.assertIn(field, entry)
        self.assertIn("min", schema[1])
        self.assertIn("max", schema[1])
        self.assertIn("step", schema[1])
        self.assertIn("unit", schema[0])

    def test_post_preset_validates_persists_and_returns_normalized_values(self):
        status, _, saved = self.server.json(
            "POST", "/preset", {"hair_length": 0.8, "updo_hold": 1.0}
        )
        self.assertEqual(status, 200)
        expected = {**DEFAULTS, "hair_length": 0.8, "updo_hold": 1.0}
        self.assertEqual(saved, expected)
        self.assertEqual(json.loads(self.server.preset.read_text(encoding="utf-8")), expected)
        self.assertEqual(self.server.json("GET", "/preset")[2], expected)
        leftovers = [p.name for p in self.server.preset.parent.iterdir() if p.name != "hair-current.json"]
        self.assertEqual(leftovers, [])

    def test_invalid_payloads_are_rejected_without_touching_live_preset(self):
        valid = {**DEFAULTS, "hair_length": 0.7}
        self.assertEqual(self.server.json("POST", "/preset", valid)[0], 200)
        before = self.server.preset.read_bytes()
        cases = [
            {"unknown": 1},
            {"hair_length": 0.05},
            {"hair_length": 5},
            {"hair_length": True},
            {"hair_length": "0.5"},
            {"hair_length": None},
            {"hair_length": float("nan")},
            [],
            "text",
        ]
        for payload in cases:
            with self.subTest(payload=repr(payload)):
                status, _, error = self.server.json("POST", "/preset", payload)
                self.assertEqual(status, 400)
                self.assertIn("error", error)
                self.assertEqual(self.server.preset.read_bytes(), before)
        # Raw malformed JSON and non-finite literals.
        for raw in (b"", b"{", b'{"hair_length": NaN}', b'{"hair_length": Infinity}', b"\xff"):
            with self.subTest(raw=raw):
                status, _, _ = self.server.request(
                    "POST", "/preset", raw, {"Content-Type": "application/json"}, raw=True
                )
                self.assertEqual(status, 400)
                self.assertEqual(self.server.preset.read_bytes(), before)
        # A later valid write still works and clears the earlier validation state.
        status, _, saved = self.server.json("POST", "/preset", {"hair_length": 0.6})
        self.assertEqual(status, 200)
        self.assertEqual(saved["hair_length"], 0.6)
        self.assertEqual(saved["wave_amplitude"], DEFAULTS["wave_amplitude"])

    def test_huge_integer_payload_rejected_as_400(self):
        before = self.server.preset.read_bytes()
        raw = b'{"hair_length": ' + b"9" * 401 + b"}"
        status, _, error = self.server.json("POST", "/preset", raw, raw=True)
        self.assertEqual(status, 400)
        self.assertEqual(error.get("field"), "hair_length")
        self.assertIn("Недопустимое значение", error["error"])
        self.assertEqual(self.server.preset.read_bytes(), before)
        status, _, error = self.server.json("POST", "/presets/huge", raw, raw=True)
        self.assertEqual(status, 400)
        self.assertFalse((self.server.presets_dir / "huge.json").exists())
        self.assertEqual(self.server.json("POST", "/preset", {"hair_length": 0.5})[0], 200)

    def test_trailing_newline_preset_id_is_rejected(self):
        before = sorted(p.name for p in self.server.presets_dir.iterdir())
        for method in ("GET", "POST"):
            with self.subTest(method=method):
                body = None if method == "GET" else {"hair_length": 0.5}
                status, _, _ = self.server.json(method, "/presets/abc%0A", body)
                self.assertIn(status, (400, 404))
                status, _, _ = self.server.json(method, "/presets/sleek-long%0A", body)
                self.assertIn(status, (400, 404))
        self.assertEqual(sorted(p.name for p in self.server.presets_dir.iterdir()), before)
        self.assertFalse((self.server.presets_dir / "abc\n.json").exists())

    def test_long_path_returns_414(self):
        long_path = "/" + "a" * 600
        status, _, error = self.server.json("GET", long_path)
        self.assertEqual(status, 414)
        self.assertIn("512", error["error"])
        status, _, error = self.server.json("POST", "/presets/" + "a" * 600, {"hair_length": 0.5})
        self.assertEqual(status, 414)
        status, _, _ = self.server.json("GET", "/schema")
        self.assertEqual(status, 200)

    def test_validation_error_names_offending_field(self):
        for payload, field in (
            ({"hair_length": 99}, "hair_length"),
            ({"unknown_key": 1}, "unknown_key"),
            ({"updo_hold": "x"}, "updo_hold"),
            ({"style": "mohawk"}, "style"),
            ({"style": 3}, "style"),
        ):
            with self.subTest(payload=payload):
                status, _, error = self.server.json("POST", "/preset", payload)
                self.assertEqual(status, 400)
                self.assertEqual(error.get("field"), field)

    def test_content_type_and_method_guards(self):
        status, _, _ = self.server.request(
            "POST", "/preset", b'{"hair_length": 0.5}', {"Content-Type": "text/plain"}, raw=True
        )
        self.assertEqual(status, 415)
        status, _, _ = self.server.request(
            "POST", "/preset", b'{"hair_length": 0.5}', {"Content-Type": "application/json; charset=utf-8"}, raw=True
        )
        self.assertEqual(status, 200)
        status, _, _ = self.server.request("PUT", "/preset", {"hair_length": 0.5})
        self.assertEqual(status, 405)
        status, _, _ = self.server.request("DELETE", "/preset")
        self.assertEqual(status, 405)
        status, _, _ = self.server.json("GET", "/missing")
        self.assertEqual(status, 404)
        status, _, _ = self.server.json("POST", "/missing", {})
        self.assertEqual(status, 404)

    def test_loopback_host_and_origin_guards(self):
        port = int(self.server.base.rsplit(":", 1)[1])
        other_port = 1 if port != 1 else 2
        status, _, error = self.server.json(
            "GET", "/schema", headers={"Host": "evil.example"}
        )
        self.assertEqual(status, 403)
        self.assertIn("loopback", error["error"].lower())
        status, _, error = self.server.json(
            "POST", "/preset", {"hair_length": 0.5}, headers={"Origin": "http://evil.example"}
        )
        self.assertEqual(status, 403)
        for host in (f"localhost:{port}", f"127.0.0.1:{port}", "localhost", "127.0.0.1"):
            with self.subTest(host=host):
                status, _, _ = self.server.json("GET", "/schema", headers={"Host": host})
                self.assertEqual(status, 200)
        for host, expected in (
            (f"127.0.0.1:{other_port}", 403),
            ("localhost:9999", 403),
            ("127.0.0.1:abc", 400),
            ("127.0.0.1:", 400),
            ("evil.example:80", 403),
            ("127.0.0.1.evil.example", 403),
        ):
            with self.subTest(host=host):
                status, _, _ = self.server.json("GET", "/schema", headers={"Host": host})
                self.assertEqual(status, expected)
        # Missing Host header: HTTP/1.0 request without Host is rejected.
        response = self.server.raw_request(b"GET /schema HTTP/1.0\r\n\r\n")
        self.assertIn(b" 400 ", response.split(b"\r\n", 1)[0] + b" ")
        self.assertIn("Host".encode("utf-8"), response)
        # POST without Host must be closed rather than desynchronizing a body.
        response = self.server.raw_request(
            b"POST /preset HTTP/1.0\r\nContent-Type: application/json\r\n"
            b"Content-Length: 17\r\n\r\n{\"hair_length\":0.5}"
        )
        self.assertIn(b" 400 ", response.split(b"\r\n", 1)[0] + b" ")
        for origin in (
            self.server.base,
            f"http://localhost:{port}",
            f"http://127.0.0.1:{port}",
        ):
            with self.subTest(origin=origin):
                status, _, _ = self.server.json(
                    "POST", "/preset", {"hair_length": 0.5}, headers={"Origin": origin}
                )
                self.assertEqual(status, 200)
        for bad_origin in (
            "http://127.0.0.1.evil.example",
            "https://localhost:8792",
            "https://127.0.0.1:" + str(port),
            "null",
            "http://localhost",
            f"http://127.0.0.1:{other_port}",
            "http://localhost:9999",
            f"http://user@127.0.0.1:{port}",
            f"http://127.0.0.1:{port}/evil",
        ):
            with self.subTest(origin=bad_origin):
                status, _, _ = self.server.json(
                    "POST", "/preset", {"hair_length": 0.5}, headers={"Origin": bad_origin}
                )
                self.assertEqual(status, 403)

    def test_preset_library_listing_loading_and_metadata(self):
        status, _, data = self.server.json("GET", "/presets")
        self.assertEqual(status, 200)
        self.assertEqual([item["id"] for item in data["presets"]], ["sleek-long", "soft-waves"])
        self.assertEqual(data["errors"], [])
        by_id = {item["id"]: item for item in data["presets"]}
        self.assertEqual(by_id["sleek-long"]["title"], "Гладкие длинные")
        self.assertEqual(by_id["soft-waves"]["parameters"]["wave_amplitude"], 0.55)
        self.assertEqual(by_id["sleek-long"]["parameters"]["curl_radius"], 0.4)
        status, _, preset = self.server.json("GET", "/presets/soft-waves")
        self.assertEqual(status, 200)
        self.assertEqual(preset["hair_length"], 0.65)
        self.assertEqual(self.server.json("GET", "/presets/missing")[0], 404)
        self.assertIn(self.server.json("GET", "/presets/BadId")[0], (400, 404))
        self.assertIn(self.server.json("GET", "/presets/..%2Fevil")[0], (400, 404))

    def test_save_preset_to_library_is_atomic_and_validated(self):
        payload = {**DEFAULTS, "hair_length": 0.33, "curl_radius": 0.66}
        status, _, saved = self.server.json("POST", "/presets/my-style", payload)
        self.assertEqual(status, 200)
        self.assertEqual(saved["hair_length"], 0.33)
        path = self.server.presets_dir / "my-style.json"
        self.assertTrue(path.exists())
        self.assertEqual(json.loads(path.read_text(encoding="utf-8")), saved)
        self.assertEqual(list(path.parent.glob(".*.tmp")), [])
        status, _, data = self.server.json("GET", "/presets")
        ids = [item["id"] for item in data["presets"]]
        self.assertIn("my-style", ids)
        self.assertEqual(data["errors"], [])
        entry = next(item for item in data["presets"] if item["id"] == "my-style")
        self.assertEqual(entry["title"], "My style")
        self.assertEqual(entry["description"], "")
        # Overwrite with a partial payload (missing keys default).
        status, _, saved = self.server.json("POST", "/presets/my-style", {"hair_length": 0.44})
        self.assertEqual(status, 200)
        self.assertEqual(saved["hair_length"], 0.44)
        self.assertEqual(saved["wave_amplitude"], DEFAULTS["wave_amplitude"])
        # Invalid payloads and identifiers never create files.
        before = path.read_bytes()
        self.assertEqual(self.server.json("POST", "/presets/my-style", {"hair_length": 9})[0], 400)
        self.assertEqual(self.server.json("POST", "/presets/other", {"nope": 1})[0], 400)
        self.assertFalse((self.server.presets_dir / "other.json").exists())
        for bad in ("Bad", "has space", "a/b", "..", "-lead", "x" * 49):
            with self.subTest(preset_id=bad):
                status, _, _ = self.server.json(
                    "POST", "/presets/" + urllib.parse.quote(bad, safe=""), payload
                )
                self.assertIn(status, (400, 404))
        self.assertEqual(path.read_bytes(), before)
        self.assertEqual(sorted(p.name for p in path.parent.iterdir() if p.name.startswith(".")), [])

    def test_invalid_library_file_is_reported_but_does_not_break_other_presets(self):
        (self.server.presets_dir / "broken.json").write_text("{not json", encoding="utf-8")
        write_json(self.server.presets_dir / "out-of-range.json", {"hair_length": 4.0})
        status, _, data = self.server.json("GET", "/presets")
        self.assertEqual(status, 200)
        ids = [item["id"] for item in data["presets"]]
        self.assertEqual(ids, ["sleek-long", "soft-waves"])
        errors = {item["id"]: item["error"] for item in data["errors"]}
        self.assertEqual(set(errors), {"broken", "out-of-range"})
        self.assertEqual(self.server.json("GET", "/presets/broken")[0], 400)
        self.assertEqual(self.server.json("GET", "/presets/out-of-range")[0], 400)

    def test_corrupt_live_preset_is_reported_and_can_be_replaced(self):
        self.server.preset.write_text("{broken", encoding="utf-8")
        status, _, error = self.server.json("GET", "/preset")
        self.assertEqual(status, 400)
        self.assertIn("повреждён", error["error"].lower())
        status, _, saved = self.server.json("POST", "/preset", {"hair_length": 0.55})
        self.assertEqual(status, 200)
        self.assertEqual(self.server.json("GET", "/preset")[2]["hair_length"], 0.55)

    def test_concurrent_writes_and_reads_keep_preset_valid(self):
        stop = threading.Event()
        read_errors = []

        def reader():
            while not stop.is_set():
                try:
                    status, _, preset = self.server.json("GET", "/preset")
                    if status != 200 or set(preset) != set(DEFAULTS):
                        read_errors.append(f"bad read: {status} {preset}")
                    raw = json.loads(self.server.preset.read_text(encoding="utf-8"))
                    if set(raw) != set(DEFAULTS):
                        read_errors.append(f"bad file: {raw}")
                except Exception as error:  # noqa: BLE001 - reported to the test
                    read_errors.append(repr(error))

        threads = [threading.Thread(target=reader)]
        threads[0].start()
        failures = []

        def writer(index):
            try:
                for step in range(12):
                    value = 0.1 + 0.05 * ((index + step) % 17)
                    status, _, saved = self.server.json(
                        "POST", "/preset", {"hair_length": value, "updo_hold": step / 12}
                    )
                    if status != 200 or saved["hair_length"] != value:
                        failures.append((index, step, status, saved))
                    if step % 4 == 0:
                        status, _, _ = self.server.json("POST", "/preset", {"hair_length": 99})
                        if status != 400:
                            failures.append((index, step, "invalid", status))
            except Exception as error:  # noqa: BLE001
                failures.append(repr(error))

        workers = [threading.Thread(target=writer, args=(i,)) for i in range(5)]
        for worker in workers:
            worker.start()
        for worker in workers:
            worker.join()
        stop.set()
        threads[0].join()
        self.assertEqual(failures, [])
        self.assertEqual(read_errors, [])
        final = json.loads(self.server.preset.read_text(encoding="utf-8"))
        self.assertEqual(set(final), set(DEFAULTS))
        for key in DEFAULTS:
            if key == "style":
                self.assertIn(final[key], SCHEMA[0]["options"])
            else:
                self.assertTrue(0.1 <= final[key] <= 1.0)
        self.assertEqual(sorted(p.name for p in self.server.preset.parent.iterdir()), ["hair-current.json"])

    def test_oversized_payload_rejected(self):
        status, _, error = self.server.json(
            "POST", "/preset", {"hair_length": 0.5, "padding": "x" * (262144 + 10)}
        )
        # The JSON exceeds the default limit even before unknown-key validation.
        self.assertEqual(status, 413)
        self.assertIn("262144", error["error"])
        status, _, _ = self.server.json("POST", "/preset", {"hair_length": 0.5})
        self.assertEqual(status, 200)

    def test_write_failure_preserves_previous_preset(self):
        if os.geteuid() == 0:
            self.skipTest("root ignores directory write permissions")
        valid = self.server.json("POST", "/preset", {"hair_length": 0.61})[2]
        before = self.server.preset.read_bytes()
        self.server.preset.parent.chmod(0o500)
        try:
            status, _, error = self.server.json("POST", "/preset", {"hair_length": 0.62})
        finally:
            self.server.preset.parent.chmod(0o700)
        self.assertEqual(status, 500)
        self.assertIn("error", error)
        self.assertEqual(self.server.preset.read_bytes(), before)
        self.assertEqual(self.server.json("GET", "/preset")[2], valid)
        self.assertEqual(sorted(p.name for p in self.server.preset.parent.iterdir()), ["hair-current.json"])


class DefaultPresetTests(unittest.TestCase):
    def test_default_preset_path_is_outside_repository(self):
        module = load_module()
        tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(tempdir.cleanup)
        expected = Path(tempdir.name) / "voxy-hair-current.json"
        # Unit check: the parsed default resolves to the system temp directory.
        parsed = module.parse_args([])
        self.assertEqual(parsed.preset.name, "voxy-hair-current.json")
        self.assertFalse(parsed.preset.resolve().is_relative_to(ROOT))
        self.assertTrue(
            parsed.preset.resolve().is_relative_to(Path(tempfile.gettempdir()).resolve())
        )
        repo_live = ROOT / "assets/characters/hair-current.json"
        had_repo_live = repo_live.exists()
        server = ServerProcess(Path(tempdir.name), use_default_preset=True).start()
        self.addCleanup(server.stop)
        self.assertEqual(server.preset.resolve(), expected.resolve())
        self.assertTrue(server.preset.is_file())
        self.assertEqual(server.json("GET", "/preset")[2], DEFAULTS)
        if not had_repo_live:
            self.assertFalse(repo_live.exists())


class ExampleArgTests(unittest.TestCase):
    """CLI argument handling of the native preview example (before any window is opened)."""

    def example_binary(self) -> Path | None:
        source = ROOT / "crates/voxy_app/examples/hair_constructor.rs"
        candidates = [
            ROOT / "target/debug/examples/hair_constructor",
            ROOT / "target/release/examples/hair_constructor",
        ]
        existing = [path for path in candidates if path.is_file()]
        if not existing:
            return None
        newest = max(existing, key=lambda path: path.stat().st_mtime)
        if newest.stat().st_mtime < source.stat().st_mtime:
            return None
        return newest

    def run_example(self, *args):
        binary = self.example_binary()
        if binary is None:
            self.skipTest("hair_constructor example binary is missing or stale; build it first")
        return subprocess.run(
            [str(binary), *args], cwd=str(ROOT), capture_output=True, text=True, timeout=30
        )

    def test_help_prints_usage_and_exits_zero(self):
        result = self.run_example("--help")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("usage: hair_constructor", result.stdout)

    def test_preset_without_value_is_a_clear_error(self):
        for args in (("--preset",), ("--preset", "--other"), ("--bogus",), ("a", "b")):
            with self.subTest(args=args):
                result = self.run_example(*args)
                self.assertNotEqual(result.returncode, 0)
                self.assertTrue(
                    "requires a path" in result.stderr
                    or "unknown argument" in result.stderr
                    or "unexpected argument" in result.stderr,
                    result.stderr,
                )


class SmallLimitTests(unittest.TestCase):
    def test_custom_payload_bound_is_enforced(self):
        tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(tempdir.cleanup)
        server = ServerProcess(Path(tempdir.name), max_payload=1024).start()
        self.addCleanup(server.stop)
        status, _, _ = server.json("POST", "/preset", {"hair_length": 0.5})
        self.assertEqual(status, 200)
        payload = {"hair_length": 0.5, "x": "y" * 1200}
        status, _, error = server.json("POST", "/preset", payload)
        self.assertEqual(status, 413)
        self.assertIn("1024", error["error"])
        self.assertEqual(server.json("GET", "/preset")[2]["hair_length"], 0.5)


class RealAssetsTests(unittest.TestCase):
    """Integration with the committed schema/presets once task-173 assets exist."""

    def test_repo_hair_assets_validate_through_server(self):
        schema_path = ROOT / "assets/characters/hair-controls.json"
        presets_dir = ROOT / "assets/characters/hair-presets"
        if not schema_path.exists() or not presets_dir.is_dir():
            self.skipTest("hair assets not present yet")
        tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(tempdir.cleanup)
        root = Path(tempdir.name)
        server = ServerProcess(root, labels=None)
        # Point the server at the real assets while keeping the live preset in tmp.
        server.schema = schema_path
        server.presets_dir = presets_dir
        server.labels = TOOL / "preset-labels.json"
        server.start()
        self.addCleanup(server.stop)
        status, _, data = server.json("GET", "/presets")
        self.assertEqual(status, 200)
        self.assertEqual(data["errors"], [])
        self.assertGreaterEqual(len(data["presets"]), 10)
        schema = server.json("GET", "/schema")[2]
        keys = {entry["key"] for entry in schema}
        for preset in data["presets"]:
            with self.subTest(preset=preset["id"]):
                self.assertEqual(set(preset["parameters"]), keys)
                self.assertTrue(preset["title"])
                self.assertTrue(preset["description"])
        status, _, live = server.json("GET", "/preset")
        self.assertEqual(status, 200)
        self.assertEqual(set(live), keys)


if __name__ == "__main__":
    unittest.main()
