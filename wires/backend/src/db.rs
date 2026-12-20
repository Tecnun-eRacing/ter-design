//! Database access helpers. All queries are runtime-checked (no `query!` macros).

use std::collections::HashMap;

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::models::{Connector, ConnectorRow, Harness, HarnessFull, Node, NodeRow, Pin, Wire};
use crate::validate;

pub const OPEN_NAME: &str = "OPEN";
pub const OPEN_X: f64 = -300.0;
pub const OPEN_Y: f64 = 0.0;

/// Increment the harness revision and touch updated_at.
pub async fn bump(conn: &mut PgConnection, harness_id: Uuid) -> ApiResult<()> {
    sqlx::query("UPDATE harness SET revision = revision + 1, updated_at = now() WHERE id = $1")
        .bind(harness_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn get_harness(conn: &mut PgConnection, id: Uuid) -> ApiResult<Harness> {
    sqlx::query_as::<_, Harness>("SELECT * FROM harness WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("harness not found"))
}

/// Lock the harness row (serializes concurrent mutations of one harness) and return it.
pub async fn lock_harness(conn: &mut PgConnection, id: Uuid) -> ApiResult<Harness> {
    sqlx::query_as::<_, Harness>("SELECT * FROM harness WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("harness not found"))
}

pub async fn insert_harness(conn: &mut PgConnection, name: &str, description: &str) -> ApiResult<Harness> {
    Ok(sqlx::query_as::<_, Harness>(
        "INSERT INTO harness (id, name, description) VALUES ($1, $2, $3) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(description)
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn insert_node(conn: &mut PgConnection, n: &NodeRow) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO node (id, harness_id, name, description, x, y, color, is_open, is_through) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(n.id)
    .bind(n.harness_id)
    .bind(&n.name)
    .bind(&n.description)
    .bind(n.x)
    .bind(n.y)
    .bind(&n.color)
    .bind(n.is_open)
    .bind(n.is_through)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_connector(conn: &mut PgConnection, c: &ConnectorRow) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO connector (id, node_id, name, part_number, pin_count, sort_order) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(c.id)
    .bind(c.node_id)
    .bind(&c.name)
    .bind(&c.part_number)
    .bind(c.pin_count)
    .bind(c.sort_order)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn insert_pin(conn: &mut PgConnection, p: &Pin) -> ApiResult<()> {
    sqlx::query("INSERT INTO pin (id, connector_id, number, label) VALUES ($1, $2, $3, $4)")
        .bind(p.id)
        .bind(p.connector_id)
        .bind(p.number)
        .bind(&p.label)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn insert_wire(conn: &mut PgConnection, w: &Wire) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO wire (id, harness_id, from_pin, to_pin, color, gauge, label, multiwire, notes) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(w.id)
    .bind(w.harness_id)
    .bind(w.from_pin)
    .bind(w.to_pin)
    .bind(&w.color)
    .bind(&w.gauge)
    .bind(&w.label)
    .bind(w.multiwire)
    .bind(&w.notes)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The default OPEN node (one connector "OPEN" with pin 1), not yet inserted.
pub fn open_node(harness_id: Uuid, x: f64, y: f64) -> Node {
    let nid = Uuid::new_v4();
    let cid = Uuid::new_v4();
    Node {
        row: NodeRow {
            id: nid,
            harness_id,
            name: OPEN_NAME.into(),
            description: "Open / unterminated wire ends".into(),
            x,
            y,
            color: None,
            is_open: true,
            is_through: false,
        },
        connectors: vec![Connector {
            row: ConnectorRow {
                id: cid,
                node_id: nid,
                name: OPEN_NAME.into(),
                part_number: None,
                pin_count: 1,
                sort_order: 0,
            },
            pins: vec![Pin { id: Uuid::new_v4(), connector_id: cid, number: 1, label: None }],
        }],
    }
}

/// Insert a node with its connectors and pins.
pub async fn insert_node_tree(conn: &mut PgConnection, n: &Node) -> ApiResult<()> {
    insert_node(conn, &n.row).await?;
    for c in &n.connectors {
        insert_connector(conn, &c.row).await?;
        for p in &c.pins {
            insert_pin(conn, p).await?;
        }
    }
    Ok(())
}

fn assemble(nodes: Vec<NodeRow>, conns: Vec<ConnectorRow>, pins: Vec<Pin>) -> Vec<Node> {
    let mut pins_by_conn: HashMap<Uuid, Vec<Pin>> = HashMap::new();
    for p in pins {
        pins_by_conn.entry(p.connector_id).or_default().push(p);
    }
    let mut conns_by_node: HashMap<Uuid, Vec<Connector>> = HashMap::new();
    for c in conns {
        let mut pins = pins_by_conn.remove(&c.id).unwrap_or_default();
        pins.sort_by_key(|p| p.number);
        conns_by_node.entry(c.node_id).or_default().push(Connector { row: c, pins });
    }
    nodes
        .into_iter()
        .map(|n| {
            let mut connectors = conns_by_node.remove(&n.id).unwrap_or_default();
            connectors.sort_by(|a, b| {
                a.row.sort_order.cmp(&b.row.sort_order).then_with(|| a.row.name.cmp(&b.row.name))
            });
            Node { row: n, connectors }
        })
        .collect()
}

/// All nodes of a harness (OPEN first, then by name).
pub async fn load_nodes(conn: &mut PgConnection, harness_id: Uuid) -> ApiResult<Vec<Node>> {
    let nodes = sqlx::query_as::<_, NodeRow>(
        "SELECT * FROM node WHERE harness_id = $1 ORDER BY is_open DESC, name, id",
    )
    .bind(harness_id)
    .fetch_all(&mut *conn)
    .await?;
    let conns = sqlx::query_as::<_, ConnectorRow>(
        "SELECT c.* FROM connector c JOIN node n ON n.id = c.node_id WHERE n.harness_id = $1",
    )
    .bind(harness_id)
    .fetch_all(&mut *conn)
    .await?;
    let pins = sqlx::query_as::<_, Pin>(
        "SELECT p.* FROM pin p JOIN connector c ON c.id = p.connector_id \
         JOIN node n ON n.id = c.node_id WHERE n.harness_id = $1",
    )
    .bind(harness_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(assemble(nodes, conns, pins))
}

pub async fn load_node(conn: &mut PgConnection, node_id: Uuid) -> ApiResult<Node> {
    let node = sqlx::query_as::<_, NodeRow>("SELECT * FROM node WHERE id = $1")
        .bind(node_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("node not found"))?;
    let conns = sqlx::query_as::<_, ConnectorRow>("SELECT * FROM connector WHERE node_id = $1")
        .bind(node_id)
        .fetch_all(&mut *conn)
        .await?;
    let pins = sqlx::query_as::<_, Pin>(
        "SELECT p.* FROM pin p JOIN connector c ON c.id = p.connector_id WHERE c.node_id = $1",
    )
    .bind(node_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(assemble(vec![node], conns, pins).remove(0))
}

pub async fn load_connector(conn: &mut PgConnection, connector_id: Uuid) -> ApiResult<Connector> {
    let row = sqlx::query_as::<_, ConnectorRow>("SELECT * FROM connector WHERE id = $1")
        .bind(connector_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("connector not found"))?;
    let pins = sqlx::query_as::<_, Pin>("SELECT * FROM pin WHERE connector_id = $1 ORDER BY number")
        .bind(connector_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(Connector { row, pins })
}

pub async fn load_wires(conn: &mut PgConnection, harness_id: Uuid) -> ApiResult<Vec<Wire>> {
    Ok(sqlx::query_as::<_, Wire>("SELECT * FROM wire WHERE harness_id = $1 ORDER BY id")
        .bind(harness_id)
        .fetch_all(&mut *conn)
        .await?)
}

pub async fn load_full(conn: &mut PgConnection, harness_id: Uuid) -> ApiResult<HarnessFull> {
    let harness = get_harness(conn, harness_id).await?;
    let nodes = load_nodes(conn, harness_id).await?;
    let wires = load_wires(conn, harness_id).await?;
    let issues = validate::check(&nodes, &wires);
    Ok(HarnessFull { harness, nodes, wires, issues })
}

/// Context of a node: (harness_id, is_open).
pub async fn node_ctx(conn: &mut PgConnection, node_id: Uuid) -> ApiResult<(Uuid, bool)> {
    sqlx::query_as::<_, (Uuid, bool)>("SELECT harness_id, is_open FROM node WHERE id = $1")
        .bind(node_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("node not found"))
}

/// Context of a connector: (harness_id, node_id, node is_open).
pub async fn connector_ctx(conn: &mut PgConnection, connector_id: Uuid) -> ApiResult<(Uuid, Uuid, bool)> {
    sqlx::query_as::<_, (Uuid, Uuid, bool)>(
        "SELECT n.harness_id, n.id, n.is_open FROM connector c JOIN node n ON n.id = c.node_id WHERE c.id = $1",
    )
    .bind(connector_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::not_found("connector not found"))
}

/// Harness owning a pin, or None if the pin does not exist.
pub async fn pin_harness(conn: &mut PgConnection, pin_id: Uuid) -> ApiResult<Option<Uuid>> {
    Ok(sqlx::query_as::<_, (Uuid,)>(
        "SELECT n.harness_id FROM pin p JOIN connector c ON c.id = p.connector_id \
         JOIN node n ON n.id = c.node_id WHERE p.id = $1",
    )
    .bind(pin_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|r| r.0))
}

/// Pin 1 of the harness's OPEN node.
pub async fn open_pin(conn: &mut PgConnection, harness_id: Uuid) -> ApiResult<Uuid> {
    sqlx::query_as::<_, (Uuid,)>(
        "SELECT p.id FROM pin p JOIN connector c ON c.id = p.connector_id \
         JOIN node n ON n.id = c.node_id \
         WHERE n.harness_id = $1 AND n.is_open AND p.number = 1 \
         ORDER BY c.sort_order LIMIT 1",
    )
    .bind(harness_id)
    .fetch_optional(&mut *conn)
    .await?
    .map(|r| r.0)
    .ok_or_else(|| ApiError::internal("harness has no OPEN node"))
}

/// 409 if another node in the harness already has this name.
pub async fn ensure_node_name_free(
    conn: &mut PgConnection,
    harness_id: Uuid,
    name: &str,
    except: Uuid,
) -> ApiResult<()> {
    let (taken,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM node WHERE harness_id = $1 AND name = $2 AND id <> $3)",
    )
    .bind(harness_id)
    .bind(name)
    .bind(except)
    .fetch_one(&mut *conn)
    .await?;
    if taken {
        return Err(ApiError::conflict(format!("a node named \"{name}\" already exists in this harness")));
    }
    Ok(())
}

/// 409 if another connector on the node already has this name.
pub async fn ensure_connector_name_free(
    conn: &mut PgConnection,
    node_id: Uuid,
    name: &str,
    except: Uuid,
) -> ApiResult<()> {
    let (taken,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM connector WHERE node_id = $1 AND name = $2 AND id <> $3)",
    )
    .bind(node_id)
    .bind(name)
    .bind(except)
    .fetch_one(&mut *conn)
    .await?;
    if taken {
        return Err(ApiError::conflict(format!("a connector named \"{name}\" already exists on this node")));
    }
    Ok(())
}
