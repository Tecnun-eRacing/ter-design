// Editor state: loaded harness, selection, hover, view filters, viewport.
import { SvelteSet } from 'svelte/reactivity';
import { api } from './api';
import { colorKey } from './colors';
import { toast, toastError } from './session.svelte';
import {
  HEADER_H,
  facingSides,
  layoutNode,
  unionRect,
  type Anchor,
  type NodeLayout,
  type Pt,
  type Rect,
} from './geometry';
import { placeNodes } from './nodeJson';
import type { Connector, HarnessFull, Issue, Node, NodeJson, Pin, Severity, Wire } from './types';

export type Selection = { kind: 'node' | 'connector' | 'wire'; id: string } | null;

export interface PinRef {
  pin: Pin;
  conn: Connector;
  node: Node;
}

export interface DrawWire {
  wire: Wire;
  a: Anchor;
  b: Anchor;
}

export interface DrawBundle {
  key: string;
  nodeA: string;
  nodeB: string;
  wires: Wire[];
  a: Anchor;
  b: Anchor;
}

export interface ColorStat {
  key: string; // normalised color text, "" = no color
  color: string | null;
  count: number;
}

const sevRank = (s: Severity) => (s === 'error' ? 2 : 1);

class EditorState {
  harnessId = $state<string | null>(null);
  full = $state<HarnessFull | null>(null);
  loadError = $state<string | null>(null);

  selection = $state<Selection>(null);
  /** Extra node multi-selection (Ctrl/Shift-click, Shift-drag box). See selectedNodeIds. */
  multi = new SvelteSet<string>();
  /** Last pointer position over the canvas (world coords), for paste. */
  mouseWorld: Pt | null = null;
  hoverPin = $state<string | null>(null);
  hoverWire = $state<string | null>(null);
  hoverBundle = $state<string | null>(null);

  tab = $state<'canvas' | 'table'>('canvas');
  showWarnings = $state(true);
  showLabels = $state(false);
  showIssues = $state(true);

  // view filters
  hidden = new SvelteSet<string>();
  collapsed = new SvelteSet<string>();
  collapseAll = $state(false);
  hideOpen = $state(false);
  onlyIssues = $state(false);
  focusNode = $state<string | null>(null);
  disabledColors = new SvelteSet<string>();
  search = $state('');

  // viewport: screen = (world - (x, y)) * k
  view = $state({ x: -40, y: -40, k: 1 });
  canvasW = $state(800);
  canvasH = $state(600);

  /** true while panning, dragging a node or drawing a wire (polling pauses) */
  busy = $state(false);
  draft = $state<{ fromPin: string; x: number; y: number } | null>(null);
  flash = $state<{ pins: Set<string>; wires: Set<string>; n: number } | null>(null);
  private flashSeq = 0;
  /** set on load; the Canvas fits the view once it knows its size */
  pendingFit = $state(false);
  /** true until the user pans/zooms: canvas resizes then re-fit automatically */
  autoFit = false;

  // ---------- derived indexes ----------
  nodes = $derived(this.full?.nodes ?? []);
  wires = $derived(this.full?.wires ?? []);
  issues = $derived(this.full?.issues ?? []);

  nodeById = $derived(new Map(this.nodes.map((n) => [n.id, n])));

  /** Selected node ids: the multi-selection plus the inspector's node selection. */
  selectedNodeIds = $derived.by(() => {
    const s = new Set<string>();
    for (const id of this.multi) if (this.nodeById.has(id)) s.add(id);
    if (this.selection?.kind === 'node' && this.nodeById.has(this.selection.id)) s.add(this.selection.id);
    return s;
  });
  openNode = $derived(this.nodes.find((n) => n.is_open) ?? null);

  pinIndex = $derived.by(() => {
    const m = new Map<string, PinRef>();
    for (const node of this.nodes) for (const conn of node.connectors) for (const pin of conn.pins) m.set(pin.id, { pin, conn, node });
    return m;
  });

  connIndex = $derived.by(() => {
    const m = new Map<string, { conn: Connector; node: Node }>();
    for (const node of this.nodes) for (const conn of node.connectors) m.set(conn.id, { conn, node });
    return m;
  });

  wireById = $derived(new Map(this.wires.map((w) => [w.id, w])));

  wiresByPin = $derived.by(() => {
    const m = new Map<string, Wire[]>();
    const add = (p: string, w: Wire) => {
      const l = m.get(p);
      if (l) l.push(w);
      else m.set(p, [w]);
    };
    for (const w of this.wires) {
      add(w.from_pin, w);
      if (w.to_pin !== w.from_pin) add(w.to_pin, w);
    }
    return m;
  });

