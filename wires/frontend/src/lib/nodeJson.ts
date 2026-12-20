// Node JSON: copy/paste, the "Import node" dialog and the AI prompt all use the
// same ID-free shape as the nodes of a harness export (see NodeJson in types.ts).
// The backend validates everything; this file only normalises friendly variants.
import { snap, type Pt } from './geometry';
import type { Node, NodeJson, ConnectorJson } from './types';

export function nodeToJson(n: Node): NodeJson {
  return {
    name: n.name,
    description: n.description,
    color: n.color,
    is_through: n.is_through,
    x: n.x,
    y: n.y,
    connectors: n.connectors.map((c) => {
      const labels: Record<string, string> = {};
      for (const p of c.pins) if (p.label) labels[String(p.number)] = p.label;
      return { name: c.name, part_number: c.part_number, pin_count: c.pin_count, sort_order: c.sort_order, pin_labels: labels };
    }),
  };
}

/** Clipboard text for one or more nodes. */
export function nodesToClipboard(nodes: Node[]): string {
  const js = nodes.map(nodeToJson);
  return JSON.stringify(js.length === 1 ? js[0] : { nodes: js }, null, 2);
}

export type ParseResult = { ok: true; nodes: NodeJson[] } | { ok: false; error: string };

const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
const str = (v: unknown): string | null => (typeof v === 'string' ? v : typeof v === 'number' ? String(v) : null);

/** Does this text look like it is meant to be JSON (rather than random clipboard text)? */
export function looksLikeJson(text: string): boolean {
  const t = stripFences(text).trim();
  return t.startsWith('{') || t.startsWith('[');
}

function stripFences(text: string): string {
  const m = text.match(/```(?:json)?\s*([\s\S]*?)```/i);
  return m ? m[1] : text;
}

function normConnector(c: unknown, where: string, errs: string[]): ConnectorJson | null {
  if (!isObj(c)) {
    errs.push(`${where}: not an object`);
    return null;
  }
  const name = str(c.name)?.trim();
  if (!name) {
    errs.push(`${where}: missing "name"`);
    return null;
  }
  const labels: Record<string, string> = {};
  let maxPin = 0;
  const put = (num: number, label: unknown) => {
    if (!Number.isInteger(num) || num < 1) return;
    maxPin = Math.max(maxPin, num);
    const l = str(label)?.trim();
    if (l) labels[String(num)] = l;
  };
  if (Array.isArray(c.pin_labels)) c.pin_labels.forEach((l, i) => put(i + 1, l));
  else if (isObj(c.pin_labels)) for (const [k, v] of Object.entries(c.pin_labels)) put(Number(k), v);
  // also accept "pins": [{ "number": 1, "label": "GND" }, ...]
  if (Array.isArray(c.pins)) for (const p of c.pins) if (isObj(p)) put(Number(p.number), p.label ?? p.name);
  let pinCount = Number(c.pin_count);
  if (c.pin_count === undefined || c.pin_count === null || !Number.isFinite(pinCount)) {
    if (!maxPin) {
      errs.push(`${where} (${name}): missing "pin_count"`);
      return null;
    }
    pinCount = maxPin;
  }
  const out: ConnectorJson = { name, pin_count: Math.round(pinCount), pin_labels: labels };
  const pn = str(c.part_number)?.trim();
  if (pn) out.part_number = pn;
  if (typeof c.sort_order === 'number') out.sort_order = Math.round(c.sort_order);
  return out;
}

function normNode(n: unknown, where: string, errs: string[]): NodeJson | null {
  if (!isObj(n)) {
    errs.push(`${where}: not an object`);
    return null;
  }
  const name = str(n.name)?.trim();
  if (!name) {
    errs.push(`${where}: missing "name"`);
    return null;
  }
  const conns = Array.isArray(n.connectors) ? n.connectors : [];
  const out: NodeJson = {
    name,
    description: str(n.description) ?? '',
    color: str(n.color),
    is_through: n.is_through === true,
    connectors: conns.map((c, i) => normConnector(c, `${name} connector #${i + 1}`, errs)).filter((c): c is ConnectorJson => !!c),
  };
  if (typeof n.x === 'number' && Number.isFinite(n.x)) out.x = n.x;
  if (typeof n.y === 'number' && Number.isFinite(n.y)) out.y = n.y;
  return out;
}

