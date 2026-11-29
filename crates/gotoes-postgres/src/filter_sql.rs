//! The SQL condition, and its bind parameters, that selects the events a
//! list of filters matches: the SQL form of `gotoes::matches_filters`. Go:
//! the filter part of `postgresstore/query_builder.go`.

use gotoes::{Filter, OWNER_WILDCARD};

#[cfg(test)]
mod tests;

/// The bind parameters of one statement, in the order of their
/// placeholders. Go: `queryArgs`. Every parameter a filter adds is text.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct QueryArgs {
    values: Vec<String>,
}

impl QueryArgs {
    /// Appends `value` and returns its placeholder: `$1` for the first
    /// parameter of the statement, `$2` for the second. Go: `queryArgs.add`.
    pub(crate) fn add(&mut self, value: &str) -> String {
        self.values.push(value.to_owned());
        format!("${}", self.values.len())
    }

    /// The parameters added so far, in order.
    pub(crate) fn values(&self) -> &[String] {
        &self.values
    }
}

/// The conditions one filter sets, in Go's order: owners, namespace,
/// aggregate type, aggregate IDs, schema types. A field that matches every
/// event has no condition: owners that are empty or hold the wildcard, an
/// empty namespace, no aggregate type, an empty list. Schema types are left
/// out unless `include_schema_types`. Go: `filterConditions`.
pub(crate) fn filter_conditions(
    filter: &Filter,
    include_schema_types: bool,
    args: &mut QueryArgs,
) -> Vec<String> {
    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
    let owners: &[String] = if every_owner { &[] } else { &filter.owners };
    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
    let schema_types: &[String] = if include_schema_types {
        &filter.schema_types
    } else {
        &[]
    };
    // The array's elements are evaluated in order, which is the order of
    // the parameters.
    [
        is_one_of("owner", owners, args),
        equals("namespace", namespace, args),
        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
        is_one_of("aggregate_id", &filter.aggregate_ids, args),
        is_one_of("schema_type", schema_types, args),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// `column IN ($n, ...)` with a parameter for each value, or `None` for no
/// values. Go: `placeholders`.
fn is_one_of(column: &str, values: &[String], args: &mut QueryArgs) -> Option<String> {
    if values.is_empty() {
        return None;
    }
    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
    Some(format!("{column} IN ({})", placeholders.join(", ")))
}

/// `column = $n` with `value` as the parameter, or `None` for no value.
fn equals(column: &str, value: Option<&str>, args: &mut QueryArgs) -> Option<String> {
    value.map(|value| format!("{column} = {}", args.add(value)))
}

/// The condition that selects the events `filters` match, with its
/// parameters, numbered from `$1`: each filter's conditions joined with
/// `AND`, or `TRUE` for a filter with none; the filters joined with `OR`
/// inside one pair of parentheses. `None` when there are no filters, which
/// select every event. Go: the branch conditions of
/// `buildQueryAndArgsWithBoundaries` for a query with no options.
pub(crate) fn filters_condition(filters: &[Filter]) -> (Option<String>, QueryArgs) {
    let mut args = QueryArgs::default();
    if filters.is_empty() {
        return (None, args);
    }
    let branches: Vec<String> = filters
        .iter()
        .map(
            |filter| match filter_conditions(filter, true, &mut args).join(" AND ") {
                none if none.is_empty() => "TRUE".to_owned(),
                conditions => conditions,
            },
        )
        .collect();
    (Some(format!("({})", branches.join(" OR "))), args)
}
