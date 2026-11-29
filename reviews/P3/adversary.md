Commit: dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4
Verdict: fail

# Test adversary: slice P3

Base 70acd17f9dfe228262cb94f9247f354d32679c90. Code `crates/gotoes-postgres/src/append_statement_sql.rs`, tests `crates/gotoes-postgres/src/append_statement_sql/tests.rs` and `golden/postgres_append.json`. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

25 wrong implementations were tried. Each was run with `cargo nextest run -p gotoes-postgres`. Each one the tests accepted was then formatted with `cargo fmt` and run through `scripts/check full`, which also accepted it. 7 were caught, 12 survived, and 6 more survived with a fault that is only a bound beyond the tested sizes.

No survivor is class (a): 4 are class (c) and 8 are class (b). The verdict is fail because any surviving wrong implementation other than a bound fails the slice. The golden table fixes the text and the parameter order for every shape Go can produce, at the tested sizes. Three things are not tested:

1. The doc comment's statement that positions are not checked. A shape with a self-reference, a forward reference and a position past the batch, for example `[[1, 0, 7], []]`, with the `CASE` text and the marker labels asserted, refuses v05, v06, v07, v18, v22 and v24.
2. That the two names are written as given. A table name and a sequence name that are not plain lower-case identifiers, for example table `Quote_Events` and sequence `"Delivery".quote_events_seq_seq`, with the text compared exactly, refuses v02 and v25; with a `'`, outer white space and `{data}` in a name it also refuses v03, v04 and v19.
3. That the sequence name is used on every call. The same table and shape built twice with two sequence names refuses v15.

Whether the first is wanted is a question for the reviewer: Go's `buildAppendStatement` is never given such positions, so a test of them fixes Rust behaviour that Go's callers cannot reach.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

#### v02_table_lowercased

`table` is lower-cased before it is written.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.to_lowercase(),
    +            sequence_name,
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: Both tested table names are lower-case. Go's `validateTableName` (`postgresstore/table_name.go`) accepts only `[a-z_][a-z0-9_]*`, so no table an application can configure is changed: class (b). The doc comment says the name is written as given, and nothing tests that.

Test needed: A direct test with a table name that is not a plain lower-case identifier, such as `Quote_Events`, asserting it is in the text unchanged in both places.

#### v03_sequence_quote_escaped

A `'` in `sequence_name` is doubled.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            table,
    +            &sequence_name.replace('\'', "''"),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No tested sequence name holds a `'`. Go writes the name as given. Only a schema whose name holds a `'` is affected: class (b).

Test needed: As for v25.

#### v04_names_trimmed

White space is trimmed from both names.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,7 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), table.trim(), sequence_name.trim(), &data),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No tested name starts or ends with white space, and none does in use: class (b).

Test needed: As for v02 and v25.

#### v19_template_filled_by_sequential_replace

The text is built with `{table}`, `{sequence}`, `{data}` and `{values}` as literal tokens, each then replaced in turn, so a table or sequence name that holds a later token is rewritten.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,11 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql("{values}", "{table}", "{sequence}", "{data}")
    +            .replace("{table}", table)
    +            .replace("{sequence}", sequence_name)
    +            .replace("{data}", &data)
    +            .replace("{values}", &rows.join(",\n")),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No tested name holds such a token and no real one does: class (b).

Test needed: The verbatim-name test for v02 and v25, if one of its names holds `{data}`.

#### v05_position_clamped_below_event

A position at or above the event's own is replaced by the position before the event (0 for event 0).

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,7 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let position = (*position).min(event.saturating_sub(1));
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: Every position in the golden table is below its event. The one self-reference in the tests, `(0, &[0, 0])` in `given_references_in_an_earlier_event_...`, has its rows and labels checked, not its `WHEN` branch, and 0 clamps to 0. Go refuses a reference to the event's own position or a later one before the statement is built (`internal/store/prepare_batch_event.go`: `batchIndex < 0 || batchIndex >= position`), so no application input reaches this: class (b). The Rust doc comment says "The positions are not checked here", and that is untested.

