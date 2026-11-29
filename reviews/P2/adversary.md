Commit: 8a4326674174b5dd8d9124ce65cd85a904636c3a
Verdict: fail

# Test adversary, slice P2 (second pass)

The slice is 895257a and 8a43266 on base
90f0b05623aebb918657b48651e979de49fcba3f. Go reference at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. This report replaces the one on
895257a.

Method: each wrong implementation below was applied on its own to
`crates/gotoes-postgres/src/filter_sql.rs` or `.../error_class.rs` at the
commit and `cargo nextest run -p gotoes-postgres --no-tests=fail
--no-fail-fast` was run. Every survivor that counts was then formatted with
`cargo fmt` and put through `scripts/check full`; all 21 passed it (exit
code 0). The file was restored after every attempt.

215 attempts: 176 caught by the tests, 3 found to be equivalent to the
code, 15 with a bound beyond the sizes tested, 21 survivors that count.

No survivor is class (a). I found no wrong implementation that a careless
author could plausibly write and that changes a result for an input an
application will send. The verdict is fail only because the rule fails any
survivor that is not a bound beyond the tested sizes; the 21 are class (b)
or (c).

Every one of the 13 survivors of the first report is now caught (F27, F29,
F30, F31, F05, F04, E29, E27, E09, E25, E32, E19, E20), by the new rows of
the golden table and by the three new hand-written tests.

The survivors of this pass come from six gaps:

1. No SQLSTATE in the table splits a multi-byte character at its second
   byte (E37).
2. No SQLSTATE in the table is a code Go names with whitespace before or
   after it, other than `42P01` (E41, E41b, E41c, E41d).
3. The codes are samples of PostgreSQL's table, not the whole table (E42i,
   E43e, E44b, E45c).
4. A kind in the middle of three or more is tested only for the unreachable
   kinds and the deadline; `malformed_checkpoint` and `network` are always
   first or last (E10d, E10e). `malformed_checkpoint` never occurs with
   `bad_connection`, `no_reply`, `reference_down`, `end_of_file` or
   `connection_refused` (E27e). A short SQLSTATE never occurs with a
   deadline and no network kind (E66).
5. No aggregate type or owner is only whitespace, and no aggregate ID ends
   in whitespace (F65, F66, F35c).
6. Characters absent from a field: `%` in a list value, `_` in a namespace,
   NUL, a carriage return, two spaces in a row (F40b, F40c, F41, F67, F57).

## Survivors that count

The diffs are as `cargo fmt` leaves them.

### Error classes

**E37. The class of a SQLSTATE is taken as a string slice, not a byte
slice.** Class (b): a careless author could write `code.get(..2)`; the
result differs only for a code whose second byte begins a multi-byte
character (`"0é"`, `"aé"`), which no server sends. Go's
`pq.ErrorCode.Class` slices bytes and answers false; the variant returns
`SqlStateTooShort`.

```diff
         _ => code
-            .as_bytes()
             .get(..2)
-            .map(|class| class == b"08")
+            .map(|class| class == "08")
             .ok_or(SqlStateTooShort),
```

Not caught. The table has `"é"` and `"08é"`, where a character ends at
byte 2. Test needed: `"0é"` among the generator's codes and errors.

**E41, E41b, E41c. `server_not_accepting_connections` trims the code
before matching the named codes.** Class (b): trimming is a plausible
careless edit; a server sends five characters with no whitespace.

```diff
-    match code {
+    match code.trim_end() {
```

```diff
-    match code {
+    match code.trim_start() {
```

```diff
-    match code {
+    match code.trim() {
```

None is caught. For `"57P01 "` Go answers false (class 57) and the variant
true; for `"08P01 "` Go answers true (class 08) and the variant false.

**E41d. `is_unreachable` trims the end of the SQLSTATE.** Class (b).

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code.trim_end()),
```

Not caught. The only codes in the table with whitespace are `" 08006"`,
`" 42P01"` and `"42P01 "`.

Test needed for E41 to E41d: `"57P01 "`, `" 57P01"`, `"53300 "`,
`" 53300"`, `"08P01 "` and `" 08P01"` among the generator's codes and
errors.

**E42i. Four more codes mean the server is not accepting connections.**
Class (c): the edit adds codes Go does not name. The codes are real
(`55P02`, `F0001`, `0Z000`, and `25P04`, PostgreSQL 17's
`transaction_timeout`).

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "55P02" | "F0001" | "25P04" | "0Z000" => Ok(true),
```

**E43e. Three more class 08 codes are treated as the protocol violation.**
Class (c). PostgreSQL defines none of the three.

```diff
-        "08P01" => Ok(false),
+        "08P01" | "08002" | "08005" | "08008" => Ok(false),
```

**E44b. `25P04` is a write refusal.** Class (c).

```diff
-const WRITE_REFUSAL_CODES: [&str; 2] = ["25006", "42501"];
+const WRITE_REFUSAL_CODES: [&str; 3] = ["25006", "42501", "25P04"];
```

**E45c. `42704` (`undefined_object`) is unrecoverable.** Class (c).

```diff
-const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];
+const UNRECOVERABLE_READER_CODES: [&str; 2] = ["42P01", "42704"];
```

