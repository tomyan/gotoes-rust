//! The SQL text, and its bind parameters, of the store's historical reads:
//! the `SELECT` of the matching events in a range, its batched and
//! `LatestN` forms, and the query that finds a branch's latest event of a
//! schema type. Go: `postgresstore/query_builder.go` and
//! `latest_schema.go` at commit d9c89c7. The text is Go's byte for byte.

use std::num::NonZeroU32;

use gotoes::{Filter, Seq};
use time::{OffsetDateTime, UtcOffset};
use tokio_postgres::types::Type;

use crate::TableName;
use crate::filter_sql::{
    QueryArgs, any_branch, filter_condition, filter_conditions, filters_condition,
};
use crate::pq_text::pq_timestamp;

#[cfg(test)]
mod tests;

/// The columns every read of events selects, in the order
/// `event_row::event_of_row` reads them. Go: `eventColumns`.
pub(crate) const EVENT_COLUMNS: &str = "seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at, origin_actor, origin_agent";

/// The condition that leaves out an expired event. Go writes it inline.
pub(crate) const NOT_EXPIRED: &str = "(erasure_expires_at IS NULL OR erasure_expires_at > NOW())";

/// The condition every read of events adds: gap markers and the store's
/// watermark checkpoints are internal (Go's `docs/design/event-storage.md`,
/// section "Stream ordering invariant", detail 3). Go:
/// `excludeInternalRows`.
pub(crate) const EXCLUDE_INTERNAL_ROWS: &str = "NOT (owner = 'system' AND (schema_type = 'gap_marker_v1' OR (schema_type = 'gap_filled_checkpoint_v1' AND namespace = 'system' AND aggregate_type = 'watermark')))";

/// What one read of events selects. Go: the filters, the options and the
/// boundaries `buildQueryAndArgsWithBoundaries` takes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ReadQuery<'a> {
    /// The filters, each a branch of the condition.
    pub(crate) filters: &'a [Filter],
    /// `Some` when the read starts at the latest event of a schema type
    /// (Go's `FromLatestSchemaType`): each branch's boundary, in the
    /// branches' order, `None` for a branch with none (Go's 0).
    pub(crate) boundaries: Option<&'a [Option<Seq>]>,
    /// Only events above this sequence. Go: `SinceSequence`, which the
    /// reader sets to its position, 0 included.
    pub(crate) after: Option<i64>,
    /// Only events created at or after this time, sent in UTC. Go:
    /// `FromTime`.
    pub(crate) from_time: Option<OffsetDateTime>,
    /// Only events at or below this sequence. Go: `ToSequence`.
    pub(crate) to_seq: Option<i64>,
    /// Only the latest this many events. Go: `LatestN`.
    pub(crate) latest_n: Option<NonZeroU32>,
}

