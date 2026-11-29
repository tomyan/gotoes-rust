Commit: e1ee89e342cd5f37364247098921372e3cf1f245
Verdict: fail

# Test adversary: slice P3, second round

Base 70acd17f9dfe228262cb94f9247f354d32679c90. Code `crates/gotoes-postgres/src/append_statement_sql.rs`, tests `crates/gotoes-postgres/src/append_statement_sql/tests.rs` and `golden/postgres_append.json`. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The earlier round reviewed dda636c5f0e4d5c3731b27b8bfefb2f3a44e5ed4; the code under test is the same as then, and the tests and the golden table have grown (13 tests, 58 golden cases).

37 wrong implementations were tried: the 25 of the earlier round again, and 12 new ones (v26 to v37). Each was run with `cargo nextest run -p gotoes-postgres`. Each one the tests accepted was then formatted with `cargo fmt` and run through `scripts/check full`, which also accepted it.

- All 12 survivors of the earlier round are now caught (v02, v03, v04, v05, v06, v07, v15, v18, v19, v22, v24, v25).
- 19 are caught in all, 10 survive, and 8 more survive with a fault that is only a bound beyond the tested sizes (the 6 of the earlier round and 2 new).
- No survivor is class (a). 4 are class (b) and 6 are class (c). The verdict is fail because any surviving wrong implementation other than a bound fails the slice.

The 10 survivors are narrower forms of the earlier ones. They fall in five groups, and a test or a change to a test for each group refuses all ten:

1. Characters the tested names do not hold (v27, v28, v37). Add a backslash, a non-ASCII letter, a tab and a newline to both names of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.
2. A template token the tested table name does not hold (v29). Put all four of `{values}`, `{table}`, `{sequence_name}` and `{data}` in both names of the same test.
3. Empty names (v31, v32). One test with both names empty.
4. The table left out of a cache key (v26). The mirror of the two-sequence-names test: one sequence name and shape, two tables.
5. Unchecked positions in an event other than the first, and a position equal to the batch length (v30, v33, v34). One shape such as `[[], [2, 3, 9], []]` with the `CASE` text and the labels asserted.

For the reviewer, on group 1: the group has no end. For any finite set of characters in the tested names there is an edit that changes some other character, and no test of examples refuses all of them. A test over generated names would; the crate has no property-testing dependency. These are not bounds on size, so under the definition file they count. Groups 1, 2, 3 and 5 all concern input Go's callers do not pass to the builder.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

#### v27_backslash_doubled_in_names

A `\` in either name is doubled.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.replace('\\', "\\\\"),
    +            &sequence_name.replace('\\', "\\\\"),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No tested name holds a `\`. The names in `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` and in the golden table hold a `'`, `"`, upper-case letters, outer spaces and `{...}` tokens, and no backslash. Go writes the name as given. Go's `validateTableName` refuses such a table, and only a schema or table whose quoted name holds a backslash gives such a sequence name: class (b). Escaping "for safety" is an edit an author could make without intending a change.

Test needed: A `\` in both names of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` (for example `Quote\s` and `"Deli\very".seq`).

#### v29_template_replace_table_before_sequence

The text is built with `{values}`, `{table}`, `{sequence_name}` and `{data}` as literal tokens, replaced in the order data, values, table, sequence name. A table name that holds `{sequence_name}` is rewritten with the sequence name.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,11 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql("{values}", "{table}", "{sequence_name}", "{data}")
    +            .replace("{data}", &data)
    +            .replace("{values}", &rows.join(",\n"))
    +            .replace("{table}", table)
    +            .replace("{sequence_name}", sequence_name),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier v19 (order table, sequence, data, values) is now caught, because the tested table name holds `{data} {values}` and the sequence name holds `{table} {sequence_name}`. In this order the only name that can be rewritten is a table name holding `{sequence_name}`, and the tested table name does not hold it. No real name does: class (b).

Test needed: Each of the two names in `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` holding all four tokens `{values}`, `{table}`, `{sequence_name}` and `{data}`. With all four in both names, every order of sequential replacement rewrites a name (the name inserted first holds the token replaced last).

#### v31_empty_sequence_name_derived_from_table

An empty `sequence_name` is replaced by `public.{table}_seq_seq`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,16 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            table,
    +            &if sequence_name.is_empty() {
    +                format!("public.{table}_seq_seq")
    +            } else {
    +                sequence_name.to_owned()
    +            },
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No test passes an empty sequence name. Go's callers return an error before the builder when the table has no sequence (`postgresstore/sequence_name.go`, `sequence_taken.go`), so the builder is not given an empty name: class (b). A default of this kind is something a careless author could add.

