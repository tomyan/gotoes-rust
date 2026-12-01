Commit: 045354160a28fb9a036879cc1347716382a6a31d
Verdict: fail

# Test adversary: slice P3, fifth round

**Verdict: fail.** Two class (b) variants pass the tests at 0453541: g68 and g69. One more test, described under "What fails" below, would refuse them both.

## What was reviewed

- **Base:** f486e882afa6af859f9d3f24ff7f55457f18e5f5.
- **Code:** `crates/gotoes-postgres/src/append_statement_sql.rs`.
- **Tests:** `crates/gotoes-postgres/src/append_statement_sql/tests.rs`, the new `crates/gotoes-postgres/src/append_statement_sql/keyword_and_shape_tests.rs`, and `golden/postgres_append.json`.
- **Go reference:** `/home/user/gotoes` at 9bdd029, `postgresstore/append_statement_sql.go`.
- **Change since 307a501:** 0453541 adds `keyword_and_shape_tests.rs` and its `mod` line. The builder's code is unchanged.
- **Rule applied:** `.claude/agents/test-adversary.md` at this commit. Class (c) survivors and bound-only survivors are listed and do not fail the slice.

## How it was run

- 70 wrong implementations were tried:
  - the 55 of the first three rounds (v01 to v55);
  - the 11 of the fourth round (f56 to f66);
  - 4 new ones (g67 to g70), written against the new key-word test.
- Each was applied to a fresh worktree at 0453541 and run with `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast`, CARGO_TARGET_DIR unset.
- `scripts/check full` was not run on the survivors.

## Results

- **Previous survivors now caught (11):**
  - The two class (b) families of the fourth round are caught: v47, f56, f59 and f60.
  - So are f57 and the class (c) variants v38, v39, v52 and v55.
  - So are v09 and v49, which were listed as bounds before. Their faults now fall inside the tested range of 12 positions and 12 markers.
- **Caught in total:** 50 of 70.
- **Survivors that count:**
  - Class (a): none.
  - Class (b): 2 (g68, g69).
  - Class (c): 8 (v40, v42, v43, v46, v50, v54, g67, g70).
- **Survive only on a bound:** 9. These are v08, v10, v16, v17, v23, v35, v36, v44 and f66.
- **Not a wrong implementation:** f64.

## What fails

g68 and g69 quote a key word that is one part of a dot-qualified name. The new test puts every key word in as a whole name, never as one part of a qualified name. So a helper that quotes reserved parts of a name of the form `schema.relation`, and returns an unqualified name unchanged, passes the tests:

- g68 applies the helper to both names;
- g69 applies it to the sequence name only.

The helper is a `split_once('.')` whose `None` branch returns the name as given. That is how such a helper is usually written; it needs no knowledge of the tests' values. So I class both as mistakes an author could make, not as contrived edits.

The inputs are outside realistic use, which makes them (b) and not (a):

- Go's `validateTableName` refuses a table name with a dot.
- `pg_get_serial_sequence` quotes any part of the sequence name that needs it, so a bare reserved part never reaches the builder.