  issuePins = $derived.by(() => {
    const m = new Map<string, Severity>();
    for (const i of this.issues) for (const p of i.pin_ids) {
      const cur = m.get(p);
      if (!cur || sevRank(i.severity) > sevRank(cur)) m.set(p, i.severity);
    }
    return m;
  });

  issueWires = $derived.by(() => {
    const m = new Map<string, Severity>();
    for (const i of this.issues) for (const w of i.wire_ids) {
      const cur = m.get(w);
      if (!cur || sevRank(i.severity) > sevRank(cur)) m.set(w, i.severity);
    }
    return m;
  });

  errorCount = $derived(this.issues.filter((i) => i.severity === 'error').length);
  warningCount = $derived(this.issues.filter((i) => i.severity === 'warning').length);

  layouts = $derived.by(() => {
    const m = new Map<string, NodeLayout>();
    for (const n of this.nodes) m.set(n.id, layoutNode(n, this.isCollapsed(n)));
    return m;
  });

  /** node id -> set of directly wired node ids */
  neighbours = $derived.by(() => {
    const m = new Map<string, Set<string>>();
    for (const w of this.wires) {
      const a = this.pinIndex.get(w.from_pin)?.node.id;
      const b = this.pinIndex.get(w.to_pin)?.node.id;
      if (!a || !b) continue;
      if (!m.has(a)) m.set(a, new Set());
      if (!m.has(b)) m.set(b, new Set());
      m.get(a)!.add(b);
      m.get(b)!.add(a);
    }
    return m;
  });

  visibleNodeIds = $derived.by(() => {
    const s = new Set<string>();
    const focus = this.focusNode ? new Set([this.focusNode, ...(this.neighbours.get(this.focusNode) ?? [])]) : null;
    for (const n of this.nodes) {
      if (this.hidden.has(n.id)) continue;
      if (n.is_open && this.hideOpen) continue;
      if (focus && !focus.has(n.id)) continue;
      s.add(n.id);
    }
    return s;
  });

  searchMatch = $derived.by(() => {
    const q = this.search.trim().toLowerCase();
    const res = { active: q.length > 0, nodes: new Set<string>(), conns: new Set<string>(), pins: new Set<string>(), wires: new Set<string>() };
    if (!res.active) return res;
    const hit = (s: string | null | undefined) => !!s && s.toLowerCase().includes(q);
    for (const n of this.nodes) {
      let any = hit(n.name) || hit(n.description);
      for (const c of n.connectors) {
        let cHit = hit(c.name) || hit(c.part_number);
        for (const p of c.pins) {
          if (hit(p.label)) {
            res.pins.add(p.id);
            cHit = true;
          }
        }
        if (cHit) {
          res.conns.add(c.id);
          any = true;
        }
      }
      if (any) res.nodes.add(n.id);
    }
    for (const w of this.wires) {
      if (hit(w.label) || hit(w.gauge) || hit(w.color) || hit(w.notes)) {
        res.wires.add(w.id);
        res.pins.add(w.from_pin);
        res.pins.add(w.to_pin);
        const a = this.pinIndex.get(w.from_pin);
        const b = this.pinIndex.get(w.to_pin);
        if (a) res.nodes.add(a.node.id);
        if (b) res.nodes.add(b.node.id);
      }
    }
    return res;
  });

  presentColors = $derived.by(() => {
    const m = new Map<string, ColorStat>();
    for (const w of this.wires) {
      const k = colorKey(w.color);
      const cur = m.get(k);
      if (cur) cur.count++;
      else m.set(k, { key: k, color: w.color && w.color.trim() ? w.color.trim() : null, count: 1 });
    }
    return [...m.values()].sort((a, b) => b.count - a.count || a.key.localeCompare(b.key));
  });

  visibleWires = $derived.by(() => {
    return this.wires.filter((w) => {
      const a = this.pinIndex.get(w.from_pin);
      const b = this.pinIndex.get(w.to_pin);
      if (!a || !b) return false;
      if (!this.visibleNodeIds.has(a.node.id) || !this.visibleNodeIds.has(b.node.id)) return false;
      if (this.disabledColors.has(colorKey(w.color))) return false;
      if (this.onlyIssues && !this.issueWires.has(w.id)) return false;
      return true;
    });
  });

