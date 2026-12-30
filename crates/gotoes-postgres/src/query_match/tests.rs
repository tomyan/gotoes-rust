//! Tests of the live stream's predicate. The fixture is Go's
//! (`query_match_test.go`), with the delivery-quote domain in place of
//! orders and payments; the agreement of the predicate with the SQL is in
//! `database_tests/query_match_tests.rs`.

use gotoes::{ErasureConfig, EventKey, EventMetadata, Filter, Seq, Start};
use time::{Duration, OffsetDateTime};

use super::matches_query;
use crate::fixture_tests::seq;
use crate::ordered_reader::{Boundary, Selection};

/// One row of the fixture, inserted at its sequence. Go: `matchRow`.
#[derive(Debug, Clone)]
pub(crate) struct MatchRow {
    pub(crate) seq: i64,
    pub(crate) owner: &'static str,
    pub(crate) namespace: &'static str,
    pub(crate) aggregate_type: &'static str,
    pub(crate) aggregate_id: &'static str,
    pub(crate) schema_type: &'static str,
    pub(crate) created: OffsetDateTime,
    pub(crate) expires_at: Option<OffsetDateTime>,
}

impl MatchRow {
    /// The row's metadata, its id `row-<seq>`. Go: `matchRow.metadata`.
    pub(crate) fn metadata(&self) -> EventMetadata {
        let key = EventKey {
            owner: self.owner.to_owned(),
            namespace: self.namespace.to_owned(),
            aggregate_type: self.aggregate_type.to_owned(),
            aggregate_id: self.aggregate_id.to_owned(),
            id: format!("row-{}", self.seq),
        };
        let mut metadata = EventMetadata::new(seq(self.seq), key, self.created, self.schema_type);
        metadata.erasure = self.expires_at.map(|expires_at| {
            let mut erasure = ErasureConfig::default();
            erasure.expires_at = Some(expires_at);
            erasure
        });
        metadata
    }
}

/// `now` truncated to the microsecond, a PostgreSQL timestamp's precision.
pub(crate) fn to_microsecond(time: OffsetDateTime) -> OffsetDateTime {
    time.replace_nanosecond(time.nanosecond() / 1000 * 1000)
        .expect("a whole number of microseconds is a valid nanosecond")
}

/// The fixture's rows: sequence, owner, namespace, aggregate type,
/// aggregate id, schema type, minutes after the first row's time, and
/// hours from now to the expiry.
type FixtureRow = (
    i64,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    i64,
    Option<i64>,
);

/// The rows of [`match_fixture`].
#[rustfmt::skip]
const ROWS: [FixtureRow; 12] = [
    (1, "default", "quotes", "delivery", "d1", "quote_received_v1", 0, None),
    (2, "system", "system", "system", "gap-2", "gap_marker_v1", 0, None),
    (3, "system", "system", "watermark", "contiguous", "gap_filled_checkpoint_v1", 0, None),
    (4, "system", "system", "other", "x", "quote_received_v1", 0, None),
    (5, "default", "quotes", "watermark", "contiguous", "gap_filled_checkpoint_v1", 0, None),
    (6, "default", "quotes", "delivery", "d1", "quote_withdrawn_v1", 0, Some(-1)),
    (7, "default", "quotes", "delivery", "d2", "quote_withdrawn_v1", 0, Some(1)),
    (8, "default", "bookings", "booking", "b1", "booking_v1", 60, None),
    (9, "other", "quotes", "delivery", "d1", "quote_received_v1", 60, None),
    (10, "default", "quotes", "delivery", "d3", "quote_received_v1", 90, None),
    (11, "default", "quotes", "delivery", "d2", "quote_withdrawn_v1", 120, None),
    (12, "system", "quotes", "system", "gap-12", "gap_marker_v1", 0, None),
];

/// Every kind of row the predicate tells apart: ordinary rows under
/// several owners, namespaces and schema types; a gap marker and a
/// checkpoint under the store's key; rows that share one field with those
/// and are not internal; an expired row and one expiring later; rows made
/// an hour apart. Go: `matchFixture`.
pub(crate) fn match_fixture(now: OffsetDateTime) -> Vec<MatchRow> {
    let t0 = to_microsecond(now - Duration::hours(2));
    ROWS.iter()
        .map(
            |&(
                seq,
                owner,
                namespace,
                aggregate_type,
                aggregate_id,
                schema_type,
                minutes,
                expiry,
            )| MatchRow {
                seq,
                owner,
                namespace,
                aggregate_type,
                aggregate_id,
                schema_type,
                created: t0 + Duration::minutes(minutes),
                expires_at: expiry.map(|hours| now + Duration::hours(hours)),
            },
        )
        .collect()
}

