Commit: 307a5017620d25b2837925572431c80802778a0c
Verdict: fail

# Test adversary: slice P3, fourth round

Base f486e882afa6af859f9d3f24ff7f55457f18e5f5. Code `crates/gotoes-postgres/src/append_statement_sql.rs`, tests `crates/gotoes-postgres/src/append_statement_sql/tests.rs` and `golden/postgres_append.json`. Go reference `/home/user/gotoes` at 9bdd029, `postgresstore/append_statement_sql.go`. The commit under review is the third-round commit e96afa7 rebased onto the new base: the code, the tests and the golden table are byte for byte the same as at e96afa7 (`git diff e96afa7 307a501` on those three paths is empty). The pass rule applied is the one in `.claude/agents/test-adversary.md` at 307a501: class (c) survivors and bound-only survivors are listed and do not fail the slice.

66 wrong implementations were tried: the 55 of the earlier rounds again (v01 to v55, the diffs taken from the third-round report) and 11 new ones (f56 to f66). Each was applied to a worktree at 307a501 and run with `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast`, CARGO_TARGET_DIR unset. `scripts/check full` was not run on the survivors in this round.

- The results of the 55 earlier variants are the same as in the third round: 34 caught, 11 survive, 10 survive only on a bound.
- Of the 11 new ones, 5 are caught, 4 survive and count, 1 survives only on a bound (f66), and 1 is not wrong (f64; see Notes).
- Survivors that count: none of class (a); 4 of class (b) (v47, f56, f59, f60); 11 of class (c) (v38, v39, v40, v42, v43, v46, v50, v52, v54, v55, f57).

The verdict is fail on the four class (b) survivors. They are in two families, and one test per family refuses the whole family, not one more example:

1. **Key words written as table names (v47, f56).** The table name is quoted when it is a PostgreSQL key word. No tested table name is a lower-case key word. Test needed: the names test run over every PostgreSQL key word as the table name and as the sequence name, each compared with `text_with_names_substituted`. That is about 500 names from `kwlist.h` or `SELECT word FROM pg_get_keywords()`, in lower case and in upper case. The key word list is finite, so the test covers every key word an edit of this kind could test for. It also refuses f57.
2. **Shapes in which the first event has references (f59, f60).** A batch of one event with a reference has its reference ignored. When every event of the batch has references, the `ELSE` is left out. In both shapes the first event has a reference, which Go refuses before it builds the statement, and the only tested shape of that kind (`[[1, 0, 7], []]`) has two events and leaves event 1 without references. Test needed: one test over a range. For each batch size from 1 to 10, for each event of the batch, and for each of these reference lists: each position 0 to 11 alone, then all of 0 to 11 in order. Build the shape where that event has the list and the others have none, and build the shape where every event has the list. Compare the whole `CASE` text and the labels with values that a helper in the test works out on its own. This refuses f59, f60, v38, v39 and v55. Any narrower variant left after it differs only above 10 events or above position 11, which is a bound.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

#### v47_reserved_word_table_quoted

Carried over from the third round. A table named `user`, `order`, `group` or `table` is written in double quotes.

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

Caught by: nothing.

Why it is (b): Each of these names passes Go's `validateTableName`, and Go writes it without quotes. PostgreSQL then refuses the statement because the name is a reserved word, so no working application has such a table. An author could quote reserved words to be helpful without meaning to change Go's behaviour.

Test needed: family 1 above.

#### f56_every_reserved_key_word_table_quoted

New. This is v47 with PostgreSQL's whole list of reserved key words (78 words) in place of four. The table name is quoted when it equals a lower-case reserved word. This is how an author would write "quote it if it is reserved".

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

Caught by: nothing. The same edit with a comparison that ignores case (f58) is caught, because the substitution helper builds its text with the table `TABLE`.

Why it is (b): As for v47. Every name this changes is a reserved word, and Go's statement fails for each of them.

Test needed: family 1 above.

#### f59_single_event_batch_references_ignored

New. In a batch of one event, the event's references are ignored: no parameter, no `replace()`, no `CASE`. An author could reason that a lone event has nothing to reference and write this as a shortcut.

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

Caught by: nothing. No test or golden case has a batch of one event with references.

Why it is (b): In a batch of one, every reference names the event itself or a position past the batch. Go refuses both (`internal/store/prepare_batch_event.go`) before it builds the statement. Go's builder still writes them, and the tests hold this builder to the same behaviour in other shapes.

Test needed: family 2 above. The single example `[[0]]`, with the text and the labels asserted, refuses this variant alone.

#### f60_else_left_out_when_every_event_is_patched

New. When every event of the batch has references, the `CASE` is written without `ELSE i.data::jsonb`. An author could see that the `ELSE` is never reached in that case and leave it out.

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

Caught by: nothing. In every tested shape at least one event has no references.

Why it is (b): For every event to have references, the first event must have one, and Go refuses that. Go still writes the `ELSE`.

Test needed: family 2 above. The single example `[[0], [0]]` refuses this variant alone.

### Class (c): needs a deliberate, contrived edit

