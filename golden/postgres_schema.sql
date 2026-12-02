-- The events table postgresstore.ApplySchema produces, for operators who
-- apply schema with their own tooling. postgresstore/schema_sql_test.go
-- applies this file and ApplySchema to two fresh schemas and fails if the
-- two catalogues differ, so this file and the Go code say the same thing.
--
-- The table name is "events", the default; a store on another table name
-- (postgresstore.NewWithTable) needs the name substituted here, including
-- in the constraint and index names. Store.Start refuses a table whose
-- columns, constraints or indexes differ from this.

CREATE TABLE IF NOT EXISTS events (
    seq                BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id                 TEXT NOT NULL,
    owner              TEXT NOT NULL DEFAULT 'default',
    created            TIMESTAMPTZ NOT NULL,
    schema_type        TEXT NOT NULL,
    aggregate_type     TEXT NOT NULL,
    aggregate_id       TEXT NOT NULL,
    namespace          TEXT NOT NULL,
    data               JSONB NOT NULL,
    erasure_expires_at TIMESTAMPTZ,
    origin_actor       TEXT NOT NULL DEFAULT '',
    origin_agent       TEXT NOT NULL DEFAULT '',

    -- The idempotency key: the same event can be appended once.
    CONSTRAINT events_unique_event UNIQUE (owner, namespace, aggregate_type, aggregate_id, id)
);

CREATE INDEX IF NOT EXISTS idx_events_owner ON events (owner);
CREATE INDEX IF NOT EXISTS idx_events_owner_namespace ON events (owner, namespace);
CREATE INDEX IF NOT EXISTS idx_events_namespace ON events (namespace);
CREATE INDEX IF NOT EXISTS idx_events_aggregate ON events (owner, namespace, aggregate_type, aggregate_id);
CREATE INDEX IF NOT EXISTS idx_events_created ON events (created);
CREATE INDEX IF NOT EXISTS idx_events_schema_type ON events (schema_type);
CREATE INDEX IF NOT EXISTS idx_events_owner_schema_type_seq_desc ON events (owner, schema_type, seq DESC);
CREATE INDEX IF NOT EXISTS idx_events_erasure_expires ON events (erasure_expires_at) WHERE erasure_expires_at IS NOT NULL;
