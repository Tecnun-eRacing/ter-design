CREATE TABLE harness (
    id          UUID PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    revision    BIGINT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE node (
    id          UUID PRIMARY KEY,
    harness_id  UUID NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    x           DOUBLE PRECISION NOT NULL DEFAULT 0,
    y           DOUBLE PRECISION NOT NULL DEFAULT 0,
    color       TEXT,
    is_open     BOOLEAN NOT NULL DEFAULT FALSE
);
CREATE INDEX node_harness_idx ON node(harness_id);
CREATE UNIQUE INDEX node_one_open_per_harness ON node(harness_id) WHERE is_open;

CREATE TABLE connector (
    id          UUID PRIMARY KEY,
    node_id     UUID NOT NULL REFERENCES node(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    part_number TEXT,
    pin_count   INTEGER NOT NULL CHECK (pin_count >= 1),
    sort_order  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX connector_node_idx ON connector(node_id);

CREATE TABLE pin (
    id           UUID PRIMARY KEY,
    connector_id UUID NOT NULL REFERENCES connector(id) ON DELETE CASCADE,
    number       INTEGER NOT NULL,
    label        TEXT,
    UNIQUE (connector_id, number)
);

CREATE TABLE wire (
    id         UUID PRIMARY KEY,
    harness_id UUID NOT NULL REFERENCES harness(id) ON DELETE CASCADE,
    from_pin   UUID NOT NULL REFERENCES pin(id) ON DELETE CASCADE,
    to_pin     UUID NOT NULL REFERENCES pin(id) ON DELETE CASCADE,
    color      TEXT,
    gauge      TEXT,
    label      TEXT,
    multiwire  BOOLEAN NOT NULL DEFAULT FALSE,
    notes      TEXT
);
CREATE INDEX wire_harness_idx ON wire(harness_id);
