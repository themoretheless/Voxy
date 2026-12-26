#!/usr/bin/env python3
"""Local hairstyle constructor; atomic JSON updates consumed by the native preview.

The server binds loopback only, validates every parameter against
``assets/characters/hair-controls.json`` and writes the live preset atomically
(temp file + fsync + rename), so the native preview never observes a partial JSON
document. It has no third-party dependencies.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_SCHEMA = ROOT / "assets/characters/hair-controls.json"
# Live preset lives outside the repository by default so simply running the
# constructor never leaves an untracked file in assets/characters/. The example
# resolves the same temp-directory path via std::env::temp_dir().
DEFAULT_PRESET = Path(tempfile.gettempdir()) / "voxy-hair-current.json"
DEFAULT_PRESETS_DIR = ROOT / "assets/characters/hair-presets"
DEFAULT_LABELS = Path(__file__).with_name("preset-labels.json")
DEFAULT_PORT = 8792
MAX_PAYLOAD = 262_144
MAX_PATH = 512
# \Z (not $) so a trailing newline cannot smuggle an invalid preset id.
PRESET_ID = re.compile(r"^[a-z0-9][a-z0-9_-]{0,47}\Z")
LOOPBACK_HOSTS = {"127.0.0.1", "localhost", "[::1]"}


class ApiError(Exception):
    """HTTP error with a user-facing Russian message and optional field name."""

    def __init__(self, status: int, message: str, field: str | None = None):
        super().__init__(message)
        self.status = status
        self.message = message
        self.field = field


class ValidationError(ValueError):
    """Invalid parameter payload; carries the offending key when known."""

    def __init__(self, message: str, field: str | None = None):
        super().__init__(message)
        self.field = field


def _finite_number(value: object) -> bool:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return False
    try:
        return math.isfinite(float(value))
    except (OverflowError, ValueError):
        # JSON allows arbitrarily large integers (e.g. 10**400); they are finite
        # in Python but overflow f64 and must be rejected as invalid values.
        return False


def load_schema(path: str | Path) -> list[dict]:
    """Loads and validates the constructor schema. Raises ValueError when malformed."""
    path = Path(path)
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise ValueError(f"Не удалось прочитать схему {path}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"Некорректный JSON схемы {path}: {exc}") from exc
    if not isinstance(raw, list) or not raw:
        raise ValueError("Схема должна быть непустым массивом параметров")
    schema: list[dict] = []
    seen: set[str] = set()
    for index, entry in enumerate(raw):
        if not isinstance(entry, dict):
            raise ValueError(f"Элемент схемы #{index} должен быть объектом")
        for field in ("key", "group", "label"):
            value = entry.get(field)
            if not isinstance(value, str) or not value.strip():
                raise ValueError(f"Элемент схемы #{index}: поле {field!r} обязательно")
        key = entry["key"]
        if key in seen:
            raise ValueError(f"Повторяющийся параметр схемы: {key}")
        seen.add(key)
        kind = entry.get("kind", "number")
        if kind not in ("number", "enum"):
            raise ValueError(f"Параметр {key}: неизвестный kind {kind!r}")
        if kind == "enum":
            options = entry.get("options")
            if not isinstance(options, list) or not options:
                raise ValueError(f"Параметр {key}: options должно быть непустым списком")
            if any(not isinstance(option, str) or not option for option in options):
                raise ValueError(f"Параметр {key}: options должны быть непустыми строками")
            if len(set(options)) != len(options):
                raise ValueError(f"Параметр {key}: options содержит повторы")
            default = entry.get("default")
            if not isinstance(default, str) or default not in options:
                raise ValueError(f"Параметр {key}: default должен входить в options")
            copied = dict(entry)
            copied["kind"] = "enum"
            copied["options"] = list(options)
            copied.setdefault("unit", "")
            schema.append(copied)
            continue
        for field in ("default", "min", "max"):
            if not _finite_number(entry.get(field)):
                raise ValueError(f"Параметр {key}: поле {field!r} должно быть числом")
        if entry["min"] > entry["max"]:
            raise ValueError(f"Параметр {key}: min больше max")
        if not entry["min"] <= entry["default"] <= entry["max"]:
            raise ValueError(f"Параметр {key}: default вне диапазона min..max")
        if "step" in entry:
            step = entry["step"]
            if not _finite_number(step) or step <= 0:
                raise ValueError(f"Параметр {key}: step должно быть положительным числом")
        if "unit" in entry and not isinstance(entry["unit"], str):
            raise ValueError(f"Параметр {key}: unit должно быть строкой")
        copied = dict(entry)
        copied["kind"] = "number"
        copied.setdefault("unit", "")
        copied.setdefault("step", 0.01 if entry["max"] - entry["min"] <= 10 else 0.1)
        schema.append(copied)
    return schema


def load_labels(path: str | Path | None) -> dict[str, dict[str, str]]:
    """Loads optional preset display titles/descriptions keyed by preset id."""
    if path is None:
        return {}
    path = Path(path)
    if not path.exists():
        return {}
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise ValueError(f"Некорректный файл подписей пресетов {path}: {exc}") from exc
    if not isinstance(raw, dict):
        raise ValueError("Файл подписей пресетов должен быть объектом")
    labels: dict[str, dict[str, str]] = {}
    for preset_id, meta in raw.items():
        if not PRESET_ID.match(str(preset_id)):
            raise ValueError(f"Недопустимый идентификатор в подписях пресетов: {preset_id}")
        if not isinstance(meta, dict):
            raise ValueError(f"Подпись пресета {preset_id} должна быть объектом")
        title = meta.get("title", "")
        description = meta.get("description", "")
        if not isinstance(title, str) or not isinstance(description, str):
            raise ValueError(f"Подпись пресета {preset_id}: title/description должны быть строками")
        labels[str(preset_id)] = {"title": title.strip(), "description": description.strip()}
    return labels


def validate_payload(data: object, schema: list[dict]) -> dict[str, int | float | str]:
    """Validates a parameter map, filling missing keys with defaults."""
    if not isinstance(data, dict):
        raise ValueError("Ожидается объект параметров")
    controls = {entry["key"]: entry for entry in schema}
    values: dict[str, int | float | str] = {entry["key"]: entry["default"] for entry in schema}
    for key, value in data.items():
        control = controls.get(key)
        if control is None:
            raise ValidationError(f"Неизвестный параметр: {key}", key)
        if control.get("kind") == "enum":
            options = control["options"]
            if not isinstance(value, str) or value not in options:
                raise ValidationError(
                    f"Недопустимое значение: {key} (ожидается одно из: {', '.join(options)})",
                    key,
                )
            values[key] = value
            continue
        if not _finite_number(value):
            raise ValidationError(f"Недопустимое значение: {key}", key)
        if not control["min"] <= value <= control["max"]:
            raise ValidationError(
                f"Значение вне диапазона: {key} "
                f"({control['min']}…{control['max']}), получено {value}",
                key,
            )
        values[key] = value
    return values


def atomic_write_json(path: str | Path, data: object) -> None:
    """Writes JSON atomically: unique temp file in the same directory, fsync, rename."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(dir=path.parent, prefix=f".{path.name}.", suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(data, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(temporary, 0o644)
        os.replace(temporary, path)
        try:
            directory = os.open(path.parent, os.O_RDONLY)
        except OSError:
            return
        try:
            os.fsync(directory)
        except OSError:
            pass
        finally:
            os.close(directory)
    finally:
        if os.path.exists(temporary):
            try:
                os.unlink(temporary)
            except OSError:
                pass


