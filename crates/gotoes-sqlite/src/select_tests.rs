//! The statements of a read, as text and parameters: the SQL form of the
//! rules of `gotoes::query_rules` for each filter field and bound. The
//! cases are those of the PostgreSQL store's filter and query SQL tests
//! that apply to this store's translation (`gotoes-postgres`'s
//! `filter_sql/tests.rs` and `query_sql/tests.rs`; Go:
//! `postgresstore/query_builder_test.go`,
//! `query_builder_latest_schema_test.go` and
//! `query_builder_time_test.go`); the text differs, as each statement here
//! is one filter's, and lists are one JSON parameter.

use crate::common::Value;
use gotoes::{Filter, Owners, Seq};
use time::OffsetDateTime;
use time::macros::datetime;

use crate::common::sql::read::{Candidates, Conditions};
use crate::common::sql::row::COLUMNS;
use crate::common::sql::select::{Order, SchemaTypes, Statement, statements};

const NOW: OffsetDateTime = datetime!(2027-03-03 12:00:00.000000250 UTC);

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

fn conditions(filters: Vec<Filter>) -> Conditions {
    Conditions::from(filters)
}

/// The statements of a read of `conditions` from the beginning at
/// [`NOW`], oldest first, with no limit.
fn oldest(conditions: &Conditions) -> Vec<Statement> {
    let candidates = Candidates {
        conditions,
        after: None,
        now: NOW,
    };
    statements(&candidates, SchemaTypes::Filter, Order::Oldest, None)
}

/// The statements of the boundary of `quote_received_v1` for
/// `conditions` at [`NOW`].
fn boundary(conditions: &Conditions) -> Vec<Statement> {
    let candidates = Candidates {
        conditions,
        after: None,
        now: NOW,
    };
    let only = SchemaTypes::Only("quote_received_v1");
    statements(&candidates, only, Order::Newest, Some(1))
}

/// The text of a statement with `conditions` after the expiry check.
fn text(conditions: &str, tail: &str) -> String {
    let expiry = "(expires_seconds IS NULL OR (expires_seconds, expires_nanos) > (?1, ?2))";
    format!("SELECT {COLUMNS} FROM events WHERE {expiry}{conditions} ORDER BY seq {tail}")
}

/// The parameters of the expiry check at [`NOW`], then `rest`.
fn parameters(rest: &[Value]) -> Vec<Value> {
    let mut all = vec![Value::Integer(1_804_075_200), Value::Integer(250)];
    all.extend_from_slice(rest);
    all
}

fn list(json: &str) -> Value {
    Value::Text(json.to_owned())
}

fn value(text: &str) -> Value {
    Value::Text(text.to_owned())
}

// Go: query_builder.go, buildQueryAndArgsWithBoundaries with no filters
// selects every row (gotoes-postgres
// `given_no_filters_then_there_is_no_condition_and_an_empty_filter_is_true`).
#[test]
fn given_no_filters_then_one_statement_with_only_the_expiry_check() {
    let built = oldest(&conditions(Vec::new()));

    assert_eq!(
        built,
        [Statement {
            text: text("", "ASC"),
            parameters: parameters(&[]),
        }]
    );
}

#[test]
fn given_an_empty_filter_then_its_statement_has_only_the_expiry_check() {
    let built = oldest(&conditions(vec![Filter::default()]));

    assert_eq!(built.len(), 1);
    assert_eq!(built[0].text, text("", "ASC"));
}