None of the four is caught. The same edits with codes the table holds are
caught (E42 to E42h, E43, E43c, E43d, E44, E44c, E44d, E45, E45b, E45d,
E45e). Test needed: every code of PostgreSQL's error code table (Appendix
A, about 260 codes) among the generator's codes, in place of samples of
each class, and every `08xxx` code with a digit in the last place.

**E10d. A malformed checkpoint counts only as the first or the last
kind.** Class (c).

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.kinds.first() == Some(&ErrorKind::MalformedCheckpoint)
+        || error.kinds.last() == Some(&ErrorKind::MalformedCheckpoint))
```

**E10e. Without a SQLSTATE, a network kind counts only as the first or the
last kind.** Class (c).

```diff
-        None => Ok(error.is_any(&[ErrorKind::Network])),
+        None => Ok(error.kinds.first() == Some(&ErrorKind::Network)
+            || error.kinds.last() == Some(&ErrorKind::Network)),
```

Neither is caught. The golden test runs each error's kinds as written and
reversed, and in every error of three or more kinds `malformed_checkpoint`
is first and `network` last. The same edit to `is_any` (E10c) and to the
deadline (E10f) is caught. Test needed: hand-written cases
`kinds(&[Network, MalformedCheckpoint, DeadlineExceeded])` expecting
`Unrecoverable`, and `kinds(&[MalformedCheckpoint, Network,
DeadlineExceeded])` expecting `is_unreachable(.., false, false)` to be
`Ok(true)`; or the golden test run over every rotation of the kinds.

**E27e. A malformed checkpoint with a bad connection is recoverable.**
Class (c).

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint])
+        && !error.is_any(&[ErrorKind::BadConnection]))
```

Not caught. The same edit with `Network`, `DeadlineExceeded`,
`ConnectionReset` or any unreachable kind (E27, E27b, E27c, E27d) is
caught. Test needed: `given_a_malformed_checkpoint_with_other_kinds_...`
run over each of the nine other kinds beside `MalformedCheckpoint`.

**E66. A short SQLSTATE with a deadline and no network kind answers false
where Go panics.** Class (c).

```diff
     match error.sqlstate {
+        Some(code)
+            if code.len() < 2
+                && error.kinds.contains(&ErrorKind::DeadlineExceeded)
+                && !error.kinds.contains(&ErrorKind::Network) =>
+        {
+            Ok(false)
+        }
         Some(code) => server_not_accepting_connections(code),
```

Not caught. Every short SQLSTATE with a deadline also has `network`. Test
needed: `(&[DeadlineExceeded], true, true, Err(SqlStateTooShort))` and
`(&[DeadlineExceeded], false, false, Err(SqlStateTooShort))` in
`given_a_sqlstate_shorter_than_two_bytes_...`.

### Filter SQL

**F65. An aggregate type of only whitespace sets no condition.**
Class (b).

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals(
+            "aggregate_type",
+            filter
+                .aggregate_type
+                .as_deref()
+                .filter(|kind| kind.is_empty() || !kind.trim().is_empty()),
+            args,
+        ),
```

Not caught. The same rule for the namespace (F05) is caught by the
namespace `" "`; no aggregate type in the table is only whitespace.

**F66. Owners that are all whitespace set no condition.** Class (c), and
the input is unrealistic.

```diff
-    let owners: &[String] = if every_owner { &[] } else { &filter.owners };
+    let owners: &[String] = if every_owner
+        || (!filter.owners.is_empty()
+            && filter
+                .owners
+                .iter()
+                .all(|o| !o.is_empty() && o.trim().is_empty()))
+    {
+        &[]
+    } else {
+        &filter.owners
+    };
```

**F35c. Trailing whitespace is cut from aggregate IDs.** Class (c), and
the input is unrealistic.

```diff
-        is_one_of("aggregate_id", &filter.aggregate_ids, args),
+        is_one_of(
+            "aggregate_id",
+            &filter
+                .aggregate_ids
+                .iter()
+                .map(|id| id.trim_end().to_owned())
+                .collect::<Vec<_>>(),
+            args,
+        ),
```

Not caught. `trim_end` on every list (F35) and on every parameter (F30b)
is caught; aggregate IDs are the one field with no value that ends in
whitespace (`" a"` and `"\tb"` begin with it).

Test needed for F65, F66 and F35c: rows of `zzFilters` with aggregate type
`" "`, owners `[" "]` and aggregate IDs `["a "]`.

**F40b. `%` is escaped in list values.** Class (c).

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values
+        .iter()
+        .map(|value| args.add(&value.replace('%', "\\%")))
+        .collect();
```

**F40c. `_` is escaped in the namespace.** Class (c). The input is
realistic: a namespace `delivery_quotes` would be queried as
`delivery\_quotes` and match nothing.

```diff
-        equals("namespace", namespace, args),
+        equals(
+            "namespace",
+            namespace.map(|n| n.replace('_', "\\_")).as_deref(),
+            args,
+        ),
```

Neither is caught. `%` occurs only in the namespace `a%b`, `_` only in
schema types; the same escapes on every parameter (F40, F40d) are caught.

