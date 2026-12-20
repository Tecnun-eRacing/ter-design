//! Export / import (human-readable, ID-free JSON) and CSV wire list.
//! The planning/building functions are pure; only `import` touches the DB.

use std::collections::{HashMap, HashSet};

use sqlx::PgConnection;
use uuid::Uuid;

use crate::db;
use crate::error::{ApiError, ApiResult, MAX_NAME_LEN, MAX_PINS, clean_name, opt_text};
use crate::models::{
    Connector, ConnectorRow, ExportConnector, ExportHarness, ExportNode, ExportWire, Harness, ImportNodes, Node,
    NodeRow, Pin, Wire,
};

pub const FORMAT: &str = "wires-harness/v1";

pub fn pin_ref(node: &str, connector: &str, number: i32) -> String {
    format!("{node}.{connector}.{number}")
}

/// pin id -> (node name, connector name, pin number, pin label)
fn pin_lookup(nodes: &[Node]) -> HashMap<Uuid, (&str, &str, i32, Option<&str>)> {
    let mut m = HashMap::new();
    for n in nodes {
        for c in &n.connectors {
            for p in &c.pins {
                m.insert(p.id, (n.row.name.as_str(), c.row.name.as_str(), p.number, p.label.as_deref()));
            }
        }
    }
    m
}

pub fn build_export(h: &Harness, nodes: &[Node], wires: &[Wire]) -> ExportHarness {
    let pins = pin_lookup(nodes);
    let mut enodes: Vec<ExportNode> = nodes
        .iter()
        .map(|n| ExportNode {
            name: n.row.name.clone(),
            description: n.row.description.clone(),
            x: n.row.x,
            y: n.row.y,
            color: n.row.color.clone(),
            is_open: n.row.is_open,
            is_through: n.row.is_through,
            connectors: n
                .connectors
                .iter()
                .map(|c| ExportConnector {
                    name: c.row.name.clone(),
                    part_number: c.row.part_number.clone(),
                    pin_count: c.row.pin_count,
                    sort_order: c.row.sort_order,
                    pin_labels: c
                        .pins
                        .iter()
                        .filter_map(|p| p.label.clone().map(|l| (p.number, l)))
                        .collect(),
                })
                .collect(),
        })
        .collect();
    enodes.sort_by(|a, b| b.is_open.cmp(&a.is_open).then_with(|| a.name.cmp(&b.name)));

    let r = |id: &Uuid| {
        pins.get(id)
            .map(|(n, c, p, _)| pin_ref(n, c, *p))
            .unwrap_or_else(|| format!("?{id}"))
    };
    let mut ewires: Vec<ExportWire> = wires
        .iter()
        .map(|w| ExportWire {
            from: r(&w.from_pin),
            to: r(&w.to_pin),
            color: w.color.clone(),
            gauge: w.gauge.clone(),
            label: w.label.clone(),
            multiwire: w.multiwire,
            notes: w.notes.clone(),
        })
        .collect();
    ewires.sort_by(|a, b| (&a.from, &a.to, &a.label).cmp(&(&b.from, &b.to, &b.label)));

    ExportHarness {
        format: FORMAT.into(),
        name: h.name.clone(),
        description: h.description.clone(),
        nodes: enodes,
        wires: ewires,
    }
}

