Commit: d880b751e64490fd40aa42a7807c0ed51080ac28
Verdict: fail

# Test adversary, slice P2 (third pass)

Slice P2 is a39ab7e and d880b75 on base
edab7bfbfb5fd6131edee032765e23acb60ad4c3 (slice P3's reviewed head). The
Go reference is 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. This report
replaces the one on 8a43266. 8a43266 is the same slice before the rebase:
`git diff 8a43266 d880b75` is empty for `filter_sql*`, `error_class*`,
`golden/postgres_query.json` and the generator. So every survivor of the
second pass was expected to survive again, and every one did.

Method: each wrong implementation was applied on its own, in a worktree at
d880b75, to `crates/gotoes-postgres/src/filter_sql.rs` or `.../error_class.rs`.
Then `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast` ran
with `CARGO_TARGET_DIR` unset. At the commit, 39 tests pass. The file was
restored after every attempt. Each class (b) survivor was also put through
`cargo clippy -p gotoes-postgres --all-targets -- -D warnings`, and all
passed it.

51 attempts: the 21 survivors of the second pass, 26 new attempts and 2
bounds checked again. Results: 27 caught, 1 equivalent to the code, 2
bounds, 7 class (b) survivors and 17 class (c) survivors. None passed as
class (a).

**The verdict is fail because seven class (b) survivors remain: E37, E41,
E41b, E41c, E41d, F65 and F41.** Each is a mistake an author could make
without meaning to (cut whitespace, take a `str` slice instead of a byte
slice, drop NUL, treat a blank aggregate type as none). Each changes the
answer only for an input no server or application sends. The pass rule
counts class (b), so the slice fails.

## Class (b) survivors (these fail the slice)

**E37. The class of a SQLSTATE is taken as a string slice, not a byte
slice.** For a code whose second byte begins a multi-byte character
(`"0é"`, `"aé"`), Go's `pq.ErrorCode.Class` slices bytes and answers false.
The variant returns `Err(SqlStateTooShort)`. Not caught.

```diff
         _ => code
-            .as_bytes()
             .get(..2)
-            .map(|class| class == b"08")
+            .map(|class| class == "08")
             .ok_or(SqlStateTooShort),
```

**E41, E41b, E41c. `server_not_accepting_connections` trims the code before
matching.** For `"57P01 "` Go answers false (its class is 57, not 08) and the
variant answers true. For `"08P01 "` Go answers true and the variant false.
None of the three is caught.

```diff
-    match code {
+    match code.trim_end() {      // E41; E41b trim_start(), E41c trim()
```

**E41d. `is_unreachable` trims the end of the SQLSTATE.** Not caught.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code.trim_end()),
```

**F65. An aggregate type of only whitespace sets no condition.** Go sets
`aggregate_type = $n` for any `Some`. Not caught.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref()
+            .filter(|k| k.is_empty() || !k.trim().is_empty()), args),
```

**F41. NUL is removed from every parameter.** Go passes the value unchanged.
Not caught.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('\0', ""));
```

### Tests needed, one for each family

**Family A: the text of a parameter.** This family is F41 and F65 here,
together with the class (c) F35c, F40b, F40c, F57, F66, F67, N05 and N10
and the bound F42. It needs one property test in `filter_sql/tests.rs`.
Build filters whose five fields are drawn from a seeded generator of
strings: any `char`, including NUL, `\r`, `\n`, `\t`, non-ASCII whitespace,
capitals, `%`, `_`, `/` and `'`, with lengths from 0 to 200 and fields that
are whitespace only. Assert that `values()` is, byte for byte and in Go's
order, the owners (unless one of them is exactly `*`), the namespace if it
is not empty, the aggregate type if it is `Some`, the aggregate IDs, and the
schema types. Assert also that there is one condition for each field that
contributes. Go's `filterConditions` and `placeholders`
(`postgresstore/query_builder.go` at 9bdd029) pass every value to
`args.add` unchanged, so the property is Go's rule. It is not a further
example.

**Family B: the text of a SQLSTATE.** This family is E37, E41, E41b, E41c
and E41d here, with the class (c) N22. It needs one addition to the
generator (`golden/gen/postgres_query_gen_test.go.txt`) for `zzCodes` and
the errors. Each code of the code list goes in bare, with each of `" "`,
`"\t"` and `"\n"` before and after it. Add every string of one and two
characters over the alphabet `0`, `8`, `P`, `a`, `é`, which includes
`"0é"`, `"aé"` and `"é8"`. Record the panics, as `unreachable_panics`
already does.

## Class (c) survivors (they do not fail the slice)

