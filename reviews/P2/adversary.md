Commit: 989e468736c5ceee61173aee29c4254c217c2849
Verdict: pass

# Test adversary, slice P2 (fourth pass, confirmed at 989e468)

## Confirmation at 989e468

989e468 follows 66b2c3d, the commit the fourth pass reviewed. Between them
`git diff 66b2c3d 989e468` changes two files outside `reviews/`:

- the doc comment of `generated_value` in
  `crates/gotoes-postgres/src/filter_sql/tests.rs`;
- one line of `PLAN.md`.

No test code, library code, generator, golden file or
`.claude/agents/test-adversary.md` changed. So every result below, found at
66b2c3d, holds at 989e468.

I checked this in a new worktree at 989e468, with `CARGO_TARGET_DIR` unset
and `timeout 200 cargo nextest run -p gotoes-postgres`. The 40 tests pass.
Six variants were applied again, each on its own, and gave the same results
as at 66b2c3d:

| Variant | Result at 989e468 |
| --- | --- |
| E37 | caught |
| E41d | caught |
| F65 | caught |
| F41 | caught |
| E42i | survives, class (c) |
| G01 | survives, class (c) |

The other attempts were not run again at 989e468.

## Fourth pass, at 66b2c3d

The slice is a39ab7e, d880b75, 66b2c3d and 989e468 on base
edab7bfbfb5fd6131edee032765e23acb60ad4c3. The Go reference is
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. This report replaces the one on
d880b75, which failed with seven class (b) survivors in two families.

66b2c3d changes no library code: `filter_sql.rs` and `error_class.rs` are as
they were at d880b75. It adds two things:

- the property test
  `given_generated_filters_then_the_parameters_are_the_field_values_unchanged_in_gos_order`
  (family A);
- SQLSTATEs with white space before and after them, and every text of one or
  two characters over `0 8 P a é`, in the generator and the golden file
  (family B).

The pass rule in `.claude/agents/test-adversary.md` is the same at 66b2c3d
as at d880b75.

Method: each wrong implementation was applied on its own, in a new worktree
at 66b2c3d, to `crates/gotoes-postgres/src/filter_sql.rs` or
`.../error_class.rs`. Then `timeout 200 cargo nextest run -p gotoes-postgres
--no-fail-fast` ran with `CARGO_TARGET_DIR` unset. At the commit, 40 tests
pass. The file was restored after every attempt.

The golden file was checked in two ways:

- **Regenerated from Go.** I copied the generator at 66b2c3d into a clean
  worktree of gotoes at 9bdd029 as `postgresstore/zz_gen_test.go`, then ran
  `TestZZWritePostgresQueryGolden` as the generator's header says. Its output
  is byte for byte the same as `golden/postgres_query.json` at 66b2c3d.
- **Against Go's rule.** A separate check of the 997 codes, and of the 1158
  errors that carry only a SQLSTATE, against Go's `serverNotAcceptingConnections`,
  `isWriteRefusal` and `classifyReaderError` finds no disagreement.

40 attempts: the 7 class (b) survivors of the last pass, the 14 class (c)
survivors, 3 that passed last time, 5 that were caught last time, 11 new
attempts, and the bounds F20c and F42.

| Result | Count |
| --- | --- |
| Caught | 23 |
| Equivalent to the code | 3 |
| Bounds beyond the tested sizes | 3 |
| Class (c) survivors | 11 |
| Class (a) survivors | 0 |
| Class (b) survivors | 0 |

## The class (b) survivors of the last pass: all caught

| Variant | Wrong implementation | Caught by |
| --- | --- | --- |
| E37 | class taken as a `str` slice: `code.get(..2).map(\|c\| c == "08")` | codes, errors |
| E41 | `match code.trim_end()` | codes, errors |
| E41b | `match code.trim_start()` | codes, errors |
| E41c | `match code.trim()` | codes, errors |
| E41d | `server_not_accepting_connections(code.trim_end())` in `is_unreachable` | errors |
| F65 | an aggregate type of only white space sets no condition | property |
| F41 | NUL removed from every parameter | property |

`codes` is `given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos`,
`errors` is `given_each_error_when_classed_then_the_three_answers_are_gos`, and
`property` is
`given_generated_filters_then_the_parameters_are_the_field_values_unchanged_in_gos_order`.

## Earlier class (c) survivors that are now caught

