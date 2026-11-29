Commit: e3f7c2be60324d91d2c6589eaaa11fb4c911e3e3
Verdict: fail

# Test adversary: slice P5 (schema check), second review

Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. The first review was of
1f245c9. Each variant was applied to a scratch worktree at the commit and run
with `cargo nextest run -p gotoes-postgres` (47 tests at the commit, all
passing). Every variant that passed the tests was then formatted with
`cargo fmt` and run through `scripts/check full`, which also passed for each
of them. 53 wrong variants were tried: 24 were caught, 27 passed and count,
2 passed and are bounds.

All 16 variants that passed at 1f245c9 (14 counted, 2 bounds) are caught at
this commit by the generated cases the commit added.

What still passes is of three kinds, none of class (a):

- Whitespace removed from one end only. The new cases put a space on both
  ends of a type, a definition and a name, so an implementation that trims
  one end still sees a difference and still prints Go's sentence. Only the
  default has a case for each end.
- Comparison that ignores letter case where no upper-case case exists: the
  index definition and the constraint's name. Columns and indexes have
  "named in upper case"; constraints do not.
- Deliberate exceptions for one value, or for a pair of edits no case
  combines.

No variant found changes a result for a value PostgreSQL's catalogues return
for a table an operator could plausibly have, except N12 and N13, whose
inputs an operator could make and whose edits are deliberate.

All diffs are against `crates/gotoes-postgres/src/schema_check.rs` unless a
file is named.

## Variants that passed

### N1, N2, N3, N35, N4, N36: whitespace ignored at one end of a type or a definition. Class (b)

```diff
-        if got.data_type != want.data_type {
+        if got.data_type.trim_end() != want.data_type {
```
```diff
-        if got.data_type != want.data_type {
+        if got.data_type.trim_start() != want.data_type {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.trim_end() != want.definition {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.trim_start() != want.definition {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.trim_end() != want.definition => {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.trim_start() != want.definition => {
```

No test caught any of the six. The cases "of the type between spaces" and
"with its definition between spaces" have a space at both ends; after one end
is trimmed the other still differs, and the sentence prints the untrimmed
text, as Go's does. `trim()` at both ends (V1, V3, V4) is caught. The
catalogue functions do not return padded text.

