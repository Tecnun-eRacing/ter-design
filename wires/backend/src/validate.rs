//! Pure design-rule checks over a loaded harness.

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use crate::models::{Issue, IssueKind, Node, Severity, Wire};

struct PinInfo {
    /// "Node.Connector.Pin (label)"
    display: String,
    /// "Node.Connector"
    connector_display: String,
    connector_id: Uuid,
    is_open: bool,
    is_through: bool,
}

fn pin_index(nodes: &[Node]) -> HashMap<Uuid, PinInfo> {
    let mut m = HashMap::new();
    for n in nodes {
        for c in &n.connectors {
            for p in &c.pins {
                let mut display = format!("{}.{}.{}", n.row.name, c.row.name, p.number);
                if let Some(l) = p.label.as_deref().filter(|l| !l.is_empty()) {
                    display.push_str(&format!(" ({l})"));
                }
                m.insert(
                    p.id,
                    PinInfo {
                        display,
                        connector_display: format!("{}.{}", n.row.name, c.row.name),
                        connector_id: c.row.id,
                        is_open: n.row.is_open,
                        is_through: n.row.is_through,
                    },
                );
            }
        }
    }
    m
}

/// Run all checks. Output order: errors first, then by message.
pub fn check(nodes: &[Node], wires: &[Wire]) -> Vec<Issue> {
    let pins = pin_index(nodes);
    let name = |id: &Uuid| -> String {
        pins.get(id)
            .map(|p| p.display.clone())
            .unwrap_or_else(|| format!("<unknown pin {id}>"))
    };
    let mut issues = Vec::new();

    // Wires touching each pin (a self wire counts once).
    let mut by_pin: HashMap<Uuid, Vec<&Wire>> = HashMap::new();
    for w in wires {
        by_pin.entry(w.from_pin).or_default().push(w);
        if w.to_pin != w.from_pin {
            by_pin.entry(w.to_pin).or_default().push(w);
        }
    }

    for (pid, info) in &pins {
        if info.is_open {
            continue;
        }
        let ws = by_pin.get(pid).map(Vec::as_slice).unwrap_or(&[]);
        if ws.is_empty() {
            // (2) unconnected pin
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::UnconnectedPin,
                message: format!("{} is not connected", info.display),
                pin_ids: vec![*pid],
                wire_ids: vec![],
            });
        } else if info.is_through && ws.len() == 1 {
            // (6) pass-through pin wired on one side only
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::ThroughPinOneSide,
                message: format!("{} is a pass-through pin but only one side is wired", info.display),
                pin_ids: vec![*pid],
                wire_ids: ws.iter().map(|w| w.id).collect(),
            });
        } else if ws.len() > if info.is_through { 2 } else { 1 } && ws.iter().any(|w| !w.multiwire) {
            // (1) several wires on one pin, not all flagged multiwire
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::MultipleWiresOnPin,
                message: format!(
                    "{} has {} wires{} (mark them as multiwire if intended)",
                    info.display,
                    ws.len(),
                    if info.is_through { ", a pass-through pin expects 2" } else { "" }
                ),
                pin_ids: vec![*pid],
                wire_ids: ws.iter().map(|w| w.id).collect(),
            });
        }
    }

    // (4) duplicate wires: same unordered pin pair
    let mut pairs: BTreeMap<(Uuid, Uuid), Vec<Uuid>> = BTreeMap::new();
    for w in wires {
        if w.from_pin == w.to_pin {
            continue;
        }
        let key = if w.from_pin < w.to_pin { (w.from_pin, w.to_pin) } else { (w.to_pin, w.from_pin) };
        pairs.entry(key).or_default().push(w.id);
    }
    for ((a, b), ids) in pairs {
        if ids.len() > 1 {
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::DuplicateWire,
                message: format!("{} and {} are connected by {} wires", name(&a), name(&b), ids.len()),
                pin_ids: vec![a, b],
                wire_ids: ids,
            });
        }
    }

    for w in wires {
        if w.from_pin == w.to_pin {
            // (3) self wire
            issues.push(Issue {
                severity: Severity::Error,
                kind: IssueKind::SelfWire,
                message: format!("wire connects {} to itself", name(&w.from_pin)),
                pin_ids: vec![w.from_pin],
                wire_ids: vec![w.id],
            });
            continue;
        }
        // (5) both ends on the same connector
        if let (Some(a), Some(b)) = (pins.get(&w.from_pin), pins.get(&w.to_pin))
            && a.connector_id == b.connector_id
        {
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::SameConnectorWire,
                message: format!(
                    "wire {} to {} stays within connector {}",
                    a.display, b.display, a.connector_display
                ),
                pin_ids: vec![w.from_pin, w.to_pin],
                wire_ids: vec![w.id],
            });
        }
    }

    issues.sort_by(|x, y| {
        let rank = |s: Severity| match s {
            Severity::Error => 0,
            Severity::Warning => 1,
        };
        rank(x.severity)
            .cmp(&rank(y.severity))
            .then_with(|| x.message.cmp(&y.message))
            .then_with(|| x.wire_ids.cmp(&y.wire_ids))
    });
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Connector, ConnectorRow, NodeRow, Pin};

    struct B {
        nodes: Vec<Node>,
        hid: Uuid,
    }

    impl B {
        fn new() -> Self {
            let hid = Uuid::new_v4();
            let mut b = B { nodes: vec![], hid };
            b.node("OPEN", true, &[("OPEN", 1)]);
            b
        }
        fn node(&mut self, name: &str, is_open: bool, conns: &[(&str, i32)]) {
            let nid = Uuid::new_v4();
            let connectors = conns
                .iter()
                .enumerate()
                .map(|(i, (cn, count))| {
                    let cid = Uuid::new_v4();
                    Connector {
                        row: ConnectorRow {
                            id: cid,
                            node_id: nid,
                            name: cn.to_string(),
                            part_number: None,
                            pin_count: *count,
                            sort_order: i as i32,
                        },
                        pins: (1..=*count)
                            .map(|n| Pin { id: Uuid::new_v4(), connector_id: cid, number: n, label: None })
                            .collect(),
                    }
                })
                .collect();
            self.nodes.push(Node {
                row: NodeRow {
                    id: nid,
                    harness_id: self.hid,
                    name: name.into(),
                    description: String::new(),
                    x: 0.0,
                    y: 0.0,
                    color: None,
                    is_open,
                    is_through: false,
                },
                connectors,
            });
        }
        fn pin(&self, node: &str, conn: &str, n: i32) -> Uuid {
            let nd = self.nodes.iter().find(|x| x.row.name == node).unwrap();
            let c = nd.connectors.iter().find(|x| x.row.name == conn).unwrap();
            c.pins.iter().find(|p| p.number == n).unwrap().id
        }
        fn wire(&self, a: Uuid, b: Uuid, multiwire: bool) -> Wire {
            Wire {
                id: Uuid::new_v4(),
                harness_id: self.hid,
                from_pin: a,
                to_pin: b,
                color: None,
                gauge: None,
                label: None,
                multiwire,
                notes: None,
            }
        }
    }

    fn kinds(issues: &[Issue], k: IssueKind) -> Vec<&Issue> {
        issues.iter().filter(|i| i.kind == k).collect()
    }

    #[test]
    fn empty_harness_has_no_issues() {
        let b = B::new();
        assert!(check(&b.nodes, &[]).is_empty());
    }

    #[test]
    fn multiple_wires_on_pin_warns() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 1)]);
        b.node("B", false, &[("J1", 2)]);
        b.nodes[1].connectors[0].pins[0].label = Some("CAN_H".into());
        let a1 = b.pin("A", "J1", 1);
        let w = vec![b.wire(a1, b.pin("B", "J1", 1), false), b.wire(a1, b.pin("B", "J1", 2), false)];
        let issues = check(&b.nodes, &w);
        let m = kinds(&issues, IssueKind::MultipleWiresOnPin);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].pin_ids, vec![a1]);
        assert_eq!(m[0].wire_ids.len(), 2);
        assert!(m[0].message.starts_with("A.J1.1 (CAN_H) has 2 wires"), "{}", m[0].message);
        assert_eq!(m[0].severity, Severity::Warning);
        assert!(kinds(&issues, IssueKind::UnconnectedPin).is_empty());
    }

    #[test]
    fn multiwire_suppresses_multiple_warning() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 1)]);
        b.node("B", false, &[("J1", 2)]);
        let a1 = b.pin("A", "J1", 1);
        let w = vec![b.wire(a1, b.pin("B", "J1", 1), true), b.wire(a1, b.pin("B", "J1", 2), true)];
        assert!(check(&b.nodes, &w).is_empty());
        // one non-multiwire wire is enough to warn again
        let w = vec![b.wire(a1, b.pin("B", "J1", 1), true), b.wire(a1, b.pin("B", "J1", 2), false)];
        assert_eq!(kinds(&check(&b.nodes, &w), IssueKind::MultipleWiresOnPin).len(), 1);
    }

    #[test]
    fn unconnected_pin_warns() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 2)]);
        let issues = check(&b.nodes, &[]);
        let u = kinds(&issues, IssueKind::UnconnectedPin);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].message, "A.J1.1 is not connected");
        assert_eq!(u[1].message, "A.J1.2 is not connected");
    }

    #[test]
    fn open_wire_suppresses_unconnected_and_open_pin_is_exempt() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 2)]);
        let open = b.pin("OPEN", "OPEN", 1);
        let w = vec![
            b.wire(b.pin("A", "J1", 1), open, false),
            b.wire(b.pin("A", "J1", 2), open, false),
        ];
        // OPEN pin has 2 non-multiwire wires but is exempt.
        assert!(check(&b.nodes, &w).is_empty());
    }

    #[test]
    fn duplicate_wire_warns() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 1)]);
        b.node("B", false, &[("J1", 1)]);
        let (a, c) = (b.pin("A", "J1", 1), b.pin("B", "J1", 1));
        let w = vec![b.wire(a, c, true), b.wire(c, a, true)];
        let issues = check(&b.nodes, &w);
        let d = kinds(&issues, IssueKind::DuplicateWire);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].wire_ids.len(), 2);
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn self_wire_is_error_and_first() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 2)]);
        let a1 = b.pin("A", "J1", 1);
        let w = vec![b.wire(a1, a1, false)];
        let issues = check(&b.nodes, &w);
        assert_eq!(issues[0].kind, IssueKind::SelfWire);
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(kinds(&issues, IssueKind::SelfWire).len(), 1);
        // pin 1 is "connected" (once), pin 2 not
        let u = kinds(&issues, IssueKind::UnconnectedPin);
        assert_eq!(u.len(), 1);
        assert!(kinds(&issues, IssueKind::MultipleWiresOnPin).is_empty());
        assert!(kinds(&issues, IssueKind::SameConnectorWire).is_empty());
    }

    #[test]
    fn through_pin_expects_two_wires() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 3)]);
        b.node("T", false, &[("X1", 4)]);
        b.node("C", false, &[("J1", 3)]);
        b.nodes[2].row.is_through = true;
        let t = |n| b.pin("T", "X1", n);
        let w = vec![
            // pin 1: two wires, one per side -> fine
            b.wire(b.pin("A", "J1", 1), t(1), false),
            b.wire(t(1), b.pin("C", "J1", 1), false),
            // pin 2: one side only
            b.wire(b.pin("A", "J1", 2), t(2), false),
            // pin 3: three wires
            b.wire(b.pin("A", "J1", 3), t(3), false),
            b.wire(t(3), b.pin("C", "J1", 2), false),
            b.wire(t(3), b.pin("C", "J1", 3), false),
        ];
        let issues = check(&b.nodes, &w);
        let one = kinds(&issues, IssueKind::ThroughPinOneSide);
        assert_eq!(one.len(), 1, "{issues:?}");
        assert_eq!(one[0].pin_ids, vec![t(2)]);
        assert!(one[0].message.starts_with("T.X1.2 is a pass-through pin"), "{}", one[0].message);
        let multi = kinds(&issues, IssueKind::MultipleWiresOnPin);
        assert_eq!(multi.len(), 1, "{issues:?}");
        assert_eq!(multi[0].pin_ids, vec![t(3)]);
        // pin 4 unconnected
        let u = kinds(&issues, IssueKind::UnconnectedPin);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].pin_ids, vec![t(4)]);
        assert_eq!(issues.len(), 3, "{issues:?}");
    }

    #[test]
    fn same_connector_wire_warns() {
        let mut b = B::new();
        b.node("A", false, &[("J1", 2), ("J2", 1)]);
        let w = vec![
            b.wire(b.pin("A", "J1", 1), b.pin("A", "J1", 2), false),
            b.wire(b.pin("A", "J2", 1), b.pin("OPEN", "OPEN", 1), false),
        ];
        let issues = check(&b.nodes, &w);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].kind, IssueKind::SameConnectorWire);
        assert!(issues[0].message.contains("A.J1"));
    }
}
