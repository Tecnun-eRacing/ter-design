//! Shared data contract between backend and frontend.
//! Mirrors `frontend/src/lib/types.ts` — keep both in sync.
//!
//! JSON uses snake_case field names. UUIDs are strings, timestamps RFC3339.
//! PATCH bodies: every field optional; absent = unchanged. For nullable text
//! fields (color, part_number, label, gauge, notes) an empty string "" clears
//! the value (stored as NULL).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------- DB rows / API objects ----------

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Harness {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct NodeRow {
    pub id: Uuid,
    pub harness_id: Uuid,
    pub name: String,
    pub description: String,
    pub x: f64,
    pub y: f64,
    pub color: Option<String>,
    pub is_open: bool,
    /// Pass-through (inline wire-to-wire) node: each pin expects 2 wires.
    pub is_through: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ConnectorRow {
    pub id: Uuid,
    pub node_id: Uuid,
    pub name: String,
    pub part_number: Option<String>,
    pub pin_count: i32,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Pin {
    pub id: Uuid,
    pub connector_id: Uuid,
    pub number: i32,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Wire {
    pub id: Uuid,
    pub harness_id: Uuid,
    pub from_pin: Uuid,
    pub to_pin: Uuid,
    pub color: Option<String>,
    pub gauge: Option<String>,
    pub label: Option<String>,
    pub multiwire: bool,
    pub notes: Option<String>,
}

/// Connector with its pins (sorted by number).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connector {
    #[serde(flatten)]
    pub row: ConnectorRow,
    pub pins: Vec<Pin>,
}

/// Node with its connectors (sorted by sort_order, then name).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    #[serde(flatten)]
    pub row: NodeRow,
    pub connectors: Vec<Connector>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    MultipleWiresOnPin,
    UnconnectedPin,
    SelfWire,
    DuplicateWire,
    SameConnectorWire,
    ThroughPinOneSide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub severity: Severity,
    pub kind: IssueKind,
    pub message: String,
    pub pin_ids: Vec<Uuid>,
    pub wire_ids: Vec<Uuid>,
}

/// GET /api/harnesses/{id}/full
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessFull {
    pub harness: Harness,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    pub issues: Vec<Issue>,
}

// ---------- auth ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Read,
    Edit,
}

/// POST /api/login body
#[derive(Debug, Deserialize)]
pub struct LoginReq {
    pub password: String,
}

/// POST /api/login and GET /api/me response
#[derive(Debug, Serialize)]
pub struct MeResp {
    pub role: Role,
}

// ---------- request bodies ----------

/// POST /api/harnesses
#[derive(Debug, Deserialize)]
pub struct CreateHarness {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// PATCH /api/harnesses/{id}
#[derive(Debug, Deserialize, Default)]
pub struct PatchHarness {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// GET /api/harnesses/{id}/revision response
#[derive(Debug, Serialize)]
pub struct RevisionResp {
    pub revision: i64,
}

/// POST /api/harnesses/{id}/nodes
#[derive(Debug, Deserialize)]
pub struct CreateNode {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    pub color: Option<String>,
}

/// PATCH /api/nodes/{id}  (OPEN node: only x/y may change)
#[derive(Debug, Deserialize, Default)]
pub struct PatchNode {
    pub name: Option<String>,
    pub description: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub color: Option<String>,
    pub is_through: Option<bool>,
}

/// POST /api/harnesses/{id}/nodes/import  (copy/paste and JSON node import)
/// Nodes use the export format; names that clash get a " (2)", " (3)", ... suffix.
#[derive(Debug, Deserialize)]
pub struct ImportNodes {
    pub nodes: Vec<ExportNode>,
}

/// POST /api/nodes/{id}/connectors  (pins 1..=pin_count are created, labels optional)
#[derive(Debug, Deserialize)]
pub struct CreateConnector {
    pub name: String,
    pub part_number: Option<String>,
    pub pin_count: i32,
    pub sort_order: Option<i32>,
    /// Optional labels for pins 1..; shorter than pin_count is fine.
    #[serde(default)]
    pub pin_labels: Vec<Option<String>>,
}

/// PATCH /api/connectors/{id}
/// Changing pin_count adds pins / removes the highest-numbered pins;
/// returns 409 if a pin to be removed has wires.
#[derive(Debug, Deserialize, Default)]
pub struct PatchConnector {
    pub name: Option<String>,
    pub part_number: Option<String>,
    pub pin_count: Option<i32>,
    pub sort_order: Option<i32>,
}

/// PATCH /api/pins/{id}
#[derive(Debug, Deserialize, Default)]
pub struct PatchPin {
    pub label: Option<String>,
}

/// POST /api/harnesses/{id}/wires
/// If `to_pin` is null/absent the wire goes to the harness's OPEN node pin 1.
#[derive(Debug, Deserialize)]
pub struct CreateWire {
    pub from_pin: Uuid,
    pub to_pin: Option<Uuid>,
    pub color: Option<String>,
    pub gauge: Option<String>,
    pub label: Option<String>,
    #[serde(default)]
    pub multiwire: bool,
    pub notes: Option<String>,
}

/// PATCH /api/wires/{id}
#[derive(Debug, Deserialize, Default)]
pub struct PatchWire {
    pub from_pin: Option<Uuid>,
    pub to_pin: Option<Uuid>,
    pub color: Option<String>,
    pub gauge: Option<String>,
    pub label: Option<String>,
    pub multiwire: Option<bool>,
    pub notes: Option<String>,
}

// ---------- export / import ----------
// Human-readable, ID-free format: pins are referenced by "Node.Connector.pin".

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportHarness {
    pub format: String, // "wires-harness/v1"
    pub name: String,
    pub description: String,
    pub nodes: Vec<ExportNode>,
    pub wires: Vec<ExportWire>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportNode {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub is_open: bool,
    #[serde(default)]
    pub is_through: bool,
    #[serde(default)]
    pub connectors: Vec<ExportConnector>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportConnector {
    pub name: String,
    #[serde(default)]
    pub part_number: Option<String>,
    pub pin_count: i32,
    #[serde(default)]
    pub sort_order: i32,
    /// Only pins with labels: pin number -> label
    #[serde(default)]
    pub pin_labels: std::collections::BTreeMap<i32, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportWire {
    /// "NodeName.ConnectorName.PinNumber"
    pub from: String,
    pub to: String,
    pub color: Option<String>,
    pub gauge: Option<String>,
    pub label: Option<String>,
    #[serde(default)]
    pub multiwire: bool,
    pub notes: Option<String>,
}

/// Error body for all non-2xx responses: {"error": "..."}
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}