Test needed: generated cases with a leading space alone and a trailing space
alone on each column's type, each index's definition and each constraint's
definition, as the default already has (`" ''::text"` and "with its default
followed by a space").

### N5, N7, N37, N6: whitespace ignored at one end of a name. Class (b)

```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end().to_owned(), row))
```
```diff
             indexes: indexes
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end().to_owned(), row))
```
```diff
-                .map(|row| (row.name, row.definition))
+                .map(|row| (row.name.trim_end().to_owned(), row.definition))
```
```diff
-            if self.columns.contains_key(name) {
+            if self.columns.keys().any(|key| key.trim_start() == name) {
```

No test caught any of the four (column, index, constraint, retired column).
The "named between spaces" cases have a space at both ends. `trim_start` on
a constraint's name (N8) is caught, by the table named `" quotes "`, whose
own names begin with a space. Such a name needs a quoted identifier.

Test needed: generated cases with a column, an index and a constraint named
with a leading space alone and with a trailing space alone (Go: "missing
..."), and a column named as the retired one with a leading space alone and
with a trailing space alone (Go: accepted).

### N10: a constraint found under a name in another letter case. Class (b)

```diff
-        match self.constraints.get(name) {
+        match self
+            .constraints
+            .iter()
+            .find(|(key, _)| key.eq_ignore_ascii_case(name))
+            .map(|(_, value)| value)
+        {
```

No test caught it. `QUOTES_PKEY` stands in for `quotes_pkey`. The generator
has "named in upper case" for every column and every index and not for a
constraint. The name needs a quoted identifier.

Test needed: a generated case "constraint <suffix> named in upper case" for
each constraint (Go: "missing constraint ...").

### N9: an index definition compared without regard to letter case. Class (b)

```diff
-        if got.definition != want.definition {
+        if !got.definition.eq_ignore_ascii_case(want.definition) {
```

No test caught it. `BTREE (OWNER)` is accepted. The constraint definition
has "in lower case" and the type has "of the type in upper case"; the index
definition has neither. `pg_get_indexdef` writes the method in lower case and
a column of an upper-case name in quotes, so only a made-up row differs. The
same edit on the default (N11) is caught.

Test needed: a generated case "index <suffix> with its definition in upper
case" for each index (Go: "index ... is ..., want ...").

### N12: a column whose name ends with the retired name is taken for the retired column. Class (c)

```diff
-            if self.columns.contains_key(name) {
+            if self.columns.keys().any(|key| key.ends_with(name)) {
```

No test caught it. An operator's column `old_erasure_on_newer_aggregate_event`
is refused as retired; Go accepts it. The generator has the name with a
suffix (`..._2`) and not with a prefix. An operator could make the input; the
edit is deliberate.

Test needed: a generated case "a column named as the retired one with a
prefix" (Go: accepted).

### N13: an index is not missing when a constraint has its name. Class (c)

```diff
         let Some(got) = self.indexes.get(name) else {
+            if self.constraints.contains_key(name) {
+                return;
+            }
             differences.push(format!("missing index {name}"));
```

No test caught it. The indexes query leaves out an index that backs a
constraint, so a table where `idx_quotes_owner` is a `UNIQUE (owner)`
constraint reports no index of that name and Go says "missing index
idx_quotes_owner". The generator has the converse ("constraint ... reported
as an index and not a constraint") and not this.

Test needed: a generated case "index <suffix> reported as a constraint and
not an index" for each index (Go: "missing index ...").

### N17: an alias accepted for a type. Class (c)

```diff
-        if got.data_type != want.data_type {
+        if got.data_type != want.data_type
+            && !(got.data_type == "timestamptz" && want.data_type == "timestamp with time zone")
+        {
```

No test caught it. `format_type` does not return the alias.

Test needed: generated cases with each column's type as its alias
(`timestamptz`, `int8`, `varchar`), expecting "has type ..., want ...".

### N28, N29: a definition compared without the space after a comma. Class (c)

```diff
-        if got.definition != want.definition {
+        if got.definition.replace(", ", ",") != want.definition.replace(", ", ",") {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.replace(", ", ",") != want.definition.replace(", ", ",") => {
```

No test caught either. `btree (owner,namespace)` is accepted. The catalogue
functions always write the space.

Test needed: generated cases with each index's and each constraint's
definition written without the spaces after its commas.

### N27, N30: a doubled space read as one. Class (c)

```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.replace("  ", " ") != want.definition => {
```
```diff
-        if got.data_type != want.data_type {
+        if got.data_type.replace("  ", " ") != want.data_type {
```

No test caught either. `PRIMARY  KEY (seq)` and `timestamp  with time zone`
are accepted. Only a made-up row differs.

Test needed: generated cases with a doubled space inside a type and inside
a definition.

### N33, N34: a semicolon at the end ignored. Class (c)

```diff
-        if got.default_sql != want.default_sql {
+        if got.default_sql.trim_end_matches(';') != want.default_sql {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.trim_end_matches(';') != want.definition {
```

No test caught either. Only a made-up row differs.

Test needed: generated cases with a default and a definition followed by
`;`. A case that appends one character of each of several kinds (`;`, `)`,
a letter) to every compared text would refuse this family.

### N26, N39: a column found under another name when its own is absent. Class (c)

```diff
-        let Some(got) = self.columns.get(name) else {
+        let Some(got) = self
+            .columns
+            .get(name)
+            .or_else(|| self.columns.get(&format!("\"{name}\"")))
+        else {
```
```diff
+            .or_else(|| self.columns.get(&format!("{name}_new")))
```

No test caught either: a column named `"owner"` with the quotes in the name,
or `owner_new`, stands in for a missing `owner`. The generator renames an
index and a constraint with a suffix and with a part of the name removed; a
column it renames only to upper case and between spaces.

Test needed: generated cases "column <name> renamed with a suffix" and
"column <name> named in double quotes" (Go: "missing column ...").

### N23, N40, N25: one check skipped for a pair of values no case combines. Class (c)

```diff
-        if !got.valid {
+        if !got.valid && !got.definition.is_empty() {
```
```diff
-        if got.not_null != want.not_null {
+        if got.not_null != want.not_null && !got.data_type.ends_with(']') {
```
```diff
-            if self.columns.contains_key(name) {
+            if self
+                .columns
+                .get(name)
+                .is_some_and(|row| !row.not_null || row.data_type != "boolean")
+            {
```

No test caught any of the three. Each edit of the generator is applied alone
to a matching table; the only combinations are "different in every way" and
"unique and invalid". So an invalid index with an empty definition, a column
of type `text[]` with the other nullability, and the retired column as
`boolean NOT NULL` (the cases have it as nullable `boolean` and as
`text NOT NULL`) are not among the cases.

Test needed: generated cases that apply two edits of one item together, for
every pair of a column's fields and of an index's fields, and the retired
column once for each pair of a type and a nullability.

### N32: `;;` in the error's text written as `;`. Class (c)

```diff
-                differences.join("; ")
+                differences.join("; ").replace(";;", ";")
```

No test caught it. No type, default or definition in the cases holds two
semicolons together. `the_differences_are_the_sentences_of_go_s_error_in_its_order`
builds the text from the differences itself and so does not see `Display`;
`every_catalogue_gets_go_s_result_or_go_s_error_text` does, with no such
value.

Test needed: a generated default holding `;;` and one holding `; ` (the
separator), for example `'a;;b; c'::text`.

## Bounds beyond every tested size (do not count)

### N15: derived names cut at 100 characters

`schema_check/expected.rs`:
```diff
-                name: format!("{prefix}{table_name}_{suffix}"),
+                name: format!("{prefix}{table_name}_{suffix}")
+                    .chars()
+                    .take(100)
+                    .collect(),
```

Passed. The generator's table names run from 0 to 67 characters, so the
longest derived name is 98. The cut at 63 (V7 of the first review) is now
caught.

### N38: only the first 32 column rows read

```diff
             columns: columns
                 .into_iter()
+                .take(32)
```

Passed. The cases have from 0 to 14 column rows.

## Variants the tests caught

All were caught by `every_catalogue_gets_go_s_result_or_go_s_error_text` and
`the_differences_are_the_sentences_of_go_s_error_in_its_order`; V7 and V8
also by `the_expected_schema_is_go_s_definition_for_every_table_name`.

| Variant | Diff | First review |
|---|---|---|
| V15: a type accepted when it starts with the wanted type | `if !got.data_type.starts_with(want.data_type) {` | passed |
| V16: a constraint accepted when it starts with the wanted definition | `Some(got) if !got.starts_with(want.definition) => {` | passed |
| V21: a type accepted when it ends with the wanted type | `if !got.data_type.ends_with(want.data_type) {` | passed |
| V22: a constraint accepted when it ends with the wanted definition | `Some(got) if !got.ends_with(want.definition) => {` | passed |
| V20: an index accepted when it ends with the wanted definition | `if !got.definition.ends_with(want.definition) {` | passed |
| V1: a type trimmed | `if got.data_type.trim() != want.data_type {` | passed |
| V2: a default trimmed at its end | `if got.default_sql.trim_end() != want.default_sql {` | passed |
| V3: an index definition trimmed | `if got.definition.trim() != want.definition {` | passed |
| V4: a constraint definition trimmed | `Some(got) if got.trim() != want.definition => {` | passed |
| V5: column names trimmed | `.map(\|row\| (row.name.trim().to_owned(), row))` | passed |
| V25: the retired column found under a padded name | `if self.columns.keys().any(\|key\| key.trim() == name) {` | passed |
| V6: the first character of `attidentity` compared | `if got.identity.chars().next() != want.identity.chars().next() {` | passed |
| V8: derived names from the trimmed table name | `expected.rs`: `format!("{prefix}{}_{suffix}", table_name.trim())` | passed |
| V17: the table name trimmed in the errors | `let table_name = table_name.trim().to_owned();` | passed |
| V7: derived names cut at 63 characters | `expected.rs`: `.chars().take(63).collect()` | passed (bound) |
| V18: at most 32 differences listed | `differences.truncate(32);` | passed (bound) |
| N16: at most 74 differences listed | `differences.truncate(74);` | new |
| N8: constraint names trimmed at the start | `.map(\|row\| (row.name.trim_start().to_owned(), row.definition))` | new |
| N11: a default compared without regard to letter case | `if !got.default_sql.eq_ignore_ascii_case(want.default_sql) {` | new |
| N18: the last byte of `attidentity` compared | `if got.identity.as_bytes().last() != want.identity.as_bytes().last() {` | new |
| N19: `attidentity` trimmed at the start | `if got.identity.trim_start() != want.identity {` | new |
| N20: `attidentity` accepted when it ends with the wanted value | `if !got.identity.ends_with(want.identity) \|\| got.identity.is_empty() != want.identity.is_empty() {` | new |
| N21: a default trimmed at its start | `if got.default_sql.trim_start() != want.default_sql {` | new |
| N22: UNIQUE said only of a btree index | `if got.unique && got.definition.starts_with("btree") {` | new |

The eight variants the first review found caught (V9 to V14, V19, V23) were
not run again; the code they edit and the tests that caught them are
unchanged between 1f245c9 and this commit, apart from added cases.

## Not run

Variants that make an exception for one table name no case uses (for
example a name in double quotes) were not tried: there is one for every
text the generator's ten names leave out, and Go's `validateTableName`
refuses such names before the check.
