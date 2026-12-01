Commit: a544b75e8b71e1ac5f1a1a0800f856a6198ddd5c
Verdict: pass

# Test adversary: slice P3, sixth round

The tests at a544b75 refuse every class (a) and class (b) wrong implementation I tried. The variants that still pass are class (c) or differ only beyond a tested size bound, so the verdict is pass.

## Scope

Base: f486e882afa6af859f9d3f24ff7f55457f18e5f5.

Files under review:
- Code: `crates/gotoes-postgres/src/append_statement_sql.rs`.
- Tests: `crates/gotoes-postgres/src/append_statement_sql/tests.rs` and `crates/gotoes-postgres/src/append_statement_sql/keyword_and_shape_tests.rs`.
- Golden table: `golden/postgres_append.json`.

Go reference: `/home/user/gotoes` at 9bdd029, `postgresstore/append_statement_sql.go`.

Change since 0453541: a544b75 changes only `keyword_and_shape_tests.rs`. The key-word list is now all 471 key words of PostgreSQL 16. Each word is tried in lower, upper and title case, alone and as each part of `w.events_seq_id_seq`, `public.w`, `w.w` and `w.w.w`. Each name is tried as the table, as the sequence and as both. The builder's code has not changed since the first round.

Rule: `.claude/agents/test-adversary.md` at this commit. Class (c) survivors, and survivors whose only fault is a bound, are listed and do not fail the slice.

## Method

I tried 72 wrong implementations:
- the 55 of the first three rounds (v01 to v55);
- the 11 of the fourth round (f56 to f66);
- the 4 of the fifth round (g67 to g70);
- 2 new ones (h71, h72), aimed at what a complete PostgreSQL 16 list still leaves out.

Each was applied to a fresh worktree at a544b75 and run with `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast`, with CARGO_TARGET_DIR unset. `scripts/check full` was not run on the survivors.

## Results

- 54 of the 72 are caught.
- All four survivors of the fifth round are now caught by `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`:
  - g67: unreserved key words left out of the earlier list;
  - g68: reserved parts of qualified names;
  - g69: the same for the sequence name only;
  - g70: title case.
- Survivors that count: none of class (a), none of class (b), and 8 of class (c): v40, v42, v43, v46, v50, v54, h71 and h72.
- 9 survive only on a bound: v08, v10, v16, v17, v23, v35, v36, v44 and f66.
- 1 is not a wrong implementation: f64.

### Each family now

