# wires — architecture & change guide

Notes for whoever (human or AI) changes this tool next. Read the **Database rules** before touching anything that is stored.

## Layout

```
wires/
├── docker-compose.yml   db (postgres:16) + app (this repo) + ssl (nginx-auto-ssl)
├── Dockerfile           3 stages: frontend build (node) → backend build (rust) → debian runtime
├── backend/             Rust, actix-web + sqlx (runtime-checked queries, no query! macros)
│   ├── migrations/      sqlx migrations, applied automatically at startup
│   └── src/
│       ├── main.rs      server setup, runs migrations, serves the SPA from STATIC_DIR
│       ├── config.rs    env vars (DATABASE_URL, READ_PASSWORD, EDIT_PASSWORD, BIND, STATIC_DIR)
│       ├── auth.rs      shared-password cookie; middleware: GET/HEAD need read, everything else needs edit
│       ├── models.rs    ALL JSON types (DB rows, request bodies, export format)  ← mirrored in frontend types.ts
│       ├── db.rs        query helpers: insert_*, load_*, lock_harness, bump, name-uniqueness checks
│       ├── validate.rs  pure design-rule checks -> Vec<Issue> (unit tested)
│       ├── transfer.rs  export/import JSON, node import (copy/paste), CSV (pure planning fns are unit tested)
│       ├── error.rs     ApiError ({"error": "..."}), name/pin-count validation, MAX_* limits
│       └── routes/      one file per resource; mod.rs has the route table
└── frontend/            Svelte 5 (runes) + TypeScript SPA, built with Vite
    └── src/
        ├── App.svelte           hash router: #/ (harness list) and #/h/<id> (editor)
        ├── lib/types.ts         mirror of models.rs
        ├── lib/api.ts           typed fetch wrappers, one per endpoint
        ├── lib/store.svelte.ts  `ed`: the editor state singleton (data, selection, filters, viewport, derived indexes)
        ├── lib/geometry.ts      node layout (sizes, pin y positions) + wire bezier routing
        ├── lib/nodeJson.ts      node JSON <-> nodes, paste normalisation, AI prompt text
        ├── lib/clipboard.ts     clipboard writes, copy/duplicate node actions
        ├── lib/colors.ts        wire color parsing ("red", "red/white" stripes, css colors)
        └── components/          Editor (layout, toolbar, shortcuts), Canvas (SVG, drag/pan/zoom/select),
                                 NodeBox, WirePath, Sidebar, Inspector, WarningsPanel, WireTable, ImportNodeDialog
```

## Data model

`harness` → `node` → `connector` → `pin`; `wire` joins two pins of the same harness (`from_pin`, `to_pin`).

Invariants:
- Every harness has exactly one **OPEN** node (`is_open`, partial unique index) with one connector "OPEN" and pin 1. A wire to it is an intentionally open end. It can only be moved; the routes refuse other edits.
- Pins of a connector are numbered `1..=pin_count`, and changing `pin_count` adds or removes pins at the end (409 if a removed pin has wires).
- Node names are unique per harness, and connector names are unique per node. Export and import refer to pins as `Node.Connector.Pin`, so dots in names make references ambiguous; the importer resolves them when it can.
- `node.is_through` marks a pass-through (inline wire-to-wire) node: each pin expects exactly 2 wires.
- Every mutation runs in a transaction that calls `db::lock_harness` (serialises edits per harness) and `db::bump` (increments `harness.revision`). The frontend polls `/revision` every 5 s and reloads `/full` when it changes. That is the whole multi-user sync, so **always bump**.

## Request flow (frontend)

Components call `ed.act(() => api.something(...))`. It runs the request, toasts any error, then reloads `/full`, which includes the server-computed `issues`. There is no optimistic state, except node dragging (positions are mutated locally, then PATCHed). Plain selection changes go through `ed.selectOnly(...)` so the node multi-selection (`ed.multi`) is cleared. `ed.selectedNodeIds` is the effective node selection.

## Adding things

- **A field**: migration (see below) → `models.rs` (row + Create/Patch bodies + Export* with `#[serde(default)]`) → `db.rs` insert → route handler → `transfer.rs` export/plan → `types.ts` → UI. Grep for an existing field such as `is_through` to see every place one touches.
- **A check**: add an `IssueKind` variant (models.rs + types.ts + the `KIND_LABEL` map in WarningsPanel.svelte), implement it in `validate::check`, and add a unit test in the same file. Issues carry `pin_ids`/`wire_ids`, which the UI uses for highlighting and jump-to.
- **An endpoint**: handler in `routes/<resource>.rs`, a line in `routes/mod.rs`, a wrapper in `api.ts`. Auth is automatic: non-GET needs the edit password.

## JSON formats

- **Harness export** (`GET /api/harnesses/{id}/export`, `POST /api/harnesses/import`): `ExportHarness` with `format: "wires-harness/v1"`. It is ID-free; wires reference `Node.Connector.Pin`.
- **Node JSON** (`POST /api/harnesses/{id}/nodes/import`, body `{"nodes": [ExportNode...]}`): the same node shape as the export, with `x`/`y` optional. Used by Import node, Ctrl+V and Duplicate. Names already in use get a ` (2)` suffix, and the batch is all or nothing. The frontend (`nodeJson.ts`) also accepts one bare node, an array, fenced \`\`\`json blocks, `pin_labels` as an array and `pins: [{number,label}]`.
- The AI prompt (`AI_PROMPT` in `nodeJson.ts`) documents the node JSON for an LLM. Keep it in sync when the format changes.

## Database rules (the deployment holds real data)

1. **Never edit or delete an existing file in `backend/migrations/`.** sqlx stores checksums, and the app will refuse to start if an applied migration changed.
2. Add a new numbered file (`0003_<what>.sql`). Prefer additive changes, such as `ADD COLUMN ... NOT NULL DEFAULT ...`, new tables or new indexes. Avoid renames, drops and type changes. If one is unavoidable, do it in steps (add the new column, backfill, switch the code, drop later).
3. Migrations run at app start, inside the container, against the live volume. Test them against a database created by the **previous** version (see below) before deploying.
4. New export/import fields need `#[serde(default)]` so older export files still import.
5. Queries use `SELECT *` into `FromRow` structs: a new column must also be added to the struct.

## Testing without touching a deployment

Use a separate compose project name and a stdin override for the port, so the real containers and volumes are never touched:

```sh
export DOMAIN=localhost.invalid   # compose requires it even when ssl is not started
printf 'services:\n  app:\n    ports:\n      - "127.0.0.1:18080:8080"\n' \
  | docker compose -p wiresdev -f docker-compose.yml -f - up -d --build db app
# ... test on http://127.0.0.1:18080 (passwords hola / holahola) ...
docker compose -p wiresdev -f docker-compose.yml down -v --rmi local
```

To check a migration: start `wiresdev` on the old commit, create data, rebuild the new code with `up -d --build app` (same volume), and confirm the data still loads.

Unit tests and type-check without installing toolchains on the host (the source is mounted read-only and copied, so no root-owned build output is left in the repo):

```sh
docker run --rm -v "$PWD/backend":/src:ro rust:1-bookworm sh -c 'cp -r /src /tmp/b && cd /tmp/b && cargo test'
docker run --rm -v "$PWD/frontend":/src:ro node:22-alpine sh -c 'cp -r /src /tmp/f && cd /tmp/f && rm -rf node_modules && npm ci && npm run check && npm run build'
```
