Commit: e96afa7e37d114544b00186e2a001fa040526e94
Verdict: fail

# Test adversary: slice P3, third round

Base 70acd17f9dfe228262cb94f9247f354d32679c90. Code `crates/gotoes-postgres/src/append_statement_sql.rs`, tests `crates/gotoes-postgres/src/append_statement_sql/tests.rs` and `golden/postgres_append.json`. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The second round reviewed e1ee89e342cd5f37364247098921372e3cf1f245; the code under test is the same as then, and the tests have grown (16 tests, 58 golden cases).

55 wrong implementations were tried: the 37 of the first two rounds again, and 18 new ones (v38 to v55). Each was run with `cargo nextest run -p gotoes-postgres`. Each one the tests accepted was then formatted with `cargo fmt` and run through `scripts/check full`, which also accepted it.

- All 10 survivors of the second round are now caught (v26, v27, v28, v29, v30, v31, v32, v33, v34, v37).
- 34 are caught in all, 11 survive, and 10 more survive with a fault that is only a bound beyond the tested sizes (the 8 of the second round and 2 new).
- No survivor is class (a). 1 is class (b) and 10 are class (c). The verdict is fail because the definition file fails the slice on any surviving wrong implementation other than a bound.

No survivor changes the text or the parameters for input an application can send through Go's callers: a table name of `[a-z_][a-z0-9_]*` that PostgreSQL accepts unquoted, a sequence name from `pg_get_serial_sequence`, any batch size, and references to earlier positions only. For that input I found no wrong implementation that passes, other than the bounds; the golden table and the 1-to-100 test refused each one tried.

The 11 survivors fall in five groups:

1. Positions Go refuses, in places the tests do not put them (v38, v39, v55): past the event's own position in an event at position 2 or later, and a first event with one reference to itself. One test over a range of batch sizes, events and positions refuses all three and leaves only bounds.
2. Names that are not plain, with shapes other than the two they are tested with (v46, v50). Running the names tests over several shapes refuses both.
3. A cache key in which two pairs of names collide (v40). One test with two such pairs.
4. Equal non-empty names (v52). One case.
5. Whole names and characters the tests do not hold (v47, v54, v42, v43). One more example refuses each, and no number of examples ends the group.

For the reviewer, on group 5 and on the rounds so far. Group 5 has no end, and it is not a bound on size. The tested names now hold every ASCII character and eight others, so an edit to a single ASCII character is refused. What is left is an edit conditioned on a character outside that set (v43), on where a character stands (v42) or on the whole name (v47, v54). For any finite list of names there is such an edit that the list does not reach. The same holds, less sharply, for groups 1 and 2: each round's tests refused the earlier round's variants, and a narrower form of each then passed (v22, then v30, then v38). Under the definition file these count and the verdict is fail; a fourth round of examples will leave a fifth set of the same kind. Two things would end it: tests over generated names and shapes (the loop asked for under group 1 needs no new dependency; generated names would need one, or a hand-written generator), or a ruling that class (c) survivors on input Go's callers do not pass are accepted for this slice. That ruling is not mine to make.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

#### v47_reserved_word_table_quoted

A table named `user`, `order`, `group` or `table` is written in double quotes.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,17 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            if matches!(table, "user" | "order" | "group" | "table") {
    +                format!("\"{table}\"")
    +            } else {
    +                table.to_owned()
    +            }
    +            .as_str(),
    +            sequence_name,
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No test passes a table with one of these names. Each passes Go's `validateTableName`, and Go writes it without quotes; PostgreSQL then refuses the statement, because each is a reserved word, so no working application has such a table: class (b). Quoting reserved words is an edit an author could make to be helpful. The condition is on the whole name, so the test of every ASCII character does not reach it.

Test needed: The four names as tables in `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`. This refuses this variant only: for any list of tested names there is an edit that treats one other name specially (see the paragraph for the reviewer above).

### Class (c): needs a deliberate, contrived edit

#### v38_forward_reference_dropped_after_event_1

