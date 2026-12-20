// Node layout and wire geometry. All coordinates are in canvas (world) units.
import type { Node } from './types';

export const NODE_W = 220;
export const OPEN_W = 96;
export const COLLAPSED_W = 170;
export const HEADER_H = 30;
export const CONN_TITLE_H = 22;
export const PIN_H = 18;
export const CONN_PAD = 6; // space after each connector section
export const BOTTOM_PAD = 4;
export const GRID = 10;

export type Side = 'left' | 'right';

export interface ConnLayout {
  id: string;
  y: number; // top of section (relative to node)
  h: number; // title + pins
}

export interface NodeLayout {
  w: number;
  h: number;
  collapsed: boolean;
  connectors: ConnLayout[];
  /** pin id -> y of the pin row center, relative to node top */
  pinY: Map<string, number>;
}

export function layoutNode(node: Node, collapsed: boolean): NodeLayout {
  const pinY = new Map<string, number>();
  if (node.is_open) {
    // Compact: header + single row for each pin
    let y = HEADER_H;
    for (const c of node.connectors) for (const p of c.pins) {
      pinY.set(p.id, y + PIN_H / 2);
      y += PIN_H;
    }
    return { w: OPEN_W, h: y + BOTTOM_PAD, collapsed: false, connectors: [], pinY };
  }
  if (collapsed) {
    for (const c of node.connectors) for (const p of c.pins) pinY.set(p.id, HEADER_H / 2);
    return { w: COLLAPSED_W, h: HEADER_H, collapsed: true, connectors: [], pinY };
  }
  let y = HEADER_H + 4;
  const connectors: ConnLayout[] = [];
  for (const c of node.connectors) {
    const top = y;
    y += CONN_TITLE_H;
    for (const p of c.pins) {
      pinY.set(p.id, y + PIN_H / 2);
      y += PIN_H;
    }
    connectors.push({ id: c.id, y: top, h: y - top });
    y += CONN_PAD;
  }
  const h = Math.max(y + BOTTOM_PAD, HEADER_H + 24);
  return { w: NODE_W, h, collapsed: false, connectors, pinY };
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Pt {
  x: number;
  y: number;
}

export interface Anchor extends Pt {
  side: Side;
}

/** Pick the sides of two node rects that face each other. */
export function facingSides(a: Rect, b: Rect): [Side, Side] {
  const gap = 16;
  if (b.x >= a.x + a.w + gap) return ['right', 'left'];
  if (b.x + b.w + gap <= a.x) return ['left', 'right'];
  // Horizontal overlap: route both on the same side, whichever is closer to the pair's outside.
  const ca = a.x + a.w / 2;
  const cb = b.x + b.w / 2;
  return ca < cb ? ['left', 'left'] : ['right', 'right'];
}

/** Cubic bezier between two anchors; returns path data and midpoint. */
export function wireCurve(a: Anchor, b: Anchor): { d: string; mid: Pt } {
  const dirA = a.side === 'right' ? 1 : -1;
  const dirB = b.side === 'right' ? 1 : -1;
  let c1: Pt, c2: Pt;
  if (a.side !== b.side) {
    const dx = Math.max(40, Math.abs(b.x - a.x) * 0.5);
    c1 = { x: a.x + dirA * dx, y: a.y };
    c2 = { x: b.x + dirB * dx, y: b.y };
  } else {
    const bulge = 40 + Math.abs(b.y - a.y) * 0.25;
    const ext = a.side === 'right' ? Math.max(a.x, b.x) + bulge : Math.min(a.x, b.x) - bulge;
    c1 = { x: ext, y: a.y };
    c2 = { x: ext, y: b.y };
  }
  const d = `M${a.x},${a.y} C${c1.x},${c1.y} ${c2.x},${c2.y} ${b.x},${b.y}`;
  const mid = {
    x: (a.x + 3 * c1.x + 3 * c2.x + b.x) / 8,
    y: (a.y + 3 * c1.y + 3 * c2.y + b.y) / 8,
  };
  return { d, mid };
}

export function snap(v: number, g = GRID): number {
  return Math.round(v / g) * g;
}

export function truncate(s: string, max: number): string {
  return s.length > max ? s.slice(0, Math.max(1, max - 1)) + '…' : s;
}

export function unionRect(rects: Rect[]): Rect | null {
  if (!rects.length) return null;
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const r of rects) {
    x0 = Math.min(x0, r.x);
    y0 = Math.min(y0, r.y);
    x1 = Math.max(x1, r.x + r.w);
    y1 = Math.max(y1, r.y + r.h);
  }
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}