  /** Geometry for every visible wire: single wires and bundles (for collapsed nodes). */
  drawables = $derived.by(() => {
    const singles: DrawWire[] = [];
    const groups = new Map<string, { nodeA: Node; nodeB: Node; wires: Wire[] }>();
    for (const w of this.visibleWires) {
      const a = this.pinIndex.get(w.from_pin)!;
      const b = this.pinIndex.get(w.to_pin)!;
      const ca = this.isCollapsed(a.node);
      const cb = this.isCollapsed(b.node);
      if (ca || cb) {
        if (a.node.id === b.node.id) continue; // hidden inside a collapsed box
        const [n1, n2] = a.node.id < b.node.id ? [a.node, b.node] : [b.node, a.node];
        const key = n1.id + '|' + n2.id;
        const g = groups.get(key);
        if (g) g.wires.push(w);
        else groups.set(key, { nodeA: n1, nodeB: n2, wires: [w] });
        continue;
      }
      const ra = this.nodeRect(a.node);
      const rb = this.nodeRect(b.node);
      let sides: [Anchor['side'], Anchor['side']];
      if (a.node.id === b.node.id) sides = ['right', 'right'];
      else sides = facingSides(ra, rb);
      const la = this.layouts.get(a.node.id)!;
      const lb = this.layouts.get(b.node.id)!;
      singles.push({
        wire: w,
        a: { x: sides[0] === 'right' ? ra.x + ra.w : ra.x, y: ra.y + (la.pinY.get(w.from_pin) ?? HEADER_H / 2), side: sides[0] },
        b: { x: sides[1] === 'right' ? rb.x + rb.w : rb.x, y: rb.y + (lb.pinY.get(w.to_pin) ?? HEADER_H / 2), side: sides[1] },
      });
    }
    const bundles: DrawBundle[] = [];
    for (const [key, g] of groups) {
      const ra = this.nodeRect(g.nodeA);
      const rb = this.nodeRect(g.nodeB);
      const sides = facingSides(ra, rb);
      const yFor = (node: Node, r: Rect) => {
        if (this.isCollapsed(node)) return r.y + HEADER_H / 2;
        const l = this.layouts.get(node.id)!;
        let sum = 0, n = 0;
        for (const w of g.wires) for (const p of [w.from_pin, w.to_pin]) {
          if (this.pinIndex.get(p)?.node.id === node.id) {
            sum += l.pinY.get(p) ?? HEADER_H / 2;
            n++;
          }
        }
        return r.y + (n ? sum / n : HEADER_H / 2);
      };
      bundles.push({
        key,
        nodeA: g.nodeA.id,
        nodeB: g.nodeB.id,
        wires: g.wires,
        a: { x: sides[0] === 'right' ? ra.x + ra.w : ra.x, y: yFor(g.nodeA, ra), side: sides[0] },
        b: { x: sides[1] === 'right' ? rb.x + rb.w : rb.x, y: yFor(g.nodeB, rb), side: sides[1] },
      });
    }
    return { singles, bundles };
  });

  /** Pins and wires related to the hovered pin / wire / bundle. */
  highlight = $derived.by(() => {
    const pins = new Set<string>();
    const wires = new Set<string>();
    const addWire = (w: Wire) => {
      wires.add(w.id);
      pins.add(w.from_pin);
      pins.add(w.to_pin);
    };
    if (this.hoverPin) {
      pins.add(this.hoverPin);
      for (const w of this.wiresByPin.get(this.hoverPin) ?? []) addWire(w);
    } else if (this.hoverWire) {
      const w = this.wireById.get(this.hoverWire);
      if (w) addWire(w);
    } else if (this.hoverBundle) {
      const b = this.drawables.bundles.find((x) => x.key === this.hoverBundle);
      if (b) for (const w of b.wires) addWire(w);
    }
    return { active: pins.size > 0 || wires.size > 0, pins, wires };
  });

  // ---------- selection ----------
  /** Replace the whole selection (clears the node multi-selection). */
  selectOnly(sel: Selection) {
    this.multi.clear();
    this.selection = sel;
  }

  /** Ctrl/Shift-click: add or remove a node from the multi-selection. */
  toggleNodeSelected(id: string) {
    if (this.selection?.kind === 'node') this.multi.add(this.selection.id);
    if (this.multi.has(id)) {
      this.multi.delete(id);
      const next = [...this.multi][0];
      this.selection = next ? { kind: 'node', id: next } : null;
    } else {
      this.multi.add(id);
      this.selection = { kind: 'node', id };
    }
  }

  setNodeSelection(ids: string[]) {
    this.multi.clear();
    for (const id of ids) this.multi.add(id);
    this.selection = ids.length ? { kind: 'node', id: ids[0] } : null;
  }