Each of these needs an edit made on purpose: one that adds codes Go does not
name, picks one kind, one field or one character the table lacks, or works
because the test reverses the kinds. All 17 pass the tests. The 13 carried
from the second pass have their diffs in that report (cf15e22) and were
applied again here unchanged.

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
| F66 | owners that are all whitespace set no condition | A |
| F35c | trailing whitespace cut from aggregate IDs only | A |
| F40b | `%` escaped in list values only | A |
| F40c | `_` escaped in the namespace only | A |
| F67 | `\r` cut from both ends of every parameter | A |
| F57 | two spaces in a row become one | A |
| N05 | a trailing `/` cut from the namespace: `Some(filter.namespace.trim_end_matches('/'))` | A |
| N10 | non-ASCII whitespace only trimmed from every parameter: `value.trim_matches(\|c: char\| c.is_whitespace() && !c.is_ascii())` | A |
| N22 | class 08 only when the code holds no space: `Ok(code.starts_with("08") && !code.contains(' '))` after a length guard | B |

**Family C: codes Go does not name.** The generator's code list, and one
error per code, should hold every code of PostgreSQL's error code table,
which is the same set as `errorCodeNames` in lib/pq v1.10.9 `error.go`
(about 260 codes). It should also hold every code `08` followed by three
digits from `000` to `009` and `P00` to `P09`. The table would then refuse
any code added to or left out of a list, not only the samples it has now.

**Family D: kinds by position and in combination.** The generator should
build one error for every subset of the ten kinds (1024). Each goes with
SQLSTATE none, `28P01`, `42P01`, `25006`, `57P01`, `""` and `"8"`, under the
four states of the contexts. The Rust test should run each error with its
kinds in every rotation, not only forward and reversed. That refuses every
"first or last only", "only beside kind X" and "short code with kind set Y"
variant, and the bounds E10b, E32e, E22f, E28e and E40b, all at once.

## Bounds beyond every size the tests use

These do not count. Tests cover a range of sizes below each bound. F20c
(`values.iter().take(25)`) and F42 (`value.chars().take(23)`) were applied
again and still survive. The others (F19c, F19d, F21c, F23c, F23d, F25b,
E10b, E32e, E22f, E28e, E40b, E62, E65) are as listed in the second-pass
report. That code and those tests have not changed since, so I did not run
them again. Family A, with lengths up to 200, and Family D refuse F42 and
the E bounds.

## Equivalent to the code

N12 moves the deadline test after the unreachable kinds and into the
SQLSTATE branch as `Ok(check_deadline || server_not_accepting_connections(code)?)`.
`||` stops at a true deadline before the code is examined, so N12 gives the
code's answer for every input. N12b, the form that examines the code first,
is caught.

## Caught

`conditions`, `lists`, `errors` and `codes` are the four golden table tests.
Other tests are named by their first words.

| Variant | Wrong implementation | Caught by |
| --- | --- | --- |
| N01 | `'` doubled in every parameter | conditions, lists |
| N02 | `\` doubled in every parameter | conditions, lists |
| N03 | `\n` cut from both ends of every parameter | conditions, lists |
| N04 | duplicates removed from every list (first kept) | conditions, lists |
| N06 | a new `QueryArgs` for each filter in `filters_condition` | lists, `given_two_filters_...` |
| N07 | `filters_condition` passes `include_schema_types = false` | lists |
| N08 | wildcard only as the last owner | conditions, lists, `given_the_wildcard_among_owners_...` |
| N09 | owners lower-cased | conditions, lists |
| N11 | empty owner strings dropped | conditions, lists |
| N12b | the deadline examined after the SQLSTATE: `Ok(server_not_accepting_connections(code)? \|\| check_deadline)` | errors, `given_a_sqlstate_shorter_than_two_bytes_then_there_is_no_answer_...` |
| N12c | `Err(SqlStateTooShort)` for a short SQLSTATE before any kind decides | errors, `given_a_sqlstate_shorter_than_two_bytes_then_there_is_no_answer_...` |
| N13 | `caller_ended` ignored | errors, `given_a_deadline_...`, `given_a_sqlstate_shorter_...` |
| N14 | `check_ended` ignored | errors, `given_a_deadline_...` |
| N15 | `ReferenceDown` not an unreachable kind | errors |
| N16 | `NoReply` not an unreachable kind | errors |
| N17 | `BadConnection` not an unreachable kind | errors, `given_an_unreachable_kind_among_others_...` |
| N18 | `UnexpectedEndOfFile` not an unreachable kind | errors |
| N19 | every five-byte code beginning `250` is a write refusal | errors, `given_a_code_one_character_from_a_named_code_...` |
| N20 | every five-byte `42P0x` code but `42P00` is unrecoverable | errors |
| N21 | class 08 as `starts_with("08") && code.is_ascii()` | codes, errors |
| N23 | for a short SQLSTATE, fall back to the `Network` kind | errors, `given_a_sqlstate_shorter_...` |
| N24 | no write refusal beside an unreachable kind | errors |
| N25 | without a SQLSTATE, a deadline counts unless the caller ended | errors |
| N26 | the deadline counts when exactly one context ended | errors, `given_a_deadline_...` |
| N27 | the length guard counts `char`s, not bytes | codes, errors |
| N28 | a short SQLSTATE is unrecoverable | errors, `given_a_sqlstate_shorter_than_two_bytes_then_it_is_recoverable_...` |

## Housekeeping

The worktree `adv-P2` was made at d880b75 from the original tree and is
removed. Only this file in the original tree was written. Nothing was
committed.