Test needed: A direct test of a shape with a self-reference, a forward reference and a position past the batch, for example `[[1, 0, 7], []]`, asserting the whole `CASE` text (`WHEN 0 THEN` three nested `replace()` with `$12`, `$13`, `$14` and `idx = 1`, `idx = 0`, `idx = 7`) and the labels `marker:0:0`, `marker:0:1`, `marker:0:2`. This one test refuses v05, v06, v07, v18, v22 and v24.

#### v07_position_reduced_modulo_batch_length

The position written is `position % references.len()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -105,7 +105,7 @@
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
    -            let patch = parameters.patch_expression(event, positions);
    +            let patch = parameters.patch_expression(event, positions, references.len());
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    @@ -150,9 +150,10 @@
         /// row's data text, the result cast to jsonb. Each replaces a marker,
         /// which is a parameter, with the sequence assigned to the batch
         /// position the marker names.
    -    fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
    +    fn patch_expression(&mut self, event: usize, positions: &[usize], events: usize) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let position = position % events;
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No tested position is at or past the batch length. Class (b), for the reason given for v05.

Test needed: As for v05.

#### v18_position_at_or_past_batch_end_skipped

A marker naming a position at or past the batch length gets no parameter and no `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -105,7 +105,7 @@
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
    -            let patch = parameters.patch_expression(event, positions);
    +            let patch = parameters.patch_expression(event, positions, references.len());
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    @@ -150,9 +150,12 @@
         /// row's data text, the result cast to jsonb. Each replaces a marker,
         /// which is a parameter, with the sequence assigned to the batch
         /// position the marker names.
    -    fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
    +    fn patch_expression(&mut self, event: usize, positions: &[usize], events: usize) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if *position >= events {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: As v07. Of all the survivors this is the edit an author is most likely to make without intending a change, as a guard, against the doc comment; it still changes nothing for input Go lets through: class (b).

Test needed: As for v05.

#### v22_forward_reference_dropped

A marker naming a position after the event's own gets no parameter and no `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,9 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if *position > event {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No tested shape has a forward reference. Class (b).

Test needed: As for v05.

### Class (c): needs a deliberate, contrived edit

#### v15_statement_cached_by_table_and_shape

A cache of built statements keyed on the table and the shape; `sequence_name` is not in the key. The second call for a table and shape returns the first call's text whatever sequence name it is given.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,14 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    type Built = (String, Vec<Vec<usize>>, AppendStatementText);
    +    static CACHE: std::sync::Mutex<Vec<Built>> = std::sync::Mutex::new(Vec::new());
    +    let mut cache = CACHE
    +        .lock()
    +        .unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, found)) = cache.iter().find(|(t, r, _)| t == table && r == references) {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +118,12 @@
             }
         }
         let data = data_expression(&patched);
    -    AppendStatementText {
    +    let built = AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,
    -    }
    +    };
    +    cache.push((table.to_owned(), references.to_vec(), built.clone()));
    +    built
     }
     
     /// The parameters of a statement being written, in order.

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: No test calls the function twice in one process with the same table and shape and different sequence names. In the golden table the sequence name changes only with the table, and nextest runs `given_a_table_and_sequence_name_...` (the one test with another sequence name) in its own process. Two stores on tables of the same name in different schemas would get the wrong `nextval`. Adding the cache is a deliberate edit, so class (c).

Test needed: One test that builds the same table and shape twice with two sequence names and asserts each text holds its own name.

#### v25_sequence_name_lowercased

`sequence_name` is lower-cased before it is written.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            table,
    +            &sequence_name.to_lowercase(),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: Every sequence name in the tests and the golden table is lower-case. `pg_get_serial_sequence` gives a quoted name such as `"Delivery".quote_events_seq_seq` for a schema with upper-case letters, so real input is affected, but `to_lowercase()` is not written by accident: class (c).

Test needed: A case whose sequence name has upper-case letters and double quotes, such as `"Delivery".quote_events_seq_seq`, with the text compared exactly. The same test refuses v03 and v04 if the name also has a `'` and leading or trailing white space.

