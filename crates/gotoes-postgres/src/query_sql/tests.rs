//! Tests of the read statements' text. The four ported from Go name their
//! Go test; the others check Go's text for each clause, transcribed from
//! `postgresstore/query_builder.go` and `latest_schema.go` at d9c89c7, and
//! for a read from a boundary at 8fb72a1.

use gotoes::{Filter, Owners, Seq};
use time::macros::datetime;
use tokio_postgres::types::Type;

use super::{EXCLUDE_INTERNAL_ROWS, ReadQuery, boundary_query, latest_n_start_query};
use crate::TableName;

fn table() -> TableName {
    TableName::try_from("events").expect("a valid table name")
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence from 1")
}

const TAIL: &str = " AND (erasure_expires_at IS NULL OR erasure_expires_at > NOW()) AND NOT (owner = 'system' AND (schema_type = 'gap_marker_v1' OR (schema_type = 'gap_filled_checkpoint_v1' AND namespace = 'system' AND aggregate_type = 'watermark')))";

/// Go's text for the boundary and two filters, at 8fb72a1.
const EXPECTED_TWO_FILTERS_FROM_BOUNDARY: &str = "(seq >= $5 AND (owner IN ($1) AND schema_type IN ($2) OR owner IN ($3) AND schema_type IN ($4)))";

const COLUMNS: &str = "seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at, origin_actor, origin_agent";

fn owned_by(owner: &str, schema_type: &str) -> Filter {
    Filter::default()
        .with_owners(Owners::Only(vec![owner.to_owned()]))
        .with_schema_types(vec![schema_type.to_owned()])
}

// Go: TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters
// (`query_builder_latest_schema_test.go` at 8fb72a1)
#[test]
fn given_one_boundary_and_two_filters_when_building_the_tail_query_then_the_boundary_applies_to_the_or_of_the_filters()
 {
    let filters = [
        owned_by("scope-a", "contract_tail_v1"),
        owned_by("scope-b", "contract_tail_v1"),
    ];
    let query = ReadQuery {
        filters: &filters,
        boundary: Some(seq(12)),
        ..ReadQuery::default()
    };
    let (sql, args) = query.select(&table());
    assert!(sql.contains(EXPECTED_TWO_FILTERS_FROM_BOUNDARY), "{sql}");
    assert_eq!(
        args.values(),
        [
            "scope-a",
            "contract_tail_v1",
            "scope-b",
            "contract_tail_v1",
            "12"
        ]
    );
    assert_eq!(
        args.types(),
        [Type::TEXT, Type::TEXT, Type::TEXT, Type::TEXT, Type::INT8]
    );
}

// Go: TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected
// (`query_builder_latest_schema_test.go` at 8fb72a1)
#[test]
fn given_one_boundary_and_no_filters_when_building_the_tail_query_then_every_row_from_the_boundary_is_selected()
 {
    let query = ReadQuery {
        boundary: Some(seq(7)),
        ..ReadQuery::default()
    };
    let (sql, args) = query.select(&table());
    assert!(sql.contains("WHERE seq >= $1 AND"), "{sql}");
    assert_eq!(args.values(), ["7"]);
    assert_eq!(args.types(), [Type::INT8]);
}

// Go: TestBuildQuery_GivenNoBoundaryWhenBuildingTheQueryThenOnlyTheFiltersSelect
// (`query_builder_latest_schema_test.go` at 8fb72a1)
#[test]
fn given_no_boundary_when_building_the_query_then_only_the_filters_select() {
    let filters = [Filter::default().with_owners(Owners::Only(vec!["scope-a".to_owned()]))];
    let query = ReadQuery {
        filters: &filters,
        ..ReadQuery::default()
    };
    let (sql, args) = query.select(&table());
    assert!(sql.contains("WHERE (owner IN ($1)) AND"), "{sql}");
    assert!(!sql.contains("seq ="), "{sql}");
    assert!(!sql.contains("seq >="), "{sql}");
    assert_eq!(args.values(), ["scope-a"]);
    assert_eq!(args.types(), [Type::TEXT]);
}