/** Parse pasted text: one node, an array of nodes, {"nodes": [...]}, or a full harness export. */
export function parseNodeJson(text: string): ParseResult {
  const t = stripFences(text).trim();
  if (!t) return { ok: false, error: 'Paste some JSON first' };
  let data: unknown;
  try {
    data = JSON.parse(t);
  } catch (e) {
    return { ok: false, error: 'Invalid JSON: ' + (e instanceof Error ? e.message : String(e)) };
  }
  let list: unknown[];
  if (Array.isArray(data)) list = data;
  else if (isObj(data) && Array.isArray(data.nodes)) list = data.nodes.filter((n) => !(isObj(n) && n.is_open === true));
  else if (isObj(data) && 'name' in data) list = [data];
  else return { ok: false, error: 'Expected a node object, an array of nodes or {"nodes": [...]}' };
  if (!list.length) return { ok: false, error: 'No nodes found' };
  const errs: string[] = [];
  const nodes = list.map((n, i) => normNode(n, `node #${i + 1}`, errs)).filter((n): n is NodeJson => !!n);
  if (errs.length) return { ok: false, error: errs.slice(0, 10).join('; ') + (errs.length > 10 ? ` … and ${errs.length - 10} more` : '') };
  return { ok: true, nodes };
}

export function summary(nodes: NodeJson[]): string {
  const conns = nodes.reduce((s, n) => s + n.connectors.length, 0);
  const pins = nodes.reduce((s, n) => s + n.connectors.reduce((t, c) => t + c.pin_count, 0), 0);
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  return `${plural(nodes.length, 'node')}, ${plural(conns, 'connector')}, ${plural(pins, 'pin')}`;
}

/**
 * Position nodes with their top-left corner at `at`. If every node has x/y the
 * relative layout is kept (copy/paste of a group); otherwise they go in a row.
 */
export function placeNodes(nodes: NodeJson[], at: Pt): NodeJson[] {
  const haveXY = nodes.every((n) => n.x !== undefined && n.y !== undefined);
  if (haveXY) {
    const x0 = Math.min(...nodes.map((n) => n.x!));
    const y0 = Math.min(...nodes.map((n) => n.y!));
    return nodes.map((n) => ({ ...n, x: snap(at.x + n.x! - x0), y: snap(at.y + n.y! - y0) }));
  }
  return nodes.map((n, i) => ({ ...n, x: snap(at.x + i * 260), y: snap(at.y) }));
}

export const AI_PROMPT = `You are helping me enter connectors into a wire-harness drawing tool.
I will give you a picture (pinout drawing, datasheet table or photo) of one or more connectors.
Turn it into JSON that the tool can import as a "node" (a board/ECU/device or an inline connector).

Reply with ONLY one JSON object inside a single \`\`\`json code block. No comments inside the JSON.

## Schema
{
  "name": string,            // node name, e.g. "BMS" or "Front ECU". Must NOT contain "." (dots).
  "description": string,     // optional, short free text
  "is_through": boolean,     // true ONLY for an inline wire-to-wire connector (each pin joins two wires, one per side).
                             // false for anything that is a device/board/ECU. Default false.
  "connectors": [            // one entry per physical connector on the node
    {
      "name": string,        // connector designator, e.g. "J1", "X2", "CN3". Must NOT contain "." and must be unique within the node.
      "part_number": string, // optional, manufacturer part number if visible (e.g. "DT06-12SA"), else omit
      "pin_count": integer,  // total number of cavities/pins, 1..500
      "pin_labels": {        // pin number (as a string key) -> signal name. Include ONLY pins whose signal is known.
        "1": "CAN_H",
        "2": "CAN_L"
      }
    }
  ]
}

## Rules
- Pin numbers are the connector's own cavity numbers, from 1 to pin_count. If the drawing uses letters (A, B, C...) map them to 1, 2, 3... in order and put the letter at the start of the label, e.g. "A GND".
- Never invent signal names. If a pin has no visible signal, leave it out of pin_labels (it will appear as unlabeled).
- Keep labels short and as written in the source (e.g. "+12V", "GND", "CAN_H", "TEMP_SENS_1"); a slash or space is fine.
- If the picture shows several connectors of one device, put them all in the same node's "connectors" list.
- If the picture shows several separate devices, return {"nodes": [ ...one object per device... ]} instead.
- Do not include x/y positions or ids; the tool places the node itself.
- Double-check that pin_count matches the number of cavities in the picture, and that every pin_labels key is between 1 and pin_count.

## Example
\`\`\`json
{
  "name": "Dashboard",
  "description": "Driver display",
  "is_through": false,
  "connectors": [
    {
      "name": "J1",
      "part_number": "DTM06-6S",
      "pin_count": 6,
      "pin_labels": { "1": "+12V", "2": "GND", "3": "CAN_H", "4": "CAN_L", "6": "WAKE" }
    }
  ]
}
\`\`\`
`;
