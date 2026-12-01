Commit: d454e15fab4cfa2f3ed82f76cae673250d721696
Verdict: pass

# Test adversary: slice P5 (schema check), seventh review

Base 192333c71ee4972a53120ecc3b39bac579641974. The sixth review was of
1ae714c.

## How the review was run

- **Golden file.** I regenerated `golden/postgres_schema_check.json` with
  the checked-in generator on a clean worktree of Go 9bdd029. The output is
  byte for byte the committed file (4910 cases).
- **Variants.** I applied each variant to a fresh scratch worktree at the
  commit. I ran `timeout 200 cargo nextest run -p gotoes-postgres
  --no-fail-fast` with `CARGO_TARGET_DIR` unset.
- **What was tried.** 163 variants: every variant from the six earlier
  reviews, and 7 new ones (H1 to H7).

## Results

- 149 variants were caught.
- 3 passed and are equivalent: E13, F7 and G7.
- 7 passed and are class (c): A20, D1, H1, H4, H5, H6 and H7.
- 4 passed and are bounds only: N38i, B2, B4 and B5.
- No variant of class (a) or (b) passed.

The new name cases catch every name and identity variant of the sixth
review: G1 to G6, G4c, G10, G11 and G12. They also catch H2 (whitespace of
any kind trimmed from an index name's end) and H3 (whitespace and double
quotes trimmed from a column name).

All diffs are against `crates/gotoes-postgres/src/schema_check.rs`.

## How I classed the variants

The rule names three edits that take intent:

- an edit that singles out one input;
- an edit that hides behind a check no test can reach;
- an edit that defeats a test by knowing its values.

Only those are class (c). The earlier reviews classed as (b) every
normalisation that a test left open, and I keep that reading. Examples are
ignoring a trailing newline when the tests had only spaces, or stripping
quotes when the tests had none.

What has changed is what the tests now hold. They have a family that
covers a range of characters of each kind a normaliser would treat alike:

- whitespace: ten characters, ASCII and Unicode;
- quotation marks: `"`, `'` and `` ` ``;
- punctuation: `;` and `.`;
- a letter.

These are applied at both ends of every value and every name. Every space
in a value is also removed, doubled and replaced, and a space is inserted
at every gap.

A variant that still passes must strip one character that this range
leaves out, and only that character. Writing it means choosing the
character because the tests do not use it. That defeats the test by
knowing its values, so it is class (c). Stripping a natural class, such as
`char::is_whitespace` or quotes with whitespace (H2, H3), is caught.

## Equivalent variants (passed, not wrong)

- **E13: `got.data_type.replace(" [", "[")`.** No wanted type contains `[`,
  and the sentence prints the type unreplaced.
- **F7: tabs in a default read as spaces.** No wanted default contains a
  space.
- **G7: no-break spaces in a column name read as spaces.** No wanted or
  retired column name contains a space.

## Class (c) variants that passed (do not fail the slice)

### H1: square brackets stripped from a column name

```diff
             columns: columns
                 .into_iter()
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_matches(['[', ']']).to_owned(), row))
```

No test caught it. A column named `[owner]`, with the brackets in the name,
is accepted; Go says "missing column owner".

Brackets are SQL Server's identifier quotes. PostgreSQL's quoting marks,
and the backtick, are in the tests. An edit that strips brackets alone, and
not the quote marks, singles out a character the tests leave out.

Test that would refuse it: add `[` and `]` to the name family's characters.

### H4: a byte-order mark stripped from the end of a column name

```diff
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end_matches('\u{feff}').to_owned(), row))
```

No test caught it. A column `owner` followed by U+FEFF is accepted; Go says
"missing column owner". U+FEFF is not whitespace in Rust or in Go.

Test that would refuse it: add U+FEFF to the name family's characters.

### H5: U+2029 stripped from the end of a type

```diff
-        if got.data_type != want.data_type {
+        if got.data_type.trim_end_matches('\u{2029}') != want.data_type {
```

No test caught it. A type `bigint` followed by U+2029 is accepted.

The family has U+2028 and nine other whitespace characters. Stripping
U+2029 alone singles it out. `trim_end_matches(char::is_whitespace)`, the
natural form, is caught.

Test that would refuse it: every character for which `char::is_whitespace`
or Go's `unicode.IsSpace` holds, in place of the ten.

### H6, H7: NUL stripped from the end of an index definition or a column name

```diff
-        if got.definition != want.definition {
+        if got.definition.trim_end_matches('\0') != want.definition {
```
```diff
-                .map(|row| (row.name.clone(), row))
+                .map(|row| (row.name.trim_end_matches('\0').to_owned(), row))
```

No test caught either. PostgreSQL's `text` cannot hold a NUL, so no
catalogue row can contain one. The only inputs on which these variants
differ from Go cannot come from the store's queries.

Test that would refuse them: add U+0000 to the characters of both
families.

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
create the index by hand without `DESC`. The founder should note this
variant above the others.

Test that would refuse it: for each index, a case with each column's
direction changed (`DESC` removed, `DESC` added, `ASC` added).

## Bounds beyond every tested size (do not count)

- **B5: columns cut at 52.** Passed. The cases have 0 to 52 column rows.
  `take(51)` (B6) is caught.
- **N38i and B2: indexes cut at 16 and at 9.** Both passed. `take(8)` (B1)
  is caught.
- **B4: constraints cut at 3.** Passed. `take(2)` (B3) is caught.

For indexes and constraints the tested sizes are narrow: index rows 0 and 7
to 9, constraint rows 0 to 3. An operator who adds two indexes or two
constraints of their own has more rows than that, and that is an endorsed
use.

The edit `.take(n)` is deliberate, so these variants are listed and do not
count.

Test that would refuse them: "forty added indexes before the defined ones"
and "forty added constraints before the defined ones".

## What of `check_schema`'s input is still not covered by a family

The input is:

- the table name;
- whether the table exists;
- three lists of rows.

| Input | Covered by a family? |
|---|---|
| Table name | Yes, for every reachable name. Go's `validateTableName` (`table_name.go`) admits only `[a-z_][a-z0-9_]*` within a length limit. The eleven names include a single letter, `_`, digits and long names, and four names it would refuse. |
| Whether the table exists | Yes, both values, with and without rows. |
| `not_null`, `unique`, `valid` | Yes. Each is tried both ways on every item, alone and in pairs with the other fields. |
| Duplicates and order of rows | Yes: a name reported twice (first or second differing), reverse order, rotation, names exchanged. |
| Compared values: type, default, index and constraint definition | Yes. Every one-character whitespace edit: removed, doubled, inserted, replaced, at the ends. Suffixes of several kinds, letter case, near type names, text before and after, the cast removed. |
| Looked-up names: columns, the retired column, indexes, constraints | Yes. Sixteen characters at each end, `public.` in front, upper case, a space on either side or both, double quotes, a suffix, a prefix (retired column). |
| `attidentity` | Yes, at its ends and for letter case. A20 shows it is not every one-character value. |

Four things remain without a family:

1. **Edits inside a name or a value that are not spaces or letter case.**
   Examples are a character deleted or replaced in the middle:
   `aggregatetype` for `aggregate_type`, or `owner-namespace`. The cases
   have only whole renames and near type names. Every variant I found that
   would exploit this needs a contrived edit, such as `replace('-', "_")`
   or `replace('_', "")`. One test would close it: for each name and value,
   one case per position with that character deleted, and one with it
   replaced by a fixed other character.
2. **Characters at the ends outside the chosen sixteen** (H1, H4 to H7).
   One test would close it: draw the characters from every code point of
   every Unicode category that a normaliser could strip (`Zs`, `Zl`, `Zp`,
   `Cc`, `Cf`, `Pi`, `Pf`, `Ps`, `Pe`), not from a list.
3. **The direction of an index column** (D1).
4. **Index and constraint row counts above 9 and 3** (N38i, B2, B4).

None of these four has a variant of class (a) or (b) that I could find.

## Variants the tests caught

- **Which tests.** All but A24 and E8 were caught by
  `every_catalogue_gets_go_s_result_or_go_s_error_text`. A24 was caught by
  `every_boundary_of_the_table_is_quoted_as_the_table_says`. E8 was caught
  by `catalogue_tests::given_a_name_reported_twice_then_the_later_row_is_compared`
  and by the golden tests.
- **Caught for the first time:** G1 to G6, G4c, G10, G11, G12, H2 and H3.
- **Caught again:** every other N, V, A, B, D, E, F and G variant from the
  six earlier reviews that is not named above as passing.

## Not run

`scripts/check full` on the variants that passed. Each was run through the
tests only.
