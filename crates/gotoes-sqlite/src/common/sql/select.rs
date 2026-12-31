//! The statements of a read: one for each filter, or one when there are no
//! filters, each selecting the rows its filter accepts within the read's
//! bounds, as the rules of `gotoes::query_rules` select them.
//!
//! A statement's text depends only on the read's shape: which of the
//! filter's fields are set, which bounds the read has, its order and
//! whether it has a limit. Every value is a bound parameter, and a list
//! (owners, aggregate IDs, schema types) is one parameter, the list as a
//! JSON array read with `json_each`, so a statement has at most 12
//! parameters however long the lists are. The text is the same for every
//! read of a shape: the `SQLite` store's database takes each from rusqlite's
//! cache of prepared statements, and a Durable Object's `SqlStorage`, which
//! has none, runs it as it is.
//!
//! Each condition is the rule `gotoes` states, written in SQL exactly:
//! text compares byte for byte, as Rust's `==` does, and a time by its
//! instant, as `OffsetDateTime`'s order does. A statement reads by index
//! only through `aggregate_id`, when the filter lists aggregate IDs, or
//! else through `schema_type`; every other column is written `+column`,
//! which `SQLite` does not answer from an index, so that the statement
//! does not read a wide index (a namespace or owner most events share) in
//! place of a narrow one. With neither, it reads the table in sequence
//! order.

use crate::common::database::Value;
use gotoes::Filter;

use super::EVENTS;
use super::read::Candidates;
use super::row::{COLUMNS, time};

/// The order of a read's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// Ascending sequence order.
    Oldest,
    /// Descending sequence order.
    Newest,
}

/// The schema types a statement selects.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SchemaTypes<'t> {
    /// The filter's own: `Filter::matches`.
    Filter,
    /// Only this one, whatever the filter's: the boundary of a read from
    /// the latest event of a schema type, which leaves out each filter's
    /// schema types.
    Only(&'t str),
}

/// A statement's text and its parameters, in the order of their
/// placeholders.
#[derive(Debug, PartialEq)]
pub(crate) struct Statement {
    pub(crate) text: String,
    pub(crate) parameters: Vec<Value>,
}

/// The statements of a read of `candidates`: one for each filter, or one
/// with no filter condition when there are no filters, as
/// `gotoes::matches_filters` reads a filter list.
pub(crate) fn statements(
    candidates: &Candidates<'_>,
    schema_types: SchemaTypes<'_>,
    order: Order,
    limit: Option<u32>,
) -> Vec<Statement> {
    let filters = &candidates.conditions.filters;
    if filters.is_empty() {
        return vec![statement(candidates, None, schema_types, order, limit)];
    }
    filters
        .iter()
        .map(|filter| statement(candidates, Some(filter), schema_types, order, limit))
        .collect()
}

/// The statement of one filter, or of none.
fn statement(
    candidates: &Candidates<'_>,
    filter: Option<&Filter>,
    schema_types: SchemaTypes<'_>,
    order: Order,
    limit: Option<u32>,
) -> Statement {
    let mut built = Builder::default();
    built.bounds(candidates);
    built.schema_types(filter, schema_types);
    if let Some(filter) = filter {
        built.filter(filter);
    }
    let direction = match order {
        Order::Oldest => "ASC",
        Order::Newest => "DESC",
    };
    let conditions = built.conditions.join(" AND ");
    // The unary plus stops SQLite reading the bound limit while it plans the
    // statement: a bare `LIMIT ?` makes it prepare the statement a second time
    // on its first step, which doubled the cost of each live poll.
    let limit = limit.map_or_else(String::new, |limit| {
        format!(" LIMIT +{}", built.bind(Value::Integer(i64::from(limit))))
    });
    let text = format!(
        "SELECT {COLUMNS} FROM {EVENTS} WHERE {conditions} ORDER BY seq {direction}{limit}"
    );
    Statement {
        text,
        parameters: built.parameters,
    }
}

/// The conditions of one statement, and its parameters.
#[derive(Default)]
struct Builder {
    conditions: Vec<String>,
    parameters: Vec<Value>,
}

