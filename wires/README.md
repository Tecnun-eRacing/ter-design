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
| Pin with more than one wire | warning, unless every wire on that pin has **multiwire** set |
| Pin with no wire | warning. To mark a pin as intentionally open, wire it to the **OPEN** node (pin 1). Every harness has one. |
| Same pin pair wired twice | warning |
| Both ends on the same connector | warning |
| Wire from a pin to itself | error |

## Editor tips

- Drag a node by its header. Drag from a pin dot to another pin to create a wire, or drop it on empty space to make an open wire.
- In the sidebar you can hide nodes, focus on one node and its neighbours, hide OPEN, filter by color, show only wires with issues, and collapse nodes. Wires between collapsed nodes are bundled into one line.
- Click a warning to jump to it. The **Wires** tab shows a sortable wire list with CSV export.
- **Export** writes a human-readable JSON file. Pins in it are referenced as `Node.Connector.Pin`. **Import** reads that file back in.

## Development

```sh
# backend (needs a postgres)
cd backend && DATABASE_URL=postgres://wires:wires@localhost:5432/wires cargo run
cargo test          # validation tests
# frontend (proxies /api to :8080)
cd frontend && npm install && npm run dev
```
