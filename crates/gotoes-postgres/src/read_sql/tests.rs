//! Tests of the read statements' text, each Go's, transcribed from
//! `postgresstore` at d9c89c7.

use super::{
    WATERMARK_PAGE_SIZE, event_by_seq_query, fill_statement, newest_rows_query, proven_rows_query,
    sequence_bounds_query, sequence_exists_query, visible_sequences_query,
};
use crate::TableName;
use crate::query_sql::{EVENT_COLUMNS, EXCLUDE_INTERNAL_ROWS};

fn table() -> TableName {
    TableName::try_from("carrier_quotes").expect("a valid table name")
}

#[test]
fn given_a_table_then_each_statement_is_gos_text() {
    assert_eq!(
        event_by_seq_query(&table()),
        format!(
            "\n\t\tSELECT {EVENT_COLUMNS}\n\t\tFROM carrier_quotes\n\t\tWHERE seq = $1\n\t\tAND (erasure_expires_at IS NULL OR erasure_expires_at > NOW())\n\t\tAND {EXCLUDE_INTERNAL_ROWS}"
        )
    );
    assert_eq!(
        visible_sequences_query(&table()),
        "SELECT seq FROM carrier_quotes WHERE seq > $1 ORDER BY seq LIMIT 10000"
    );
    assert_eq!(WATERMARK_PAGE_SIZE, 10_000);
    assert_eq!(
        fill_statement(&table()),
        "\n\t\tINSERT INTO carrier_quotes (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)\n\t\tOVERRIDING SYSTEM VALUE\n\t\tVALUES ($1, $2, 'system', $3, $4, 'system', $5, 'system', $6)\n\t\tON CONFLICT (seq) DO NOTHING"
    );
    assert_eq!(
        sequence_bounds_query(&table()),
        "SELECT COALESCE(MAX(seq), 0), GREATEST(COALESCE(MAX(seq), 0), COALESCE(pg_sequence_last_value($1::regclass), 0)) FROM carrier_quotes"
    );
    assert_eq!(
        sequence_exists_query(&table()),
        "SELECT EXISTS(SELECT 1 FROM carrier_quotes WHERE seq = $1)"
    );
}

// No Go test: the shared reader's two queries, transcribed from
// `shared_reader_buffer.go` (`takeRows`, `readNewest`).
#[test]
fn given_a_table_then_the_shared_readers_queries_are_gos_text() {
    assert_eq!(
        proven_rows_query(&table()),
        format!(
            "SELECT {EVENT_COLUMNS} FROM carrier_quotes WHERE seq > $1 AND seq <= $2 AND {EXCLUDE_INTERNAL_ROWS} ORDER BY seq"
        )
    );
    assert_eq!(
        newest_rows_query(&table()),
        format!(
            "SELECT {EVENT_COLUMNS} FROM carrier_quotes WHERE seq <= $1 AND {EXCLUDE_INTERNAL_ROWS} ORDER BY seq DESC LIMIT 1000"
        )
    );
}