**F41. NUL is removed from every parameter.** Class (b): PostgreSQL text
cannot hold NUL.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('\0', ""));
```

**F67. Carriage returns are cut from both ends of every parameter.**
Class (c).

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.trim_matches('\r').to_owned());
```

**F57. Two spaces in a row become one.** Class (c).

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace("  ", " "));
```

None is caught. Test needed for F40b, F40c, F41, F67 and F57: one row of
`zzFilters` whose five fields each hold the same awkward text, for example
`"a_b%c  d\r"` (and `"\x00"` if Go's answer for it is wanted), so that no
field lacks a character another field has.

## Bounds beyond every size the tests use

These survive and do not count: the tests cover a range of sizes below each
bound.

| Variant | Edit | Sizes tested |
| --- | --- | --- |
| F19c | wildcard looked for among the first 25 owners: `filter.owners.iter().take(25).any(..)` | wildcard at positions 1, 2, 3 and 25 (`take(24)`, F19b, is caught) |
| F19d | wildcard ignored among more than 25 owners: `filter.owners.len() <= 25 && ..` | owner lists of 0 to 5 and 25 |
| F20c | at most 25 values in an `IN` list: `values.iter().take(25)` | lists of 0, 1, 2, 5 and 25 values (`take(24)`, F20b, is caught) |
| F21c | at most 40 filters: `filters.iter().take(40)` | lists of 0, 1, 2, 3, 5, 12, 30 and 40 filters (`take(39)`, F21b, is caught) |
| F23c | placeholder number wraps after 200: `(self.values.len() - 1) % 200 + 1` | parameters 1 to 200 (wrap after 199, F23b, is caught) |
| F23d | placeholder number stops at 255: `u8::try_from(self.values.len()).unwrap_or(u8::MAX)` | parameters 1 to 200 |
| F25b | more than 30 filters, all empty, give no condition | 30 empty filters |
| F42 | each parameter cut to 23 characters: `value.chars().take(23).collect()` | values of 0 to 8, 10, 11, 17 and 23 characters (`take(22)`, F42b, is caught) |
| E10b | only the first four kinds inspected: `self.kinds.iter().take(4)` | errors of 0 to 4 kinds (`take(3)`, E10, is caught) |
| E32e | unreachable kinds count only among fewer than five kinds | errors of 0 to 4 kinds |
| E22f | write refusal only with fewer than three kinds: `error.kinds.len() < 3 && ..` | write-refusal codes with 0, 1 and 2 kinds (`< 2`, E22e, is caught) |
| E28e | missing table unrecoverable only with fewer than three kinds | `42P01` with 0, 1 and 2 kinds (`< 2`, E28d, is caught) |
| E40b | a short SQLSTATE with more than two kinds answers false | short SQLSTATEs with 0, 1 and 2 kinds |
| E62 | `is_unreachable` answers false for a SQLSTATE longer than six bytes | SQLSTATEs of 0 to 6 bytes |
| E65 | `server_not_accepting_connections` answers false for a code longer than six bytes | codes of 0 to 6 bytes |

F42's bound is low for a store: a UUID as aggregate ID has 36 characters. A
row with values of 40 or more characters would move it out of reach of a
careless limit.

## Equivalent to the code

These pass and give the code's answer for every input. They are not wrong
implementations.

- E43b, `"08P01" | "0A000" => Ok(false)`: `0A000` is not class 08.
- E46e, without a SQLSTATE answer true unless every kind is
  `MalformedCheckpoint` or `DeadlineExceeded`: by that line no unreachable
  kind is left, so the only other kind is `Network`.
- E60, `has_code` requires five bytes: every named code has five.

## Caught

`conditions` is
`given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos`,
`lists` is
`given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos`,
`errors` is `given_each_error_when_classed_then_the_three_answers_are_gos`,
`codes` is
`given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos`.
Other tests are named by their first words. Each row gives the lines the
edit removed (`-`) and added (`+`); the file is `filter_sql.rs` for F and
`error_class.rs` for E.

**F01.** Caught by lists, conditions, `given_the_wildcard_among_owners_then_no_...`.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.first().is_some_and(|owner| owner == OWNER_WILDCARD);
```

**F02.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner.contains(OWNER_WILDCARD));
```

**F03.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner.trim() == OWNER_WILDCARD);
```

**F04.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner.trim_start() == OWNER_WILDCARD);
```

**F04b.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner.trim_end() == OWNER_WILDCARD);
```

**F05.** Caught by lists, conditions.

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.trim().is_empty());
```

**F06.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().filter(|kind| !kind.is_empty()), args),
```

**F07.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let mut sorted = values.to_vec();
+    sorted.sort();
+    let placeholders: Vec<String> = sorted.iter().map(|value| args.add(value)).collect();
```

**F08.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let mut unique = values.to_vec();
+    unique.dedup();
+    let placeholders: Vec<String> = unique.iter().map(|value| args.add(value)).collect();
```