For an event at batch position 2 or later, a marker naming a later position gets no parameter and no `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,9 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if event > 1 && *position > event {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier v30 (the same from event 1 on) is now caught by `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`. Positions past the event's own are tested in events 0 and 1 only; in every golden shape an event at position 2 or later names earlier positions. Go refuses these positions before the statement is built: class (c).

Test needed: One test over a range in place of one more example: for each batch of 1 to 10 events and each event of it, the positions 0 to 11 in order as that event's references, with the `CASE` text and the labels worked out by a helper and compared in full. A threshold above 10 events is then a bound beyond the tested sizes. It also refuses v39.

#### v39_self_reference_skipped_after_event_1

For an event at batch position 2 or later, a marker naming the event's own position gets no parameter and no `replace()`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,9 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if event > 1 && *position == event {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: A reference to the event's own position is tested in events 0 and 1 (`[[1, 0, 7], []]`, `[[], [1], []]`, `[[], [2, 3, 9, 1], []]`) and not in a later one. Class (c).

Test needed: As for v38.

#### v55_self_reference_in_event_0_only_when_alone

When the first event has one reference and it names position 0, the marker gets no parameter and no `replace()`; the branch written is `WHEN 0 THEN i.data::jsonb`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -153,6 +153,9 @@
         fn patch_expression(&mut self, event: usize, positions: &[usize]) -> String {
             let mut expression = "i.data".to_owned();
             for (marker, position) in positions.iter().enumerate() {
    +            if event == 0 && *position == 0 && positions.len() == 1 {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The first event has references in one tested shape, `[[1, 0, 7], []]`, where it has three. No tested shape has a first event with one reference. Class (c).

Test needed: The shape `[[0]]` with the text and the labels asserted; or, in the test asked for under v38, each position alone as well as all in order.

#### v40_cache_key_is_the_two_names_joined

A cache of built statements keyed on the two names joined with nothing between them, and the shape. `("ab", "c")` and `("a", "bc")` share a key, so the second call returns the first call's text.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,18 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    type Built = (String, Vec<Vec<usize>>, AppendStatementText);
    +    static CACHE: std::sync::Mutex<Vec<Built>> = std::sync::Mutex::new(Vec::new());
    +    let names = format!("{table}{sequence_name}");
    +    let mut cache = CACHE
    +        .lock()
    +        .unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, found)) = cache
    +        .iter()
    +        .find(|(n, r, _)| *n == names && r == references)
    +    {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +122,12 @@
             }
         }
         let data = data_expression(&patched);
    -    AppendStatementText {
    +    let built = AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,
    -    }
    +    };
    +    cache.push((names, references.to_vec(), built.clone()));
    +    built
     }

     /// The parameters of a statement being written, in order.

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The earlier caches keyed on one name (v15, v26) are caught by the two tests that build one shape with two tables and with two sequence names. No test builds, in one process, two pairs of names whose joined text is the same: the pairs in `given_an_empty_table_or_sequence_name_...` join to the empty text, `public.events_seq_seq` and `events`. Adding a cache is a deliberate edit: class (c).

Test needed: In one test, one shape built for `("events", "_seq")` and then for `("events_", "seq")`, the second text holding `JOIN events_ e` and `nextval('seq')`.

#### v42_leading_byte_order_mark_stripped

A U+FEFF at the start of either name is removed.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            table.trim_start_matches('\u{feff}'),
    +            sequence_name.trim_start_matches('\u{feff}'),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The names in `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` hold U+FEFF, but not first. Class (c).

Test needed: A name that starts with U+FEFF in that test. See the paragraph for the reviewer above.

#### v43_no_break_space_to_space

A U+00A0 in either name is replaced by a space.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.replace('\u{a0}', " "),
    +            &sequence_name.replace('\u{a0}', " "),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The tested names hold every character from U+0000 to U+007F and eight others; U+00A0 is not one of them. Class (c).

Test needed: U+00A0 in `every_ascii_character_and_more`. See the paragraph for the reviewer above.

#### v46_names_trimmed_when_no_event_has_references

White space is trimmed from both names when no event of the batch has a reference.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,20 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            if patched.is_empty() {
    +                table.trim()
    +            } else {
    +                table
    +            },
    +            if patched.is_empty() {
    +                sequence_name.trim()
    +            } else {
    +                sequence_name
    +            },
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: Every test that passes a name with outer white space, and both golden cases with such names, use a shape with a reference (`[[], [0]]` or `[[], [], [0, 1]]`). The shapes without references are built with plain names only. Class (c).

Test needed: The loop of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given` and of the empty-names test run over several shapes and not one: no events, one event, events without references, and a batch of 10 with references. It also refuses v50.

#### v50_names_lowercased_in_batches_of_more_than_3