  /** Nodes to copy: the selected nodes, or the node of the selected connector. */
  nodesForCopy(): Node[] {
    const ids = new Set(this.selectedNodeIds);
    if (!ids.size && this.selection?.kind === 'connector') {
      const r = this.connIndex.get(this.selection.id);
      if (r) ids.add(r.node.id);
    }
    return this.nodes.filter((n) => ids.has(n.id) && !n.is_open);
  }

  /**
   * Add nodes (connectors + pins, no wires) at `at`, then select them.
   * Throws on API errors so callers can show them where they like.
   */
  async importNodesAt(nodes: NodeJson[], at: Pt): Promise<Node[]> {
    const id = this.harnessId;
    if (!id) return [];
    const placed = placeNodes(nodes, at);
    let out: Node[];
    try {
      out = await api.importNodes(id, { nodes: placed });
    } finally {
      await this.reload().catch(() => {});
    }
    this.setNodeSelection(out.map((n) => n.id));
    for (const n of out) this.hidden.delete(n.id);
    const renamed = out.filter((n, i) => placed[i] && n.name !== placed[i].name).map((n) => n.name);
    toast(
      `Added ${out.length} node${out.length === 1 ? '' : 's'}` + (renamed.length ? ` (name taken, renamed: ${renamed.join(', ')})` : ''),
    );
    return out;
  }

  // ---------- helpers ----------
  isCollapsed(n: Node): boolean {
    if (n.is_open) return false;
    return this.collapseAll || this.collapsed.has(n.id);
  }

  nodeRect(n: Node): Rect {
    const l = this.layouts.get(n.id);
    return { x: n.x, y: n.y, w: l?.w ?? 220, h: l?.h ?? 40 };
  }

  /** Center (world) of a pin's row; used for centering on issues. */
  pinPoint(pinId: string): Pt | null {
    const r = this.pinIndex.get(pinId);
    if (!r) return null;
    const l = this.layouts.get(r.node.id);
    if (!l) return null;
    return { x: r.node.x + l.w / 2, y: r.node.y + (l.pinY.get(pinId) ?? HEADER_H / 2) };
  }

  pinName(pinId: string, withLabel = true): string {
    const r = this.pinIndex.get(pinId);
    if (!r) return '?';
    const base = r.node.is_open ? 'OPEN' : `${r.node.name}.${r.conn.name}.${r.pin.number}`;
    return withLabel && r.pin.label ? `${base} (${r.pin.label})` : base;
  }

  isOpenPin(pinId: string): boolean {
    return this.pinIndex.get(pinId)?.node.is_open ?? false;
  }

  // ---------- loading ----------
  reset(id: string) {
    this.harnessId = id;
    this.full = null;
    this.loadError = null;
    this.selection = null;
    this.multi.clear();
    this.mouseWorld = null;
    this.hoverPin = this.hoverWire = this.hoverBundle = null;
    this.hidden.clear();
    this.collapsed.clear();
    this.disabledColors.clear();
    this.collapseAll = false;
    this.hideOpen = false;
    this.onlyIssues = false;
    this.focusNode = null;
    this.search = '';
    this.tab = 'canvas';
    this.busy = false;
    this.draft = null;
    this.flash = null;
    this.pendingFit = true;
    this.autoFit = true;
  }

  async reload() {
    const id = this.harnessId;
    if (!id) return;
    try {
      const f = await api.full(id);
      if (id !== this.harnessId) return;
      this.full = f;
      this.loadError = null;
    } catch (e) {
      this.loadError = e instanceof Error ? e.message : String(e);
      throw e;
    }
  }

  async poll() {
    const id = this.harnessId;
    if (!id || !this.full || this.busy) return;
    try {
      const r = await api.revision(id);
      if (this.busy || id !== this.harnessId || !this.full) return;
      if (r.revision !== this.full.harness.revision) await this.reload();
    } catch {
      /* ignore polling errors (401 handled globally) */
    }
  }

  /** Run a mutation, toast errors, then reload the full harness. */
  async act<T>(fn: () => Promise<T>): Promise<T | undefined> {
    let out: T | undefined;
    try {
      out = await fn();
    } catch (e) {
      toastError(e);
    }
    try {
      await this.reload();
    } catch (e) {
      toastError(e);
    }
    return out;
  }

  // ---------- viewport ----------
  screenToWorld(sx: number, sy: number): Pt {
    return { x: this.view.x + sx / this.view.k, y: this.view.y + sy / this.view.k };
  }

