// Shared data contract — mirrors backend/src/models.rs. Keep both in sync.
// PATCH bodies: absent = unchanged; "" clears nullable text fields.

export type Uuid = string;

export interface Harness {
  id: Uuid;
  name: string;
  description: string;
  revision: number;
  created_at: string;
  updated_at: string;
}

export interface Pin {
  id: Uuid;
  connector_id: Uuid;
  number: number;
  label: string | null;
}

export interface Connector {
  id: Uuid;
  node_id: Uuid;
  name: string;
  part_number: string | null;
  pin_count: number;
  sort_order: number;
  pins: Pin[];
}

export interface Node {
  id: Uuid;
  harness_id: Uuid;
  name: string;
  description: string;
  x: number;
  y: number;
  color: string | null;
  is_open: boolean;
  connectors: Connector[];
}

export interface Wire {
  id: Uuid;
  harness_id: Uuid;
  from_pin: Uuid;
  to_pin: Uuid;
  color: string | null; // css color or "primary/stripe"
  gauge: string | null;
  label: string | null;
  multiwire: boolean;
  notes: string | null;
}

export type Severity = 'warning' | 'error';
export type IssueKind =
  | 'multiple_wires_on_pin'
  | 'unconnected_pin'
  | 'self_wire'
  | 'duplicate_wire'
  | 'same_connector_wire';

export interface Issue {
  severity: Severity;
  kind: IssueKind;
  message: string;
  pin_ids: Uuid[];
  wire_ids: Uuid[];
}

export interface HarnessFull {
  harness: Harness;
  nodes: Node[];
  wires: Wire[];
  issues: Issue[];
}

export type Role = 'read' | 'edit';
export interface MeResp { role: Role }

export interface CreateHarness { name: string; description?: string }
export interface PatchHarness { name?: string; description?: string }
export interface RevisionResp { revision: number }

export interface CreateNode { name: string; description?: string; x?: number; y?: number; color?: string | null }
export interface PatchNode { name?: string; description?: string; x?: number; y?: number; color?: string }

export interface CreateConnector {
  name: string;
  part_number?: string | null;
  pin_count: number;
  sort_order?: number;
  pin_labels?: (string | null)[];
}
export interface PatchConnector { name?: string; part_number?: string; pin_count?: number; sort_order?: number }
export interface PatchPin { label?: string }

export interface CreateWire {
  from_pin: Uuid;
  to_pin?: Uuid | null; // null/absent => OPEN node pin 1
  color?: string | null;
  gauge?: string | null;
  label?: string | null;
  multiwire?: boolean;
  notes?: string | null;
}
export interface PatchWire {
  from_pin?: Uuid;
  to_pin?: Uuid;
  color?: string;
  gauge?: string;
  label?: string;
  multiwire?: boolean;
  notes?: string;
}

export interface ErrorBody { error: string }