Both names are lower-cased when the batch has more than three events.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,22 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            if references.len() > 3 {
    +                table.to_lowercase()
    +            } else {
    +                table.to_owned()
    +            }
    +            .as_str(),
    +            if references.len() > 3 {
    +                sequence_name.to_lowercase()
    +            } else {
    +                sequence_name.to_owned()
    +            }
    +            .as_str(),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: As v46: names that are not lower-case are built with batches of 2 and 3 events only. Class (c).

Test needed: As for v46.

#### v52_equal_names_sequence_gets_seq_suffix

When the two names are equal and not empty, `_seq` is added to the sequence name.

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
    +            &if table == sequence_name && !table.is_empty() {
    +                format!("{sequence_name}_seq")
    +            } else {
    +                sequence_name.to_owned()
    +            },
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: The only test that passes equal names passes two empty names. Class (c).

Test needed: One case with the same non-empty text for both names, for example in the list of `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

#### v54_sequence_name_pg_temp_schema_stripped

A sequence name that starts with `pg_temp.` loses that prefix.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,14 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            table,
    +            sequence_name
    +                .strip_prefix("pg_temp.")
    +                .unwrap_or(sequence_name),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: nothing. `cargo nextest run` passed and `scripts/check full` passed.

Why it passes: No tested sequence name starts with `pg_temp.`. `pg_get_serial_sequence` gives `pg_temp_N.name` for a temporary table, not `pg_temp.name`, so no real input is changed. Class (c). Like v47 the condition is on the whole name.

Test needed: A sequence name `pg_temp.events_seq_seq` in the names test. See the paragraph for the reviewer above.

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

`Marker::marker` wraps at 16. Range covered: as v09.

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

`WHEN` branches after the first 99 are left out. Range covered: golden shapes have 1, 2, 3, 9 and 99 events with references.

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

### v44_names_truncated_at_1024_characters

New in this round. Each name is cut to its first 1024 characters. Range covered: names of several lengths from 0 to 137 characters are compared in full, and the same cut at 63 characters is caught (v45).

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.chars().take(1024).collect::<String>(),
    +            &sequence_name.chars().take(1024).collect::<String>(),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

### v49_position_past_batch_end_and_above_9_skipped

New in this round. A marker naming a position that is at or past the batch length and above 9 gets no parameter and no `replace()`. Range covered: the tested positions at or past the batch length are 7 (batch of 2) and 3 and 9 (batch of 3); positions inside the batch run from 0 to 98. Listed here because the fault is a bound on the size of a position past the batch, and three sizes of it are tested. If the reviewer does not take three sizes as a range, it counts as a class (c) survivor with v38, and the test asked for under v38 covers 12 sizes.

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
    +            if *position >= events && *position > 9 {
    +                continue;
    +            }
                 let placeholder = self.placeholder(AppendParameter::Marker { event, marker });
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"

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

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`, `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v02_table_lowercased

`table` lower-cased. Survivor of the first round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v03_sequence_quote_escaped

A `'` in `sequence_name` doubled. Survivor of the first round.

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

White space trimmed from both names. Survivor of the first round.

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

A position at or above the event's own replaced by the one before the event. Survivor of the first round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v06_no_when_branch_for_event_0

No `WHEN 0` branch. Survivor of the first round.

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

Position written modulo the batch length. Survivor of the first round.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`.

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

Cache keyed on table and shape, not the sequence name. Survivor of the first round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v18_position_at_or_past_batch_end_skipped

A marker naming a position at or past the batch length skipped. Survivor of the first round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v19_template_filled_by_sequential_replace

Template tokens replaced in the order table, sequence, data, values. Survivor of the first round.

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

A marker naming a later position skipped. Survivor of the first round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v24_marker_event_is_the_position_named

`Marker::event` holds the position named when it is not below the event. Survivor of the first round.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v25_sequence_name_lowercased

`sequence_name` lower-cased. Survivor of the first round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v26_statement_cached_by_sequence_and_shape

A cache of built statements keyed on the sequence name and the shape; `table` is not in the key. The second call for a sequence name and shape returns the first call's text whatever table it is given. Survivor of the second round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own`.

### v27_backslash_doubled_in_names

A `\` in either name is doubled. Survivor of the second round.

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

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v28_non_ascii_dropped_from_names

Characters outside ASCII are removed from both names. Survivor of the second round.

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

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v29_template_replace_table_before_sequence

The text is built with `{values}`, `{table}`, `{sequence_name}` and `{data}` as literal tokens, replaced in the order data, values, table, sequence name. A table name that holds `{sequence_name}` is rewritten with the sequence name. Survivor of the second round.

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

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v30_forward_reference_dropped_after_event_0

For an event other than the first, a marker naming a later position gets no parameter and no `replace()`. Survivor of the second round.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v31_empty_sequence_name_derived_from_table

An empty `sequence_name` is replaced by `public.{table}_seq_seq`. Survivor of the second round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`.

