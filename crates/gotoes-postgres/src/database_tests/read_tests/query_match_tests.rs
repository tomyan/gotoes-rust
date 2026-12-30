//! The live stream's predicate against the table read's SQL: one set of
//! rows, every query run both ways. Go: `query_match_test.go`.

use gotoes::Start;
use time::OffsetDateTime;

use super::ReadTable;
use crate::ordered_reader::{Boundary, Selection};
use crate::pq_text::pq_timestamp;
use crate::query_match::tests::{MatchRow, match_fixture, match_queries, selected};
use crate::query_sql::ReadQuery;
use crate::send::query_typed;

/// Inserts `rows` at their own sequences. Go: `insertMatchRows`.
async fn insert(table: &ReadTable, rows: &[MatchRow]) {
    let sql = format!(
        "INSERT INTO {} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at)
         OVERRIDING SYSTEM VALUE VALUES ($1, $2, $3, $4::text::timestamptz, $5, $6, $7, $8, '{{}}', $9::text::timestamptz)",
        table.table
    );
    for row in rows {
        let created = pq_timestamp(row.created);
        let expires_at = row.expires_at.map(pq_timestamp);
        table
            .client
            .execute(
                &sql,
                &[
                    &row.seq,
                    &format!("row-{}", row.seq),
                    &row.owner,
                    &created,
                    &row.schema_type,
                    &row.aggregate_type,
                    &row.aggregate_id,
                    &row.namespace,
                    &expires_at,
                ],
            )
            .await
            .unwrap_or_else(|error| panic!("insert row {}: {error}", row.seq));
    }
}

// Go: TestQueryMatch_GivenEveryKindOfRow_WhenEachQueryRunsInGoAndInSQL_ThenBothSelectTheSameRows
#[tokio::test]
async fn given_every_kind_of_row_when_each_query_runs_as_the_predicate_and_as_sql_then_both_select_the_same_rows()
 {
    let table = ReadTable::new().await;
    let now = OffsetDateTime::now_utc();
    let rows = match_fixture(now);
    insert(&table, &rows).await;
    let t0 = rows[0].created;
    for query in match_queries(t0) {
        let mut selection = query.selection;
        if let Start::LatestOfSchemaType(schema_type) = &selection.start {
            let boundary = table
                .store
                .latest_schema_boundary(&selection.filters, schema_type, selection.to_seq)
                .await
                .expect("read the boundary");
            selection.boundary = Some(Boundary(boundary));
        }
        let in_sql = selected_in_sql(&table, &selection).await;
        let in_rust = selected(&rows, &selection, now);
        assert_eq!(in_rust, in_sql, "{}: the predicate and the SQL", query.name);
    }
}

/// The sequences the table read's SQL selects for `selection`.
async fn selected_in_sql(table: &ReadTable, selection: &Selection) -> Vec<i64> {
    let read = ReadQuery {
        filters: &selection.filters,
        boundary: selection.resolved_boundary(),
        after: match selection.start {
            Start::AfterSeq(after) => Some(after.get()),
            _ => None,
        },
        from_time: match selection.start {
            Start::Time(from) => Some(from),
            _ => None,
        },
        to_seq: selection.to_seq.map(gotoes::Seq::get),
        latest_n: None,
    };
    let (sql, args) = read.select(&table.table);
    query_typed(
        &table.client,
        &format!("SELECT seq FROM ({sql}) AS selected ORDER BY seq"),
        &args,
    )
    .await
    .expect("run the query")
    .iter()
    .map(|row| row.get(0))
    .collect()
}