class ConstructorState:
    """Schema, live preset and preset library shared by request handlers."""

    def __init__(
        self,
        schema: list[dict],
        preset_path: str | Path,
        presets_dir: str | Path,
        labels: dict[str, dict[str, str]] | None = None,
    ):
        self.schema = schema
        self.controls = {entry["key"]: entry for entry in schema}
        self.preset_path = Path(preset_path).resolve()
        self.presets_dir = Path(presets_dir).resolve()
        self.labels = labels or {}
        self._lock = threading.Lock()
        if not self.preset_path.exists():
            self.save_live({})

    def defaults(self) -> dict[str, int | float | str]:
        return {entry["key"]: entry["default"] for entry in self.schema}

    def read_live(self) -> dict[str, int | float | str]:
        try:
            raw = json.loads(self.preset_path.read_text(encoding="utf-8"))
        except FileNotFoundError:
            return self.defaults()
        except (OSError, json.JSONDecodeError) as exc:
            raise ValueError(f"Живой пресет повреждён: {exc}") from exc
        return validate_payload(raw, self.schema)

    def save_live(self, data: object) -> dict[str, int | float | str]:
        normalized = validate_payload(data, self.schema)
        with self._lock:
            atomic_write_json(self.preset_path, normalized)
        return normalized

    def preset_entries(self) -> tuple[list[dict], list[dict]]:
        presets: list[dict] = []
        errors: list[dict] = []
        if not self.presets_dir.is_dir():
            return presets, errors
        for path in sorted(self.presets_dir.glob("*.json")):
            preset_id = path.stem
            if not PRESET_ID.match(preset_id):
                errors.append({"id": preset_id, "error": "Недопустимый идентификатор файла"})
                continue
            try:
                values = validate_payload(
                    json.loads(path.read_text(encoding="utf-8")), self.schema
                )
            except (OSError, json.JSONDecodeError, ValueError) as exc:
                errors.append({"id": preset_id, "error": str(exc)})
                continue
            meta = self.labels.get(preset_id, {})
            title = meta.get("title") or preset_id.replace("-", " ").replace("_", " ").capitalize()
            presets.append(
                {
                    "id": preset_id,
                    "title": title,
                    "description": meta.get("description", ""),
                    "parameters": values,
                }
            )
        return presets, errors

    def read_preset(self, preset_id: str) -> dict[str, int | float | str]:
        if not PRESET_ID.match(preset_id):
            raise ValueError("Недопустимый идентификатор пресета")
        path = self.presets_dir / f"{preset_id}.json"
        if not path.is_file():
            raise KeyError(preset_id)
        try:
            raw = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise ValueError(f"Пресет {preset_id} повреждён: {exc}") from exc
        return validate_payload(raw, self.schema)

    def save_preset(self, preset_id: str, data: object) -> dict[str, int | float | str]:
        if not PRESET_ID.match(preset_id):
            raise ValueError(
                "Идентификатор пресета: строчные латинские буквы, цифры, «-» и «_», до 48 символов"
            )
        normalized = validate_payload(data, self.schema)
        with self._lock:
            atomic_write_json(self.presets_dir / f"{preset_id}.json", normalized)
        return normalized


