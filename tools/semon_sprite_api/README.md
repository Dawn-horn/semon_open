# Semon Sprite API

Standalone HTTP API for the Semon sprite pipeline. It does not require Codex.

## Install

```bash
python -m pip install pillow
```

## Run

```bash
python tools/semon_sprite_api/server.py
```

Default URL:

```text
http://127.0.0.1:8787
```

Optional environment variables:

- `SEMON_SPRITE_API_HOST`
- `SEMON_SPRITE_API_PORT`
- `SEMON_SPRITE_API_ROOT`

## Basic Flow

1. Create a run:

```bash
curl -X POST http://127.0.0.1:8787/v1/runs ^
  -H "Content-Type: application/json" ^
  -d "{\"creatureId\":\"chaomo-youngling\",\"displayName\":\"潮沫幼灵\",\"description\":\"水系幼体像素风生灵\",\"styleNotes\":\"pixel art\",\"chroma\":\"#ff00ff\"}"
```

2. Generate images with any tool, then upload PNG files as base64:

```json
{
  "contentBase64": "<png bytes as base64>"
}
```

Upload slots:

```text
base
idle
attack
hit
faint
```

Endpoint:

```text
POST /v1/runs/{runId}/assets/{slot}
```

3. Package:

```bash
curl -X POST http://127.0.0.1:8787/v1/runs/chaomo-youngling/package ^
  -H "Content-Type: application/json" ^
  -d "{\"removeKeyFringe\":true,\"tolerance\":42,\"fringeStrength\":120}"
```

4. Download artifacts:

```text
GET /v1/runs/{runId}/artifact?path=final/chaomo-youngling_atlas.png
GET /v1/runs/{runId}/artifact?path=final/chaomo-youngling_metadata.json
GET /v1/runs/{runId}/artifact?path=qa/contact-sheet.png
```

OpenAPI summary:

```text
GET /openapi.json
```

## Notes

This API owns deterministic asset processing only: prompts, run folders, upload slots, chroma-key cleanup, atlas composition, validation, contact sheets, and GIF previews.

Image generation is intentionally provider-agnostic in v0.1. External developers can use any image model or manual art workflow, then upload the resulting PNG strips.
