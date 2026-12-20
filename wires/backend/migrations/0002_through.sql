-- Pass-through (inline wire-to-wire) nodes: each pin expects two wires, one per side.
-- Additive with a default: existing rows become regular nodes.
ALTER TABLE node ADD COLUMN is_through BOOLEAN NOT NULL DEFAULT FALSE;