**F09.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().filter(|value| !value.is_empty()).map(|value| args.add(value)).collect();
```

**F10.** Caught by lists, conditions.

```diff
+        if let Some(at) = self.values.iter().position(|held| held == value) {
+            return format!("${}", at + 1);
+        }
```

**F11.** Caught by lists.

```diff
-    (Some(format!("({})", branches.join(" OR "))), args)
+    let kept: Vec<String> = if branches.iter().any(|b| b != "TRUE") { branches.into_iter().filter(|b| b != "TRUE").collect() } else { branches };
+    (Some(format!("({})", kept.join(" OR "))), args)
```

**F12.** Caught by lists.

```diff
+    let mut branches = branches;
+    branches.dedup();
```

**F13.** Caught by lists.

```diff
+    if branches.iter().any(|b| b == "TRUE") {
+        return (Some("(TRUE)".to_owned()), QueryArgs::default());
+    }
```

**F14.** Caught by conditions.

```diff
-    let schema_types: &[String] = if include_schema_types {
+    let schema_types: &[String] = if include_schema_types || true {
```

**F14b.** Caught by lists.

```diff
-            |filter| match filter_conditions(filter, true, &mut args).join(" AND ") {
+            |filter| match filter_conditions(filter, false, &mut args).join(" AND ") {
```

**F15.** Caught by lists, conditions, `given_the_wildcard_among_owners_then_no_...`.

```diff
+    if every_owner {
+        return Vec::new();
+    }
```

**F16.** Caught by lists, conditions.

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty() && *namespace != OWNER_WILDCARD);
```

**F17.** Caught by lists, conditions.

```diff
-        is_one_of("aggregate_id", &filter.aggregate_ids, args),
+        is_one_of("aggregate_id", if filter.aggregate_ids.iter().any(|id| id == OWNER_WILDCARD) { &[] } else { &filter.aggregate_ids }, args),
```

**F18.** Caught by lists, conditions.

```diff
-        is_one_of("schema_type", schema_types, args),
+        is_one_of("schema_type", if schema_types.iter().any(|id| id == OWNER_WILDCARD) { &[] } else { schema_types }, args),
```

**F18b.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().filter(|kind| *kind != OWNER_WILDCARD), args),
```

**F19.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().take(3).any(|owner| owner == OWNER_WILDCARD);
```

**F19b.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().take(24).any(|owner| owner == OWNER_WILDCARD);
```

**F20.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().take(5).map(|value| args.add(value)).collect();
```

**F20b.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().take(24).map(|value| args.add(value)).collect();
```

**F21.** Caught by lists.

```diff
+        .take(12)
```

**F21b.** Caught by lists.

```diff
+        .take(39)
```

**F22.** Caught by lists, conditions.

```diff
-        format!("${}", self.values.len())
+        format!("${}", (self.values.len() - 1) % 26 + 1)
```

**F23.** Caught by lists.

```diff
-        format!("${}", self.values.len())
+        format!("${}", self.values.len() % 100)
```

**F23b.** Caught by lists.

```diff
-        format!("${}", self.values.len())
+        format!("${}", (self.values.len() - 1) % 199 + 1)
```

**F24.** Caught by lists.

```diff
-                none if none.is_empty() => "TRUE".to_owned(),
+                none if none.is_empty() && *filter == Filter::default() => "TRUE".to_owned(),
```

**F25.** Caught by lists.

```diff
-    if filters.is_empty() {
+    if filters.is_empty() || (filters.len() > 12 && filters.iter().all(|f| *f == Filter::default())) {
```

**F26.** Caught by lists, conditions.

```diff
-    let owners: &[String] = if every_owner { &[] } else { &filter.owners };
+    let owners: &[String] = if every_owner || filter.owners.iter().all(String::is_empty) { &[] } else { &filter.owners };
```

**F27.** Caught by lists, conditions.

```diff
-        equals("namespace", namespace, args),
+        equals("namespace", namespace.map(str::to_lowercase).as_deref(), args),
```

**F28.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.trim().to_owned());
```

**F29.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(&value.to_lowercase())).collect();
```

**F30.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.trim_start().to_owned());
```

**F30b.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.trim_end().to_owned());
```

**F31.** Caught by lists, conditions.

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.trim()).filter(|namespace| !namespace.is_empty());
```

**F31b.** Caught by lists, conditions.

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.trim_start()).filter(|namespace| !namespace.is_empty());
```

**F31c.** Caught by lists, conditions.

```diff
-    let namespace = Some(filter.namespace.as_str()).filter(|namespace| !namespace.is_empty());
+    let namespace = Some(filter.namespace.trim_end()).filter(|namespace| !namespace.is_empty());
```

**F32.** Caught by lists, conditions, `given_two_filters_then_they_are_joined_...`.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(&value.to_uppercase())).collect();
```

**F33.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().map(str::to_lowercase).as_deref(), args),
```

**F34.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().map(str::trim), args),
```

**F34b.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().map(str::trim_start), args),
```

**F34c.** Caught by lists, conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().map(str::trim_end), args),
```

**F35.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(value.trim_end())).collect();
```

**F35b.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(value.trim_start())).collect();
```

