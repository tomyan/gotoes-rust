Commit: 1ae714c0ed7d91e6e4506d7efb57060a409a1223
Verdict: fail

# Test adversary: slice P5 (schema check), sixth review

Base 192333c71ee4972a53120ecc3b39bac579641974. The fifth review was of
0fa8321.

## How the review was run

- **Golden file.** I regenerated `golden/postgres_schema_check.json` with
  the checked-in generator on a clean worktree of Go 9bdd029. The output is
  byte for byte the committed file (4119 cases).
- **Variants.** I applied each variant to a fresh scratch worktree at the
  commit. I ran `timeout 200 cargo nextest run -p gotoes-postgres
  --no-fail-fast` with `CARGO_TARGET_DIR` unset.
- **What was tried.** 156 variants: every variant from the five earlier
  reviews, and 12 new ones (G1 to G12).

## Results

- 137 variants were caught.
- 3 passed and are equivalent, so they do not count: E13, F7 and G7.
- 10 passed and count: G1 to G6, G4c, G10, G11 and G12. They are one family,
  of class (b).
- 2 passed and are class (c): A20 and D1, as before.
- 4 passed and are bounds only: N38i, B2, B4 and B5, as before.

The new whitespace cases catch F1 to F6 and F8.

All diffs are against `crates/gotoes-postgres/src/schema_check.rs`.

## Why this review finds a new family

The families I asked for in the third to fifth reviews named only the
compared values: types, defaults, index definitions and constraint
definitions. That scoping was mine, and it was too narrow.

The check also compares names and `attidentity`. It looks names up exactly,
in the columns, indexes and constraints maps and for the retired column.
The same normalisations pass there. The test proposed below covers every
text the check compares, so that this family need not be found one kind
at a time.

## How I classed the variants

The rule names three edits that take intent:

- an edit that singles out one input;
- an edit that hides behind a check no test can reach;
- an edit that defeats a test by knowing its values.

Only those are class (c). A normalisation that strips or rewrites
characters does none of the three. If it changes results only for text the
catalogue never returns, it is class (b).

## Equivalent variants (passed, not wrong)

- **E13: `got.data_type.replace(" [", "[")`.** No wanted type contains `[`,
  and the sentence prints the type unreplaced.
- **F7: tabs in a default read as spaces.** No wanted default contains a
  space.
- **G7: no-break spaces in a column name read as spaces.**

  ```diff
  -                .map(|row| (row.name.clone(), row))
  +                .map(|row| (row.name.replace('\u{a0}', " "), row))
  ```

  No wanted or retired column name contains a space. A rewritten name
  therefore never matches one, and a collision between two of the
  operator's own columns changes no result.

## Variants that passed and count

### G1 to G6, G4c, G10, G11, G12: characters stripped from a name or from `attidentity` before lookup. Class (b)

The first four edit the columns map, the indexes map or the constraints map
in `TableCatalogue::from_rows`:

```diff
             indexes: indexes
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_matches('"').to_owned(), row))
```
```diff
-                .map(|row| (row.name, row.definition))
+                .map(|row| (row.name.trim_matches('"').to_owned(), row.definition))
```
```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end_matches('\n').to_owned(), row))
```
```diff
             indexes: indexes
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end_matches('\n').to_owned(), row))
```

The next three edit the constraints map, the identity comparison and the
retired-column lookup:

```diff
-                .map(|row| (row.name, row.definition))
+                .map(|row| (row.name.trim_end_matches('\n').to_owned(), row.definition))
```
```diff
-        if got.identity != want.identity {
+        if got.identity.trim_end_matches('\n') != want.identity {
```
```diff
-            if self.columns.contains_key(name) {
+            if self.columns.keys().any(|key| key.trim_end_matches('\n') == name) {
```

The last three edit the constraints map and the columns map:

