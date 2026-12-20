# wires — wire harness drawing tool

A web tool for drawing wire harnesses. Nodes (ECUs, boards, …) have connectors, connectors have pins, and wires run pin to pin. The harness is checked as you edit.

- **Backend:** Rust (actix-web + sqlx), data in Postgres (`backend/`)
- **Frontend:** Svelte + TypeScript SPA, served by the backend (`frontend/`)
- **SSL:** `valian/docker-nginx-auto-ssl` (Let's Encrypt)

## Run

```sh
cp .env.example .env   # set DOMAIN (DNS must point at this host) and POSTGRES_PASSWORD
docker compose up -d --build
```

To run locally without SSL, uncomment the `ports` block of `app` in `docker-compose.yml`. Then run `docker compose up -d --build db app` and open http://localhost:8080.

## Access

There are no accounts, only one shared password:

| password   | rights       |
|------------|--------------|
| `hola`     | read only    |
| `holahola` | read + edit  |

To change them, set `READ_PASSWORD` and `EDIT_PASSWORD` in `.env`.

## Checks

| check | severity |
|---|---|
| Pin with more than one wire | warning, unless every wire on that pin has **multiwire** set (pass-through nodes: more than two) |
| Pass-through pin with only one wire | warning (pass-through nodes only) |
| Pin with no wire | warning. To mark a pin as intentionally open, wire it to the **OPEN** node (pin 1). Every harness has one. |
| Same pin pair wired twice | warning |
| Both ends on the same connector | warning |
| Wire from a pin to itself | error |

## Editor tips

- Drag a node by its header. Drag from a pin dot to another pin to create a wire, or drop it on empty space to make an open wire.
- In the sidebar you can hide nodes, focus on one node and its neighbours, hide OPEN, filter by color, show only wires with issues, and collapse nodes. Wires between collapsed nodes are bundled into one line.
- **Multi-select:** Ctrl/Shift-click nodes (on the canvas or in the sidebar list), or Shift-drag on empty canvas for a box. Drag any selected node to move them all together. Esc clears the selection.
- **Copy / paste:** Ctrl+C copies the selected node(s) as JSON (connectors and pin labels, not wires). Ctrl+V on the canvas pastes at the mouse, in this harness or any other. **Duplicate** in the inspector does the same in one step. Names already in use get a ` (2)` suffix.
- **Import node** (sidebar) creates nodes from pasted JSON. **Copy AI prompt** copies instructions that turn a connector picture into that JSON. Paste the prompt and a screenshot into an AI chat, then paste its answer into Import node.
- **Leave open:** in a connector's pin list, an unwired pin has a **leave open** button that wires it to OPEN for you. **Leave all N unwired open** does it for every unwired pin of the connector.
- **Pass-through** (node inspector checkbox) marks an inline wire-to-wire connector: every pin should have 2 wires, one per side, instead of using multiwire.
- Click a warning to jump to it. The **Wires** tab shows a sortable wire list with CSV export.
- **Export** writes a human-readable JSON file. Pins in it are referenced as `Node.Connector.Pin`. **Import** reads that file back in.

## Development

See [ARCHITECTURE.md](ARCHITECTURE.md) for how the code is organised and the rules for changing it (especially the database).


```sh
# backend (needs a postgres)
cd backend && DATABASE_URL=postgres://wires:wires@localhost:5432/wires cargo run
cargo test          # validation tests
# frontend (proxies /api to :8080)
cd frontend && npm install && npm run dev
```