**F35d.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let placeholders: Vec<String> = values.iter().map(|value| args.add(value.trim_end_matches(' '))).collect();
```

**F36.** Caught by lists, conditions.

```diff
-    let owners: &[String] = if every_owner { &[] } else { &filter.owners };
+    let owners: &[String] = if every_owner || filter.owners.iter().any(String::is_empty) { &[] } else { &filter.owners };
```

**F37.** Caught by lists, conditions, `given_two_filters_then_they_are_joined_...`.

```diff
-        is_one_of("aggregate_id", &filter.aggregate_ids, args),
+        is_one_of("aggregate_id", if filter.aggregate_type.is_some() { &filter.aggregate_ids } else { &[] }, args),
```

**F38.** Caught by lists, conditions.

```diff
-    let schema_types: &[String] = if include_schema_types {
+    let schema_types: &[String] = if include_schema_types && !every_owner {
```

**F39.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('\'', "''"));
```

**F40.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('%', "\\%"));
```

**F40d.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('_', "\\_"));
```

**F42b.** Caught by lists.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.chars().take(22).collect());
```

**F43.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.chars().filter(|c| !c.is_control()).collect());
```

**F44.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.chars().filter(char::is_ascii).collect());
```

**F45.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('\\', "\\\\"));
```

**F46.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.replace('"', ""));
```

**F47.** Caught by lists, conditions.

```diff
-    let placeholders: Vec<String> = values.iter().map(|value| args.add(value)).collect();
+    let mut seen = std::collections::BTreeSet::new();
+    let placeholders: Vec<String> = values.iter().filter(|value| seen.insert(value.as_str())).map(|value| args.add(value)).collect();
```

**F48.** Caught by lists, conditions, `given_two_filters_then_they_are_joined_...`.

```diff
+    if let [only] = placeholders.as_slice() {
+        return Some(format!("{column} = {only}"));
+    }
```

**F49.** Caught by lists, `given_no_filters_then_there_is_no_...`.

```diff
+    if let [only] = branches.as_slice() {
+        return (Some(only.clone()), args);
+    }
```

**F50.** Caught by lists, `given_two_filters_then_they_are_joined_...`.

```diff
+                many if many.contains(" AND ") && filters.len() > 1 => format!("({many})"),
```

**F51.** Caught by lists, conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD || owner == "**");
```

**F52.** Caught by lists, conditions, `given_the_wildcard_among_owners_then_no_...`.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.iter().all(|owner| owner == OWNER_WILDCARD) && !filter.owners.is_empty();
```

**F53.** Caught by lists, conditions, `given_the_wildcard_among_owners_then_no_...`.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = filter.owners.last().is_some_and(|owner| owner == OWNER_WILDCARD);
```

**F54.** Caught by lists, conditions, `given_the_wildcard_among_owners_then_no_...`.

```diff
-    let owners: &[String] = if every_owner { &[] } else { &filter.owners };
+    let kept: Vec<String> = filter.owners.iter().filter(|owner| *owner != OWNER_WILDCARD).cloned().collect();
+    let owners: &[String] = &kept;
```

**F55.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.to_lowercase());
```

**F56.** Caught by lists, conditions.

```diff
-        self.values.push(value.to_owned());
+        self.values.push(value.split_whitespace().collect::<Vec<_>>().join(" "));
```

**E01.** Caught by `given_a_code_one_character_from_a_...`, errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.iter().any(|code| code.eq_ignore_ascii_case(sqlstate)))
```

**E02.** Caught by errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.contains(&sqlstate.trim()))
```

**E02b.** Caught by errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.contains(&sqlstate.trim_start()))
```

**E02c.** Caught by errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.contains(&sqlstate.trim_end()))
```

**E02d.** Caught by `given_a_code_one_character_from_a_...`, errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.iter().any(|code| sqlstate.starts_with(code)))
```

**E02e.** Caught by `given_a_code_one_character_from_a_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.iter().any(|code| code.starts_with(sqlstate)))
```

**E02f.** Caught by errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.iter().any(|code| sqlstate.ends_with(code)))
```

**E02g.** Caught by `given_a_code_one_character_from_a_...`, errors.

```diff
-            .is_some_and(|sqlstate| codes.contains(&sqlstate))
+            .is_some_and(|sqlstate| codes.iter().any(|code| sqlstate.contains(code)))
```

**E03.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        violation if violation.eq_ignore_ascii_case("08P01") => Ok(false),
```

**E03b.** Caught by codes, errors.

```diff
-    match code {
+    match code.to_ascii_uppercase().as_str() {
```

**E04.** Caught by codes, errors.

```diff
-        _ => code
-            .as_bytes()
-            .get(..2)
-            .map(|class| class == b"08")
-            .ok_or(SqlStateTooShort),
+        _ if code.len() < 2 => Err(SqlStateTooShort),
+        _ => Ok(code.len() == 5 && code.starts_with("08")),
```