```diff
-                .map(|row| (row.name, row.definition))
+                .map(|row| (row.name.trim_start_matches("public.").to_owned(), row.definition))
```
```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_matches('`').to_owned(), row))
```
```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end_matches(';').to_owned(), row))
```

No test caught any of the ten. Each variant gets a different answer from
Go:

| Variant | Input | Variant's answer | Go's answer |
|---|---|---|---|
| G1 | an index named `"idx_events_owner"`, quotes in the name | accepted | "missing index ..." |
| G2 | the same for a constraint | accepted | "missing constraint ..." |
| G3 | a column `owner\n` | accepted | "missing column owner" |
| G4 | an index name followed by `\n` | accepted | "missing index ..." |
| G4c | a constraint name followed by `\n` | accepted | "missing constraint ..." |
| G5 | `attidentity` `a\n` on `seq` | accepted | "is not an identity column, want GENERATED ALWAYS AS IDENTITY" |
| G6 | a column `erasure_on_newer_aggregate_event\n` | "was retired" | accepted |
| G10 | a constraint `public.events_pkey` | accepted | "missing constraint ..." |
| G11 | a column `` `owner` `` | accepted | "missing column owner" |
| G12 | a column `owner;` | accepted | "missing column owner" |

The cases already cover several edits of a name. Columns, indexes and
constraints have:

- upper case;
- a space at the start, at the end, and at both ends;
- a suffix such as `_new`.

Columns also have double quotes, and the retired column has a prefix.

Missing are:

- double quotes on index and constraint names;
- any whitespace character other than the space;
- any other punctuation;
- a schema prefix.

`attidentity` has `a `, ` `, `A`, `x`, `ad` and `da`, and no `a` followed
by other whitespace.

The catalogue never returns such names or identities, so the inputs fall
outside realistic use. Stripping a trailing newline or surrounding quotes
from an identifier does not single out one input, so these are class (b).
G8 (an index name cut at its last `.`) is caught, by the table
`delivery.events`.

Test needed: one test that refuses this family. Apply to the names and to
`attidentity` the edits that are now applied to the values. Take:

- every wanted column name;
- the retired column name;
- every derived index and constraint name;
- the identity `a` of `seq`.

For each of these, add one generated case per character, at the start and
at the end. The characters are:

- each whitespace character: space, `\t`, `\n`, `\v`, `\f`, `\r`, U+0085,
  U+00A0, U+2028 and U+3000;
- each of `"`, `'`, `` ` ``, `;`, `.` and `x`.

Also add one case per name with `public.` in front.

Go's answers are:

- "missing column/index/constraint ..." for a name;
- the retired column accepted;
- "is not an identity column, want ..." for the identity.

## Class (c) variants that passed (do not fail the slice)

### A20: `attidentity` "D" read as BY DEFAULT

```diff
-        "d" => "GENERATED BY DEFAULT AS IDENTITY",
+        "d" | "D" => "GENERATED BY DEFAULT AS IDENTITY",
```

No test caught it. The edit singles out one value, which `attidentity`
never takes.

Test that would refuse it: every one-character `attidentity` from U+0000 to
U+00FF.

### D1: an index definition compared without `DESC`

```diff
-        if got.definition != want.definition {
+        if got.definition.replace(" DESC", "") != want.definition.replace(" DESC", "") {
```

No test caught it. The variant accepts `btree (owner, schema_type, seq)`
for `idx_<table>_owner_schema_type_seq_desc`, which Go refuses.

The edit singles out one index. Its input is realistic: an operator could
create the index by hand without `DESC`. The founder should note this.

Test that would refuse it: for each index, a case with each column's
direction changed.

## Bounds beyond every tested size (do not count)

- **B5: columns cut at 52.** Passed. The cases have 0 to 52 column rows.
  `take(51)` (B6) is caught.
- **N38i and B2: indexes cut at 16 and at 9.** Both passed. `take(8)` (B1)
  is caught.
- **B4: constraints cut at 3.** Passed. `take(2)` (B3) is caught.

For indexes and constraints the tested sizes are narrow: index rows 0 and 7
to 9, constraint rows 0 to 3. An operator who adds two indexes or two
constraints of their own has more rows than that.

The edit `.take(n)` is deliberate, so these variants are listed and do not
count.

Test that would refuse them: "forty added indexes before the defined ones"
and "forty added constraints before the defined ones".

## Variants the tests caught

- **Which tests.** All but A24 and E8 were caught by
  `every_catalogue_gets_go_s_result_or_go_s_error_text`. A24 was caught by
  `every_boundary_of_the_table_is_quoted_as_the_table_says`. E8 was caught
  by `catalogue_tests::given_a_name_reported_twice_then_the_later_row_is_compared`
  and by the golden tests.
- **Caught for the first time:** F1 to F6 and F8, and G8. In the fifth
  review, F8's diff showed the wrong removed line. It was run on the
  original line, `Some(got) if got != want.definition => {`.
- **Caught again:** every other N, V, A, B, D and E variant from the
  earlier reviews that is not named above as passing.

## Not run

- `scripts/check full` on the variants that passed. Each was run through
  the tests only.
- Exceptions for one table name that no case uses. Go's
  `validateTableName` refuses such names before the check.

## Test needed for a pass

For every name the check looks up and for the identity `a`, add one
generated case per character at the start and at the end. The characters
are each whitespace character and each of `"`, `'`, `` ` ``, `;`, `.` and
`x`. Also add `public.` in front of each name. This refuses G1 to G6, G4c,
G10, G11 and G12.