/// Everything needed to insert an imported harness (ids already generated).
#[derive(Debug)]
pub struct ImportPlan {
    pub name: String,
    pub description: String,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

struct RefIndex {
    /// (node, connector, pin number -> pin id)
    conns: Vec<(String, String, HashMap<i32, Uuid>)>,
    open_pin: Uuid,
}

impl RefIndex {
    fn resolve(&self, r: &str) -> Result<Uuid, String> {
        let r = r.trim();
        if r == db::OPEN_NAME {
            return Ok(self.open_pin);
        }
        let Some((rest, num)) = r.rsplit_once('.') else {
            return Err(format!("\"{r}\": expected \"Node.Connector.Pin\""));
        };
        let Ok(num) = num.trim().parse::<i32>() else {
            return Err(format!("\"{r}\": pin number \"{num}\" is not a number"));
        };
        let matches: Vec<_> = self
            .conns
            .iter()
            .filter(|(n, c, _)| rest.len() == n.len() + 1 + c.len() && rest == format!("{n}.{c}"))
            .collect();
        match matches.as_slice() {
            [] => Err(format!("\"{r}\": no connector \"{rest}\"")),
            [(n, c, pins)] => pins
                .get(&num)
                .copied()
                .ok_or_else(|| format!("\"{r}\": connector {n}.{c} has no pin {num}")),
            _ => Err(format!("\"{r}\": ambiguous reference (node/connector names contain dots)")),
        }
    }
}

/// Validate an export document and turn it into rows with fresh ids.
/// Returns 400 listing every problem found.
pub fn plan_import(e: &ExportHarness, harness_id: Uuid) -> ApiResult<ImportPlan> {
    let mut errs: Vec<String> = Vec::new();
    if e.format != FORMAT {
        errs.push(format!("unsupported format \"{}\" (expected \"{FORMAT}\")", e.format));
    }
    let name = clean_name(&e.name, "harness").unwrap_or_else(|err| {
        errs.push(err.msg);
        String::new()
    });

    let open_count = e.nodes.iter().filter(|n| n.is_open).count();
    if open_count > 1 {
        errs.push(format!("{open_count} nodes are marked is_open; at most one is allowed"));
    }

    let mut nodes: Vec<Node> = Vec::new();
    let mut seen_nodes = HashSet::new();
    let mut has_open = false;
    for en in &e.nodes {
        if en.is_open {
            if has_open {
                continue;
            }
            has_open = true;
            // The OPEN node is always canonical: name "OPEN", one connector "OPEN" with pin 1.
            let mut n = db::open_node(harness_id, finite(en.x), finite(en.y));
            n.row.color = opt_text(en.color.clone());
            if !en.description.trim().is_empty() {
                n.row.description = en.description.trim().to_string();
            }
            seen_nodes.insert(n.row.name.clone());
            nodes.push(n);
            continue;
        }
        let Some(node) = plan_node(en, harness_id, &mut errs) else {
            continue;
        };
        if !seen_nodes.insert(node.row.name.clone()) {
            errs.push(format!("duplicate node name \"{}\"", node.row.name));
            continue;
        }
        nodes.push(node);
    }
    if !has_open {
        if seen_nodes.contains(db::OPEN_NAME) {
            errs.push(format!(
                "node name \"{}\" is reserved for the open-wire node (mark it is_open or rename it)",
                db::OPEN_NAME
            ));
        } else {
            nodes.insert(0, db::open_node(harness_id, db::OPEN_X, db::OPEN_Y));
        }
    }

    let open_pin = nodes
        .iter()
        .find(|n| n.row.is_open)
        .map(|n| n.connectors[0].pins[0].id)
        .unwrap_or_else(Uuid::nil);
    let index = RefIndex {
        conns: nodes
            .iter()
            .flat_map(|n| {
                n.connectors.iter().map(|c| {
                    (
                        n.row.name.clone(),
                        c.row.name.clone(),
                        c.pins.iter().map(|p| (p.number, p.id)).collect(),
                    )
                })
            })
            .collect(),
        open_pin,
    };

    let mut wires = Vec::new();
    for (i, ew) in e.wires.iter().enumerate() {
        let from = index.resolve(&ew.from);
        let to = index.resolve(&ew.to);
        match (from, to) {
            (Ok(f), Ok(t)) => {
                if f == t {
                    errs.push(format!("wire #{}: connects {} to itself", i + 1, ew.from.trim()));
                    continue;
                }
                wires.push(Wire {
                    id: Uuid::new_v4(),
                    harness_id,
                    from_pin: f,
                    to_pin: t,
                    color: opt_text(ew.color.clone()),
                    gauge: opt_text(ew.gauge.clone()),
                    label: opt_text(ew.label.clone()),
                    multiwire: ew.multiwire,
                    notes: opt_text(ew.notes.clone()),
                });
            }
            (f, t) => {
                for err in [f.err(), t.err()].into_iter().flatten() {
                    errs.push(format!("wire #{}: unresolved {err}", i + 1));
                }
            }
        }
    }

    if !errs.is_empty() {
        return Err(join_errors("import failed", errs));
    }
    Ok(ImportPlan { name, description: e.description.trim().to_string(), nodes, wires })
}

/// Validate one (non-OPEN) node of the export format and turn it into rows
/// with fresh ids. Problems are appended to `errs`; returns None if the node
/// itself is unusable. Connector problems drop only that connector.
pub fn plan_node(en: &ExportNode, harness_id: Uuid, errs: &mut Vec<String>) -> Option<Node> {
    let nname = match clean_name(&en.name, "node") {
        Ok(n) => n,
        Err(err) => {
            errs.push(err.msg);
            return None;
        }
    };
    let nid = Uuid::new_v4();
    let mut seen_conns = HashSet::new();
    let mut connectors = Vec::new();
    for ec in &en.connectors {
        let cname = match clean_name(&ec.name, "connector") {
            Ok(c) => c,
            Err(err) => {
                errs.push(format!("node {nname}: {}", err.msg));
                continue;
            }
        };
        if !seen_conns.insert(cname.clone()) {
            errs.push(format!("node {nname}: duplicate connector name \"{cname}\""));
            continue;
        }
        if !(1..=MAX_PINS).contains(&ec.pin_count) {
            errs.push(format!("{nname}.{cname}: pin_count must be between 1 and {MAX_PINS}"));
            continue;
        }
        for k in ec.pin_labels.keys() {
            if *k < 1 || *k > ec.pin_count {
                errs.push(format!("{nname}.{cname}: label for pin {k} but pin_count is {}", ec.pin_count));
            }
        }
        let cid = Uuid::new_v4();
        let pins = (1..=ec.pin_count)
            .map(|num| Pin {
                id: Uuid::new_v4(),
                connector_id: cid,
                number: num,
                label: opt_text(ec.pin_labels.get(&num).cloned()),
            })
            .collect();
        connectors.push(Connector {
            row: ConnectorRow {
                id: cid,
                node_id: nid,
                name: cname,
                part_number: opt_text(ec.part_number.clone()),
                pin_count: ec.pin_count,
                sort_order: ec.sort_order,
            },
            pins,
        });
    }
    Some(Node {
        row: NodeRow {
            id: nid,
            harness_id,
            name: nname,
            description: en.description.trim().to_string(),
            x: finite(en.x),
            y: finite(en.y),
            color: opt_text(en.color.clone()),
            is_open: false,
            is_through: en.is_through,
        },
        connectors,
    })
}

/// Pick a free node name: `name`, else `name (2)`, `name (3)`, ... (kept within MAX_NAME_LEN).
pub fn unique_name(name: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(name) {
        return name.to_string();
    }
    for i in 2.. {
        let suffix = format!(" ({i})");
        let base: String = name.chars().take(MAX_NAME_LEN.saturating_sub(suffix.chars().count())).collect();
        let cand = format!("{}{suffix}", base.trim_end());
        if !taken.contains(&cand) {
            return cand;
        }
    }
    unreachable!()
}

fn join_errors(prefix: &str, errs: Vec<String>) -> ApiError {
    const MAX: usize = 30;
    let more = errs.len().saturating_sub(MAX);
    let mut msg = format!("{prefix}: {}", errs.into_iter().take(MAX).collect::<Vec<_>>().join("; "));
    if more > 0 {
        msg.push_str(&format!("; ... and {more} more"));
    }
    ApiError::bad_request(msg)
}

/// Validate nodes to add to an existing harness whose node names are `existing`.
/// Clashing names get a numeric suffix. All-or-nothing: any error rejects the batch.
pub fn plan_import_nodes(req: &ImportNodes, harness_id: Uuid, existing: &HashSet<String>) -> ApiResult<Vec<Node>> {
    let mut errs = Vec::new();
    if req.nodes.is_empty() {
        errs.push("no nodes given".to_string());
    }
    let mut taken = existing.clone();
    taken.insert(db::OPEN_NAME.to_string());
    let mut out = Vec::new();
    for (i, en) in req.nodes.iter().enumerate() {
        if en.is_open {
            errs.push(format!("node #{}: the OPEN node cannot be imported", i + 1));
            continue;
        }
        if let Some(mut n) = plan_node(en, harness_id, &mut errs) {
            n.row.name = unique_name(&n.row.name, &taken);
            taken.insert(n.row.name.clone());
            out.push(n);
        }
    }
    if !errs.is_empty() {
        return Err(join_errors("node import failed", errs));
    }
    Ok(out)
}

/// Insert nodes into an existing harness. Call inside a transaction.
pub async fn import_nodes(conn: &mut PgConnection, harness_id: Uuid, req: &ImportNodes) -> ApiResult<Vec<Node>> {
    db::lock_harness(conn, harness_id).await?;
    let existing: HashSet<String> = sqlx::query_as::<_, (String,)>("SELECT name FROM node WHERE harness_id = $1")
        .bind(harness_id)
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .map(|r| r.0)
        .collect();
    let plan = plan_import_nodes(req, harness_id, &existing)?;
    for n in &plan {
        db::insert_node_tree(conn, n).await?;
    }
    db::bump(conn, harness_id).await?;
    Ok(plan)
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Insert a harness from an export document. Call inside a transaction.
pub async fn import(conn: &mut PgConnection, e: &ExportHarness) -> ApiResult<Harness> {
    let hid = Uuid::new_v4();
    let plan = plan_import(e, hid)?;
    let h = sqlx::query_as::<_, Harness>(
        "INSERT INTO harness (id, name, description) VALUES ($1, $2, $3) RETURNING *",
    )
    .bind(hid)
    .bind(&plan.name)
    .bind(&plan.description)
    .fetch_one(&mut *conn)
    .await?;
    for n in &plan.nodes {
        db::insert_node_tree(conn, n).await?;
    }
    for w in &plan.wires {
        db::insert_wire(conn, w).await?;
    }
    Ok(h)
}

// ---------- CSV ----------

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn build_csv(nodes: &[Node], wires: &[Wire]) -> String {
    let pins = pin_lookup(nodes);
    let mut rows: Vec<[String; 13]> = wires
        .iter()
        .map(|w| {
            let end = |id: &Uuid| -> [String; 4] {
                match pins.get(id) {
                    Some((n, c, p, l)) => [n.to_string(), c.to_string(), p.to_string(), l.unwrap_or("").to_string()],
                    None => ["?".into(), "?".into(), "?".into(), String::new()],
                }
            };
            let [fnode, fconn, fpin, flabel] = end(&w.from_pin);
            let [tnode, tconn, tpin, tlabel] = end(&w.to_pin);
            [
                fnode,
                fconn,
                fpin,
                flabel,
                tnode,
                tconn,
                tpin,
                tlabel,
                w.color.clone().unwrap_or_default(),
                w.gauge.clone().unwrap_or_default(),
                w.label.clone().unwrap_or_default(),
                w.multiwire.to_string(),
                w.notes.clone().unwrap_or_default(),
            ]
        })
        .collect();
    // node, connector, numeric pin
    rows.sort_by(|a, b| {
        let k = |r: &[String; 13]| (r[0].clone(), r[1].clone(), r[2].parse::<i64>().unwrap_or(i64::MAX));
        k(a).cmp(&k(b)).then_with(|| a.cmp(b))
    });
    let mut out = String::from(
        "from_node,from_connector,from_pin,from_label,to_node,to_connector,to_pin,to_label,color,gauge,label,multiwire,notes\r\n",
    );
    for r in rows {
        out.push_str(&r.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// Filename-safe version of a harness name for Content-Disposition.
pub fn safe_filename(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || " -_.()".contains(c) { c } else { '_' })
        .collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "harness".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::collections::BTreeMap;

    fn sample() -> ExportHarness {
        let mut labels = BTreeMap::new();
        labels.insert(1, "CAN_H".to_string());
        let wire = |from: &str, to: &str, label: Option<&str>| ExportWire {
            from: from.into(),
            to: to.into(),
            color: None,
            gauge: None,
            label: label.map(Into::into),
            multiwire: false,
            notes: None,
        };
        ExportHarness {
            format: FORMAT.into(),
            name: "LV".into(),
            description: String::new(),
            nodes: vec![
                ExportNode {
                    name: "BMS".into(),
                    description: String::new(),
                    x: 10.0,
                    y: 20.0,
                    color: Some("red".into()),
                    is_open: false,
                    is_through: false,
                    connectors: vec![ExportConnector {
                        name: "J1".into(),
                        part_number: None,
                        pin_count: 3,
                        sort_order: 0,
                        pin_labels: labels,
                    }],
                },
                ExportNode {
                    name: "Main.ECU".into(),
                    description: String::new(),
                    x: 0.0,
                    y: 0.0,
                    color: None,
                    is_open: false,
                    is_through: false,
                    connectors: vec![ExportConnector {
                        name: "J2".into(),
                        part_number: Some("PN-1".into()),
                        pin_count: 2,
                        sort_order: 0,
                        pin_labels: BTreeMap::new(),
                    }],
                },
            ],
            wires: vec![
                wire("BMS.J1.1", "Main.ECU.J2.2", Some("a, \"b\"")),
                wire("BMS.J1.2", "OPEN.OPEN.1", None),
            ],
        }
    }

    #[test]
    fn import_adds_open_and_resolves_dotted_names() {
        let p = plan_import(&sample(), Uuid::new_v4()).unwrap();
        assert_eq!(p.nodes.len(), 3);
        assert!(p.nodes[0].row.is_open);
        assert_eq!(p.wires.len(), 2);
    }

    #[test]
    fn import_reports_unresolved() {
        let mut e = sample();
        e.wires[0].to = "Nope.J1.1".into();
        e.wires[1].from = "BMS.J1.9".into();
        let err = plan_import(&e, Uuid::new_v4()).unwrap_err();
        assert_eq!(err.status, actix_web::http::StatusCode::BAD_REQUEST);
        assert!(err.msg.contains("Nope.J1.1"), "{}", err.msg);
        assert!(err.msg.contains("has no pin 9"), "{}", err.msg);
    }

    #[test]
    fn export_import_roundtrip_and_csv() {
        let hid = Uuid::new_v4();
        let p = plan_import(&sample(), hid).unwrap();
        let h = Harness {
            id: hid,
            name: p.name.clone(),
            description: p.description.clone(),
            revision: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let ex = build_export(&h, &p.nodes, &p.wires);
        let p2 = plan_import(&ex, Uuid::new_v4()).unwrap();
        let ex2 = build_export(&h, &p2.nodes, &p2.wires);
        assert_eq!(serde_json::to_value(&ex).unwrap(), serde_json::to_value(&ex2).unwrap());
        assert_eq!(ex.nodes[0].name, "OPEN");
        let csv = build_csv(&p.nodes, &p.wires);
        assert!(csv.contains("\"a, \"\"b\"\"\""), "{csv}");
        assert_eq!(csv.lines().count(), 3);
    }

    #[test]
    fn import_nodes_renames_clashes_and_keeps_through() {
        let mut n = sample().nodes[0].clone();
        n.is_through = true;
        let req = ImportNodes { nodes: vec![n.clone(), n.clone()] };
        let existing: HashSet<String> = ["BMS".to_string()].into();
        let out = plan_import_nodes(&req, Uuid::new_v4(), &existing).unwrap();
        let names: Vec<_> = out.iter().map(|n| n.row.name.as_str()).collect();
        assert_eq!(names, ["BMS (2)", "BMS (3)"]);
        assert!(out[0].row.is_through);
        assert_eq!(out[0].connectors[0].pins.len(), 3);
        assert_eq!(out[0].connectors[0].pins[0].label.as_deref(), Some("CAN_H"));
    }

    #[test]
    fn import_nodes_rejects_bad_input() {
        let mut n = sample().nodes[0].clone();
        n.connectors[0].pin_count = 0;
        let mut open = n.clone();
        open.is_open = true;
        let req = ImportNodes { nodes: vec![n, open] };
        let err = plan_import_nodes(&req, Uuid::new_v4(), &HashSet::new()).unwrap_err();
        assert!(err.msg.contains("pin_count"), "{}", err.msg);
        assert!(err.msg.contains("OPEN node cannot be imported"), "{}", err.msg);
        assert!(plan_import_nodes(&ImportNodes { nodes: vec![] }, Uuid::new_v4(), &HashSet::new()).is_err());
    }

    #[test]
    fn node_json_minimal_and_old_exports_parse() {
        // Minimal AI-style node: no x/y/color/description/is_through/part_number/sort_order.
        let req: ImportNodes = serde_json::from_str(
            r#"{"nodes":[{"name":"ECU","connectors":[{"name":"J1","pin_count":2,"pin_labels":{"1":"GND"}}]}]}"#,
        )
        .unwrap();
        let out = plan_import_nodes(&req, Uuid::new_v4(), &HashSet::new()).unwrap();
        assert!(!out[0].row.is_through);
        assert_eq!(out[0].connectors[0].pins[0].label.as_deref(), Some("GND"));
    }

    #[test]
    fn unique_name_suffixes() {
        let taken: HashSet<String> = ["A".into(), "A (2)".into()].into();
        assert_eq!(unique_name("B", &taken), "B");
        assert_eq!(unique_name("A", &taken), "A (3)");
    }

    #[test]
    fn csv_quoting() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("x\"y"), "\"x\"\"y\"");
        assert_eq!(csv_field("l1\nl2"), "\"l1\nl2\"");
    }
}