**E05.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline {
+        return Ok(true);
+    }
+    if error.sqlstate.is_none() && error.is_any(&UNREACHABLE_KINDS) {
```

**E06.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && error.sqlstate.is_none())
```

**E07.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.first().is_some_and(|kind| kinds.contains(kind))
```

**E08.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_malformed_checkpoint_with_other_kinds_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.last().is_some_and(|kind| kinds.contains(kind))
```

**E09.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.iter().take(2).any(|kind| kinds.contains(kind))
```

**E10.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.iter().take(3).any(|kind| kinds.contains(kind))
```

**E10c.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-        self.kinds.iter().any(|kind| kinds.contains(kind))
+        self.kinds.first().is_some_and(|kind| kinds.contains(kind)) || self.kinds.last().is_some_and(|kind| kinds.contains(kind))
```

**E10f.** Caught by errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        (error.kinds.first() == Some(&ErrorKind::DeadlineExceeded) || error.kinds.last() == Some(&ErrorKind::DeadlineExceeded)) && check_ended && !caller_ended;
```

**E11.** Caught by `given_a_deadline_then_it_is_unreachable_...`, errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended != caller_ended;
```

**E12.** Caught by `given_a_network_error_with_a_sqlstate_...`, errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        check_ended && !caller_ended;
```

**E12b.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended;
```

**E12c.** Caught by `given_a_deadline_then_it_is_unreachable_...`, errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && !caller_ended;
```

**E12d.** Caught by errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && (!caller_ended || error.sqlstate.is_none());
```

**E12e.** Caught by errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && (!caller_ended || !error.kinds.contains(&ErrorKind::Network));
```

**E12f.** Caught by errors.

```diff
-        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended;
+        error.is_any(&[ErrorKind::DeadlineExceeded]) && check_ended && !caller_ended && !error.is_any(&[ErrorKind::MalformedCheckpoint]);
```

**E13.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
+    if error.is_any(&[ErrorKind::DeadlineExceeded]) && caller_ended {
+        return Ok(false);
+    }
```

**E15.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_network_error_with_a_sqlstate_...`, errors.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code).map(|answer| answer || error.is_any(&[ErrorKind::Network])),
```

**E16.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        violation if violation.starts_with("08P") => Ok(false),
```

**E16b.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        violation if violation.starts_with("08P01") => Ok(false),
```

**E17.** Caught by codes, errors.

```diff
-        _ => code
-            .as_bytes()
-            .get(..2)
-            .map(|class| class == b"08")
-            .ok_or(SqlStateTooShort),
+        _ if code.len() < 2 => Err(SqlStateTooShort),
+        _ => Ok(code.contains("08")),
```

**E18.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" => Ok(true),
+        named if named.len() == 5 && named.starts_with("57P0") => Ok(true),
```

**E18b.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" => Ok(true),
+        named if ["57P01", "57P02", "57P03"].iter().any(|n| named.starts_with(n)) => Ok(true),
```

**E19.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-    match error.sqlstate {
+    match error.sqlstate.filter(|code| code.len() >= 2) {
```

**E20.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-    match error.sqlstate {
+    match error.sqlstate.filter(|code| !code.is_empty()) {
```

**E22.** Caught by errors.

```diff
-    error.has_code(&WRITE_REFUSAL_CODES)
+    !error.is_any(&[ErrorKind::MalformedCheckpoint]) && error.has_code(&WRITE_REFUSAL_CODES)
```

**E22b.** Caught by errors.

```diff
-    error.has_code(&WRITE_REFUSAL_CODES)
+    !error.is_any(&UNREACHABLE_KINDS) && error.has_code(&WRITE_REFUSAL_CODES)
```

**E22c.** Caught by errors.

```diff
-    error.has_code(&WRITE_REFUSAL_CODES)
+    !error.is_any(&[ErrorKind::DeadlineExceeded]) && error.has_code(&WRITE_REFUSAL_CODES)
```

**E22d.** Caught by errors.

```diff
-    error.has_code(&WRITE_REFUSAL_CODES)
+    !error.is_any(&[ErrorKind::Network]) && error.has_code(&WRITE_REFUSAL_CODES)
```

**E22e.** Caught by errors.

```diff
-    error.has_code(&WRITE_REFUSAL_CODES)
+    error.kinds.len() < 2 && error.has_code(&WRITE_REFUSAL_CODES)
```

**E25.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(caller_ended && check_ended && error.is_any(&[ErrorKind::DeadlineExceeded]))) {
```

**E26.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.has_code(&WRITE_REFUSAL_CODES))
```

**E27.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.is_any(&[ErrorKind::Network]))
```

**E27b.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.is_any(&UNREACHABLE_KINDS))
```

**E27c.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.is_any(&[ErrorKind::DeadlineExceeded]))
```

**E27d.** Caught by errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if (error.is_any(&[ErrorKind::MalformedCheckpoint]) && !error.is_any(&[ErrorKind::ConnectionReset]))
```

**E28.** Caught by errors.

```diff
-        || error.has_code(&UNRECOVERABLE_READER_CODES)
+        || (error.has_code(&UNRECOVERABLE_READER_CODES) && !error.is_any(&UNREACHABLE_KINDS))
```

**E28b.** Caught by errors.

```diff
-        || error.has_code(&UNRECOVERABLE_READER_CODES)
+        || (error.has_code(&UNRECOVERABLE_READER_CODES) && !error.is_any(&[ErrorKind::Network]))
```

**E28c.** Caught by errors.

```diff
-        || error.has_code(&UNRECOVERABLE_READER_CODES)
+        || (error.has_code(&UNRECOVERABLE_READER_CODES) && !error.is_any(&[ErrorKind::DeadlineExceeded]))
```

**E28d.** Caught by errors.

```diff
-        || error.has_code(&UNRECOVERABLE_READER_CODES)
+        || (error.has_code(&UNRECOVERABLE_READER_CODES) && error.kinds.len() < 2)
```

**E29.** Caught by `given_a_malformed_checkpoint_with_other_kinds_...`, errors.

```diff
-    if error.is_any(&[ErrorKind::MalformedCheckpoint])
+    if error.kinds == [ErrorKind::MalformedCheckpoint]
```

**E32.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(error.sqlstate.is_some() && error.is_any(&[ErrorKind::DeadlineExceeded]))) {
```