impl Builder {
    /// Appends `value` and returns its placeholder: `?1` for the first.
    fn bind(&mut self, value: Value) -> String {
        self.parameters.push(value);
        format!("?{}", self.parameters.len())
    }

    fn condition(&mut self, condition: String) {
        self.conditions.push(condition);
    }

    /// The read's bounds: not expired at its time (`is_expired`: an expiry
    /// at or before it hides the event), after its sequence, at or below
    /// its `to_seq`, and created at or after its time.
    fn bounds(&mut self, candidates: &Candidates<'_>) {
        let (seconds, nanos, _) = time(candidates.now);
        let seconds = self.bind(Value::Integer(seconds));
        let nanos = self.bind(Value::Integer(nanos));
        self.condition(format!(
            "(expires_seconds IS NULL OR (expires_seconds, expires_nanos) > ({seconds}, {nanos}))"
        ));
        if let Some(after) = candidates.after {
            let after = self.bind(Value::Integer(after.get()));
            self.condition(format!("seq > {after}"));
        }
        if let Some(to_seq) = candidates.conditions.to_seq {
            let to_seq = self.bind(Value::Integer(to_seq.get()));
            self.condition(format!("seq <= {to_seq}"));
        }
        if let Some(from) = candidates.conditions.created_from {
            let (seconds, nanos, _) = time(from);
            let seconds = self.bind(Value::Integer(seconds));
            let nanos = self.bind(Value::Integer(nanos));
            self.condition(format!(
                "(created_seconds, created_nanos) >= ({seconds}, {nanos})"
            ));
        }
    }

    /// The schema type condition: the filter's list, written `+schema_type`
    /// when the filter lists aggregate IDs, whose index is read instead;
    /// or the one schema type of a boundary.
    fn schema_types(&mut self, filter: Option<&Filter>, schema_types: SchemaTypes<'_>) {
        let by_aggregate = filter.is_some_and(|filter| !filter.aggregate_ids.is_empty());
        let column = if by_aggregate {
            "+schema_type"
        } else {
            "schema_type"
        };
        match schema_types {
            SchemaTypes::Only(schema_type) => {
                let schema_type = self.bind(Value::Text(schema_type.to_owned()));
                self.condition(format!("{column} = {schema_type}"));
            }
            SchemaTypes::Filter => {
                if let Some(listed) = filter.map(|filter| &filter.schema_types) {
                    self.one_of(column, listed);
                }
            }
        }
    }

    /// The conditions of `filter`'s fields but its schema types, as
    /// `Filter::matches` reads each: owners as `Owners::listed` gives them
    /// (none for every owner; an empty list matches none), the namespace
    /// and aggregate type when set (`Some("")` matching only `""`), and the
    /// aggregate IDs when listed.
    fn filter(&mut self, filter: &Filter) {
        if let Some(owners) = filter.owners.listed() {
            let owners = self.bind(json_list(owners));
            self.condition(format!("+owner IN (SELECT value FROM json_each({owners}))"));
        }
        if let Some(namespace) = &filter.namespace {
            let namespace = self.bind(Value::Text(namespace.clone()));
            self.condition(format!("+namespace = {namespace}"));
        }
        if let Some(aggregate_type) = &filter.aggregate_type {
            let aggregate_type = self.bind(Value::Text(aggregate_type.clone()));
            self.condition(format!("+aggregate_type = {aggregate_type}"));
        }
        self.one_of("aggregate_id", &filter.aggregate_ids);
    }

    /// `column IN` the values of `listed`, none when `listed` is empty,
    /// which matches every value.
    fn one_of(&mut self, column: &str, listed: &[String]) {
        if listed.is_empty() {
            return;
        }
        let listed = self.bind(json_list(listed));
        self.condition(format!(
            "{column} IN (SELECT value FROM json_each({listed}))"
        ));
    }
}

/// `values` as a JSON array, the text `json_each` reads.
fn json_list(values: &[String]) -> Value {
    Value::Text(serde_json::Value::from(values.to_vec()).to_string())
}