Test needed: A direct test with both names empty, asserting `nextval('')`, `JOIN  e ON` and `INSERT INTO  (seq,`. It also refuses v32.

#### v32_empty_table_defaults_to_events

An empty `table` is replaced by `events`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            if table.is_empty() { "events" } else { table },
    +            sequence_name,
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No test passes an empty table name. Go's `validateTableName` refuses it when the store is built: class (b).

Test needed: As for v31.

### Class (c): needs a deliberate, contrived edit

#### v26_statement_cached_by_sequence_and_shape

A cache of built statements keyed on the sequence name and the shape; `table` is not in the key. The second call for a sequence name and shape returns the first call's text whatever table it is given.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,17 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    type Built = (String, Vec<Vec<usize>>, AppendStatementText);
    +    static CACHE: std::sync::Mutex<Vec<Built>> = std::sync::Mutex::new(Vec::new());
    +    let mut cache = CACHE
    +        .lock()
    +        .unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, found)) = cache
    +        .iter()
    +        .find(|(s, r, _)| s == sequence_name && r == references)
    +    {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +121,12 @@
             }
         }
         let data = data_expression(&patched);
    -    AppendStatementText {
    +    let built = AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,
    -    }
    +    };
    +    cache.push((sequence_name.to_owned(), references.to_vec(), built.clone()));
    +    built
     }

     /// The parameters of a statement being written, in order.

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier v15 (cache keyed on table and shape) is now caught by `given_one_table_and_shape_with_two_sequence_names_...`. The mirror of it is not: no test builds one sequence name and shape with two tables in one process. In the golden table each sequence name goes with one table, and nextest runs each test in its own process. Adding the cache is a deliberate edit: class (c).

Test needed: The mirror of `given_one_table_and_shape_with_two_sequence_names_...`: the same sequence name and shape built with two table names in one test, each text holding its own table twice and not the other.

#### v28_non_ascii_dropped_from_names

Characters outside ASCII are removed from both names.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.replace(|c: char| !c.is_ascii(), ""),
    +            &sequence_name.replace(|c: char| !c.is_ascii(), ""),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: Every tested name is ASCII. PostgreSQL accepts non-ASCII identifiers, so a sequence in a schema named with such letters is changed, but the edit is deliberate: class (c).

Test needed: A non-ASCII letter in both names of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` (for example `Übersicht`).

#### v37_names_control_characters_to_spaces

Each control character (tab, newline and so on) in a name is replaced by a space.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.replace(char::is_control, " "),
    +            &sequence_name.replace(char::is_control, " "),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No tested name holds a control character. Deliberate and outside real use: class (c).

Test needed: A tab and a newline in both names of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

#### v30_forward_reference_dropped_after_event_0

For an event other than the first, a marker naming a later position gets no parameter and no `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,9 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if event > 0 && *position > event {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier v22 (the same for every event) is now caught. The new test and the new golden shapes have a forward reference and a position past the batch only in event 0 (`[[1, 0, 7], []]`); the other new shape, `[[], [1], []]`, is a self-reference. Go refuses these positions before the statement is built, and exempting event 0 is contrived: class (c).

Test needed: A forward reference and a position past the batch from an event other than the first, for example the shape `[[], [2, 3, 9], []]` with the whole `CASE` text and the labels asserted. It also refuses v33 (position 3 is the batch length) and v34.

#### v33_position_equal_to_batch_length_skipped

A marker naming exactly the batch length (one past the last event) gets no parameter and no `replace()`.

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
    +            if *position == events {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier v18 (`>=`) is now caught by position 7 in a batch of 2. No tested position equals the batch length. Contrived: class (c).

Test needed: As for v30.

#### v34_position_clamped_to_last_event_after_event_0

For an event other than the first, a position past the batch is replaced by the last batch position.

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
    @@ -150,9 +150,14 @@
         /// row's data text, the result cast to jsonb. Each replaces a marker,
         /// which is a parameter, with the sequence assigned to the batch
         /// position the marker names.
    -    fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
    +    fn patch_expression(&mut self, event: usize, positions: &[usize], events: usize) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let position = if event > 0 {
    +                (*position).min(events - 1)
    +            } else {
    +                *position
    +            };
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: As v30: the one tested position past the batch is in event 0. Contrived: class (c).

Test needed: As for v30.

## Bounds beyond the tested sizes (do not count)

Each of these passed the tests and `scripts/check full`. Its only fault is a bound above every size the tests use, and a test covers a range of sizes.

### v08_event_number_wraps_at_256

The batch position written in an input row wraps at 256. Range covered: rows are compared for every batch size from 1 to 100 and in golden shapes of 0, 1, 2, 3, 10 and 100 events.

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

### v36_marker_number_wraps_at_16

New in this round. `Marker::marker` wraps at 16. Range covered: as v09.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,7 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            let marker = marker % 16;
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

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

### v35_when_branches_beyond_99_dropped

New in this round. `WHEN` branches after the first 99 are left out. Range covered: golden shapes have 1, 2, 3, 9 and 99 events with references.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -106,7 +106,9 @@
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);
    -            patched.push(format!("WHEN {event} THEN {patch}"));
    +            if patched.len() < 99 {
    +                patched.push(format!("WHEN {event} THEN {patch}"));
    +            }
             }
         }
         let data = data_expression(&patched);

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