### v32_empty_table_defaults_to_events

An empty `table` is replaced by `events`. Survivor of the second round.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`.

### v33_position_equal_to_batch_length_skipped

A marker naming exactly the batch length (one past the last event) gets no parameter and no `replace()`. Survivor of the second round.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v34_position_clamped_to_last_event_after_event_0

For an event other than the first, a position past the batch is replaced by the last batch position. Survivor of the second round.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

### v37_names_control_characters_to_spaces

Each control character (tab, newline and so on) in a name is replaced by a space. Survivor of the second round.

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

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v41_cache_key_is_the_positions_flattened

New in this round. Cache keyed on both names, the number of events and the positions of all events in one list, so that `[[], [0], []]` and `[[], [], [0]]` share a key.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -99,6 +99,17 @@
         sequence_name: &str,
         references: &[Vec<usize>],
     ) -> AppendStatementText {
    +    type Built = (String, String, usize, Vec<usize>, AppendStatementText);
    +    static CACHE: std::sync::Mutex<Vec<Built>> = std::sync::Mutex::new(Vec::new());
    +    let flat: Vec<usize> = references.iter().flatten().copied().collect();
    +    let mut cache = CACHE
    +        .lock()
    +        .unwrap_or_else(std::sync::PoisonError::into_inner);
    +    if let Some((_, _, _, _, found)) = cache.iter().find(|(t, s, n, f, _)| {
    +        t == table && s == sequence_name && *n == references.len() && *f == flat
    +    }) {
    +        return found.clone();
    +    }
         let mut parameters = Parameters(vec![AppendParameter::Created]);
         let mut rows = Vec::with_capacity(references.len());
         let mut patched = Vec::new();
    @@ -110,10 +121,18 @@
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
    +        references.len(),
    +        flat,
    +        built.clone(),
    +    ));
    +    built
     }

     /// The parameters of a statement being written, in order.

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

### v45_names_truncated_at_63_characters

New in this round. Each name cut to its first 63 characters (the length of a PostgreSQL identifier).

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,12 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &table.chars().take(63).collect::<String>(),
    +            &sequence_name.chars().take(63).collect::<String>(),
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v48_unqualified_table_given_public_schema

New in this round. A table name without a `.` is written as `public.{table}`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,16 @@
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(
    +            &rows.join(",\n"),
    +            &if table.contains('.') {
    +                table.to_owned()
    +            } else {
    +                format!("public.{table}")
    +            },
    +            sequence_name,
    +            &data,
    +        ),
             parameters: parameters.0,
         }
     }

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v51_no_parameters_when_table_is_not_lower_case_ascii

New in this round. The parameter list is empty when the table name has a character other than a lower-case ASCII letter or `_`. The tests of awkward names do not compare parameters; the two golden cases with such names do.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -112,7 +112,11 @@
         let data = data_expression(&patched);
         AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    -        parameters: parameters.0,
    +        parameters: if table.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
    +            parameters.0
    +        } else {
    +            Vec::new()
    +        },
         }
     }

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`.

### v53_when_branches_sorted_as_text

New in this round. The `WHEN` branches sorted as text, so that `WHEN 10` comes before `WHEN 2`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -109,6 +109,7 @@
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    +    patched.sort();
         let data = data_expression(&patched);
         AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

## Notes

- Not written, because the byte-for-byte golden comparison refuses them on inspection: the two names swapped, the table written in one of its two places only, a `created` parameter for each row, markers labelled by the position they name, `WHEN` branches joined with anything but one space, positions sorted or de-duplicated (golden shapes `[1, 0]`, `[0, 0]`, `[0, 1, 0]`), any change to the fixed text of the statement.
- `text_with_names_substituted` works the expected text out from the function under test, built with the names `TABLE` and `SEQUENCE`. A fault that is the same for those two names and for the tested names passes that comparison. The fixed text and the places of the names are held by the golden table and by `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, and I found no variant that passes on this account alone (v48 is an attempt, and is caught).
- The names tests compare the text and not the parameters. A variant whose parameters depend on a name (v51) is caught only by the two golden cases with names that are not plain.
- The worktree was restored to the commit after each variant.
