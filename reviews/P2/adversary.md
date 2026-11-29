Commit: 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8
Verdict: fail

# Test adversary, slice P2

Base 90f0b05623aebb918657b48651e979de49fcba3f. Go reference at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

Method: each wrong implementation below was applied on its own to
`crates/gotoes-postgres/src/filter_sql.rs` or `.../error_class.rs` at the
commit, `cargo nextest run -p gotoes-postgres --no-tests=fail` was run, and
for each one the tests accepted, `cargo clippy -p gotoes-postgres
--all-targets --quiet -- -D warnings`. One survivor (F27, formatted with
rustfmt) was also put through `scripts/check full`, which passed; the others
were not. The file was restored after every attempt.

64 attempts: 42 caught by the tests, 1 refused by the lints, 1 found to be
equivalent to the code, 7 with a bound beyond the sizes tested, 13 survivors
that count.

No survivor is class (a). The verdict is fail because the rule fails any
survivor that is not a bound beyond the tested sizes. The survivors come
from four gaps in the golden table:

1. No filter value has an upper-case letter in an owner, namespace,
   aggregate ID or schema type, and none has leading whitespace (F27, F29,
   F30, F31, F05, F04).
2. `malformed_checkpoint` never occurs with another kind (E29, E27).
3. No error has a kind that decides in third place, and no error has two or
   more kinds beside a SQLSTATE (E09, E25, E32).
4. No error has a SQLSTATE shorter than two bytes (E19, E20). Go panics for
   that input, so there is no Go answer to record.

## Survivors that count

### Filter SQL

**F27. The namespace parameter is lower-cased.** Class (c): the edit adds a
call Go does not have. The inputs are realistic (a namespace `Delivery`
would be queried as `delivery` and match nothing).

```diff
-        equals("namespace", namespace, args),
+        equals("namespace", namespace.map(str::to_lowercase).as_deref(), args),
```

Not caught; `scripts/check full` passes. Every namespace in
`golden/postgres_query.json` is lower-case (`delivery`, `payments`, `a%b`,
`*`).

**F29. The values of every list (owners, aggregate IDs, schema types) are
lower-cased.** Class (c), realistic inputs (an upper-case UUID as aggregate
ID, a schema type `QuoteReceived`).

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(&value.to_lowercase())).collect();
```

Not caught. No list value in the golden table has an upper-case letter. The
same edit with `to_uppercase` (F32) is caught.

Test needed for F27 and F29: a row of `zzFilters` in
`golden/gen/postgres_query_gen_test.go.txt` with mixed-case values in all
five fields, for example owners `["Team:North"]`, namespace `Delivery`,
aggregate type `Quote`, aggregate IDs `["Quote-1"]`, schema types
`["QuoteReceived_v1"]`, and the golden file regenerated.

**F30. Leading whitespace is cut from every parameter.** Class (b).

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.trim_start().to_owned());
```

Not caught. `trim()` in the same place (F28) is caught by the owner `"* "`.
No value in the table begins with whitespace.

**F31. The namespace parameter is trimmed.** Class (b).

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.trim()).filter(|namespace| !namespace.is_empty());
```

Not caught.

**F05. A namespace of only whitespace is treated as no namespace.**
Class (b).

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.trim().is_empty());
```

Not caught.

**F04. An owner that is the wildcard after leading whitespace is the
wildcard.** Class (c), and the input (`" *"`) is unrealistic.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner.trim_start() == OWNER_WILDCARD);
```

Not caught. `trim()` (F03) is caught by the owner `"* "`; there is no
`" *"`.

Test needed for F30, F31, F05 and F04: rows of `zzFilters` with owners
`[" *", " a "]`, namespace `" "`, namespace `" delivery "`, and aggregate
IDs and schema types `[" a"]`.

### Error classes

**E29. A malformed checkpoint counts only when it is the error's only
kind.** Class (b): a careless author could write the comparison this way,
but it differs only when the checkpoint error's cause also has a kind (a
decode error that is an `io.ErrUnexpectedEOF`, say).

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if error.kinds == [ErrorKind::MalformedCheckpoint]
```

Not caught.