#### v06_no_when_branch_for_event_0

Event 0's markers become parameters but its `WHEN 0` branch is left out, so the statement has parameters the text never names.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -106,7 +106,9 @@
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);
    -            patched.push(format!("WHEN {event} THEN {patch}"));
    +            if event > 0 {
    +                patched.push(format!("WHEN {event} THEN {patch}"));
    +            }
             }
         }
         let data = data_expression(&patched);

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: The only test with references in event 0 (`given_references_in_an_earlier_event_...`) checks the rows and some labels, not the `CASE`; `given_any_shape_..._every_parameter_number_is_in_the_text_...` has no shape with references in event 0. Event 0 can only reference itself or a later event, which Go refuses before the statement is built, and the edit is contrived: class (c).

Test needed: As for v05.

#### v24_marker_event_is_the_position_named

`Marker::event` holds the position named when that position is not below the event.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,7 +153,10 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    -            let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
    +            let placeholder = self.placeholder(AppendParameter::Marker {
    +                event: if *position < event { event } else { *position },
    +                marker,
    +            });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"
                 );

Caught by: nothing. `cargo nextest run` passed (10 of 10) and `scripts/check full` passed.

Why it passes: As v05; contrived: class (c).

Test needed: As for v05.

## Bounds beyond the tested sizes (do not count)

Each of these passed the tests and `scripts/check full`. Its only fault is a bound above every size the tests use, and a test covers a range of sizes.

### v08_event_number_wraps_at_256

The batch position written in an input row wraps at 256. Range covered: rows are compared for every batch size from 1 to 100 (`given_batches_of_1_to_100_events_...`) and in golden shapes of 0, 1, 2, 3, 10 and 100 events.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -140,6 +140,7 @@
                 actor,
                 agent,
             ] = ROW_COLUMNS.map(|column| self.placeholder(AppendParameter::Column { column, event }));
    +        let event = event % 256;
             format!(
                 "({event}, {id}, {owner}, $1::timestamptz, {schema_type}, {aggregate_type}, {aggregate_id}, \
                  {namespace}, {data}::text, {erasure}::timestamptz, {actor}, {agent})"

### v23_events_beyond_100_dropped

Events after the first 100 are left out. Range covered: as v08.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -102,7 +102,7 @@
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    -    for (event, positions) in references.iter().enumerate() {
    +    for (event, positions) in references.iter().enumerate().take(100) {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);

### v09_only_first_nine_markers_patched

Only the first nine markers of an event are patched. Range covered: golden shapes have events with 1, 2, 3 and 9 markers.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -105,7 +105,7 @@
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
    -            let patch = parameters.patch_expression(event, positions);
    +            let patch = parameters.patch_expression(event, &positions[..positions.len().min(9)]);
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }

### v10_position_wraps_at_256

The position a marker names wraps at 256. Range covered: golden positions run from 0 to 98.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,7 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let position = position % 256;
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

### v16_placeholder_number_wraps_at_65536

The placeholder number wraps at 65536. Range covered: statements of 1 to 1100 parameters are compared; PostgreSQL accepts at most 65535 parameters.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -123,7 +123,7 @@
         /// Adds a parameter and returns its placeholder, `$1` for the first.
         fn placeholder(&mut self, parameter: AppendParameter) -> String {
             self.0.push(parameter);
    -        format!("${}", self.0.len())
    +        format!("${}", self.0.len() % 65536)
         }
     
         /// The input row of the event at batch position `event`.

### v17_parameters_beyond_1100_dropped

Parameters after the first 1100 are dropped from the list. Range covered: parameter lists of 1, 11, 21 and so on to 1001, and up to 1100, are compared in full.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -112,7 +112,7 @@
         let data = data_expression(&patched);
         AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    -        parameters: parameters.0,
    +        parameters: parameters.0.into_iter().take(1100).collect(),
         }
     }
     

## Caught

### v01_sequence_derived_from_table

