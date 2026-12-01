Commit: 0fa8321a820dbc18782389eb2e0be981d8dcf0e8
Verdict: fail

# Test adversary: slice P5 (schema check), fifth review

Base 192333c71ee4972a53120ecc3b39bac579641974. The fourth review was of
f616dd2.

## How the review was run

- **Golden file.** I regenerated `golden/postgres_schema_check.json` with
  the checked-in generator on a clean worktree of Go 9bdd029. The output is
  byte for byte the committed file (3291 cases).
- **Variants.** I applied each variant to a fresh scratch worktree at the
  commit. I ran `timeout 200 cargo nextest run -p gotoes-postgres
  --no-fail-fast` with `CARGO_TARGET_DIR` unset.
- **What was tried.** 144 variants: every variant from the four earlier
  reviews, and 8 new ones (F1 to F8).

## Results

- 129 variants were caught.
- 2 passed and are equivalent, so they do not count: E13 and F7.
- 7 passed and count: F1 to F6 and F8. They are one family, of class (b).
- 2 passed and are class (c): A20 and D1, as before.
- 4 passed and are bounds only: N38i, B2, B4 and B5, as before.

E10, E10c, E12 and E14 are now caught by the inserted-space cases.

All diffs are against `crates/gotoes-postgres/src/schema_check.rs`.

## How I classed the variants

The rule names three edits that take intent:

- an edit that singles out one input;
- an edit that hides behind a check no test can reach;
- an edit that defeats a test by knowing its values.

Only those are class (c). A normalisation of whitespace applies to every
text it touches, so it does none of the three. If it changes results only
for text the catalogue functions never write, it is class (b). This is the
reading the third and fourth reviews used.

## Equivalent variants (passed, not wrong)

### E13: `got.data_type.replace(" [", "[")`

The test writer is right: this variant is equivalent, and it is withdrawn.

No wanted type contains `[`. So for any type that contains ` [`, the
replaced text still holds `[` and still differs from the wanted type. A
type without ` [` is not changed. The sentence prints `got.data_type`
unreplaced. Every input therefore gets Go's answer.

My fourth review wrongly said E13 accepts `bigint []`.

### F7: tabs in a default read as spaces

```diff
-        if got.default_sql != want.default_sql {
+        if got.default_sql.replace('\t', " ") != want.default_sql {
```

This variant is equivalent for the same reason. No wanted default contains
a space, so a default with a tab replaced still differs from the wanted
one.

## Variants that passed and count

### F1 to F6, F8: whitespace other than the space removed or read as a space. Class (b)

```diff
-        if got.definition != want.definition {
+        if got.definition.trim_end_matches('\n') != want.definition {
```
```diff
-        if got.data_type != want.data_type {
+        if got.data_type.trim_end_matches('\n') != want.data_type {
```
```diff
-        if got.default_sql != want.default_sql {
+        if got.default_sql.trim_end_matches('\n') != want.default_sql {
```
```diff
-            Some(got) if got != want.definition => {
+            Some(got) if got.trim_end_matches('\n') != want.definition => {
```
```diff
-        if got.definition != want.definition {
+        if got.definition.replace('\t', " ") != want.definition {
```
```diff
-        if got.data_type != want.data_type {
+        if got.data_type.replace('\u{a0}', " ") != want.data_type {
```
```diff
-            Some(got) if got.replace("( ", "(").replace(" )", ")") != want.definition => {
+            Some(got) if got.replace(['\t', '\n'], " ") != want.definition => {
```

No test caught any of the seven. Each variant accepts a text that Go
refuses:

| Variant | Accepts | Where |
|---|---|---|
| F1 | `btree (owner)\n` | index definition |
| F2 | `bigint\n` | column type |
| F3 | `'default'::text\n` | default |
| F4 | `PRIMARY KEY (seq)\n` | constraint definition |
| F5 | `btree\t(owner)` | index definition |
| F6 | `timestamp` + U+00A0 + `with time zone` | column type |
| F8 | `UNIQUE\t(owner, ...)` | constraint definition |

The tab, newline, carriage return, no-break space, U+2028 and U+3000 occur
only inside the quoted defaults. They are never at the end of a compared
text, and never where a type or definition has a space. Every whitespace
case uses the ASCII space.

The catalogue functions write none of these characters, so the inputs fall
outside realistic use.

Stripping a trailing newline (F1 to F4) is a common reflex. It does not
single out one input, so it is not class (c).

Test needed: one test that refuses this family and every other whitespace
normalisation. For every column type, default, index definition and
constraint definition:

- one case for each whitespace character other than the space, put at the
  start and at the end;
- for each space in the text, one case with that space replaced by each of
  those characters.

The characters are `\t`, `\n`, `\v`, `\f`, `\r`, U+0085, U+00A0, U+2028
and U+3000. Go refuses every such text with "has type ...", "has default
...", "index ... is ..." or "constraint ... is ...".

With the cases already present for a space removed, doubled and inserted,
every one-character whitespace edit of every compared text would then be
covered.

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

The edit names a word that occurs in one wanted definition, which singles
out one index. Its input is realistic: an operator could create the index
by hand without `DESC`. The founder should note this.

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
- **Caught for the first time:** E10, E10c, E12 and E14.
- **Caught again:**
  - every variant the fourth review lists as caught;
  - N28, N29, D7, A14 and A16;
  - all the N, V, A, B, D and E variants from the earlier reviews that are
    not named above as passing.

## Not run

- `scripts/check full` on the variants that passed. Each was run through
  the tests only.
- Exceptions for one table name that no case uses. Go's
  `validateTableName` refuses such names before the check.

## Test needed for a pass

For every compared text, add one generated case for each whitespace
character other than the space:

- at the start;
- at the end;
- in place of each space, one space at a time.

This refuses F1 to F6 and F8.