// Go: TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter
#[test]
fn given_a_time_start_when_built_then_it_uses_an_inclusive_utc_parameter() {
    let from_time = datetime!(2026-07-19 05:30:00 -07:00);
    let query = ReadQuery {
        from_time: Some(from_time),
        ..ReadQuery::default()
    };
    let (sql, args) = query.select(&table());
    assert!(sql.contains("created >= $1"), "{sql}");
    assert_eq!(args.values(), ["2026-07-19 12:30:00Z"]);
    assert_eq!(args.types(), [Type::TIMESTAMPTZ]);
}

#[test]
fn given_no_filters_and_no_options_then_the_select_is_gos_with_the_expiry_and_internal_rows() {
    let (sql, args) = ReadQuery::default().select(&table());
    let conditions = TAIL.trim_start_matches(" AND ");
    assert_eq!(
        sql,
        format!("SELECT {COLUMNS} FROM events WHERE {conditions} ORDER BY seq")
    );
    assert!(args.values().is_empty());
}

#[test]
fn given_every_range_then_the_conditions_follow_gos_order_and_numbering() {
    let filters = [Filter::default().with_namespace("quotes".to_owned())];
    let query = ReadQuery {
        filters: &filters,
        after: Some(0),
        from_time: Some(datetime!(2026-12-05 09:00:00.5 UTC)),
        to_seq: Some(90),
        ..ReadQuery::default()
    };
    let (sql, args) = query.batched(&table(), 100);
    assert_eq!(
        sql,
        format!(
            "SELECT {COLUMNS} FROM events WHERE (namespace = $1) AND seq > $2 AND created >= $3 AND seq <= $4{TAIL} ORDER BY seq LIMIT 100"
        )
    );
    assert_eq!(
        args.values(),
        ["quotes", "0", "2026-12-05 09:00:00.5Z", "90"]
    );
    assert_eq!(
        args.types(),
        [Type::TEXT, Type::INT8, Type::TIMESTAMPTZ, Type::INT8]
    );
}

#[test]
fn given_latest_n_then_the_select_is_gos_sub_select_and_its_start_query_wraps_it() {
    let query = ReadQuery {
        latest_n: std::num::NonZeroU32::new(3),
        ..ReadQuery::default()
    };
    let (sql, _) = query.select(&table());
    let conditions = TAIL.trim_start_matches(" AND ");
    let expected = format!(
        "SELECT * FROM (SELECT {COLUMNS} FROM events WHERE {conditions} ORDER BY seq DESC LIMIT 3) AS subq ORDER BY seq"
    );
    assert_eq!(sql, expected);
    let window = "SELECT count(*), min(seq), max(seq), (array_agg(created ORDER BY seq))[1], (array_agg(created ORDER BY seq DESC))[1]";
    assert_eq!(
        latest_n_start_query(&sql, None),
        format!(
            "{window} FROM (SELECT seq, created FROM ({expected}) AS latest ORDER BY seq) AS selected"
        )
    );
    // New (slice Q2): the window of the oldest `limit` of the latest n.
    assert_eq!(
        latest_n_start_query(&sql, std::num::NonZeroU32::new(2)),
        format!(
            "{window} FROM (SELECT seq, created FROM ({expected}) AS latest ORDER BY seq LIMIT 2) AS selected"
        )
    );
}

#[test]
fn given_a_branch_and_a_bound_then_the_boundary_query_is_gos() {
    let filter = owned_by("parcel_co", "ignored_v1");
    let (sql, args) = boundary_query(&table(), &filter, "quote_received_v1", Some(seq(40)));
    assert_eq!(
        sql,
        format!(
            "SELECT seq FROM events WHERE owner IN ($1) AND schema_type = $2 AND seq <= $3{TAIL} ORDER BY seq DESC LIMIT 1"
        )
    );
    assert_eq!(args.values(), ["parcel_co", "quote_received_v1", "40"]);
    let (sql, _) = boundary_query(&table(), &Filter::default(), "quote_received_v1", None);
    assert!(
        sql.starts_with("SELECT seq FROM events WHERE schema_type = $1 AND (erasure"),
        "{sql}"
    );
}

#[test]
fn given_the_golden_constant_then_the_internal_rows_condition_is_gos() {
    let golden: serde_json::Value =
        serde_json::from_str(include_str!("../../../../golden/postgres_records.json"))
            .expect("the golden table is JSON");
    assert_eq!(
        golden["constants"]["exclude_internal_rows"].as_str(),
        Some(EXCLUDE_INTERNAL_ROWS)
    );
}
