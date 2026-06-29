from __future__ import annotations

import json
import os
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

from pipeline import ComposeOptions, create_run, make_contact_sheet, package, render_previews, run_status, safe_run_dir, save_asset, validate, compose


REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ROOT = REPO_ROOT / "generated_sprites_api"
API_ROOT = Path(os.environ.get("SEMON_SPRITE_API_ROOT", str(DEFAULT_ROOT))).resolve()


OPENAPI = {
    "openapi": "3.0.3",
    "info": {"title": "Semon Sprite API", "version": "0.1.0"},
    "paths": {
        "/health": {"get": {"summary": "Health check"}},
        "/v1/runs": {"post": {"summary": "Create a sprite run"}},
        "/v1/runs/{runId}": {"get": {"summary": "Get run status"}},
        "/v1/runs/{runId}/assets/{slot}": {"post": {"summary": "Upload base or action row PNG as base64 JSON"}},
        "/v1/runs/{runId}/compose": {"post": {"summary": "Compose uploaded rows into atlas and metadata"}},
        "/v1/runs/{runId}/validate": {"post": {"summary": "Validate final atlas"}},
        "/v1/runs/{runId}/contact-sheet": {"post": {"summary": "Create QA contact sheet"}},
        "/v1/runs/{runId}/previews": {"post": {"summary": "Create GIF previews"}},
        "/v1/runs/{runId}/package": {"post": {"summary": "Run compose, validate, contact sheet, and previews"}},
        "/v1/runs/{runId}/artifact": {"get": {"summary": "Download a run artifact by relative path query parameter"}},
    },
}


def json_bytes(data: Any, status: int = 200) -> tuple[int, bytes, str]:
    return status, json.dumps(data, ensure_ascii=False, indent=2).encode("utf-8"), "application/json; charset=utf-8"


class Handler(BaseHTTPRequestHandler):
    server_version = "SemonSpriteAPI/0.1"

    def do_GET(self) -> None:
        self.dispatch("GET")

    def do_POST(self) -> None:
        self.dispatch("POST")

    def dispatch(self, method: str) -> None:
        try:
            status, body, content_type = self.route(method)
        except FileNotFoundError as exc:
            status, body, content_type = json_bytes({"ok": False, "error": str(exc)}, 404)
        except ValueError as exc:
            status, body, content_type = json_bytes({"ok": False, "error": str(exc)}, 400)
        except Exception as exc:
            status, body, content_type = json_bytes({"ok": False, "error": f"{type(exc).__name__}: {exc}"}, 500)
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def read_json(self) -> dict[str, Any]:
        length = int(self.headers.get("Content-Length", "0"))
        if length == 0:
            return {}
        raw = self.rfile.read(length)
        return json.loads(raw.decode("utf-8"))

    def route(self, method: str) -> tuple[int, bytes, str]:
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path.strip("/")
        parts = path.split("/") if path else []
        query = urllib.parse.parse_qs(parsed.query)

        if method == "GET" and path == "health":
            return json_bytes({"ok": True, "root": str(API_ROOT)})
        if method == "GET" and path == "openapi.json":
            return json_bytes(OPENAPI)
        if method == "POST" and parts == ["v1", "runs"]:
            payload = self.read_json()
            return json_bytes(create_run(API_ROOT, payload), 201)

        if len(parts) >= 3 and parts[0] == "v1" and parts[1] == "runs":
            run_id = parts[2]
            if method == "GET" and len(parts) == 3:
                return json_bytes(run_status(API_ROOT, run_id))
            if method == "POST" and len(parts) == 5 and parts[3] == "assets":
                payload = self.read_json()
                return json_bytes(save_asset(API_ROOT, run_id, parts[4], payload["contentBase64"]))
            if method == "POST" and len(parts) == 4 and parts[3] == "compose":
                payload = self.read_json()
                options = ComposeOptions(
                    tolerance=int(payload.get("tolerance", 42)),
                    remove_key_fringe=bool(payload.get("removeKeyFringe", True)),
                    fringe_strength=int(payload.get("fringeStrength", 120)),
                )
                return json_bytes(compose(API_ROOT, run_id, options))
            if method == "POST" and len(parts) == 4 and parts[3] == "validate":
                return json_bytes(validate(API_ROOT, run_id))
            if method == "POST" and len(parts) == 4 and parts[3] == "contact-sheet":
                return json_bytes(make_contact_sheet(API_ROOT, run_id))
            if method == "POST" and len(parts) == 4 and parts[3] == "previews":
                return json_bytes(render_previews(API_ROOT, run_id))
            if method == "POST" and len(parts) == 4 and parts[3] == "package":
                payload = self.read_json()
                options = ComposeOptions(
                    tolerance=int(payload.get("tolerance", 42)),
                    remove_key_fringe=bool(payload.get("removeKeyFringe", True)),
                    fringe_strength=int(payload.get("fringeStrength", 120)),
                )
                return json_bytes(package(API_ROOT, run_id, options))
            if method == "GET" and len(parts) == 4 and parts[3] == "artifact":
                rel = query.get("path", [""])[0]
                run_dir = safe_run_dir(API_ROOT, run_id)
                target = (run_dir / rel).resolve()
                if run_dir not in target.parents and target != run_dir:
                    raise ValueError("Artifact path resolves outside run")
                if not target.exists() or not target.is_file():
                    raise FileNotFoundError("Artifact not found")
                return 200, target.read_bytes(), guess_type(target)

        return json_bytes({"ok": False, "error": "Not found"}, 404)


def guess_type(path: Path) -> str:
    suffix = path.suffix.lower()
    if suffix == ".png":
        return "image/png"
    if suffix == ".webp":
        return "image/webp"
    if suffix == ".gif":
        return "image/gif"
    if suffix == ".json":
        return "application/json; charset=utf-8"
    if suffix == ".md":
        return "text/markdown; charset=utf-8"
    return "application/octet-stream"


def main() -> None:
    host = os.environ.get("SEMON_SPRITE_API_HOST", "127.0.0.1")
    port = int(os.environ.get("SEMON_SPRITE_API_PORT", "8787"))
    API_ROOT.mkdir(parents=True, exist_ok=True)
    httpd = ThreadingHTTPServer((host, port), Handler)
    print(f"Semon Sprite API listening on http://{host}:{port}")
    print(f"Artifact root: {API_ROOT}")
    httpd.serve_forever()


if __name__ == "__main__":
    main()
