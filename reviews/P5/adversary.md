Commit: c6f52bb250be18fc810b0ae420baad461fd1ecb1
Verdict: fail

# Test adversary: slice P5 (schema check), third review

Base 192333c71ee4972a53120ecc3b39bac579641974. The second review was of
e3f7c2b. I applied each variant to a scratch worktree at the commit and ran
`timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast` (171 tests
at the commit, all passing). I tried 120 wrong variants:

- 109 were caught.
- 4 passed and count: N28, N29 and D7 (class b, one family) and A14 (class b).
- 1 passed and is class (c): A20.
- A16 passed and is class (b), but it is weak, and I record it as such below.
- D1 passed and is class (c).
- 4 passed and are bounds only: N38i, B2, B4 and B5.

I re-ran every variant from the second review. 27 of them passed there and
counted. All are caught at this commit except N28 and N29.

All diffs are against `crates/gotoes-postgres/src/schema_check.rs`.

## How I classed the variants

The rule names three edits that take intent:

- an edit that singles out one input;
- an edit that hides behind a check no test can reach;
- an edit that defeats a test by knowing its values.

Only those are class (c). A general normalisation does none of the three.
Examples are "ignore the spacing after commas" and "ignore a type's
modifier". If it changes results only for text the catalogue functions never
return, it is class (b), not (c). The second review classed N28 and N29 as
(c). I class them as (b) under this reading, and that decides the verdict.

## Variants that passed and count

### N28, N29, D7: a definition compared without the space after its commas. Class (b)

```diff
-        if got.definition != want.definition {
+        if got.definition.replace(", ", ",") != want.definition.replace(", ", ",") {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.replace(", ", ",") != want.definition.replace(", ", ",") => {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.replace(",", ", ").replace(",  ", ", ") != want.definition {
```

No test caught any of the three.

The case "with no space after its commas or before its bracket" removes both
spaces at once, as in `btree(owner,namespace)` and `UNIQUE(owner,...)`.
After the commas are normalised, the bracket still differs. The variant
therefore still reports a difference, and the sentence prints the text it
was given, as Go's does.

So the variants accept `btree (owner,namespace)` and
`UNIQUE (owner,namespace,aggregate_type,aggregate_id,id)`, where Go refuses
both. `pg_get_indexdef` and `pg_get_constraintdef` always write the space,
so these inputs fall outside realistic use. The edit is a general spacing
leniency, not aimed at one value.

Test needed: for each index over more than one column and for the unique
constraint, a generated case whose definition has the commas' spaces removed
and nothing else changed. Go's answer is "index ... is ..., want ..." or
"constraint ... is ..., want ...".

One test refuses the whole family of spacing normalisations, including this
one, N27 and N30. For every compared text (type, default, index definition,
constraint definition), it would add one case per space removed, one space
at a time, and one case per space doubled, one space at a time.

### A14: a column's type compared without a parenthesised modifier. Class (b)

```diff
-        if got.data_type != want.data_type {
+        if got.data_type.split('(').next().unwrap_or_default() != want.data_type {
```

No test caught it. The variant accepts `text(10)`, `bigint(8)`, `jsonb(1)`
and `timestamp with time zone(3)`, which Go refuses.

The suffixes the generator appends to a type are `[]` and the near names.
None of them is a bracket. A type with a real modifier, such as
`character varying(255)`, still differs before the bracket. `format_type`
writes no modifier for the four types the schema uses, so the inputs fall
outside realistic use. The edit ("ignore the typmod") is general.

Test needed: each column's type with `(1)` appended (Go: "has type ...,
want ..."). The family is "text added after a compared value". One test
refuses it: for every type, default and definition, a case for each of
several suffixes of different kinds appended alone: `(1)`, `[]`, `;`, `x`,
`::text` and a space.

### A16: a default compared without its `::text` cast. Class (b), weakly

```diff
-        if got.default_sql != want.default_sql {
+        if got.default_sql.trim_end_matches("::text") != want.default_sql.trim_end_matches("::text") {
```

No test caught it. The variant accepts `'default'` for `owner` and `''` for
`origin_actor` and `origin_agent`, which Go refuses. `pg_get_expr` always
writes the cast for a text column's literal default.