/// One query of the agreement test. Go: `matchQuery`.
pub(crate) struct MatchQuery {
    pub(crate) name: &'static str,
    pub(crate) selection: Selection,
}

/// A selection of `filters` from `start`, with `to_seq`.
fn selection(filters: Vec<Filter>, start: Start, to_seq: Option<Seq>) -> Selection {
    Selection {
        filters,
        start,
        to_seq,
        at_least: None,
        boundary: None,
        limit: None,
    }
}

/// A query of the agreement test.
fn query(
    name: &'static str,
    filters: Vec<Filter>,
    start: Start,
    to_seq: Option<Seq>,
) -> MatchQuery {
    MatchQuery {
        name,
        selection: selection(filters, start, to_seq),
    }
}

/// The namespace of most of the fixture's rows.
fn quotes() -> Filter {
    Filter::default().with_namespace("quotes")
}

/// A filter of the owners `owners`.
fn owners(owners: &[&str]) -> Filter {
    let owners = owners.iter().map(|owner| (*owner).to_owned()).collect();
    Filter::default().with_owners(gotoes::Owners::Only(owners))
}

/// Go's queries of `matchQueries`, in Go's order: the filters, the
/// ranges, and the latest event of a schema type. The time starts are
/// rounded to the microsecond as the store rounds them (`roundFromTime`):
/// a time 400 ns after a row's is rounded down to it, and 600 ns after,
/// up past it.
pub(crate) fn match_queries(t0: OffsetDateTime) -> Vec<MatchQuery> {
    let mut queries = filter_queries();
    queries.extend(range_queries(t0));
    queries.extend(latest_queries());
    queries
}

/// The queries of filters alone.
fn filter_queries() -> Vec<MatchQuery> {
    let received = vec!["quote_received_v1".to_owned()];
    let withdrawn = vec!["quote_withdrawn_v1".to_owned()];
    let delivery = Filter::default()
        .with_aggregate_type("delivery")
        .with_aggregate_ids(vec!["d1".to_owned(), "d3".to_owned()]);
    let two_branches = vec![
        quotes().with_schema_types(withdrawn),
        Filter::default().with_namespace("bookings"),
    ];
    vec![
        query("no filters", vec![], Start::Beginning, None),
        query("namespace", vec![quotes()], Start::Beginning, None),
        query(
            "namespace and schema types",
            vec![quotes().with_schema_types(received)],
            Start::Beginning,
            None,
        ),
        query("owners", vec![owners(&["other"])], Start::Beginning, None),
        query(
            "owner wildcard",
            vec![owners(&["*"])],
            Start::Beginning,
            None,
        ),
        query(
            "owner system",
            vec![owners(&["system"])],
            Start::Beginning,
            None,
        ),
        query(
            "aggregate type and ids",
            vec![delivery],
            Start::Beginning,
            None,
        ),
        query("two branches", two_branches, Start::Beginning, None),
    ]
}

/// The queries of sequence and time ranges.
fn range_queries(t0: OffsetDateTime) -> Vec<MatchQuery> {
    let at_row = t0 + Duration::hours(1);
    let from = |time| crate::round_time::round_time_start(Start::Time(time));
    vec![
        query("after a sequence", vec![], Start::AfterSeq(seq(5)), None),
        query("to a sequence", vec![], Start::Beginning, Some(seq(8))),
        query(
            "after and to a sequence with a filter",
            vec![quotes()],
            Start::AfterSeq(seq(5)),
            Some(seq(8)),
        ),
        query(
            "a time start",
            vec![],
            from(t0 + Duration::minutes(30)),
            None,
        ),
        query(
            "a time start equal to rows' created",
            vec![],
            from(at_row),
            None,
        ),
        query(
            "a time start 400 ns after rows' created",
            vec![],
            from(at_row + Duration::nanoseconds(400)),
            None,
        ),
        query(
            "a time start 600 ns after rows' created",
            vec![],
            from(at_row + Duration::nanoseconds(600)),
            None,
        ),
    ]
}

/// The queries from the latest event of a schema type.
fn latest_queries() -> Vec<MatchQuery> {
    let received = || Start::LatestOfSchemaType("quote_received_v1".to_owned());
    let two_branches = vec![
        Filter::default().with_aggregate_ids(vec!["d1".to_owned()]),
        Filter::default().with_namespace("bookings"),
    ];
    vec![
        query(
            "latest of a schema type with no filters",
            vec![],
            received(),
            None,
        ),
        query(
            "latest of a schema type with two branches",
            two_branches,
            received(),
            None,
        ),
        // Row 10 is the boundary of both: the first query's filter refuses
        // it, the second query's filter accepts it. Go: the two queries
        // dba19de added to `matchQueries` at 8fb72a1.
        query(
            "latest of a schema type whose boundary row the filters reject",
            vec![quotes().with_schema_types(vec!["quote_withdrawn_v1".to_owned()])],
            received(),
            None,
        ),
        query(
            "latest of a schema type whose boundary row the filters accept",
            vec![quotes().with_schema_types(vec![
                "quote_received_v1".to_owned(),
                "quote_withdrawn_v1".to_owned(),
            ])],
            received(),
            None,
        ),
        query(
            "latest of a schema type no row has",
            vec![quotes()],
            Start::LatestOfSchemaType("never_v1".to_owned()),
            None,
        ),
    ]
}

