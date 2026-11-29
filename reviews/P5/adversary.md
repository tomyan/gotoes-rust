Commit: 1f245c9fb5448fc6f71d1c2677ba7bea45d0848b
Verdict: fail

# Test adversary: slice P5 (schema check)

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Each variant was applied to a
scratch worktree at the commit and run with `cargo nextest run -p
gotoes-postgres` (44 tests at the commit, all passing). Every variant that
passed the tests was then run through `scripts/check full`, which also passed
(V7 after `cargo fmt`). 24 wrong variants were tried: 8 were caught, 14 passed
and count, 2 passed and are bounds.

The tests refuse every variant that changes a result for a value the system
catalogues return for a table an operator could plausibly have. What passes
is comparison that is looser than Go's equality in three ways the generated
cases do not reach: surrounding whitespace, text added after (or before) the
wanted text of a type or a constraint, and an identity value of more than one
character. The index definition has a case for added text after it ("with a
predicate added"); the column type and the constraint definition have none.

All diffs are against `crates/gotoes-postgres/src/schema_check.rs` unless a
file is named.

## Variants that passed

### V15: a column type is accepted when it starts with the wanted type. Class (c)

```diff
-        if got.data_type != want.data_type {
+        if !got.data_type.starts_with(want.data_type) {
```

No test caught it. `text[]` is accepted for `text`, `bigint[]` for `bigint`,
`jsonb[]` for `jsonb`, `timestamp with time zone[]` for the two timestamps.
These are texts `format_type` returns, so the input is real; the edit is
deliberate, which is why it is (c) and not (a). The other types in the
generated cases are `character varying(255)`, the empty text, upper case,
`boolean`, `integer`, `timestamp without time zone` and `json`, and none
starts with a wanted type.

Test needed: a generated case for each column with the type followed by more
text (`<type>[]`), expecting Go's "has type ..., want ...".

### V16: a constraint is accepted when it starts with the wanted definition. Class (c)

```diff
-            Some(got) if got != want.definition => {
+            Some(got) if !got.starts_with(want.definition) => {
```

No test caught it. `PRIMARY KEY (seq) DEFERRABLE` and `UNIQUE (owner,
namespace, aggregate_type, aggregate_id, id) INCLUDE (seq)` are accepted;
`pg_get_constraintdef` returns both forms. Deliberate edit, real input. The
same edit on the index definition (V19) is caught.

Test needed: a generated case for each constraint with text added after the
definition (` DEFERRABLE`), expecting "constraint ... is ..., want ...".

### V21, V22, V20: accepted when it ends with the wanted text. Class (c)

```diff
-        if got.data_type != want.data_type {
+        if !got.data_type.ends_with(want.data_type) {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if !got.ends_with(want.definition) => {
```
```diff
-        if got.definition != want.definition {
+        if !got.definition.ends_with(want.definition) {
```

No test caught any of the three (type, constraint, index). The catalogues do
not put text before a type, a constraint definition or an index method, so
only a made-up row differs.

Test needed: a generated case for a column type, an index definition and a
constraint definition with text added before it (`x<definition>`).

### V1, V2, V3, V4: surrounding whitespace ignored in what the catalogue reports. Class (b)

```diff
-        if got.data_type != want.data_type {
+        if got.data_type.trim() != want.data_type {
```
```diff
-        if got.default_sql != want.default_sql {
+        if got.default_sql.trim_end() != want.default_sql {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.trim() != want.definition {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.trim() != want.definition => {
```

No test caught any of the four. Trimming a value read from a database is a
plausible habit, but `format_type`, `pg_get_expr`, the `substring` of
`pg_get_indexdef` and `pg_get_constraintdef` do not return padded text. The
generated cases have a default with a leading space (`" ''::text"`), which is
why V2 trims the end only; a default trimmed at both ends is caught.

Test needed: generated cases with a trailing space on a default and a leading
and a trailing space on a type, an index definition and a constraint
definition, each expecting Go's difference.

### V5, V25: surrounding whitespace ignored in a column's name. Class (b)

```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim().to_owned(), row))
                 .collect(),
```
```diff
-            if self.columns.contains_key(name) {
+            if self.columns.keys().any(|key| key.trim() == name) {
```

No test caught either. A column named `" owner"` stands in for `owner`, and
`" erasure_on_newer_aggregate_event"` is taken for the retired column. Such a
name needs a quoted identifier with a space.

Test needed: generated cases with a column, an index and a constraint renamed
with a leading or trailing space (Go: "missing ..."), and a column named as
the retired one with a space (Go: accepted).

### V6: only the first character of `attidentity` compared. Class (b)

```diff
-        if got.identity != want.identity {
+        if got.identity.chars().next() != want.identity.chars().next() {
```

No test caught it. The identities in the generated cases are the empty text,
`a`, `d`, `x` and `A`, all of one character. `attidentity` is a `"char"`, so
PostgreSQL returns no longer value.

Test needed: a generated case with identity `"ad"` on `seq` (Go: "column seq
is not an identity column, want GENERATED ALWAYS AS IDENTITY").

### V8, V17: the table name trimmed. Class (b)

`schema_check/expected.rs`:
```diff
-                name: format!("{prefix}{table_name}_{suffix}"),
+                name: format!("{prefix}{}_{suffix}", table_name.trim()),
```
```diff
-    let table_name = table_name.to_owned();
+    let table_name = table_name.trim().to_owned();
```

No test caught either: V8 derives the index and constraint names from the
trimmed name, V17 prints the trimmed name in both errors and holds it in the
error's field. None of the eight table names of the generator has a space.
Go's `validateTableName` (another slice) refuses such a name before the
check, so a caller does not reach this.

Test needed: a table name with a leading and a trailing space among the
generator's names, for the definition and for a case of each error.

## Bounds beyond every tested size (do not count)

### V7: derived names cut at 63 characters

`schema_check/expected.rs`:
```diff
-                name: format!("{prefix}{table_name}_{suffix}"),
+                name: format!("{prefix}{table_name}_{suffix}")
+                    .chars()
+                    .take(63)
+                    .collect(),
```

Passed. The generator's table names run from 0 to 19 characters, so the
longest derived name is 50. Go's `checkDerivedNameLength` refuses a table
name whose derived names would be longer than PostgreSQL keeps.

### V18: at most 32 differences listed

```diff
+        differences.truncate(32);
         differences
```

Passed. The generated cases have from 1 to 22 differences; a table can have
75.

## Variants the tests caught

| Variant | Diff | Caught by |
|---|---|---|
| V9: `\u` escape ends at U+FFFD | `go_quote.rs`: `'\u{80}'..='\u{ffff}'` to `'\u{80}'..='\u{fffd}'` | `every_boundary_of_the_table_is_quoted_as_the_table_says` |
| V10: of two index rows with one name the first is kept | `indexes` built with `entry(..).or_insert(row)` | `every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order` |
| V11: a table with no columns reported as missing | `let Some(catalogue) = catalogue.filter(\|c\| !c.columns.is_empty()) else {` | the same two |
| V12: an unknown `attidentity` read as none before comparing | `if identity(&got.identity) != identity(want.identity) {` | the same two |
| V13: nothing more said of an index once its definition differs | `return;` after the definition's sentence | the same two |
| V14: INVALID not said of a unique index | `else if !got.valid {` | the same two |
| V19: an index accepted when it starts with the wanted definition | `if !got.definition.starts_with(want.definition) {` | the same two |
| V23: a default accepted when it ends with the wanted one | `if got.default_sql.is_empty() != want.default_sql.is_empty() \|\| !got.default_sql.ends_with(want.default_sql) {` | the same two |

## Not a wrong implementation

Writing the wanted default as `format!("\"{}\"", want.default_sql)` in place
of `go_quote(want.default_sql)` passes the tests. The three wanted defaults
hold no quote, backslash or unprintable character, so the text is the same
for every input; it is not counted.