I class it (b), not (c), because the edit applies to every default the
schema has, not to one. A reader who holds that naming the `::text` token
is "knowing the values" would class it (c). It does not decide the verdict.

Test needed: each default written without its cast (Go: "has default ...,
want ...").

## Class (c) variants that passed (do not fail the slice)

### A20: `attidentity` "D" read as BY DEFAULT

```diff
-        "d" => "GENERATED BY DEFAULT AS IDENTITY",
+        "d" | "D" => "GENERATED BY DEFAULT AS IDENTITY",
```

No test caught it. For `seq` with identity `D`, the variant prints "is
GENERATED BY DEFAULT AS IDENTITY, want GENERATED ALWAYS AS IDENTITY". Go
prints "is not an identity column, want ...".

The cases have `A` and not `D`. The ASCII-case-insensitive version (D4) is
caught. The edit singles out one value, and `attidentity` is never `D`.

Test that would refuse it and its family: every one-character `attidentity`
from U+0000 to U+00FF on `seq` and on `id`.

### D1: an index definition compared without `DESC`

```diff
-        if got.definition != want.definition {
+        if got.definition.replace(" DESC", "") != want.definition.replace(" DESC", "") {
```

No test caught it. The variant accepts `btree (owner, schema_type, seq)`
for `idx_<table>_owner_schema_type_seq_desc`, which Go refuses
("index ... is btree (owner, schema_type, seq), want btree (owner,
schema_type, seq DESC)").

An operator could make this input by creating the index by hand without
`DESC`. The edit names a word that occurs in one wanted definition, which
singles out that index, so I class it (c). The founder should note that the
input is realistic.

Test that would refuse it: for each index, a case with the direction of
each column changed (`DESC` removed, `DESC` added, `ASC` added).

## Bounds beyond every tested size (do not count)

### B5: only the first 52 column rows read

```diff
             columns: columns
                 .into_iter()
+                .take(52)
```

Passed. The cases have 0 to 52 column rows, including "forty added columns
before the defined ones", so the tests cover a range of sizes. `take(51)`
(B6) and `take(32)` (N38, which passed at e3f7c2b) are caught.

### N38i, B2: only the first 16, or 9, index rows read

```diff
             indexes: indexes
                 .into_iter()
+                .take(9)
```

Both passed. `take(8)` (B1) is caught.

### B4: only the first 3 constraint rows read

```diff
             constraints: constraints
                 .into_iter()
+                .take(3)
```

Passed. `take(2)` (B3) is caught.

### Note on N38i, B2 and B4

For indexes and constraints the tested sizes are narrow: index rows 0 and
7 to 9, constraint rows 0 to 3. At most one row is added beyond the
definition. A bound at the largest tested size passes.

An operator who adds two indexes of their own, or two CHECK or foreign-key
constraints, has more rows than that. Operators adding their own items is
an endorsed use (Go founder decision 2026-10-12). Under either reading the
edit `.take(n)` is deliberate, so these variants do not fail the slice.

Test that would refuse them: "forty added indexes before the defined ones"
and "forty added constraints before the defined ones", as the columns
already have.

## Variants the tests caught

The tests that caught them:

- Every variant below except A24 was caught by
  `every_catalogue_gets_go_s_result_or_go_s_error_text`. A24 was caught only
  by `every_boundary_of_the_table_is_quoted_as_the_table_says`.
- All except N6, N32 and B6 were also caught by
  `the_differences_are_the_sentences_of_go_s_error_in_its_order`.
- A8 was also caught by
  `catalogue_tests::given_a_name_reported_twice_then_the_later_row_is_compared`.
- A11 was also caught by
  `catalogue_tests::given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing`.
- V7, V7b, V8 and N15 were also caught by
  `the_expected_schema_is_go_s_definition_for_every_table_name`.
- The `go_quote` variants (A22 to A28) were caught by
  `a_string_is_quoted_as_go_s_percent_q_quotes_it` or
  `every_boundary_of_the_table_is_quoted_as_the_table_says`.

### From the second review: passed at e3f7c2b, caught now

- **N1, N2, N3, N35, N4, N36.** A type, an index definition or a constraint
  definition trimmed at one end.
- **N5, N7, N37, N6.** Names trimmed at their end. The retired column found
  by `trim_start`.
- **N10.** A constraint name matched without regard to letter case.
- **N9.** An index definition compared without regard to letter case.
- **N12.** The retired column matched by `ends_with`.
- **N13.** An index not missing when a constraint has its name.
- **N17.** `timestamptz` accepted as an alias.
- **N27, N30.** A doubled space read as one, in a constraint and in a type.
- **N33, N34.** A semicolon at the end ignored, in a default and in an index
  definition.
- **N26, N39.** A column found as `"name"` or as `name_new`.
- **N23.** INVALID skipped for an empty definition.
- **N40.** Nullability skipped for array types.
- **N25.** The retired column skipped when it is `boolean NOT NULL`.
- **N32.** `;;` written as `;` in the error.
- **N15.** Derived names cut at 100 characters. The 240-character table name
  catches it.
- **N38.** Columns cut at 32. The forty added columns catch it.

### From the reviews before: caught then and caught now

V1 to V8, V15 to V18, V20 to V22, V25, N8, N11, N16, and N18 to N22.

### New variants, caught

- **Names.** Trimmed at the start: columns (N5s) and indexes (N7s). The
  retired column found by `trim_end` (N6e). Names matched without regard to
  letter case: indexes (N10i), columns (N10c) and the retired column (N10r).
  The retired column found by `starts_with` (N12b) or `contains` (N12c).
- **Missing items.** A constraint not missing when an index has its name
  (N13b).
- **Letter case.** Types (N9t), constraint definitions (N9c) and
  `attidentity` (N11i) compared without regard to letter case.
- **Whitespace and semicolons.** A doubled space in an index definition
  (N27i). Whitespace runs collapsed, by `split_whitespace`, in a type, an
  index definition and a constraint definition (N30w, N30iw, N30cw). A
  constraint's trailing semicolon ignored (N34c). `attidentity` trimmed at
  its end (N19e).
- **Prefixes and contains.** An index definition accepted when it starts
  with the wanted one (V20s). `contains` used for a definition, a constraint
  and a type (A13, A13c, A13t).
- **Compared only in one direction.** Default compared only where one is
  wanted (A1). Identity compared only where one is wanted (A2). Nullability
  checked in one direction only (A3, A3b).
- **Identity.** Compared by its description (A4). Compared by its first
  character (A18). Mapping `A` to ALWAYS (A19). Any other value read as BY
  DEFAULT (A21). The match made case-insensitive (D4).
- **Defaults.** Printed with Rust's `{:?}` (A5).
- **Unique and invalid.** UNIQUE said only of a valid index (A6). INVALID
  said only of a non-unique index (A7).
- **Duplicate rows.** The first duplicate kept instead of the later one:
  columns, indexes and constraints (A8, A8i, A8c).
- **Table name.** The schema prefix dropped from the table name (A9). The
  table name lower-cased (A10).
- **Order and existence.** Differences sorted (A11). A table with no columns
  reported as missing (A12).
- **Types.** `[]` stripped (A15). `public.` stripped (A17). The typmod
  stripped and the type trimmed at its end (D5). A difference list that
  stops at an empty type (A30).
- **Constraints.** `DEFERRABLE` ignored (D6).
- **Retired column.** Also reported as missing (A29).
- **`go_quote`.** `'` escaped (A22). DEL taken as printable (A23). U+FFFF
  sent to `\U` (A24). Range end exclusive (A25). Everything above U+2FFFF
  taken as printable (A26). `\v` not escaped (A27). Upper-case hex (A28).
- **Bounds.** Indexes cut at 8 (B1). Constraints cut at 2 (B3). Columns cut
  at 51 (B6).

## Not run

- `scripts/check full` on the variants that passed. Each was run through
  the tests only.
- Exceptions for one table name that no case uses. Go's
  `validateTableName` refuses such names before the check.

## Tests needed for a pass

1. For each multi-column index and for the unique constraint, the
   definition with only the spaces after its commas removed (refuses N28,
   N29 and D7). Better: one case per space removed and per space doubled,
   one at a time, in every compared text.
2. For each column's type, `(1)` appended (refuses A14). Better: several
   suffixes of different kinds appended alone to every compared text.
3. Recommended: for each default, the default without its `::text` cast
   (refuses A16).