`sequence_name` ignored; the name is derived from the table as `public.{table}_seq_seq`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,7 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), table, &format!("public.{table}_seq_seq"), &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

### v11_marker_numbered_across_batch

`Marker::marker` counts across the whole batch, not within the event.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -102,10 +102,12 @@
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    +    let mut seen = 0;
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
    -            let patch = parameters.patch_expression(event, positions);
    +            let patch = parameters.patch_expression(event, positions, seen);
    +            seen += positions.len();
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    @@ -150,9 +152,10 @@
         /// row's data text, the result cast to jsonb. Each replaces a marker,
         /// which is a parameter, with the sequence assigned to the batch
         /// position the marker names.
    -    fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
    +    fn patch_expression(&mut self, event: usize, positions: &[usize], seen: usize) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let marker = marker + seen;
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

### v12_markers_after_all_rows

Every row's parameters are numbered first, the markers after all rows.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -104,6 +104,8 @@
         let mut patched = Vec::new();
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
    +    }
    +    for (event, positions) in references.iter().enumerate() {
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);
                 patched.push(format!("WHEN {event} THEN {patch}"));

Caught by: both golden tests, `given_references_in_an_earlier_event_...`, `given_references_in_several_events_...`.

### v13_duplicate_positions_share_a_marker

Two markers of one event that name the same position get one parameter and one `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -152,7 +152,13 @@
         /// position the marker names.
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
    -        for (marker, position) in positions.iter().enumerate() {
    +        let mut distinct: Vec<usize> = Vec::new();
    +        for position in positions {
    +            if !distinct.contains(position) {
    +                distinct.push(*position);
    +            }
    +        }
    +        for (marker, position) in distinct.iter().enumerate() {
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: both golden tests, `given_references_in_an_earlier_event_...`.

### v14_when_numbered_by_patched_count

The `WHEN` number is the count of patched events, not the batch position.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -106,6 +106,7 @@
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);
    +            let event = patched.len() + 1;
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_several_references_in_one_event_...`.

### v20_erasure_and_actor_swapped_in_parameters

`ErasureExpiresAt` and `OriginActor` swapped in `ROW_COLUMNS`; the text is unchanged, the parameter descriptions are wrong.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -74,8 +74,8 @@
         AppendColumn::AggregateId,
         AppendColumn::Namespace,
         AppendColumn::Data,
    -    AppendColumn::ErasureExpiresAt,
         AppendColumn::OriginActor,
    +    AppendColumn::ErasureExpiresAt,
         AppendColumn::OriginAgent,
     ];
     

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_a_golden_shape_without_erasure_expiry_...`, `given_batches_of_1_to_100_events_...`.

### v21_statement_cached_by_marker_counts

A cache keyed on table, sequence name and the number of markers of each event; the positions the markers name are not in the key.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,13 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    static CACHE: std::sync::Mutex<Vec<(String, String, Vec<usize>, AppendStatementText)>> =
    +        std::sync::Mutex::new(Vec::new());
    +    let counts: Vec<usize> = references.iter().map(Vec::len).collect();
    +    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, _, found)) = cache.iter().find(|(t, s, c, _)| t == table && s == sequence_name && *c == counts) {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +117,12 @@
             }
         }
         let data = data_expression(&patched);
    -    AppendStatementText {
    +    let built = AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,
    -    }
    +    };
    +    cache.push((table.to_owned(), sequence_name.to_owned(), counts, built.clone()));
    +    built
     }
     
     /// The parameters of a statement being written, in order.

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte` (two golden shapes with the same counts and different positions are built in one process).

## Notes

- Not written, because the byte-for-byte golden comparison refuses them on inspection: the two names swapped, the table written in one of its two places only, a `created` parameter for each row, markers labelled by the position they name, `WHEN` branches joined with anything but one space.
- v15 as first written was refused by clippy's `type_complexity` lint, which is a matter of how the cache's type was spelt; with a type alias it passed the full gate. The diff above is the one that passed.
- The scratch tree was restored to the commit after each variant.
