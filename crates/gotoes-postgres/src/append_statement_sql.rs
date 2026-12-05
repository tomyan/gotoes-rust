//! The SQL text of the append statement and the order of its bind
//! parameters, for a batch of a given shape. Port of Go's
//! `buildAppendStatement` (`postgresstore/append_statement_sql.go`); the
//! statement is described in Go's `docs/design/event-storage.md`, section
//! "Appends are one statement".

use crate::TableName;

#[cfg(test)]
mod keyword_and_shape_tests;
#[cfg(test)]
mod tests;

/// A column of the statement's input rows whose value is a bind parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppendColumn {
    /// The event's ID.
    Id,
    /// The event's owner.
    Owner,
    /// The event's schema type.
    SchemaType,
    /// The event's aggregate type.
    AggregateType,
    /// The event's aggregate ID.
    AggregateId,
    /// The event's namespace.
    Namespace,
    /// The event's encoded data, as text.
    Data,
    /// The time the event's erasure is due, or NULL.
    ErasureExpiresAt,
    /// The actor of the event's origin.
    OriginActor,
    /// The agent of the event's origin; empty when there is none.
    OriginAgent,
}

/// What one bind parameter of the append statement carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppendParameter {
    /// The creation time, one value shared by every row of the batch.
    Created,
    /// The value of `column` for the event at batch position `event`.
    Column {
        /// The column.
        column: AppendColumn,
        /// The batch position of the event, from 0.
        event: usize,
    },
    /// The decimal digits, as text, of a marker written in an event's data
    /// in place of a sequence.
    Marker {
        /// The batch position of the event whose data holds the marker.
        event: usize,
        /// Which of that event's markers, from 0, in the order given.
        marker: usize,
    },
}

/// The append statement for one batch shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppendStatementText {
    /// The SQL text.
    pub(crate) sql: String,
    /// What each bind parameter carries: `parameters[n]` describes `$n+1`.
    pub(crate) parameters: Vec<AppendParameter>,
}

/// The columns of one input row that are bind parameters, in the order Go
/// numbers them. `created` is written between `Owner` and `SchemaType` and
/// is the statement's first parameter, shared by every row.
const ROW_COLUMNS: [AppendColumn; 10] = [
    AppendColumn::Id,
    AppendColumn::Owner,
    AppendColumn::SchemaType,
    AppendColumn::AggregateType,
    AppendColumn::AggregateId,
    AppendColumn::Namespace,
    AppendColumn::Data,
    AppendColumn::ErasureExpiresAt,
    AppendColumn::OriginActor,
    AppendColumn::OriginAgent,
];

/// Writes the statement that appends a batch to `table_name`, taking the batch's
/// sequences from the sequence `sequence_name`. Both names are written into
/// the text as given. `sequence_name` is the name of the identity sequence
/// of the table's `seq` column, which Go reads from the database with
/// `pg_get_serial_sequence`; the caller supplies it.
///
/// `references` has one entry for each event of the batch, in batch order:
/// the batch positions that the event's sequence reference markers name, in
/// the order of the markers. An event with no references has an empty
/// entry. The positions are not checked here.
///
/// The text depends on nothing else: not on the values of the events, of
/// the markers or of the creation time, and not on whether an event has an
/// erasure expiry or an origin agent. The statement's common table
/// expressions are described on Go's `buildAppendStatement`.
pub(crate) fn append_statement_text(
    table_name: &TableName,
    sequence_name: &str,
    references: &[Vec<usize>],
) -> AppendStatementText {
    let mut parameters = Parameters(vec![AppendParameter::Created]);
    let mut rows = Vec::with_capacity(references.len());
    let mut patched = Vec::new();
    for (event, positions) in references.iter().enumerate() {
        rows.push(parameters.input_row(event));
        if !positions.is_empty() {
            let patch = parameters.patch_expression(event, positions);
            patched.push(format!("WHEN {event} THEN {patch}"));
        }
    }
    let data = data_expression(&patched);
    AppendStatementText {
        sql: statement_sql(&rows.join(",\n"), table_name, sequence_name, &data),
        parameters: parameters.0,
    }
}