def _host_parts(header: str) -> tuple[str, int | None] | None:
    """Parses a Host header into (hostname, port); returns None when malformed."""
    header = header.strip().lower()
    if not header:
        return None
    if header.startswith("["):
        end = header.find("]")
        if end == -1:
            return None
        host = header[: end + 1]
        rest = header[end + 1 :]
        if not rest:
            return host, None
        if not rest.startswith(":"):
            return None
        port_text = rest[1:]
    else:
        host, separator, port_text = header.partition(":")
        if not separator:
            return host, None
    if not port_text.isdigit():
        return None
    port = int(port_text)
    if not 0 <= port <= 65535:
        return None
    return host, port


def _allowed_origin(origin: str, port: int) -> bool:
    """Allows only the constructor's own loopback origin (same scheme and port)."""
    try:
        parts = urlsplit(origin)
        origin_port = parts.port
    except ValueError:
        return False
    return (
        parts.scheme == "http"
        and parts.hostname in ("127.0.0.1", "localhost", "::1")
        and origin_port == port
        and not parts.username
        and not parts.password
        and parts.path in ("", "/")
    )


class Handler(BaseHTTPRequestHandler):
    server_version = "VoxyHairConstructor/1.0"
    protocol_version = "HTTP/1.1"
    server: "ConstructorServer"

    def log_message(self, fmt: str, *args: object) -> None:  # noqa: D401 - quiet server
        if getattr(self.server, "verbose", False):
            sys.stderr.write("%s - %s\n" % (self.address_string(), fmt % args))

    def _guard(self) -> None:
        host = self.headers.get("Host")
        if host is None:
            raise ApiError(400, "Требуется заголовок Host")
        parsed_host = _host_parts(host)
        if parsed_host is None:
            raise ApiError(400, "Некорректный заголовок Host")
        hostname, host_port = parsed_host
        if hostname not in LOOPBACK_HOSTS:
            raise ApiError(403, "Доступ разрешён только с loopback-адреса")
        server_port = self.server.server_address[1]
        if host_port is not None and host_port != server_port:
            raise ApiError(403, "Порт Host не совпадает с портом конструктора")
        origin = self.headers.get("Origin")
        if origin is not None and not _allowed_origin(origin, server_port):
            raise ApiError(403, "Запрос с постороннего Origin отклонён")
        if self.headers.get("Access-Control-Request-Method") is not None:
            raise ApiError(403, "CORS-запросы не поддерживаются")

    def _reply(
        self,
        status: int,
        body: bytes,
        content_type: str,
        extra_headers: dict[str, str] | None = None,
    ) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        for name, value in (extra_headers or {}).items():
            self.send_header(name, value)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def _reply_json(self, status: int, payload: object) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self._reply(status, body, "application/json; charset=utf-8")

    def _reply_error(self, status: int, message: str, field: str | None = None) -> None:
        # A request body that was never read would be parsed as the next request
        # on a keep-alive connection; close it instead of desynchronizing.
        if self.command in ("POST", "PUT", "PATCH") and not getattr(
            self, "_body_consumed", False
        ):
            self.close_connection = True
        payload: dict[str, object] = {"error": message}
        if field is not None:
            payload["field"] = field
        self._reply_json(status, payload)

    def _path(self) -> str:
        path = unquote(urlsplit(self.path).path)
        if len(path) > MAX_PATH:
            self.close_connection = True
            raise ApiError(414, f"Слишком длинный путь запроса (максимум {MAX_PATH} символов)")
        return path

    def _read_json(self) -> object:
        if self.headers.get("Transfer-Encoding"):
            raise ApiError(411, "Требуется Content-Length (chunked не поддерживается)")
        raw_length = self.headers.get("Content-Length")
        if raw_length is None:
            raise ApiError(411, "Требуется Content-Length")
        try:
            length = int(raw_length)
        except ValueError as exc:
            raise ApiError(400, "Некорректный Content-Length") from exc
        if length < 0:
            raise ApiError(400, "Некорректный Content-Length")
        limit = self.server.max_payload
        if length > limit:
            self.close_connection = True
            raise ApiError(413, f"Слишком большой запрос: максимум {limit} байт")
        content_type = self.headers.get("Content-Type", "")
        if content_type.split(";", 1)[0].strip().lower() != "application/json":
            self.close_connection = True
            raise ApiError(415, "Ожидается Content-Type: application/json")
        raw = self.rfile.read(length)
        self._body_consumed = True
        if len(raw) != length:
            raise ApiError(400, "Неполный запрос")
        try:
            return json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise ApiError(400, f"Некорректный JSON: {exc}") from exc

    def _dispatch(self, method: str) -> None:
        self._body_consumed = False
        try:
            self._guard()
            path = self._path()
            state = self.server.state
            if method == "GET":
                if path in ("/", "/index.html"):
                    html = Path(__file__).with_name("index.html").read_bytes()
                    self._reply(
                        200,
                        html,
                        "text/html; charset=utf-8",
                        {
                            "Content-Security-Policy": (
                                "default-src 'self'; script-src 'self' 'unsafe-inline'; "
                                "style-src 'self' 'unsafe-inline'; img-src 'self' data:; "
                                "connect-src 'self'; base-uri 'none'; form-action 'none'"
                            )
                        },
                    )
                    return
                if path == "/schema":
                    self._reply_json(200, state.schema)
                    return
                if path == "/preset":
                    self._reply_json(200, state.read_live())
                    return
                if path == "/presets":
                    presets, errors = state.preset_entries()
                    self._reply_json(200, {"presets": presets, "errors": errors})
                    return
                if path == "/status":
                    presets, errors = state.preset_entries()
                    self._reply_json(
                        200,
                        {
                            "schema_parameters": len(state.schema),
                            "presets": len(presets),
                            "preset_errors": len(errors),
                            "preset_name": state.preset_path.name,
                            "presets_dir": state.presets_dir.name,
                        },
                    )
                    return
                if path.startswith("/presets/"):
                    preset_id = path[len("/presets/") :]
                    try:
                        values = state.read_preset(preset_id)
                    except KeyError as exc:
                        raise ApiError(404, f"Пресет не найден: {preset_id}") from exc
                    self._reply_json(200, values)
                    return
                raise ApiError(404, "Not found")
            if method == "POST":
                if path == "/preset":
                    self._reply_json(200, state.save_live(self._read_json()))
                    return
                if path.startswith("/presets/"):
                    preset_id = path[len("/presets/") :]
                    self._reply_json(200, state.save_preset(preset_id, self._read_json()))
                    return
                raise ApiError(404, "Not found")
            raise ApiError(405, "Метод не поддерживается")
        except ApiError as exc:
            self._reply_error(exc.status, exc.message, exc.field)
        except ValueError as exc:
            self._reply_error(400, str(exc), getattr(exc, "field", None))
        except KeyError:
            self._reply_error(404, "Not found")
        except OSError as exc:
            self._reply_error(500, f"Ошибка файловой системы: {exc}")
        except Exception as exc:  # pragma: no cover - last-resort guard for a local tool
            self._reply_error(500, f"Внутренняя ошибка: {exc}")

    def do_GET(self) -> None:  # noqa: N802 - BaseHTTPRequestHandler API
        self._dispatch("GET")

    def do_HEAD(self) -> None:  # noqa: N802
        self._dispatch("GET")

    def do_POST(self) -> None:  # noqa: N802
        self._dispatch("POST")

    def do_PUT(self) -> None:  # noqa: N802
        self._dispatch("PUT")

    def do_PATCH(self) -> None:  # noqa: N802
        self._dispatch("PATCH")

    def do_DELETE(self) -> None:  # noqa: N802
        self._dispatch("DELETE")

    def do_OPTIONS(self) -> None:  # noqa: N802
        self._dispatch("OPTIONS")