Parameters after the first 1100 are dropped from the list. Range covered: parameter lists of 11, 21 and so on to 1001, and up to 1100, are compared in full.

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

`sequence_name` ignored; the name is derived from the table.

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
    +            &format!("public.{table}_seq_seq"),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v02_table_lowercased

`table` lower-cased. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v03_sequence_quote_escaped

A `'` in `sequence_name` doubled. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v04_names_trimmed

White space trimmed from both names. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v05_position_clamped_below_event

A position at or above the event's own replaced by the one before the event. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v06_no_when_branch_for_event_0

No `WHEN 0` branch. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v07_position_reduced_modulo_batch_length

Position written modulo the batch length. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v11_marker_numbered_across_batch

`Marker::marker` counts across the batch.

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

Markers numbered after all rows.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`.

### v13_duplicate_positions_share_a_marker

Duplicate positions of one event share a parameter.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

### v14_when_numbered_by_patched_count

`WHEN` numbered by the count of patched events.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence`.

### v15_statement_cached_by_table_and_shape

Cache keyed on table and shape, not the sequence name. Survivor of the earlier round.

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

Caught by: `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v18_position_at_or_past_batch_end_skipped

A marker naming a position at or past the batch length skipped. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v19_template_filled_by_sequential_replace

Template tokens replaced in the order table, sequence, data, values. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v20_erasure_and_actor_swapped_in_parameters

`ErasureExpiresAt` and `OriginActor` swapped in `ROW_COLUMNS`.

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

Caught by: `given_a_golden_shape_without_erasure_expiry_when_built_then_gos_null_arguments_are_the_erasure_parameters`, `given_batches_of_1_to_100_events_when_built_then_each_row_takes_the_next_ten_parameters`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`.

### v21_statement_cached_by_marker_counts

Cache keyed on the marker counts, not the positions.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,18 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    static CACHE: std::sync::Mutex<Vec<(String, String, Vec<usize>, AppendStatementText)>> =
    +        std::sync::Mutex::new(Vec::new());
    +    let counts: Vec<usize> = references.iter().map(Vec::len).collect();
    +    let mut cache = CACHE
    +        .lock()
    +        .unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, _, found)) = cache
    +        .iter()
    +        .find(|(t, s, c, _)| t == table && s == sequence_name && *c == counts)
    +    {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +122,17 @@
             }
         }
         let data = data_expression(&patched);
    -    AppendStatementText {
    +    let built = AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,
    -    }
    +    };
    +    cache.push((
    +        table.to_owned(),
    +        sequence_name.to_owned(),
    +        counts,
    +        built.clone(),
    +    ));
    +    built
     }

     /// The parameters of a statement being written, in order.

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

### v22_forward_reference_dropped

A marker naming a later position skipped. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v24_marker_event_is_the_position_named

`Marker::event` holds the position named when it is not below the event. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

### v25_sequence_name_lowercased

`sequence_name` lower-cased. Survivor of the earlier round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

## Notes

- Not written, because the byte-for-byte golden comparison refuses them on inspection: the two names swapped, the table written in one of its two places only, a `created` parameter for each row, markers labelled by the position they name, `WHEN` branches joined with anything but one space, positions sorted or de-duplicated (golden shapes `[1, 0]`, `[0, 0]`, `[0, 1, 0]`).
- The scratch tree was restored to the commit after each variant.