  viewCenter(): Pt {
    return this.screenToWorld(this.canvasW / 2, this.canvasH / 2);
  }

  zoomAt(sx: number, sy: number, factor: number) {
    this.autoFit = false;
    const k = Math.min(4, Math.max(0.1, this.view.k * factor));
    const w = this.screenToWorld(sx, sy);
    this.view = { x: w.x - sx / k, y: w.y - sy / k, k };
  }

  fitRect(r: Rect, maxK = 1.5, pad = 50) {
    const cw = Math.max(100, this.canvasW);
    const ch = Math.max(100, this.canvasH);
    const k = Math.min(maxK, (cw - 2 * pad) / Math.max(r.w, 1), (ch - 2 * pad) / Math.max(r.h, 1));
    const kk = Math.max(0.1, k);
    this.view = { x: r.x + r.w / 2 - cw / 2 / kk, y: r.y + r.h / 2 - ch / 2 / kk, k: kk };
  }

  fit() {
    const rects = this.nodes.filter((n) => this.visibleNodeIds.has(n.id)).map((n) => this.nodeRect(n));
    const u = unionRect(rects);
    if (u) this.fitRect(u, 1.2);
  }

  /** Center the given world points, zooming out only if they do not fit. */
  centerOn(points: Pt[]) {
    if (!points.length) return;
    this.autoFit = false;
    const u = unionRect(points.map((p) => ({ x: p.x - 60, y: p.y - 40, w: 120, h: 80 })))!;
    const k = this.view.k;
    const fits = u.w * k < this.canvasW - 80 && u.h * k < this.canvasH - 80;
    if (fits) {
      this.view = { x: u.x + u.w / 2 - this.canvasW / 2 / k, y: u.y + u.h / 2 - this.canvasH / 2 / k, k };
    } else {
      this.fitRect(u, k);
    }
  }

  /** Make sure nodes owning these pins are visible under the current filters. */
  revealPins(pinIds: string[]) {
    for (const p of pinIds) {
      const r = this.pinIndex.get(p);
      if (!r) continue;
      this.hidden.delete(r.node.id);
      if (r.node.is_open) this.hideOpen = false;
      if (this.focusNode && this.focusNode !== r.node.id && !this.neighbours.get(this.focusNode)?.has(r.node.id)) this.focusNode = null;
    }
  }

  flashThese(pins: string[], wires: string[]) {
    const n = ++this.flashSeq;
    this.flash = { pins: new Set(pins), wires: new Set(wires), n };
    setTimeout(() => {
      if (this.flash?.n === n) this.flash = null;
    }, 2400);
  }

  /** Select, reveal, center and flash the pins/wires of an issue. */
  focusIssue(issue: Issue) {
    this.tab = 'canvas';
    const pins = new Set(issue.pin_ids);
    for (const wid of issue.wire_ids) {
      const w = this.wireById.get(wid);
      if (w) {
        pins.add(w.from_pin);
        pins.add(w.to_pin);
        this.disabledColors.delete(colorKey(w.color));
      }
    }
    this.revealPins([...pins]);
    if (issue.wire_ids.length) this.selectOnly({ kind: 'wire', id: issue.wire_ids[0] });
    else if (issue.pin_ids.length) {
      const r = this.pinIndex.get(issue.pin_ids[0]);
      if (r) this.selectOnly({ kind: 'connector', id: r.conn.id });
    }
    const pts = [...pins].map((p) => this.pinPoint(p)).filter((p): p is Pt => !!p);
    this.centerOn(pts);
    this.flashThese([...pins], issue.wire_ids);
  }

  focusWire(wireId: string) {
    const w = this.wireById.get(wireId);
    if (!w) return;
    this.tab = 'canvas';
    this.selectOnly({ kind: 'wire', id: wireId });
    this.disabledColors.delete(colorKey(w.color));
    this.revealPins([w.from_pin, w.to_pin]);
    const pts = [w.from_pin, w.to_pin].map((p) => this.pinPoint(p)).filter((p): p is Pt => !!p);
    this.centerOn(pts);
    this.flashThese([w.from_pin, w.to_pin], [wireId]);
  }

  focusNodeOnCanvas(nodeId: string) {
    const n = this.nodeById.get(nodeId);
    if (!n) return;
    this.hidden.delete(nodeId);
    if (n.is_open) this.hideOpen = false;
    const r = this.nodeRect(n);
    this.centerOn([{ x: r.x + r.w / 2, y: r.y + r.h / 2 }]);
  }
}

export const ed = new EditorState();