class ConstructorServer(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, address: tuple[str, int], state: ConstructorState, verbose: bool = False):
        self.state = state
        self.max_payload = MAX_PAYLOAD
        self.verbose = verbose
        super().__init__(address, Handler)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Voxy hairstyle constructor")
    parser.add_argument("--preset", type=Path, default=DEFAULT_PRESET)
    parser.add_argument("--schema", type=Path, default=DEFAULT_SCHEMA)
    parser.add_argument("--presets-dir", type=Path, default=DEFAULT_PRESETS_DIR)
    parser.add_argument("--labels", type=Path, default=DEFAULT_LABELS)
    parser.add_argument("--port", type=int, default=DEFAULT_PORT)
    parser.add_argument("--max-payload", type=int, default=MAX_PAYLOAD)
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args(argv)
    if not 0 <= args.port <= 65535:
        parser.error("--port должен быть в диапазоне 0..65535")
    if not 1024 <= args.max_payload <= 16 * 1024 * 1024:
        parser.error("--max-payload должен быть в диапазоне 1024..16777216")
    return args


def create_server(
    schema_path: str | Path,
    preset_path: str | Path,
    presets_dir: str | Path,
    labels_path: str | Path | None = None,
    port: int = 0,
    max_payload: int = MAX_PAYLOAD,
    verbose: bool = False,
) -> ConstructorServer:
    schema = load_schema(schema_path)
    labels = load_labels(labels_path)
    state = ConstructorState(schema, preset_path, presets_dir, labels)
    server = ConstructorServer(("127.0.0.1", port), state, verbose=verbose)
    server.max_payload = max_payload
    return server


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    server = create_server(
        args.schema,
        args.preset,
        args.presets_dir,
        args.labels,
        args.port,
        args.max_payload,
        args.verbose,
    )
    schema = server.state.schema
    print(
        f"Constructor: http://127.0.0.1:{server.server_address[1]}; preset: {server.state.preset_path}",
        flush=True,
    )
    print(
        f"Schema: {len(schema)} parameters; presets: {server.state.presets_dir}",
        flush=True,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