impl ReadQuery<'_> {
    /// The `SELECT` of the matching events in sequence order, with its
    /// parameters. Go: `buildQueryAndArgsWithBoundaries` with
    /// `isCountQuery` false.
    pub(crate) fn select(&self, table_name: &TableName) -> (String, QueryArgs) {
        let WhereClause {
            text: where_clause,
            args,
        } = self.where_clause();
        let query = match self.latest_n {
            Some(latest_n) => format!(
                "SELECT * FROM (SELECT {EVENT_COLUMNS} FROM {table_name}{where_clause} ORDER BY seq DESC LIMIT {latest_n}) AS subq ORDER BY seq"
            ),
            None => format!("SELECT {EVENT_COLUMNS} FROM {table_name}{where_clause} ORDER BY seq"),
        };
        (query, args)
    }

    /// [`Self::select`] with at most `batch_size` rows. Go:
    /// `buildBatchedQueryAndArgsWithBoundaries`.
    pub(crate) fn batched(&self, table_name: &TableName, batch_size: usize) -> (String, QueryArgs) {
        let (query, args) = self.select(table_name);
        (format!("{query} LIMIT {batch_size}"), args)
    }

    /// ` WHERE` and the conditions, in Go's order, with their parameters.
    fn where_clause(&self) -> WhereClause {
        let (branches, mut args) = match self.boundaries {
            None => filters_condition(self.filters),
            Some(boundaries) => self.bounded_branches(boundaries),
        };
        let mut conditions: Vec<String> = branches.into_iter().collect();
        if let Some(after) = self.after {
            conditions.push(format!("seq > {}", add_seq(&mut args, after)));
        }
        if let Some(from_time) = self.from_time {
            // Go passes `FromTime.UTC()`. A time at the very end of the range
            // `OffsetDateTime` holds may have no UTC form; it is then sent as
            // the same instant written with its own offset.
            let utc = from_time
                .checked_to_offset(UtcOffset::UTC)
                .unwrap_or(from_time);
            let placeholder = args.add_typed(pq_timestamp(utc), Type::TIMESTAMPTZ);
            conditions.push(format!("created >= {placeholder}"));
        }
        if let Some(to_seq) = self.to_seq {
            conditions.push(format!("seq <= {}", add_seq(&mut args, to_seq)));
        }
        conditions.push(NOT_EXPIRED.to_owned());
        conditions.push(EXCLUDE_INTERNAL_ROWS.to_owned());
        WhereClause {
            text: format!(" WHERE {}", conditions.join(" AND ")),
            args,
        }
    }

    /// The branches of a read that starts at the latest event of a schema
    /// type: each branch's conditions joined with `AND`, or `TRUE`, and
    /// inside `(seq = $b OR (seq > $b AND ...))` when the branch has a
    /// boundary; the branches joined with `OR` in one pair of parentheses.
    /// With no filters there is one branch, which matches every event.
    fn bounded_branches(&self, boundaries: &[Option<Seq>]) -> (Option<String>, QueryArgs) {
        let every_event = [Filter::default()];
        let branches = match self.filters {
            [] => &every_event[..],
            filters => filters,
        };
        any_branch(branches, |index, filter, args| {
            let ordinary = filter_condition(filter, args);
            match boundaries.get(index).copied().flatten() {
                Some(boundary) => {
                    let placeholder = add_seq(args, boundary.get());
                    format!("(seq = {placeholder} OR (seq > {placeholder} AND {ordinary}))")
                }
                None => ordinary,
            }
        })
    }
}

/// A `WHERE` clause and its parameters.
#[derive(Debug)]
struct WhereClause {
    text: String,
    args: QueryArgs,
}

/// Adds a sequence as lib/pq sends an `int64`: its decimal digits, as
/// `int8`.
fn add_seq(args: &mut QueryArgs, seq: i64) -> String {
    args.add_typed(seq.to_string(), Type::INT8)
}

/// The query that finds the latest event of `schema_type` that `filter`'s
/// conditions other than its schema types select, at or below `to_seq`:
/// one branch's boundary. Go: the query of `resolveLatestSchemaBoundaries`.
pub(crate) fn boundary_query(
    table_name: &TableName,
    filter: &Filter,
    schema_type: &str,
    to_seq: Option<Seq>,
) -> (String, QueryArgs) {
    let mut args = QueryArgs::default();
    let mut conditions = filter_conditions(filter, false, &mut args);
    conditions.push(format!("schema_type = {}", args.add(schema_type)));
    if let Some(to_seq) = to_seq {
        conditions.push(format!("seq <= {}", add_seq(&mut args, to_seq.get())));
    }
    conditions.push(NOT_EXPIRED.to_owned());
    conditions.push(EXCLUDE_INTERNAL_ROWS.to_owned());
    let query = format!(
        "SELECT seq FROM {table_name} WHERE {} ORDER BY seq DESC LIMIT 1",
        conditions.join(" AND ")
    );
    (query, args)
}

/// The query that reads a `LatestN` read's window: the read's own
/// `SELECT` around it, the oldest `limit` of its events when it has one,
/// giving in one row their count and the first and last sequence and
/// creation time (null when none). Go: `startBeforeLatestN`, which reads
/// the first sequence alone; the window is not Go's (founder decision 90).
pub(crate) fn latest_n_start_query(read: &str, limit: Option<NonZeroU32>) -> String {
    let limit = limit.map_or_else(String::new, |limit| format!(" LIMIT {limit}"));
    format!(
        "SELECT count(*), min(seq), max(seq), (array_agg(created ORDER BY seq))[1], (array_agg(created ORDER BY seq DESC))[1] FROM (SELECT seq, created FROM ({read}) AS latest ORDER BY seq{limit}) AS selected"
    )
}