**Test needed:** in `given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, also use each key word as a part of a qualified name: `w.events_seq_id_seq`, `public.w`, `w.w` and `w.w.w`, in lower and in upper case, as the table name and as the sequence name. Compare each with `with_names`. This refuses per-part quoting of names of up to three parts, whether it is written with `split_once` or with `split`.

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

None.

### Class (b): changes results only for inputs outside realistic use

#### g68_reserved_parts_of_qualified_names_quoted

Each part of a dot-qualified table or sequence name is quoted when it is a reserved word. A name without a dot is written as given.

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

Caught by: nothing.

Checked by hand: with the variant applied, the table `public.user` and the sequence `order.events_seq` are written as `INSERT INTO public."user" (` and `nextval('"order".events_seq')`. Go writes them as given.

Test needed: the qualified key-word names above.

#### g69_reserved_parts_of_qualified_sequence_name_quoted

As g68, for the sequence name only. An author could write this because the sequence name is the one that comes schema-qualified from the database.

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

Caught by: nothing.

The text differs from Go's, but PostgreSQL resolves both forms to the same sequence. Go writes the name inside a `regclass` string literal, and PostgreSQL reads `'user.x'` and `'"user".x'` as the same name.

Test needed: as for g68.

### Class (c): needs a deliberate, contrived edit

These do not fail the slice. They are listed so that the founder can read what the rule lets through.

#### g67_untested_unreserved_key_word_table_quoted

The table name is quoted when it is one of a list of unreserved key words: `version`, `content`, `names`, `index`, `key`, `level`, `system`, `action`, `row`, `rows`, `schema`, `role`, `comment`. The list also has one word that is not a key word, `account`.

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

Caught by: nothing.

Why (c): `KEY_WORDS` holds all reserved key words, the key words reserved as function or type names, and nine unreserved ones. Two lists an author would naturally write are caught:

- every key word (f57);
- reserved key words only (f56).

A list that leaves out exactly the tested unreserved words takes knowing the test's values.

This variant changes the text for a table named, for example, `version`. PostgreSQL resolves `"version"` and `version` to the same table.

Test needed: the whole of `pg_get_keywords()` in `KEY_WORDS`, unreserved words included, about 500 words. With the whole list, any key-word list an author picks is caught.

#### g70_title_case_key_word_table_quoted

A table name in title case whose lower-case form is a reserved word, such as `User`, is quoted.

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

Caught by: nothing. The test uses lower case and upper case only.

Why (c): the condition on title case is contrived. Go's validator also refuses any name that is not lower case.

Test needed: a mixed-case form of each key word, for example `User`, in the key-word test.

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

Why (c): it adds a cache whose key is the two names joined. The key-word test builds pairs such as (`user`, `user`) and (`user`, `events_seq_id_seq`), and no two of its pairs join to the same text.

Test needed: in one test, build `("events", "_seq")` and then `("events_", "seq")` with one shape. Check that the second text holds `JOIN events_ e` and `nextval('seq')`.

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

Caught by: nothing. The names with white space are still built only with shapes that have references. The new shape test uses plain names.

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

Caught by: nothing. The key-word test builds batches of 2 events only.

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

Test needed: the sequence name `pg_temp.events_seq_seq` in the names test.

## Bounds beyond the tested sizes (do not count)

Each of these passed `cargo nextest run`. Its only fault is a bound above every size the tests use, and a test covers a range of sizes.

| Variant | Range the tests cover |
| --- | --- |
| v08_event_number_wraps_at_256 | Batch sizes 1 to 100 are compared. |
| v23_events_beyond_100_dropped | As v08. |
| v36_marker_number_wraps_at_16 | Events with 1 to 12 markers are compared by the shape test. |
| v10_position_wraps_at_256 | Positions 0 to 98. |
| v35_when_branches_beyond_99_dropped | 1 to 10 events with references in the shape test, and 99 in the golden table. |
| v16_placeholder_number_wraps_at_65536 | Up to 1100 parameters. |
| v17_parameters_beyond_1100_dropped | As v16. |
| v44_names_truncated_at_1024_characters | Names of 0 to 137 characters; the same cut at 63 characters (v45) is caught. |
| f66_references_sorted_before_patching | Unsorted lists of 1 to 4 markers. |

f66 sorts an event's positions when it has more than 9. The shape test's lists of 12 positions are already in order, so sorting them changes nothing. A test with a list of 12 positions in reverse order would refuse it.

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

Caught by: `FAIL`, `[`, `0.260s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.120s]`, `(12/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.110s]`, `(16/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.097s]`, `(12/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.111s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.104s]`, `(16/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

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

Caught by: `FAIL`, `[`, `0.107s]`, `(10/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`, `given_references_in_several_events_when_built_then_each_event_has_its_own_when_branch`.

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

Caught by: `FAIL`, `[`, `0.146s]`, `(15/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_several_references_in_one_event_when_built_then_each_is_patched_with_its_own_positions_sequence`.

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

Caught by: `FAIL`, `[`, `0.098s]`, `(`, `7/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_table_and_shape_with_two_sequence_names_when_built_then_each_text_has_its_own`.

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

Caught by: `FAIL`, `[`, `0.096s]`, `(11/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.113s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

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

Caught by: `FAIL`, `[`, `0.094s]`, `(11/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.115s]`, `(12/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.092s]`, `(`, `8/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.094s]`, `(`, `6/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_one_sequence_name_and_shape_with_two_tables_when_built_then_each_text_has_its_own`.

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

Caught by: `FAIL`, `[`, `0.097s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.114s]`, `(16/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.091s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.131s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.092s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.093s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.137s]`, `(14/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_parameters_are_in_gos_order`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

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

Caught by: `FAIL`, `[`, `0.104s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.098s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.109s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.109s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.095s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.096s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.113s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_every_postgresql_key_word_as_a_name_when_built_then_it_is_written_as_given`, `given_an_empty_table_or_sequence_name_when_built_then_nothing_is_written_in_its_place`, `given_names_that_are_not_plain_identifiers_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.097s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.120s]`, `(18/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`.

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

Caught by: `FAIL`, `[`, `0.090s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_references_in_an_earlier_event_when_built_then_later_rows_are_numbered_after_its_markers`.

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

Caught by: `FAIL`, `[`, `0.101s]`, `(12/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`, `given_positions_at_and_past_the_events_own_when_built_then_each_is_written_as_given`, `given_positions_past_its_own_in_a_later_event_when_built_then_each_is_written_as_given`.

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

Caught by: `FAIL`, `[`, `0.088s]`, `(17/18)`, `gotoes-postgres`, `append_statement_sql::keyword_and_shape_tests::given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos`, `given_each_golden_shape_when_built_then_the_text_is_gos_byte_for_byte`.

## Notes

- **f64 is not a wrong implementation.** f64_patched_branches_deduplicated skips a `WHEN` branch whose text equals one already written. Each branch starts with its own event number, so no two branches are ever equal, and the variant writes the same text as the code.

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

- **Realistic input finds no survivors.** Realistic input here means a table name of `[a-z_][a-z0-9_]*`, a sequence name from `pg_get_serial_sequence`, any batch size, and references to earlier positions only. For that input, no variant tried survives other than the bounds.
  - g67 changes only the text for an unreserved key-word table name, and PostgreSQL resolves the quoted and unquoted forms to the same table.
  - Every other edit tried on this input is refused by the golden table, the 1-to-100 test, the names test or the new shape test.
- **Family 2 is closed.** The fourth round's family 2 (reference shapes, including v38, v39 and v55) is refused in full up to 10 events and position 11.
- **Family 1 is closed for whole names only.** Family 1 (key words) is refused for whole names. Its remaining forms are g68 and g69 (key words inside qualified names), and g67 and g70, which are class (c).
- **Worktree removed.** The scratch worktree at `/tmp/claude-0/-home-user/05a7c4c4-0954-5bd5-8097-e8f076435978/scratchpad/adv-P3` has been removed.