**E32b.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !error.is_any(&[ErrorKind::MalformedCheckpoint])) {
```

**E32c.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(error.sqlstate.is_some() && error.is_any(&[ErrorKind::MalformedCheckpoint]))) {
```

**E32d.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && !(error.sqlstate.is_some_and(|c| c.len() < 2))) {
```

**E32f.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    if check_deadline || error.is_any(&UNREACHABLE_KINDS) {
+    if check_deadline || (error.is_any(&UNREACHABLE_KINDS) && error.kinds.len() < 4) {
```

**E33.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, codes, errors.

```diff
-        _ => code
-            .as_bytes()
-            .get(..2)
-            .map(|class| class == b"08")
-            .ok_or(SqlStateTooShort),
+        _ => Ok(code.as_bytes().get(..2).is_some_and(|class| class == b"08")),
```

**E34.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
+    if error.sqlstate.is_some_and(|code| code.len() < 2) {
+        return Err(SqlStateTooShort);
+    }
```

**E35.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, codes, errors.

```diff
-        _ => code
-            .as_bytes()
-            .get(..2)
-            .map(|class| class == b"08")
-            .ok_or(SqlStateTooShort),
+        _ if code.is_empty() => Err(SqlStateTooShort),
+        _ => Ok(code.starts_with("08")),
```

**E36.** Caught by codes, errors.

```diff
-        _ => code
-            .as_bytes()
-            .get(..2)
-            .map(|class| class == b"08")
-            .ok_or(SqlStateTooShort),
+        _ if code.chars().count() < 2 => Err(SqlStateTooShort),
+        _ => Ok(code.starts_with("08")),
```

**E38.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
+        Some(code) if code.len() < 2 && error.is_any(&[ErrorKind::Network]) => Ok(true),
```

**E39.** Caught by errors.

```diff
+        Some(code) if code.len() < 2 && error.is_any(&[ErrorKind::MalformedCheckpoint]) => Ok(false),
```

**E40.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
+        Some(code) if code.len() < 2 && error.is_any(&[ErrorKind::DeadlineExceeded]) => Ok(false),
```

**E40c.** Caught by errors.

```diff
+        Some(code) if code.len() < 2 && check_ended && !caller_ended => Ok(false),
```

**E42.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "57P04" => Ok(true),
```

**E42b.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "53400" | "57P01" | "57P02" | "57P03" => Ok(true),
```

**E42c.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "57P05" => Ok(true),
```

**E42d.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "57014" => Ok(true),
```

**E42e.** Caught by codes, errors, `given_each_sqlstate_then_only_the_connection_...`.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "53100" | "53200" => Ok(true),
```

**E42f.** Caught by codes, errors, `given_each_sqlstate_then_only_the_connection_...`.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "3D000" | "28000" => Ok(true),
```

**E42g.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "55000" | "55006" | "55P03" => Ok(true),
```

**E42h.** Caught by codes, errors.

```diff
-        "53300" | "57P01" | "57P02" | "57P03" => Ok(true),
+        "53300" | "57P01" | "57P02" | "57P03" | "55P02" | "57P06" | "72000" | "F0000" | "F0001" | "58000" => Ok(true),
```

**E43.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        "08P01" | "08P02" => Ok(false),
```

**E43c.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        "08P01" | "08003" => Ok(false),
```

**E43d.** Caught by codes, errors.

```diff
-        "08P01" => Ok(false),
+        "08P01" | "08007" => Ok(false),
```

**E44.** Caught by errors.

```diff
-const WRITE_REFUSAL_CODES: [&str; 2] = ["25006", "42501"];
+const WRITE_REFUSAL_CODES: [&str; 3] = ["25006", "42501", "25P02"];
```

**E44c.** Caught by `given_a_code_one_character_from_a_...`, errors.

```diff
-const WRITE_REFUSAL_CODES: [&str; 2] = ["25006", "42501"];
+const WRITE_REFUSAL_CODES: [&str; 3] = ["25006", "42501", "42P01"];
```

**E44d.** Caught by errors.

```diff
-const WRITE_REFUSAL_CODES: [&str; 2] = ["25006", "42501"];
+const WRITE_REFUSAL_CODES: [&str; 4] = ["25006", "42501", "0L000", "0LP01"];
```

**E45.** Caught by errors.

```diff
-const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];
+const UNRECOVERABLE_READER_CODES: [&str; 2] = ["42P01", "3F000"];
```

**E45b.** Caught by errors.

```diff
-const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];
+const UNRECOVERABLE_READER_CODES: [&str; 2] = ["42P01", "42703"];
```

**E45d.** Caught by `classify_reader_error_sorts_unrecoverable_from_recoverable_...`, errors.

```diff
-const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];
+const UNRECOVERABLE_READER_CODES: [&str; 2] = ["42P01", "42501"];
```

**E45e.** Caught by errors.

```diff
-const UNRECOVERABLE_READER_CODES: [&str; 1] = ["42P01"];
+const UNRECOVERABLE_READER_CODES: [&str; 2] = ["42P01", "3D000"];
```

**E46.** Caught by errors.

```diff
-        None => Ok(error.is_any(&[ErrorKind::Network])),
+        None => Ok(error.is_any(&[ErrorKind::Network]) && !error.is_any(&[ErrorKind::MalformedCheckpoint])),
```

**E46b.** Caught by errors.

```diff
-        None => Ok(error.is_any(&[ErrorKind::Network])),
+        None => Ok(error.is_any(&[ErrorKind::Network]) && !(error.is_any(&[ErrorKind::DeadlineExceeded]) && caller_ended)),
```

**E46c.** Caught by errors.

```diff
-        None => Ok(error.is_any(&[ErrorKind::Network])),
+        None => Ok(error.is_any(&[ErrorKind::Network, ErrorKind::MalformedCheckpoint])),
```

**E46d.** Caught by errors.

```diff
-        None => Ok(error.is_any(&[ErrorKind::Network])),
+        None => Ok(error.is_any(&[ErrorKind::Network, ErrorKind::DeadlineExceeded])),
```

**E47.** Caught by errors.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code).map(|answer| answer && !error.is_any(&[ErrorKind::MalformedCheckpoint])),
```

**E47b.** Caught by errors.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code).map(|answer| answer && !error.is_any(&[ErrorKind::DeadlineExceeded])),
```