/// The parameters of a statement being written, in order.
struct Parameters(Vec<AppendParameter>);

impl Parameters {
    /// Adds a parameter and returns its placeholder, `$1` for the first.
    fn placeholder(&mut self, parameter: AppendParameter) -> String {
        self.0.push(parameter);
        format!("${}", self.0.len())
    }

    /// The input row of the event at batch position `event`.
    fn input_row(&mut self, event: usize) -> String {
        let [
            id,
            owner,
            schema_type,
            aggregate_type,
            aggregate_id,
            namespace,
            data,
            erasure,
            actor,
            agent,
        ] = ROW_COLUMNS.map(|column| self.placeholder(AppendParameter::Column { column, event }));
        format!(
            "({event}, {id}, {owner}, $1::timestamptz, {schema_type}, {aggregate_type}, {aggregate_id}, \
             {namespace}, {data}::text, {erasure}::timestamptz, {actor}, {agent})"
        )
    }

    /// One `replace()` for each marker of the event, nested around the
    /// row's data text, the result cast to jsonb. Each replaces a marker,
    /// which is a parameter, with the sequence assigned to the batch
    /// position the marker names.
    fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
        let mut expression = "i.data".to_owned();
        for (marker, position) in positions.iter().enumerate() {
            let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
            expression = format!(
                "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"
            );
        }
        expression + "::jsonb"
    }
}

/// The expression for the stored data: each row's text cast to jsonb, or,
/// when some events have markers, a `CASE` over the batch position with one
/// branch for each such event.
fn data_expression(patched: &[String]) -> String {
    if patched.is_empty() {
        return "i.data::jsonb".to_owned();
    }
    format!("CASE i.idx {} ELSE i.data::jsonb END", patched.join(" "))
}

/// The statement's text around the input rows, the two names and the data
/// expression. The white space is Go's, tabs included.
fn statement_sql(values: &str, table_name: &TableName, sequence_name: &str, data: &str) -> String {
    format!(
        "\n\
         \t\tWITH input(idx, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at, origin_actor, origin_agent) AS (\n\
         \t\t\tVALUES {values}\n\
         \t\t),\n\
         \t\texisting AS (\n\
         \t\t\tSELECT i.idx, e.seq, e.schema_type, e.data\n\
         \t\t\tFROM input i JOIN {table_name} e ON e.owner = i.owner AND e.namespace = i.namespace\n\
         \t\t\t\tAND e.aggregate_type = i.aggregate_type AND e.aggregate_id = i.aggregate_id AND e.id = i.id\n\
         \t\t),\n\
         \t\ttaken AS MATERIALIZED (\n\
         \t\t\tSELECT nextval('{sequence_name}') AS seq FROM input WHERE NOT EXISTS (SELECT 1 FROM existing)\n\
         \t\t),\n\
         \t\tassigned AS MATERIALIZED (\n\
         \t\t\tSELECT i.idx, t.seq\n\
         \t\t\tFROM input i JOIN (SELECT seq, row_number() OVER (ORDER BY seq) - 1 AS rank FROM taken) t ON t.rank = i.idx\n\
         \t\t),\n\
         \t\tinserted AS (\n\
         \t\t\tINSERT INTO {table_name} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at, origin_actor, origin_agent)\n\
         \t\t\tOVERRIDING SYSTEM VALUE\n\
         \t\t\tSELECT a.seq, i.id, i.owner, i.created, i.schema_type, i.aggregate_type, i.aggregate_id, i.namespace,\n\
         \t\t\t\t{data},\n\
         \t\t\t\ti.erasure_expires_at, i.origin_actor, i.origin_agent\n\
         \t\t\tFROM input i JOIN assigned a USING (idx)\n\
         \t\t\tRETURNING seq\n\
         \t\t)\n\
         \t\tSELECT 'inserted', a.idx, s.seq, NULL::text, NULL::jsonb FROM inserted s JOIN assigned a USING (seq)\n\
         \t\tUNION ALL\n\
         \t\tSELECT 'existing', idx, seq, schema_type, data FROM existing\n\
         \t\tORDER BY 1, 2"
    )
}