These do not fail the slice. They are listed so that the founder can read what the rule lets through.

#### f57_key_word_table_quoted_including_unreserved

New. The table name is quoted when it is in a list of PostgreSQL key words that includes unreserved ones: `data`, `owner`, `event`, `version`, `name`, `sequence`, `type`, `quotes` and others.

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

Caught by: nothing. The test `given_one_sequence_name_and_shape_with_two_tables_...` uses the table `quotes`, which is an unreserved key word from PostgreSQL 17. That test counts occurrences of `quotes` and still counts two when the name is quoted.

Class: This variant changes the text for table names an application could use, for example `event` or `data`. PostgreSQL treats `"event"` and `event` as the same relation, so the statement does the same thing; only the text differs from Go's. Quoting unreserved key words is not a mistake an author makes by accident: PostgreSQL's own rule (`quote_ident`) quotes only reserved ones, so an author has to choose a list that goes past that rule. I class it (c) on that ground. If the reviewer reads "an author quoted every key word" as careless, it is (a), because the inputs are realistic. Either way the verdict does not change.

Test needed: family 1 above, which covers every key word category.

#### v38_forward_reference_dropped_after_event_1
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

Caught by: nothing. For an event at position 2 or later, a marker that names a later position is dropped. This singles out events by position past the tested ones. Go refuses such positions. Test needed: family 2.

#### v39_self_reference_skipped_after_event_1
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

Caught by: nothing. As v38, for a reference to the event's own position. Test needed: family 2.

#### v55_self_reference_in_event_0_only_when_alone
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

Caught by: nothing. This singles out the shape "first event, one reference, to itself". Test needed: family 2.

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

Caught by: nothing. This adds a cache whose key is the two names joined. Test needed: one test that builds `("events", "_seq")` and then `("events_", "seq")` with one shape, and checks that the second text holds `JOIN events_ e` and `nextval('seq')`.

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

Caught by: nothing. The tested names hold U+FEFF, but never as the first character. Test needed: a name that starts with U+FEFF.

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

Caught by: nothing. No tested name holds U+00A0. Test needed: U+00A0 in `every_ascii_character_and_more`. An edit conditioned on one character outside the tested set has no end: no list of example names refuses every such edit. Generated names would refuse them.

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

Caught by: nothing. Test needed: run the names tests over several shapes (no events, one event, events with no references, 10 events with references) instead of the one shape `[[], [0]]`. This also refuses v50.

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

Caught by: nothing. Test needed: as for v46.

#### v52_equal_names_sequence_gets_seq_suffix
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

Caught by: nothing. Test needed: one case in which both names are the same non-empty text.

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

Caught by: nothing. `pg_get_serial_sequence` returns `pg_temp_N.name` and never `pg_temp.name`, so this changes no real input. Test needed: the sequence name `pg_temp.events_seq_seq` in the names test.

## Bounds beyond the tested sizes (do not count)

Each of these passed `cargo nextest run`. Its only fault is a bound above every size the tests use, and a test covers a range of sizes. The ranges are as stated in the third-round report, and the tests are unchanged since then.

- v08_event_number_wraps_at_256: batch sizes 1 to 100 are compared.
- v23_events_beyond_100_dropped: as v08.
- v09_only_first_nine_markers_patched: events with 1, 2, 3 and 9 markers.
- v36_marker_number_wraps_at_16: as v09.
- v10_position_wraps_at_256: positions 0 to 98.
- v35_when_branches_beyond_99_dropped: 1, 2, 3, 9 and 99 events with references.
- v16_placeholder_number_wraps_at_65536: up to 1001 parameters in the 1-to-100 test, and 1100 in the golden table.
- v17_parameters_beyond_1100_dropped: as v16.
- v44_names_truncated_at_1024_characters: names of 0 to 137 characters; the same cut at 63 characters (v45) is caught.
- v49_position_past_batch_end_and_above_9_skipped: positions past the batch of 3, 7 and 9 are tested. Family 2 above would raise this to 12 sizes.
- f66_references_sorted_before_patching (new): an event's positions are sorted when it has more than 9. Events with 1, 2, 3, 4 and 9 markers are tested, and unsorted lists of 2 to 4 markers are caught.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence`.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own`.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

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

Caught by: `given_a_table_and_sequence_name_when_built_then_each_is_written_where_go_writes_it`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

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

Caught by: `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

## Notes

- f64_patched_branches_deduplicated is not a wrong implementation. It skips a `WHEN` branch whose text equals one already written. Each branch starts with its own event number, so no two branches are ever equal, and the variant writes the same text as the code. It is listed for completeness only.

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

- Realistic input: a table name of `[a-z_][a-z0-9_]*`, a sequence name from `pg_get_serial_sequence`, any batch size, and references to earlier positions only. For this input the only survivors are the bounds and f57. f57 changes the text and not what the statement does. Every other edit tried on this input was refused by the golden table, the 1-to-100 test or the names test.
- The worktree used was at `/tmp/claude-0/-home-user/05a7c4c4-0954-5bd5-8097-e8f076435978/scratchpad/adv-P3` and has been removed.