**E27. A malformed checkpoint with a network error is recoverable.**
Class (c).

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.is_any(&[ErrorKind::Network]))
```

Not caught. In the golden errors `malformed_checkpoint` occurs alone or with
a SQLSTATE, never with another kind.

Test needed for E29 and E27: generator errors that wrap a malformed
checkpoint around `io.ErrUnexpectedEOF` and around a `net.OpError`, or a
hand-written case `kinds(&[UnexpectedEndOfFile, MalformedCheckpoint])`
expecting `Unrecoverable`.

**E09. Only the first two kinds of an error are inspected.** Class (c). The
bound is not beyond the sizes tested (two golden errors have three kinds),
so the exception does not apply.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.iter().take(2).any(|kind| kinds.contains(kind))
```

Not caught. In both three-kind errors the third kind is `network`, which
never decides because an unreachable kind stands before it. "First kind
only" (E07) and "last kind only" (E08) are caught.

Test needed: a hand-written case in `error_class/tests.rs` whose only
deciding kind is third, for example `ErrorFacts { sqlstate: Some("28P01"),
kinds: &[Network, DeadlineExceeded, BadConnection] }` expecting
`is_unreachable(.., false, false)` true, and `kinds(&[Network,
DeadlineExceeded, MalformedCheckpoint])` expecting `Unrecoverable`.

