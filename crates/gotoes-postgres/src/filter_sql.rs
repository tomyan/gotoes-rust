//! The SQL condition, and its bind parameters, that selects the events a
//! list of filters matches: the SQL form of `gotoes::matches_filters`. Go:
//! the filter part of `postgresstore/query_builder.go`.

use gotoes::Filter;
use tokio_postgres::types::Type;

#[cfg(test)]
mod tests;

/// The bind parameters of one statement, in the order of their
/// placeholders. Go: `queryArgs`. Every parameter a filter adds is text.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct QueryArgs {
    values: Vec<String>,
    types: Vec<Type>,
}

impl QueryArgs {
    /// Appends `value` as text and returns its placeholder: `$1` for the
    /// first parameter of the statement, `$2` for the second. Go:
    /// `queryArgs.add`.
    pub(crate) fn add(&mut self, value: &str) -> String {
        self.add_typed(value.to_owned(), Type::TEXT)
    }

    /// Appends `text`, the text form of a value of type `ty`, as lib/pq
    /// sends a Go value, and returns its placeholder.
    pub(crate) fn add_typed(&mut self, text: String, ty: Type) -> String {
        self.values.push(text);
        self.types.push(ty);
        format!("${}", self.values.len())
    }

    /// The parameters added so far, in order, as text.
    pub(crate) fn values(&self) -> &[String] {
        &self.values
    }

    /// The type of each parameter, in order.
    pub(crate) fn types(&self) -> &[Type] {
        &self.types
    }
}

/// The conditions one filter sets, in Go's order: owners, namespace,
/// aggregate type, aggregate IDs, schema types. A field that matches every
/// event has no condition: owners that `Owners::listed` does not list
/// (every owner, or a list holding the wildcard), no namespace, no
/// aggregate type, an empty list. An empty list of owners, which Go cannot
/// write and which matches no owner, is `FALSE`. Schema types are left
/// out unless `include_schema_types`. Go: `filterConditions`.
pub(crate) fn filter_conditions(
    filter: &Filter,
    include_schema_types: bool,
    args: &mut QueryArgs,
) -> Vec<String> {
    let owners = filter.owners.listed();
    let schema_types: &[String] = if include_schema_types {
        &filter.schema_types
    } else {
        &[]
    };
    // The array's elements are evaluated in order, which is the order of
    // the parameters.
    [
        owners.map(|owners| is_one_of("owner", owners, args).unwrap_or_else(|| "FALSE".to_owned())),
        equals("namespace", filter.namespace.as_deref(), args),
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
/// `buildQueryAndArgsWithBoundaries` for a query with no boundaries.
pub(crate) fn filters_condition(filters: &[Filter]) -> (Option<String>, QueryArgs) {
    any_branch(filters, |_, filter, args| filter_condition(filter, args))
}

/// The condition of `branches`, each written by `branch` from its index and
/// its filter, joined with `OR` inside one pair of parentheses, with their
/// parameters numbered from `$1`. `None` when there are no branches.
pub(crate) fn any_branch(
    branches: &[Filter],
    mut branch: impl FnMut(usize, &Filter, &mut QueryArgs) -> String,
) -> (Option<String>, QueryArgs) {
    let mut args = QueryArgs::default();
    if branches.is_empty() {
        return (None, args);
    }
    let conditions: Vec<String> = branches
        .iter()
        .enumerate()
        .map(|(index, filter)| branch(index, filter, &mut args))
        .collect();
    (Some(format!("({})", conditions.join(" OR "))), args)
}

/// One filter's conditions joined with `AND`, or `TRUE` when it has none.
pub(crate) fn filter_condition(filter: &Filter, args: &mut QueryArgs) -> String {
    match filter_conditions(filter, true, args).join(" AND ") {
        none if none.is_empty() => "TRUE".to_owned(),
        conditions => conditions,
    }
}