Family A's property test catches F66, F35c, F40b, F40c, F67, F57, N05 (a
trailing `/` cut from the namespace) and N10 (non-ASCII white space only
trimmed). It also catches the bound F42 (`value.chars().take(23)`). The
`codes` and `errors` tests catch N22 (class 08 only when the code holds no
space).

## New attempts

| Variant | Wrong implementation | Result |
| --- | --- | --- |
| G01 | a leading U+FEFF cut from every parameter: `value.trim_start_matches('\u{feff}')` | survives, class (c) |
| G02 | vertical tab and form feed cut from both ends of every parameter | survives, class (c) |
| G03 | `has_code` compares `sqlstate.trim()` | caught: errors |
| G04 | the code ASCII-upper-cased before `server_not_accepting_connections` matches it | caught: codes, errors |
| G05 | class as `code.chars().take(2).eq("08".chars())` after a byte-length guard | equivalent |
| G06 | class as `code.get(..2) == Some("08")` after a byte-length guard | equivalent |
| G07 | the length guard counts `char`s; the class is taken from bytes | caught: codes, errors |
| G08 | `\r` cut from both ends of the code: `match code.trim_matches('\r')` | survives, class (c) |
| G09 | only ASCII spaces trimmed from the namespace | caught: conditions, lists, property |
| G10 | wildcard compared after `trim()` | caught: conditions, lists, property |
| G11 | at most 30 owners: `&owners[..owners.len().min(30)]` | survives, bound |

G05 and G06 give the code's answer for every input. The first two bytes are
`0` and `8` exactly when the first two characters are, and a `str` slice
that ends inside a character cannot equal `"08"`.

These were caught again: N12b, N12c, N27 and N28 (see the d880b75 report for
their diffs). N12 is still equivalent to the code.

## Class (c) survivors (they do not fail the slice)

Each needs an edit made on purpose: it adds codes Go does not name, picks
one kind or one combination of kinds, works because the test reverses the
kinds, or picks a character that the test's generator does not use.

| Variant | Edit | Test that would refuse it |
| --- | --- | --- |
| E42i | adds `55P02`, `F0001`, `25P04`, `0Z000` to the codes that mean not accepting | C |
| E43e | adds `08002`, `08005`, `08008` to the `08P01` exclusion | C |
| E44b | `25P04` is a write refusal | C |
| E45c | `42704` is unrecoverable | C |
| E10d | a malformed checkpoint counts only as the first or last kind | D |
| E10e | without a SQLSTATE, `Network` counts only as the first or last kind | D |
| E27e | a malformed checkpoint with `BadConnection` is recoverable | D |
| E66 | a short SQLSTATE with a deadline and no `Network` answers `Ok(false)` | D |
| G01 | a leading U+FEFF cut from every parameter | A with U+FEFF in `CHARACTERS` |
| G02 | `\x0b` and `\x0c` cut from both ends of every parameter | A with every ASCII control character in `CHARACTERS` |
| G08 | `\r` cut from both ends of a SQLSTATE | B with `\r` among the white space put round each code |

The diffs of E42i to E66 are in the second-pass report (cf15e22). They were
applied again here unchanged.

**Family C** is every PostgreSQL error code, the set of `errorCodeNames` in
lib/pq v1.10.9 `error.go`, in the generator's code list.

**Family D** is one generated error for each subset of the ten kinds, under
a few SQLSTATEs and the four context states, run in every rotation of the
kinds.

Neither family was added. The rule does not require them, because every
variant they would refuse is class (c).

## Bounds beyond every size the tests use

These do not count. Tests cover a range of sizes below each bound.

| Variant | Edit | Sizes tested |
| --- | --- | --- |
| F20c | at most 25 values in an `IN` list: `values.iter().take(25)` | lists of 0 to 5 values (property) and of 25 (golden) |
| G11 | at most 30 owners | owner lists of 0 to 5 and of 25 |

The other bounds of the second-pass report (F19c, F19d, F21c, F23c, F23d,
F25b, E10b, E32e, E22f, E28e, E40b, E62, E65) were not run again. The code
and the tests they concern are unchanged, apart from the tables getting
larger.

## Housekeeping

The worktrees `adv-P2` (at 66b2c3d, and again at 989e468) and `go-P2` (gotoes at 9bdd029, used to
regenerate the golden file) were made under the scratch directory and are
removed. Only this file in the original tree was written. Nothing was
committed.