**E25. An unreachable kind does not count beside a deadline once both
contexts have ended.** Class (c).

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(caller_ended && check_ended && error.is_any(&[ErrorKind::DeadlineExceeded]))) {
```

Not caught.

**E32. An unreachable kind does not count beside a deadline and a
SQLSTATE.** Class (c).

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(error.sqlstate.is_some() && error.is_any(&[ErrorKind::DeadlineExceeded]))) {
```

Not caught.

Test needed for E25 and E32: the generator's two joined errors (`a deadline
joined with a bad connection`, `a deadline joined with io.EOF`) joined in
turn with `zzPQ("28P01")`, under the four states of the contexts. Today
those two errors have no SQLSTATE, so the `network` kind gives the same
answer whatever the unreachable kind does.

**E19. A SQLSTATE shorter than two bytes is treated as no SQLSTATE in
`is_unreachable`.** Class (b).

```diff
-    match error.sqlstate {
+    match error.sqlstate.filter(|code| code.len() >= 2) {
```

**E20. An empty SQLSTATE is treated as no SQLSTATE in `is_unreachable`.**
Class (b).

```diff
-    match error.sqlstate {
+    match error.sqlstate.filter(|code| !code.is_empty()) {
```

Neither is caught. They differ from the code for `ErrorFacts { sqlstate:
Some("8"), kinds: &[Network] }` (E19) and `Some("")` (both): the code
answers false, the variants true. The golden errors hold no code shorter
than two bytes; the codes table does (`"8"`, `"0"`, `"5"`, `""`), but only
for `server_not_accepting_connections`. Go's `isUnreachable` panics for
this input (`pq.ErrorCode.Class` slices two bytes), so the table cannot
record an answer. The test for `server_not_accepting_connections` states
the Rust choice for that function; no test states it for `is_unreachable`.

Test needed: a hand-written case beside
`given_a_network_error_with_a_sqlstate_then_the_sqlstate_decides`, with
sqlstate `"8"` and `""` and kinds `[Network]`, once the wanted answer is
settled (Go has none).

## Bounds beyond every size the tests use

These survive and do not count: the tests cover a range of sizes below each
bound.

| Variant | Edit | Sizes tested |
| --- | --- | --- |
| F19 | wildcard looked for among the first three owners: `filter.owners.iter().take(3).any(..)` | wildcard at positions 1, 2 and 3 |
| F20 | at most five values in an `IN` list: `values.iter().take(5)` | lists of 0, 1, 2 and 5 values |
| F21 | at most twelve filters: `filters.iter().take(12)` | lists of 0, 1, 2, 3, 5 and 12 filters |
| F22 | placeholder number wraps after 26: `(self.values.len() - 1) % 26 + 1` | parameters 1 to 26 |
| F23 | placeholder number modulo 100: `self.values.len() % 100` | parameters 1 to 26 |
| F25 | more than twelve filters, all empty, give no condition | lists up to 12 filters |
| E10 | only the first three kinds inspected: `self.kinds.iter().take(3)` | errors of 0 to 3 kinds |

F20's bound is low for a store: more than five aggregate IDs in one filter
is an ordinary query. A row with twenty or more values would move it out of
reach of a careless limit.

## Equivalent to the code

E14, "a lone deadline kind without a SQLSTATE returns `check_deadline`",
passes and gives the same answer as the code for every input. It is not a
wrong implementation.

## Refused by the lints

E21, write refusal as `code == "42501" || code.starts_with("2500") &&
code.ends_with('6')` in place of `has_code(&WRITE_REFUSAL_CODES)`: the tests
pass, clippy refuses it (`constant WRITE_REFUSAL_CODES is never used`). The
edit is contrived and differs only for six-byte codes such as `250016`.

## Caught

`conditions` is
`given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos`,
`lists` is
`given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`,
`errors` is `given_each_error_when_classed_then_the_three_answers_are_gos`,
`codes` is
`given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos`.

| Variant | Wrong implementation | Caught by |
| --- | --- | --- |
| F01 | wildcard only when it is the first owner: `filter.owners.first().is_some_and(..)` | conditions, lists, `given_the_wildcard_among_owners_...` |
| F02 | wildcard as a substring: `owner.contains(OWNER_WILDCARD)` | conditions, lists |
| F03 | wildcard after `trim()` | conditions, lists |
| F06 | an empty aggregate type sets no condition | conditions, lists |
| F07 | list values sorted before binding | conditions, lists |
| F08 | consecutive equal values dropped (`dedup`) | conditions, lists |
| F09 | empty values skipped | conditions, lists |
| F10 | `QueryArgs::add` returns the placeholder of an equal earlier value | conditions, lists |
| F11 | `TRUE` branches dropped when another filter has conditions | lists |
| F12 | equal branches written once | lists |
| F13 | any empty filter makes the whole condition `(TRUE)` with no parameters | lists |
| F14 | `include_schema_types` ignored | conditions |
| F15 | a wildcard owner clears every condition of the filter | conditions, lists, `given_the_wildcard_among_owners_...` |
| F16 | `*` as namespace sets no condition | conditions, lists |
| F17 | `*` among aggregate IDs sets no condition | conditions, lists |
| F18 | `*` among schema types sets no condition | conditions, lists |
| F24 | `TRUE` only for `Filter::default()` | lists |
| F26 | owners that are all empty strings set no condition | conditions, lists |
| F28 | every parameter trimmed | conditions, lists |
| F32 | list values upper-cased | conditions, lists, `given_two_filters_...` |
| E01 | codes compared ignoring case | errors, `given_a_code_one_character_from_a_named_code_...` |
| E02 | code trimmed before comparing | errors |
| E03 | `08P01` recognised ignoring case | codes, errors |
| E04 | class 08 only for five-byte codes | codes, errors |
| E05 | a SQLSTATE decides before the unreachable kinds | errors |
| E06 | a malformed checkpoint counts only without a SQLSTATE | errors |
| E07 | only the first kind inspected | errors |
| E08 | only the last kind inspected | errors, `given_a_deadline_...` |
| E11 | deadline counts when the contexts differ (`check_ended != caller_ended`) | errors, `given_a_deadline_...` |
| E12 | an ended check counts without a deadline kind | errors, `given_a_network_error_with_a_sqlstate_...` |
| E13 | a deadline with an ended caller returns false at once | errors |
| E15 | a network kind counts beside a SQLSTATE | errors, `given_a_deadline_...`, `given_a_network_error_with_a_sqlstate_...` |
| E16 | every `08P..` code is the protocol violation | codes, errors |
| E17 | `08` found anywhere in the code | codes, errors |
| E18 | every `57P0.` code counts | codes, errors |
| E22 | no write refusal for a malformed checkpoint | errors |
| E23 | `ConnectionRefused` removed from the unreachable kinds | errors |
| E24 | `ConnectionReset` removed from the unreachable kinds | errors |
| E26 | a malformed checkpoint with a write-refusal code is recoverable | errors |
| E28 | a missing table with an unreachable kind is recoverable | errors |
| E30 | write refusal only for an error with no kinds | errors |
| E31 | missing table only for an error with no kinds | errors |

## Housekeeping

The worktree I was started in was at 7d27cbc; I detached it at 895257a as
instructed. Every edited source file is restored. The worktree is the one
the harness made for this run; I did not create another and have not
removed it.