- **Key words.** A variant that quotes a name on a key-word test now gets through only with a word list that leaves out every PostgreSQL 16 key word. Any list an author would take (PostgreSQL's reserved words, all of its key words, the SQL standard's reserved words, PostgreSQL 17's key words) holds some PostgreSQL 16 key word, and the test refuses it. h71 and h72 pass only because their lists were filtered against the tested words.
- **Reference shapes.** These are refused in full up to 10 events and position 11. Every shape variant that survives differs only above those sizes.
- **Realistic input.** No variant survives except the bounds. Realistic input means:
  - a table name of `[a-z_][a-z0-9_]*`;
  - a sequence name from `pg_get_serial_sequence`;
  - any batch size;
  - references to earlier positions only.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

None.

### Class (c): needs a deliberate, contrived edit

These do not fail the slice. They are listed so that the founder can read what the rule lets through.

#### h71_sql_standard_only_word_table_quoted

New. The table name is quoted when it is one of a list of SQL-standard reserved words that PostgreSQL 16 does not treat as key words, such as `count`, `date`, `max`, `sum` and `result`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,7 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const SW: &[&str] = &["abs","avg","count","date","max","min","sum","upper","lower","result","element","signal","cardinality","ceiling","floor","power","sqrt","stddev_pop"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +114,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if SW.contains(&table) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: nothing.

Why (c): the SQL standard's reserved-word list holds `select`, `user`, `all` and many other PostgreSQL key words, and the key-word test refuses it. Only a list stripped of every PostgreSQL 16 key word gets through, and writing one takes knowing the test's values.

Effect: the text changes for a table named, for example, `count`. PostgreSQL resolves `"count"` and `count` to the same table, so the statement does the same thing.

Test needed: none that ends the family. For any finite list of tested names there is another word an edit can single out. Without key words, PostgreSQL's own quoting rule gives no reason to quote these names.

#### h72_postgresql_17_key_word_table_quoted

New. The table name is quoted when it is one of the key words PostgreSQL 17 added: `quotes`, `keep`, `omit`, `empty`, `error`, the `json_*` functions, `nested`, `path`, `string`, `source`, `target` and `merge_action`.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,7 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const SW: &[&str] = &["quotes","keep","omit","empty","error","conditional","unconditional","json_exists","json_query","json_value","json_table","json_scalar","json_serialize","nested","path","string","source","target","merge_action"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +114,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if SW.contains(&table) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: nothing.

- `given_one_sequence_name_and_shape_with_two_tables_...` uses the table `quotes`, but only counts how often `quotes` appears, and a quoted `"quotes"` still counts two.
- The key-word test reads PostgreSQL 16, which has none of these words.

Why (c): PostgreSQL 17's full key-word list holds the 471 tested words and is refused. Only the words added in 17 get through, and a list of just those takes knowing the test's values. Every word in the list is unreserved, so quoting changes the text and not the table it names.

Test needed: PostgreSQL 17's key words in `KEY_WORDS`, if the store is to support PostgreSQL 17. The test's own comment ties the list to version 16.

#### v40_cache_key_is_the_two_names_joined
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

Caught by: nothing.

What it does: it adds a cache whose key is the two names joined together. The key-word test's pairs never join to the same text with a different split.

Test needed: in one test, build one shape for `("events", "_seq")` and then for `("events_", "seq")`. Check that the second text holds `JOIN events_ e` and `nextval('seq')`.

#### v42_leading_byte_order_mark_stripped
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

Caught by: nothing.

Test needed: a name that starts with U+FEFF.

#### v43_no_break_space_to_space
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

Caught by: nothing.

Test needed: U+00A0 in `every_ascii_character_and_more`. No finite list of example names refuses every edit conditioned on one character outside the tested set.

#### v46_names_trimmed_when_no_event_has_references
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

Caught by: nothing.

Why it gets through: the names that have outer white space are built only with shapes that have references.

Test needed: run the names tests over several shapes: no events, events without references, and 10 events. This also refuses v50.

#### v50_names_lowercased_in_batches_of_more_than_3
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

Caught by: nothing.

Why it gets through: the names tests and the key-word test build batches of 2 or 3 events.

Test needed: as for v46.

#### v54_sequence_name_pg_temp_schema_stripped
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

Caught by: nothing.

Why it changes no real input: `pg_get_serial_sequence` returns `pg_temp_N.name`, never `pg_temp.name`.

Test needed: the sequence name `pg_temp.events_seq_seq` in the names test.

## Bounds beyond the tested sizes (do not count)

Each of these passed `cargo nextest run`. Its only fault is a bound above every size the tests use, and a test covers a range of sizes.

| Variant | Range the tests cover |
| --- | --- |
| v08_event_number_wraps_at_256 | Batch sizes 1 to 100 are compared. |
| v23_events_beyond_100_dropped | As v08. |
| v36_marker_number_wraps_at_16 | Events with 1 to 12 markers. |
| v10_position_wraps_at_256 | Positions 0 to 98. |
| v35_when_branches_beyond_99_dropped | 1 to 10 events with references in the shape test, and 99 in the golden table. |
| v16_placeholder_number_wraps_at_65536 | Up to 1100 parameters. |
| v17_parameters_beyond_1100_dropped | As v16. |
| v44_names_truncated_at_1024_characters | Names of 0 to 137 characters. The same cut at 63 characters (v45) is caught. |
| f66_references_sorted_before_patching | Unsorted lists of 1 to 4 markers. |

f66 sorts an event's positions when it has more than 9 markers. The shape test's lists of 12 positions are already in order, so a list of 12 positions in reverse order would refuse f66.

The diffs of these variants:

### v08_event_number_wraps_at_256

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

Caught by: nothing (bound).

### v23_events_beyond_100_dropped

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

Caught by: nothing (bound).

### v36_marker_number_wraps_at_16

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

Caught by: nothing (bound).

### v10_position_wraps_at_256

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

Caught by: nothing (bound).

### v35_when_branches_beyond_99_dropped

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

Caught by: nothing (bound).

### v16_placeholder_number_wraps_at_65536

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

Caught by: nothing (bound).

### v17_parameters_beyond_1100_dropped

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

Caught by: nothing (bound).

### v44_names_truncated_at_1024_characters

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

Caught by: nothing (bound).

### f66_references_sorted_before_patching

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -105,7 +105,9 @@ pub(crate) fn append_statement_text(
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
    -            let patch = parameters.patch_expression(event, positions);
    +            let mut sorted = positions.clone();
    +            if sorted.len() > 9 { sorted.sort_unstable(); }
    +            let patch = parameters.patch_expression(event, &sorted);
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }

Caught by: nothing (bound).

## Caught

### v01_sequence_derived_from_table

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v03_sequence_quote_escaped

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v06_no_when_branch_for_event_0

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v07_position_reduced_modulo_batch_length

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v09_only_first_nine_markers_patched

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

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v11_marker_numbered_across_batch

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v12_markers_after_all_rows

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`.

### v13_duplicate_positions_share_a_marker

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence`.

### v15_statement_cached_by_table_and_shape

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v18_position_at_or_past_batch_end_skipped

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v19_template_filled_by_sequential_replace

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v22_forward_reference_dropped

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v24_marker_event_is_the_position_named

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v25_sequence_name_lowercased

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v26_statement_cached_by_sequence_and_shape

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own`.

### v27_backslash_doubled_in_names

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v31_empty_sequence_name_derived_from_table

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v34_position_clamped_to_last_event_after_event_0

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v37_names_control_characters_to_spaces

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

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### v38_forward_reference_dropped_after_event_1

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

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v39_self_reference_skipped_after_event_1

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

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v41_cache_key_is_the_positions_flattened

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v45_names_truncated_at_63_characters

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

### v47_reserved_word_table_quoted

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

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### v48_unqualified_table_given_public_schema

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

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### v49_position_past_batch_end_and_above_9_skipped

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

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### v51_no_parameters_when_table_is_not_lower_case_ascii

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

### v52_equal_names_sequence_gets_seq_suffix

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

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### v53_when_branches_sorted_as_text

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

### v55_self_reference_in_event_0_only_when_alone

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

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### f56_every_reserved_key_word_table_quoted

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -6,6 +6,7 @@
     
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -111,7 +112,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if KW.contains(&table) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### f57_key_word_table_quoted_including_unreserved

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -6,6 +6,7 @@
     
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with","data","owner","position","content","event","version","name","names","value","quotes","sequence","type","key","index","level","system","action"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -111,7 +112,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if KW.contains(&table) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### f58_reserved_key_word_table_quoted_any_case

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -6,6 +6,7 @@
     
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -111,7 +112,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if KW.contains(&table.to_lowercase().as_str()) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

### f59_single_event_batch_references_ignored

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -104,7 +104,7 @@ pub(crate) fn append_statement_text(
         let mut patched = Vec::new();
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
    -        if !positions.is_empty() {
    +        if !positions.is_empty() && references.len() > 1 {
                 let patch = parameters.patch_expression(event, positions);
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### f60_else_left_out_when_every_event_is_patched

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -109,7 +109,11 @@ pub(crate) fn append_statement_text(
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    -    let data = data_expression(&patched);
    +    let data = if patched.len() == references.len() && !patched.is_empty() {
    +        format!("CASE i.idx {} END", patched.join(" "))
    +    } else {
    +        data_expression(&patched)
    +    };
         AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
             parameters: parameters.0,

Caught by: `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### f61_public_schema_stripped_from_sequence

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -111,7 +111,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), table, sequence_name.strip_prefix("public.").unwrap_or(sequence_name), &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

### f62_event_0_references_ignored_when_alone_in_batch_or_first

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -104,7 +104,7 @@ pub(crate) fn append_statement_text(
         let mut patched = Vec::new();
         for (event, positions) in references.iter().enumerate() {
             rows.push(parameters.input_row(event));
    -        if !positions.is_empty() {
    +        if !positions.is_empty() && !(event == 0 && positions.iter().all(|p| *p == 0)) {
                 let patch = parameters.patch_expression(event, positions);
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }

Caught by: `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### f63_self_reference_uses_row_sequence

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -157,6 +157,7 @@ impl Parameters {
                 expression = format!(
                     "replace({expression}, {placeholder}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"
                 );
    +            if *position == event { expression = expression.replace(&format!("(SELECT seq FROM assigned WHERE idx = {position})::text)"), "a.seq::text)"); }
             }
             expression + "::jsonb"
         }

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### f65_case_branches_in_reverse_order

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -109,6 +109,7 @@ pub(crate) fn append_statement_text(
                 patched.push(format!("WHEN {event} THEN {patch}"));
             }
         }
    +    if patched.len() > 3 { patched.reverse(); }
         let data = data_expression(&patched);
         AppendStatementText {
             sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

### g67_untested_unreserved_key_word_table_quoted

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,7 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const UK: &[&str] = &["version","content","names","index","key","level","system","action","row","rows","schema","role","comment","account"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +114,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if UK.contains(&table) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### g68_reserved_parts_of_qualified_names_quoted

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,16 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with"];
    +
    +/// Quotes each part of a schema-qualified name that is a reserved word.
    +fn quote_parts(name: &str) -> String {
    +    let quote = |part: &str| if KW.contains(&part) { format!("\"{part}\"") } else { part.to_owned() };
    +    match name.split_once('.') {
    +        Some((schema, relation)) => format!("{}.{}", quote(schema), quote(relation)),
    +        None => name.to_owned(),
    +    }
    +}
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +123,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &quote_parts(table), &quote_parts(sequence_name), &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### g69_reserved_parts_of_qualified_sequence_name_quoted

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,16 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with"];
    +
    +/// Quotes each part of a schema-qualified name that is a reserved word.
    +fn quote_parts(name: &str) -> String {
    +    let quote = |part: &str| if KW.contains(&part) { format!("\"{part}\"") } else { part.to_owned() };
    +    match name.split_once('.') {
    +        Some((schema, relation)) => format!("{}.{}", quote(schema), quote(relation)),
    +        None => name.to_owned(),
    +    }
    +}
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +123,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), table, &quote_parts(sequence_name), &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

### g70_title_case_key_word_table_quoted

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -8,6 +8,7 @@
     mod keyword_and_shape_tests;
     #[cfg(test)]
     mod tests;
    +const KW: &[&str] = &["all","analyse","analyze","and","any","array","as","asc","asymmetric","both","case","cast","check","collate","column","constraint","create","current_catalog","current_date","current_role","current_time","current_timestamp","current_user","default","deferrable","desc","distinct","do","else","end","except","false","fetch","for","foreign","from","grant","group","having","in","initially","intersect","into","lateral","leading","limit","localtime","localtimestamp","not","null","offset","on","only","or","order","placing","primary","references","returning","select","session_user","some","symmetric","system_user","table","then","to","trailing","true","union","unique","user","using","variadic","when","where","window","with"];
     
     /// A column of the statement's input rows whose value is a bind parameter.
     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    @@ -113,7 +114,7 @@ pub(crate) fn append_statement_text(
         }
         let data = data_expression(&patched);
         AppendStatementText {
    -        sql: statement_sql(&rows.join(",\n"), table, sequence_name, &data),
    +        sql: statement_sql(&rows.join(",\n"), &if table.chars().next().is_some_and(char::is_uppercase) && table.chars().skip(1).all(|c| !c.is_uppercase()) && KW.contains(&table.to_lowercase().as_str()) { format!("\"{table}\"") } else { table.to_owned() }, sequence_name, &data),
             parameters: parameters.0,
         }
     }

Caught by: `given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given`.

## Notes

- f64_patched_branches_deduplicated is not a wrong implementation. It skips a `WHEN` branch whose text equals one already written. Each branch starts with its own event number, so no two branches are ever equal, and the variant writes the same text as the code.

    --- a/append_statement_sql.rs
    +++ b/append_statement_sql.rs
    @@ -106,7 +106,8 @@ pub(crate) fn append_statement_text(
             rows.push(parameters.input_row(event));
             if !positions.is_empty() {
                 let patch = parameters.patch_expression(event, positions);
    -            patched.push(format!("WHEN {event} THEN {patch}"));
    +            let branch = format!("WHEN {event} THEN {patch}");
    +            if !patched.contains(&branch) { patched.push(branch); }
             }
         }
         let data = data_expression(&patched);

- The scratch worktree at `/tmp/claude-0/-home-user/05a7c4c4-0954-5bd5-8097-e8f076435978/scratchpad/adv-P3` has been removed.