**E47c.** Caught by errors.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code).map(|answer| answer && !(check_ended && caller_ended)),
```

**E47d.** Caught by errors.

```diff
-        Some(code) => server_not_accepting_connections(code),
+        Some(code) => server_not_accepting_connections(code).map(|answer| answer && !caller_ended),
```

**E50a.** Caught by errors.

```diff
-    ErrorKind::ReferenceDown,
+    ErrorKind::NoReply,
```

**E50b.** Caught by errors.

```diff
-    ErrorKind::NoReply,
+    ErrorKind::EndOfFile,
```

**E50c.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    ErrorKind::BadConnection,
+    ErrorKind::NoReply,
```

**E50d.** Caught by `given_a_sqlstate_shorter_than_two_bytes_...`, `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    ErrorKind::EndOfFile,
+    ErrorKind::NoReply,
```

**E50e.** Caught by errors.

```diff
-    ErrorKind::UnexpectedEndOfFile,
+    ErrorKind::NoReply,
```

**E50f.** Caught by errors.

```diff
-    ErrorKind::ConnectionRefused,
+    ErrorKind::NoReply,
```

**E50g.** Caught by `given_an_unreachable_kind_among_others_and_...`, errors.

```diff
-    ErrorKind::ConnectionReset,
+    ErrorKind::NoReply,
```

**E51.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_network_error_with_a_sqlstate_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-    ErrorKind::ConnectionReset,
+    ErrorKind::Network,
```

**E52.** Caught by errors.

```diff
-const UNREACHABLE_KINDS: [ErrorKind; 7] = [
+const UNREACHABLE_KINDS: [ErrorKind; 8] = [
+    ErrorKind::MalformedCheckpoint,
```

**E53.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_network_error_with_a_sqlstate_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-const UNREACHABLE_KINDS: [ErrorKind; 7] = [
+const UNREACHABLE_KINDS: [ErrorKind; 8] = [
+    ErrorKind::Network,
```

**E54.** Caught by `given_a_deadline_then_it_is_unreachable_...`, `given_a_sqlstate_shorter_than_two_bytes_...`, errors.

```diff
-const UNREACHABLE_KINDS: [ErrorKind; 7] = [
+const UNREACHABLE_KINDS: [ErrorKind; 8] = [
+    ErrorKind::DeadlineExceeded,
```

**F58.** Caught by conditions.

```diff
-    let every_owner = filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
+    let every_owner = include_schema_types && filter.owners.iter().any(|owner| owner == OWNER_WILDCARD);
```

**F59.** Caught by conditions.

```diff
-        equals("aggregate_type", filter.aggregate_type.as_deref(), args),
+        equals("aggregate_type", filter.aggregate_type.as_deref().filter(|_| include_schema_types), args),
```

**E61.** Caught by errors.

```diff
+        Some(code) if code.len() != 5 && code.len() >= 2 => Ok(false),
```

**E63.** Caught by errors.

```diff
+        Some(code) if !code.is_ascii() => Ok(false),
```

**E64.** Caught by codes, errors.

```diff
+        _ if !code.is_ascii() => Ok(false),
```

## Housekeeping

The worktree is the one the harness made for this run; I detached it at
8a43266 as instructed, did not create another and have not removed it.
Every edited source file is restored (`git status` shows only this report).