// Go: filterConditions in Go's order; see also TestQueryBuilder_SingleFilter,
// ported as a store read in `reads_tests.rs`.
#[test]
fn given_every_field_of_a_filter_then_each_condition_with_its_parameter() {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery")
        .with_aggregate_ids(["delivery-1"])
        .with_schema_types(["quote_received_v1"]);

    let built = oldest(&conditions(vec![filter]));

    let conditions = " AND +schema_type IN (SELECT value FROM json_each(?3)) \
         AND +owner IN (SELECT value FROM json_each(?4)) AND +namespace = ?5 \
         AND +aggregate_type = ?6 AND aggregate_id IN (SELECT value FROM json_each(?7))";
    assert_eq!(built[0].text, text(conditions, "ASC"));
    assert_eq!(
        built[0].parameters,
        parameters(&[
            list(r#"["quote_received_v1"]"#),
            list(r#"["carrier:acme"]"#),
            value("quotes"),
            value("delivery"),
            list(r#"["delivery-1"]"#),
        ])
    );
}

#[test]
fn given_schema_types_and_no_aggregate_ids_then_the_schema_type_index_is_read() {
    let filter = Filter::default().with_schema_types(["quote_received_v1", "quote_revised_v1"]);

    let built = oldest(&conditions(vec![filter]));

    let conditions = " AND schema_type IN (SELECT value FROM json_each(?3))";
    assert_eq!(built[0].text, text(conditions, "ASC"));
    assert_eq!(
        built[0].parameters,
        parameters(&[list(r#"["quote_received_v1","quote_revised_v1"]"#)])
    );
}

// Here a list is one parameter; see also Go's
// TestQueryBuilder_MultipleAggregateIDs, ported as a store read in `reads_tests.rs`.
#[test]
fn given_many_aggregate_ids_then_one_parameter_holds_them_all() {
    let ids: Vec<String> = (0..500).map(|n| format!("delivery-{n}")).collect();
    let filter = Filter::default().with_aggregate_ids(ids.clone());

    let built = oldest(&conditions(vec![filter]));

    assert_eq!(built[0].parameters.len(), 3);
    let json = serde_json::to_string(&ids).expect("JSON");
    assert_eq!(built[0].parameters[2], list(&json));
}

// gotoes-postgres:
// `given_two_filters_then_they_are_joined_with_or_in_one_pair_of_parentheses`;
// here each filter is a statement, whose rows are merged.
#[test]
fn given_two_filters_then_a_statement_for_each() {
    let first = Filter::default().with_namespace("quotes");
    let second = Filter::default().with_aggregate_type("delivery");

    let built = oldest(&conditions(vec![first, second]));

    assert_eq!(built.len(), 2);
    assert_eq!(built[0].text, text(" AND +namespace = ?3", "ASC"));
    assert_eq!(built[0].parameters, parameters(&[value("quotes")]));
    assert_eq!(built[1].text, text(" AND +aggregate_type = ?3", "ASC"));
    assert_eq!(built[1].parameters, parameters(&[value("delivery")]));
}

// gotoes-postgres:
// `given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter`.
#[test]
fn given_the_wildcard_among_owners_then_no_owner_condition() {
    let owners = Owners::Only(vec!["carrier:acme".to_owned(), Owners::WILDCARD.to_owned()]);

    let built = oldest(&conditions(vec![Filter::default().with_owners(owners)]));

    assert_eq!(built[0].text, text("", "ASC"));
    assert_eq!(built[0].parameters, parameters(&[]));
}

// gotoes-postgres:
// `given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter`;
// here the condition is an empty list, which matches no owner.
#[test]
fn given_an_empty_list_of_owners_then_the_owner_condition_holds_an_empty_list() {
    let filter = Filter::default().with_owners(Owners::Only(Vec::new()));

    let built = oldest(&conditions(vec![filter]));

    let conditions = " AND +owner IN (SELECT value FROM json_each(?3))";
    assert_eq!(built[0].text, text(conditions, "ASC"));
    assert_eq!(built[0].parameters, parameters(&[list("[]")]));
}

// gotoes-postgres:
// `given_an_empty_namespace_value_then_it_is_a_namespace_condition_with_an_empty_parameter`.
#[test]
fn given_an_empty_namespace_value_then_a_namespace_condition_with_empty_text() {
    let mut filter = Filter::default();
    filter.namespace = Some(String::new());

    let built = oldest(&conditions(vec![filter]));

    assert_eq!(built[0].text, text(" AND +namespace = ?3", "ASC"));
    assert_eq!(built[0].parameters, parameters(&[value("")]));
}

// Go: TestBuildQuery_GivenFromTime_WhenBuilt_ThenItUsesAnInclusiveUTCParameter,
// and gotoes-postgres `given_every_range_then_the_conditions_follow_gos_order_and_numbering`.
#[test]
fn given_every_bound_then_each_condition_in_order_with_its_parameters() {
    let from = datetime!(2027-03-03 13:00:00.000000007 +01:00);
    let mut conditions = conditions(vec![Filter::default().with_namespace("quotes")]);
    conditions.to_seq = Some(seq(9));
    conditions.created_from = Some(from);
    let candidates = Candidates {
        conditions: &conditions,
        after: Some(seq(4)),
        now: NOW,
    };

    let built = statements(&candidates, SchemaTypes::Filter, Order::Newest, Some(3));

    let bounds = " AND seq > ?3 AND seq <= ?4 \
         AND (created_seconds, created_nanos) >= (?5, ?6) AND +namespace = ?7";
    assert_eq!(built[0].text, text(bounds, "DESC LIMIT +?8"));
    assert_eq!(
        built[0].parameters,
        parameters(&[
            Value::Integer(4),
            Value::Integer(9),
            // The instant in UTC: 12:00 on 2027-03-03.
            Value::Integer(1_804_075_200),
            Value::Integer(7),
            value("quotes"),
            Value::Integer(3),
        ])
    );
}

// gotoes-postgres `given_a_branch_and_a_bound_then_the_boundary_query_is_gos`
// (Go 8fb72a1, `postgresstore/latest_schema.go`,
// `latestOfSchemaTypeInBranch`; founder decisions 103 and 106): the
// boundary of each filter leaves out its schema types.
#[test]
fn given_a_boundary_then_each_filter_leaves_out_its_schema_types_for_the_one_type() {
    let by_delivery = Filter::default()
        .with_aggregate_ids(["delivery-1"])
        .with_schema_types(["quote_revised_v1"]);
    let by_namespace = Filter::default()
        .with_namespace("quotes")
        .with_schema_types(["quote_revised_v1"]);
    let mut conditions = conditions(vec![by_delivery, by_namespace]);
    conditions.to_seq = Some(seq(9));

    let built = boundary(&conditions);

    let first = " AND seq <= ?3 AND +schema_type = ?4 \
         AND aggregate_id IN (SELECT value FROM json_each(?5))";
    assert_eq!(built[0].text, text(first, "DESC LIMIT +?6"));
    let received = value("quote_received_v1");
    assert_eq!(
        built[0].parameters,
        parameters(&[
            Value::Integer(9),
            received.clone(),
            list(r#"["delivery-1"]"#),
            Value::Integer(1)
        ])
    );
    let second = " AND seq <= ?3 AND schema_type = ?4 AND +namespace = ?5";
    assert_eq!(built[1].text, text(second, "DESC LIMIT +?6"));
    assert_eq!(
        built[1].parameters,
        parameters(&[
            Value::Integer(9),
            received,
            value("quotes"),
            Value::Integer(1)
        ])
    );
}

// gotoes-postgres `given_a_branch_and_a_bound_then_the_boundary_query_is_gos`
// with no filter: the boundary of the read is the newest event of the type.
#[test]
fn given_a_boundary_and_no_filters_then_one_statement_for_the_type() {
    let built = boundary(&conditions(Vec::new()));

    assert_eq!(built.len(), 1);
    assert_eq!(
        built[0].text,
        text(" AND schema_type = ?3", "DESC LIMIT +?4")
    );
}

/// The statements of a read of `conditions` after `boundary`, oldest first:
/// the tail of a read whose boundary is the event after `boundary`.
fn tail(conditions: &Conditions, boundary: i64) -> Vec<Statement> {
    let candidates = Candidates {
        conditions,
        after: Some(seq(boundary)),
        now: NOW,
    };
    statements(&candidates, SchemaTypes::Filter, Order::Oldest, None)
}

// Go: TestBuildQuery_GivenOneBoundaryAndTwoFiltersWhenBuildingTheTailQueryThenTheBoundaryAppliesToTheOrOfTheFilters
// (`postgresstore/query_builder_latest_schema_test.go`); here each filter is
// a statement, and each carries the boundary.
#[test]
fn given_a_boundary_and_two_filters_then_the_tail_of_each_starts_after_it() {
    let by_delivery = Filter::default().with_aggregate_ids(["delivery-1"]);
    let by_namespace = Filter::default().with_namespace("quotes");

    let built = tail(&conditions(vec![by_delivery, by_namespace]), 4);

    assert_eq!(built.len(), 2);
    let first = " AND seq > ?3 AND aggregate_id IN (SELECT value FROM json_each(?4))";
    assert_eq!(built[0].text, text(first, "ASC"));
    assert_eq!(
        built[0].parameters,
        parameters(&[Value::Integer(4), list(r#"["delivery-1"]"#)])
    );
    assert_eq!(
        built[1].text,
        text(" AND seq > ?3 AND +namespace = ?4", "ASC")
    );
    assert_eq!(
        built[1].parameters,
        parameters(&[Value::Integer(4), value("quotes")])
    );
}

// Go: TestBuildQuery_GivenOneBoundaryAndNoFiltersWhenBuildingTheTailQueryThenEveryRowFromTheBoundaryIsSelected.
#[test]
fn given_a_boundary_and_no_filters_then_the_tail_is_every_row_after_it() {
    let built = tail(&conditions(Vec::new()), 4);

    assert_eq!(built.len(), 1);
    assert_eq!(built[0].text, text(" AND seq > ?3", "ASC"));
    assert_eq!(built[0].parameters, parameters(&[Value::Integer(4)]));
}

/// The plan `SQLite` gives the statement of a read of `filter` after
/// sequence 1, on the store's tables.
fn plan(filter: Filter) -> String {
    let mut connection = rusqlite::Connection::open_in_memory().expect("a database");
    crate::common::prepare(&mut connection, None).expect("the tables");
    let conditions = conditions(vec![filter]);
    let candidates = Candidates {
        conditions: &conditions,
        after: Some(seq(1)),
        now: NOW,
    };
    let built = statements(&candidates, SchemaTypes::Filter, Order::Oldest, Some(1));
    let mut explain = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {}", built[0].text))
        .expect("a plan");
    let details = explain
        .query_map(rusqlite::params_from_iter(&built[0].parameters), |row| {
            row.get::<_, String>(3)
        })
        .expect("the plan's rows")
        .collect::<Result<Vec<_>, _>>()
        .expect("the plan");
    details.join("; ")
}

#[test]
fn given_aggregate_ids_then_the_aggregate_id_index_is_read_whatever_else_is_set() {
    let by_all = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery")
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_ids(["delivery-1"]);

    let read = plan(by_all);

    assert!(
        read.contains("USING INDEX events_by_aggregate_id"),
        "{read}"
    );
}

#[test]
fn given_schema_types_and_no_aggregate_ids_then_the_plan_reads_the_schema_type_index() {
    let by_type = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_schema_types(["quote_received_v1"]);

    let read = plan(by_type);

    assert!(read.contains("USING INDEX events_by_schema_type"), "{read}");
}

#[test]
fn given_only_owners_namespace_and_aggregate_type_then_the_table_is_read_in_sequence_order() {
    let by_owner = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery");

    let read = plan(by_owner);

    assert!(
        read.starts_with("SEARCH events USING INTEGER PRIMARY KEY (rowid>?)"),
        "{read}"
    );
}

// Not ported: SQLite prepares a statement a second time on its first step when
// the planner reads a bound value, as it does for a bare `LIMIT ?`.
#[test]
fn given_every_condition_and_a_limit_when_run_then_sqlite_prepares_it_once() {
    let mut connection = rusqlite::Connection::open_in_memory().expect("a database");
    crate::common::prepare(&mut connection, None).expect("the tables");
    let every = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_aggregate_type("delivery")
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_ids(["delivery-1"]);
    let mut conditions = conditions(vec![every, Filter::default()]);
    conditions.to_seq = Some(seq(9));
    conditions.created_from = Some(NOW);
    let candidates = Candidates {
        conditions: &conditions,
        after: Some(seq(4)),
        now: NOW,
    };

    for built in statements(&candidates, SchemaTypes::Filter, Order::Newest, Some(3)) {
        let mut statement = connection.prepare(&built.text).expect("a statement");
        let mut rows = statement
            .query(rusqlite::params_from_iter(&built.parameters))
            .expect("the rows");
        while rows.next().expect("a row").is_some() {}
        drop(rows);

        let prepared_again = statement.get_status(rusqlite::StatementStatus::RePrepare);
        assert_eq!(prepared_again, 0, "{}", built.text);
        assert!(built.parameters.len() <= 12, "{}", built.text);
    }
}