/// The sequences of `rows` that `selection` selects at `now`.
pub(crate) fn selected(rows: &[MatchRow], selection: &Selection, now: OffsetDateTime) -> Vec<i64> {
    rows.iter()
        .filter(|row| matches_query(&row.metadata(), selection, now))
        .map(|row| row.seq)
        .collect()
}

/// The shape of `row` the predicate distinguishes, as Go's test sorts
/// the rows; `None` for an ordinary row.
fn shape(row: &MatchRow, now: OffsetDateTime) -> Option<&'static str> {
    let checkpoint = "gap_filled_checkpoint_v1";
    let store_key = row.namespace == "system" && row.aggregate_type == "watermark";
    match (row.owner, row.schema_type, row.expires_at) {
        ("system", "gap_marker_v1", _) => Some("gap marker"),
        ("system", schema_type, _) if schema_type == checkpoint && store_key => Some("checkpoint"),
        ("system", _, _) => Some("owner system but not internal"),
        (_, schema_type, _) if schema_type == checkpoint => {
            Some("checkpoint schema type under another owner")
        }
        (_, _, Some(expires_at)) if expires_at < now => Some("expired"),
        (_, _, Some(_)) => Some("expiring later"),
        _ => None,
    }
}

// Go: TestQueryMatch_GivenTheFixture_ThenItHoldsEveryShapeThePredicateDistinguishes
#[test]
fn given_the_fixture_then_it_holds_every_shape_the_predicate_distinguishes() {
    let now = OffsetDateTime::now_utc();
    let shapes: std::collections::HashSet<_> = match_fixture(now)
        .iter()
        .filter_map(|row| shape(row, now))
        .collect();
    for wanted in [
        "gap marker",
        "checkpoint",
        "owner system but not internal",
        "checkpoint schema type under another owner",
        "expired",
        "expiring later",
    ] {
        assert!(shapes.contains(wanted), "the fixture has no {wanted} row");
    }
}

// No Go test: the predicate's answer for each query of the fixture, as
// the agreement test finds the SQL's. The database test checks the same
// queries against the SQL; this one runs without a database.
#[test]
fn given_the_fixture_when_each_query_is_judged_then_it_selects_the_rows_the_sql_selects() {
    let now = OffsetDateTime::now_utc();
    let rows = match_fixture(now);
    let t0 = rows[0].created;
    let expected: [&[i64]; 20] = [
        &[1, 4, 5, 7, 8, 9, 10, 11],
        &[1, 5, 7, 9, 10, 11],
        &[1, 9, 10],
        &[9],
        &[1, 4, 5, 7, 8, 9, 10, 11],
        &[4],
        &[1, 9, 10],
        &[7, 8, 11],
        &[7, 8, 9, 10, 11],
        &[1, 4, 5, 7, 8],
        &[7],
        &[8, 9, 10, 11],
        &[8, 9, 10, 11],
        &[8, 9, 10, 11],
        &[10, 11],
        &[10, 11],
        &[9],
        &[11],
        &[10, 11],
        &[1, 5, 7, 9, 10, 11],
    ];
    // The boundary the store reads for each of the latest-of-type queries.
    let mut latest = [Some(10), Some(9), Some(10), Some(10), None]
        .map(|boundary| Boundary(boundary.map(seq)))
        .into_iter();
    for (query, expected) in match_queries(t0).into_iter().zip(expected) {
        let mut selection = query.selection;
        if matches!(selection.start, Start::LatestOfSchemaType(_)) {
            selection.boundary = latest.next();
        }
        assert_eq!(selected(&rows, &selection, now), expected, "{}", query.name);
    }
}

// No Go test: an expiry at exactly `now` has passed, as the SQL's
// `erasure_expires_at > NOW()` leaves the row out.
#[test]
fn given_a_row_that_expires_at_now_then_it_is_not_selected() {
    let now = to_microsecond(OffsetDateTime::now_utc());
    let mut row = match_fixture(now)[0].clone();
    row.expires_at = Some(now);
    let selection = selection(vec![], Start::Beginning, None);
    assert!(!matches_query(&row.metadata(), &selection, now));
    row.expires_at = Some(now + Duration::microseconds(1));
    assert!(matches_query(&row.metadata(), &selection, now));
}
