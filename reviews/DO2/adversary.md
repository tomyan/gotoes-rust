Commit: fd3227721bd9076de6ed2ca112bd2232210611d5
Verdict: capped

# Slice DO2: test-adversary review, round 2

Base: 6a3a6c7f109cfe827b2505e326fc308599a38751. Round 1 reviewed
c4f3069feb74bffdeb67eb01e434d0348740a783; its record follows this round's.
Worked in a scratch worktree at fd322772 with its own `CARGO_TARGET_DIR`
(`CARGO_BUILD_JOBS=2`, no incremental build, no debug information). Each
wrong implementation was applied alone and its crate was run with
`timeout 300 cargo nextest run -p <crate> --no-fail-fast`
(gotoes-durableobject: 79 tests; gotoes-sqlite: 278). The worktree has been
removed.

Every one of round 1's twelve variants is now refused. Of the new wrong
implementations, three passed, all of class (b). This is the last round, so
the verdict is `capped` and the three are listed under "Entries for
TIDY.md". For each, the test suggested below was written in the scratch
worktree and run: each passes on fd322772 and fails on its variant.

## Round 1's variants, applied again

| Variant | Test that refuses it now |
| --- | --- |
| V1 `event_size` counts `id` in place of `owner` | `limits::tests::given_texts_of_different_lengths_then_each_is_counted_once` |
| V2 `State::set` ignores `reads` | `alarm::state::tests::given_a_set_that_succeeds_after_a_read_that_finds_no_alarm_then_the_next_ask_does_not_rely_on_it` |
| V3 `issue_read` keeps `last_set` | `alarm::state::tests::given_a_set_before_a_rearm_whose_read_finds_no_alarm_then_the_next_ask_does_not_rely_on_it` |
| V4 `Alarm::ask` passes `None` as its own time | `alarm::calls_tests::given_a_rearm_that_passes_while_an_ask_reads_then_the_ask_still_sets_its_time` |
| V5 `carry_out` records the set before the call | `alarm::calls_tests::given_a_set_pending_then_a_later_ask_does_not_rely_on_it_and_sets_again` |
| V6 `retry_at` rounds by truncating division | `alarm::tests::given_a_failed_run_before_1970_then_the_retry_is_rounded_up_too` |
| V7 `batch_position` leaves out `SeqRef` | `error::tests::given_a_refused_reference_then_its_source_is_the_refusal` |
| V8 `SeqRef`'s text loses "prepare" | `error::tests::given_a_refused_reference_then_its_source_is_the_refusal` |
| V9 `held()` leaves out `Prepare` | `error::tests::given_an_event_refused_while_prepared_then_it_gives_the_prepare_error` |
| V10 `SequenceNotAvailable`'s text changed | `error::tests::given_the_variants_this_store_words_differently_then_their_texts_and_kinds` |
| V11 `PatchedData`'s kind changed | `error::tests::given_a_patched_payload_that_is_not_json_then_its_text_kind_and_position` |
| V12 `within` before `refuse` | `append::order_tests::given_a_batch_past_the_last_sequence_that_the_size_check_refuses_then_the_size_refusal_is_returned` |

## Round 2: wrong implementations that passed

### N2: `Columns::wrong` words a NULL column as "NULL" (b)

```diff
--- a/crates/gotoes-sqlite/src/common/database.rs
+++ b/crates/gotoes-sqlite/src/common/database.rs
@@ -110,7 +110,7 @@ impl Columns {
         let kind = match value {
-            Value::Null => "Null",
+            Value::Null => "NULL",
             Value::Integer(_) => "Integer",
```

Passed: no test caught it. The new tests check the type word only for
`Text` (from `Columns`) and `Real` (from rusqlite in `connection.rs`).
rusqlite writes `Null`; writing it in SQL's capitals is an easy slip. Every
column read by `integer` or `text` is `NOT NULL` in the tables the store
creates, so the text differs only for a table made by another program
(`CREATE TABLE IF NOT EXISTS` keeps it), which is outside realistic use.
Test that refuses it (written and run), in `common/sql/row_tests.rs` or a
test of `common/database.rs`:
`Columns::new(Row::new(vec![Value::Null], ["version"])).integer()` is
`Err(Storage { detail: "Invalid column type Null at index: 0, name: version" })`.

### N3: `Columns::wrong` words an integer column as "Int" (b)

```diff
--- a/crates/gotoes-sqlite/src/common/database.rs
+++ b/crates/gotoes-sqlite/src/common/database.rs
@@ -111,7 +111,7 @@ impl Columns {
             Value::Null => "Null",
-            Value::Integer(_) => "Integer",
+            Value::Integer(_) => "Int",
             Value::Text(_) => "Text",
```

Passed: no test caught it. An integer reaches `text` or `optional_text`
only from a column without `TEXT` affinity, which the store's tables do not
have; so, as for N2, only a table made by another program shows the
difference. Test that refuses it (written and run): in the same test as
N2, `Columns::new(Row::new(vec![Value::Integer(5)], ["version"])).text()` is
`Err(Storage { detail: "Invalid column type Integer at index: 0, name: version" })`.

### N8b: the open returns the counter's refusal before it checks the columns (b)

```diff
--- a/crates/gotoes-sqlite/src/common/open.rs
+++ b/crates/gotoes-sqlite/src/common/open.rs
@@ -49,14 +49,18 @@ fn check<D: Database>(database: &D, seed: Option<Seq>) -> Result<Result<(), Open
         None => sql::insert_version(database)?,
     }
-    sql::check_tables(database)?;
-    match sql::counter(database)? {
-        Some(counter) => Ok(check_seed(seed, counter.seed)),
-        None if sql::holds_events(database)? => Ok(Err(OpenError::Storage {
+    let refusal = match sql::counter(database)? {
+        Some(counter) => check_seed(seed, counter.seed),
+        None if sql::holds_events(database)? => Err(OpenError::Storage {
             detail: "the database holds events and no sequence counter".to_owned(),
-        })),
-        None => sql::insert_counter(database, seed).map(Ok),
+        }),
+        None => sql::insert_counter(database, seed).map(Ok)?,
+    };
+    if refusal.is_err() {
+        return Ok(refusal);
     }
+    sql::check_tables(database)?;
+    Ok(Ok(()))
 }
```

Passed: no test caught it. The doc comment on `check` gives the order
version, columns, counter; the tests fix only that the version comes before
the columns. With this variant a database whose events table lacks a
column, and which also has no counter row (or was made with another seed),
is refused for its counter, not for the column. Both are refusals, and the
database is outside realistic use. Test that refuses it (written and run),
in `open/tests/version_tests.rs` or `open/tests.rs`: `changed(...,
"DELETE FROM sequence_counter; ALTER TABLE events DROP COLUMN
expires_offset")`, opened, is `OpenError::Storage` whose detail starts with
`no such column: expires_offset`.

## Round 2: wrong implementations that were caught

| Variant | Test that caught it |
| --- | --- |
| N1 `wrong` takes the name at `self.index`, not `self.index - 1` | `row_tests::given_a_column_of_the_wrong_type_then_its_read_names_the_column`, `version_tests::given_a_version_other_than_1_when_opened_then_it_is_refused` |
| N4 `wrong` reports `self.index` as the index | the same two |
| N5 `connection.rs` `column` passes `String::new()` as the name again | `row_tests::given_a_column_of_the_wrong_type_then_its_read_names_the_column` |
| N6 `connection.rs` passes the first column's name for every column | `row_tests::given_a_column_of_the_wrong_type_then_its_read_names_the_column` |
| N7 `check_tables` before the version (called in `create_tables`'s place) | `version_tests::given_a_later_version_whose_tables_lack_a_column_when_opened_then_its_version_is_refused` |
| N9 `check_tables` leaves out the events columns query | `open::tests::given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused` |
| N10 `check_tables` makes no indexes | two `select_tests` plan tests, `version_tests::given_a_refused_version_when_opened_then_nothing_is_changed` |
| N11 `within`: `>= last_seq` | four tests, among them `common::append::tests::given_a_batch_up_to_the_last_sequence_then_it_is_within` |
| N12 the shared append drops `refuse` | `append::order_tests::given_a_batch_past_the_last_sequence_that_the_size_check_refuses_then_the_size_refusal_is_returned` |

`failed` in `alarm/storage.rs` is now tested natively
(`alarm::storage::tests::given_a_refused_call_then_its_error_is_storage_with_the_exceptions_text`
compares the whole error); a change to its variant or its detail fails it.

Two variants passed but are not counted, because they give the same results:

- N8: `check_tables` moved after the counter's `match`, its result kept and
  returned after `check_tables`. A refusal from the counter is
  `Ok(Err(..))`, so a missing column still wins; only a storage error from
  the counter query skips the column check, and that is an error either way.
- N13: `within` after `sql::insert`. The error rolls the transaction back
  on both stores (rusqlite's guard; `transaction_sync` on Workers), so
  nothing is stored and the error is the same;
  `order_tests::given_a_batch_past_the_last_sequence_then_it_is_refused_and_nothing_is_stored`
  passes on it.

## Class (c) variants that passed

None was attempted that needs intent. As in round 1, the Workers-only code
(the calls in `alarm/storage.rs` and `scheduled`, `run_alarm`, the store's
`add_event_batch`, and the column names in `binding.rs` `Sql::rows`) has
wrong implementations that no native test can reach; for example
`Sql::rows` could give every row an empty list of names, and the type error
would name no column on the Durable Object store. These are recorded in
`TIDY.md` ("2026-12-31, slice DO2") and wait for the Miniflare slice.

## Round 1 record (at c4f3069feb74bffdeb67eb01e434d0348740a783, verdict fail)

### Slice DO2: test-adversary review, round 1

Base: 6a3a6c7f109cfe827b2505e326fc308599a38751. Worked in a scratch
worktree at c4f3069f with its own `CARGO_TARGET_DIR`; each wrong
implementation was applied alone and the crate it lives in was run with
`cargo nextest run -p <crate> --no-fail-fast` (gotoes-durableobject: 70
tests; gotoes-sqlite: 274; gotoes: 540; gotoes-localstore: 48). The
worktree has been removed.

Twelve wrong implementations passed: nine of class (a) and three of class
(b). For the four alarm variants (V2 to V5), the tests suggested below were
written and run: each passes on the commit and fails on its variant.

#### Wrong implementations that passed

##### V1: event_size counts one text column twice and leaves out another (a)

```diff
--- a/crates/gotoes-durableobject/src/limits.rs
+++ b/crates/gotoes-durableobject/src/limits.rs
@@ -57,7 +57,7 @@ pub(crate) fn event_size(event: &Event) -> usize {
-        metadata.owner.as_str(),
+        metadata.id.as_str(),
```

Passed: no test caught it. The tests use one-letter texts for owner,
aggregate type, ID, schema type and actor, and change only the namespace,
the aggregate ID, the agent and the payload, so any of those five columns
can stand in for another (a copy-and-paste slip). An event near
`EVENT_SIZE_LIMIT` whose owner is longer than its ID is then let through,
and Cloudflare refuses the row as a storage error rather than
`EventTooLarge`, or the other way round.
Test needed in `limits/tests.rs`: an event whose nine texts have different
lengths (for example 1, 2, 4, 8, ... bytes, so that each column's
contribution can be told apart), with its size asserted.

##### V2: State::set records a set that succeeded after a later read was issued (a)

```diff
--- a/crates/gotoes-durableobject/src/alarm/state.rs
+++ b/crates/gotoes-durableobject/src/alarm/state.rs
@@ -100,9 +100,8 @@ impl State {
     pub(crate) fn set(&mut self, at: i64, reads: u64) {
-        if reads == self.reads {
-            self.last_set = Some(at);
-        }
+        let _ = reads;
+        self.last_set = Some(at);
     }
```

Passed: no test caught it. `given_a_set_that_succeeds_after_a_read_was_issued_then_it_is_not_recorded`
has its read find the alarm the set made, so the stale `last_set` is never
consulted. Where that read finds no alarm (the alarm fired in between), the
next set is made, and an ask made while that set is pending relies on the
stale time and makes no call. If the pending set then fails, the second
append commits with no alarm set for it (finding E).
Test that refuses it (written and run):

```rust
let mut state = read_as(None);
assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
assert_eq!(state.rearm(Some(400)), Call::Read(2));
state.set(100, 1);
assert_eq!(state.read(2, Some(400), None), Call::Set { at: 400, reads: 2 });
assert_eq!(state.ask(500), Call::Set { at: 400, reads: 2 });
```

##### V3: issue_read keeps the time last set (a)

```diff
--- a/crates/gotoes-durableobject/src/alarm/state.rs
+++ b/crates/gotoes-durableobject/src/alarm/state.rs
@@ -121,7 +121,6 @@ impl State {
         self.reads += 1;
         self.base = Base::Reading;
-        self.last_set = None;
         self.set_since_read = false;
```

Passed: no test caught it. It has the same effect as V2: after a rearm whose
read finds no alarm, an ask made while the new set is pending relies on the
set made before the rearm (finding D together with finding E). Test that
refuses it (written and run): as V2's, with `state.set(100, 1)` called
before `state.rearm(Some(400))`.

##### V4: Alarm::ask does not give its own time to the read's answer (a)

```diff
--- a/crates/gotoes-durableobject/src/alarm.rs
+++ b/crates/gotoes-durableobject/src/alarm.rs
@@ -101,7 +101,7 @@ impl<S: AlarmStorage> Alarm<S> {
         let call = self.state().ask(at);
-        self.carry_out(call, Some(at)).await
+        self.carry_out(call, None).await
```

Passed: no test caught it. Finding F is tested on `State::read` only; no test
in `calls_tests.rs` interleaves an ask with a rearm. When a rearm runs while
an ask waits for its read, the rearm replaces the times asked for, and the
ask's own time is lost. Its event, not yet committed, gets no alarm: with
`rearm(None)` it gets none until a later append asks.
Test that refuses it (written and run) in `calls_tests.rs`: `ask(1_000)` is
polled until it reads; `rearm(None)` is polled, its read answered `None` and
the rearm finishes; then the ask's read is answered `None`; assert that the
calls made are `[Get, Get, Set(1_000)]`.

##### V5: Alarm::carry_out records the set before the storage call is made (a)

```diff
--- a/crates/gotoes-durableobject/src/alarm.rs
+++ b/crates/gotoes-durableobject/src/alarm.rs
@@ -123,8 +123,8 @@ impl<S: AlarmStorage> Alarm<S> {
         if let Call::Set { at, reads } = call {
-            self.storage.set(at).await?;
-            self.state().set(at, reads);
+            self.state().set(at, reads);
+            self.storage.set(at).await?;
         }
```

Passed: no test caught it. No test in `calls_tests.rs` has two calls in
progress at once, so the rule that a call made while a set is pending does
not rely on it (finding E, tested on `State` only) is not tested where
`Alarm` reports the outcome. With this variant, a second ask returns at once
while the first ask's set is pending. If that set fails, the second ask's
event has no alarm.
Test that refuses it (written and run) in `calls_tests.rs`: `ask(1_000)`
polled until its set is pending; `ask(2_000)` polled; assert that it is
pending and that the calls made are `[Get, Set(1_000), Set(1_000)]`.

##### V6: retry_at rounds by truncating division (b)

```diff
--- a/crates/gotoes-durableobject/src/alarm.rs
+++ b/crates/gotoes-durableobject/src/alarm.rs
@@ -65,7 +65,7 @@ pub(crate) fn retry_at(now: OffsetDateTime) -> Option<i64> {
-    let millis = due.div_euclid(NANOS_PER_MILLI) + i128::from(due.rem_euclid(NANOS_PER_MILLI) != 0);
+    let millis = due / NANOS_PER_MILLI + i128::from(due % NANOS_PER_MILLI != 0);
```

Passed: no test caught it. When the retry time is before 1970 and falls inside a
millisecond, the retry is one millisecond late. `alarm_at` has a test for
times before 1970, but `retry_at` does not. The input is a clock reading
before 1970, outside realistic use.
Test needed in `alarm/tests.rs`: `retry_at(datetime!(1969-12-31 23:58:00.0000005 UTC))`
is `Some(millis(datetime!(1969-12-31 23:59:00.001 UTC)))`.

##### V7: batch_position leaves out SeqRef (a)

```diff
--- a/crates/gotoes-durableobject/src/error.rs
+++ b/crates/gotoes-durableobject/src/error.rs
@@ -264,7 +264,7 @@ impl StoreError for Error {
-            Self::SeqRef { position, .. } | Self::EventTooLarge { position, .. } => Some(*position),
+            Self::EventTooLarge { position, .. } => Some(*position),
```

Passed: no test caught it. `given_a_refused_reference_then_its_source_is_the_refusal`
checks the kind and the source, not the position. An application that reports
which event of a batch had a bad sequence reference gets `None`.
Test needed in `error/tests.rs`: `Error::SeqRef { position: 1, .. }.batch_position() == Some(1)`.

##### V8: SeqRef's text loses "prepare" (a)

```diff
--- a/crates/gotoes-durableobject/src/error.rs
+++ b/crates/gotoes-durableobject/src/error.rs
@@ -186,7 +186,7 @@ impl fmt::Display for Error {
-                write!(formatter, "prepare event {position}: {source}")
+                write!(formatter, "event {position}: {source}")
```

Passed: no test caught it. No test of this crate checks the text of `SeqRef`.
Test needed: the text of `Error::SeqRef { position: 1, source }` asserted
in `given_a_refused_reference_then_its_source_is_the_refusal`.

##### V9: held() leaves out Prepare (a)

```diff
--- a/crates/gotoes-durableobject/src/error.rs
+++ b/crates/gotoes-durableobject/src/error.rs
@@ -114,13 +114,13 @@ impl Error {
         match self {
-            Self::Prepare(error) => Some(error),
             Self::EventAlreadyExists(error) => Some(error),
             ...
-            Self::SeqRef { .. }
+            Self::Prepare(_)
+            | Self::SeqRef { .. }
             | Self::PatchedData { .. }
```

Passed: no test caught it. `Error::Prepare` then displays as the empty string,
has kind `Other` in place of the prepare error's kind, no source, no held
error and no batch position. Every invalid event an application appends is
returned this way. No test of this crate builds an `Error::Prepare`.
Test needed in `error/tests.rs`: an `Error::Prepare` (for example from a
batch event without an ID) whose text, kind, source, held error and
`batch_position` are those of the `PrepareError` it holds, as the memory
store's tests check.

##### V10: SequenceNotAvailable's text changed (a)

```diff
--- a/crates/gotoes-durableobject/src/error.rs
+++ b/crates/gotoes-durableobject/src/error.rs
@@ -197,7 +197,7 @@ impl fmt::Display for Error {
-                write!(formatter, "sequence {seq} not yet available")
+                write!(formatter, "sequence {seq} not available")
```

Passed: no test caught it. `wait_for_sequence` returns this error and no test
checks its text or its kind. The text is Go's.
Test needed: add `Error::SequenceNotAvailable { seq: seq(9) }`, with
"sequence 9 not yet available" and `StoreErrorKind::Other`, to
`given_the_variants_this_store_words_differently_then_their_texts_and_kinds`.

##### V11: PatchedData's kind changed (b)

```diff
--- a/crates/gotoes-durableobject/src/error.rs
+++ b/crates/gotoes-durableobject/src/error.rs
@@ -237,11 +237,11 @@ impl StoreError for Error {
             Self::SeqRef { source, .. } => source.kind(),
+            Self::PatchedData { .. } => StoreErrorKind::InvalidSeqRef,
             Self::StoreNotStarted => StoreErrorKind::StoreNotStarted,
             ...
-            Self::PatchedData { .. }
-            | Self::Storage { .. }
+            Self::Storage { .. }
```

Passed: no test caught it. The text of `PatchedData` is not tested either. The
error is "not expected", since a patch writes digits in place of digits, so
the variant changes results only for inputs outside realistic use.
Test needed: `Error::PatchedData { position: 2, detail }`, with its text,
kind `Other` and `batch_position`, in `error/tests.rs`.

##### V12: the shared append checks the last sequence before the size (b)

```diff
--- a/crates/gotoes-sqlite/src/common/append.rs
+++ b/crates/gotoes-sqlite/src/common/append.rs
@@ -44,8 +44,8 @@ impl<D: Database, C: Clock> Store<D, C> {
                 accept_batch(batch, &keys, highest, now, markers).map_err(Error::from_local)?;
-            refuse(&accepted)?;
-            within(&accepted, shared.last_seq)?;
+            within(&accepted, shared.last_seq)?;
+            refuse(&accepted)?;
             sql::insert(database, &accepted)?;
```

Passed: no test caught it (gotoes-sqlite, 274 tests; gotoes-durableobject, 70). The
doc comment on `Store::append` and on the store's `add_event_batch` gives the size
refusal first. No native test runs `append` with a `refuse` that refuses:
the `SQLite` store passes `no_limit`, and the Durable Object store's append
runs only on Workers. The order matters only for a batch that is both
oversized and past `SEQ_LIMIT`, outside realistic use.
Test needed in gotoes-sqlite's `common` tests: a `Store` on SQLite with a
small `last_seq` and a `refuse` that refuses, appending a batch past
`last_seq`, expecting the refusal of `refuse`. The same test would also
refuse a `refuse` call that was dropped or moved after the insert without
its `?`.

#### Wrong implementations that were caught

| Variant | Test that caught it |
| --- | --- |
| `alarm_at` rounds up with `(due + 999_999).div_euclid` (exact milliseconds not moved on) | `given_an_expiry_on_a_millisecond_...`, `given_the_alarm_time_then_the_event_is_erasable_...` |
| `decide`: `set < at` in place of `set <= at` | six alarm tests, among them `given_a_set_that_succeeded_when_asked_for_a_later_time_then_nothing_is_set` |
| `rearm` adds `next` to the times asked for in place of replacing them | `given_a_rearm_then_the_time_last_set_is_forgotten` and two more |
| `read` takes a stale read's answer (`read <= self.reads`) | `given_a_stale_read_then_its_answer_is_not_taken_as_the_alarm` |
| `ask` reads again while a read is in progress | `given_a_read_in_progress_when_another_call_asks_then_it_sets_without_waiting` |
| `retry_at` rounds down | `given_a_failed_run_then_the_retry_is_one_interval_later_rounded_up` |
| `binding`: `< SEQ_LIMIT` | `given_integers_within_the_limit_then_they_are_bound_as_numbers` |
| `refuse`: `>= EVENT_SIZE_LIMIT` | `given_an_event_of_exactly_the_limit_then_it_is_taken` |
| `event_size` leaves out the agent | `given_an_event_then_its_size_is_its_texts_and_eight_bytes_for_each_integer` |
| `check_seed`: `>= SEQ_LIMIT` | `given_seeds_then_those_above_the_sequence_limit_are_refused` |
| `earliest_expiry` (store) adds the nanoseconds wrongly before 1970 | `given_an_expiry_before_1970_then_its_nanoseconds_are_added_to_its_seconds` |
| `EventBatch::earliest_expiry` takes the first expiry, not the earliest | `given_events_with_and_without_erasure_times_then_the_earliest_expiry_is_the_earliest_time` |
| `within` checks the first event, not the last | `given_a_batch_whose_last_event_is_past_the_last_sequence_then_it_is_refused` |
| `Lifecycle::live_only` in phase `New` | `given_a_live_only_lifecycle_then_it_serves_live_queries_and_has_no_loop` |
| schema version refused with `!= 1` (one text for every version) | `given_a_version_other_than_1_when_opened_then_it_is_refused` |
| version row not written to a new database | five tests in `version_tests.rs` |

One variant passed but is not counted: `time_of` built from
`from_unix_timestamp(millis / 1000)` plus `millis % 1000` milliseconds. It
gives the same time for every millisecond count within the years -9999 to
9999, which are the only values `alarm_at` and `retry_at` return to it. Only
outside that range does it differ, where it panics in place of returning
`None`.

#### Class (c) variants that passed

None was attempted that needs intent. Under its own heading, for the founder:
the Workers-only code (`alarm/storage.rs`, `run_alarm`, the store's
`add_event_batch`) has wrong implementations that no native test can reach.
For example, `add_event_batch` could pass `|_| Ok(())` in place of
`limits::refuse`, or call `ask` after the append, and `run_alarm` could
rearm with `retry_at(now)` on success. These are listed in `TIDY.md`
("2026-12-31, slice DO2") and wait for the Miniflare slice; no native test
would refuse them.

## Entries for TIDY.md

- `reviews/DO2/adversary.md`, N2, class (b): `Columns::wrong` can word a
  NULL column as "NULL" in place of rusqlite's "Null". Test that would
  refuse it: `Columns::new(Row::new(vec![Value::Null], ["version"])).integer()`
  is `Storage { detail: "Invalid column type Null at index: 0, name: version" }`.
- `reviews/DO2/adversary.md`, N3, class (b): `Columns::wrong` can word an
  integer column as "Int" in place of "Integer". Test that would refuse it:
  `Columns::new(Row::new(vec![Value::Integer(5)], ["version"])).text()` is
  `Storage { detail: "Invalid column type Integer at index: 0, name: version" }`.
- `reviews/DO2/adversary.md`, N8b, class (b): the open can return the
  counter's refusal (no counter row with events, or another seed) before it
  checks the tables' columns. Test that would refuse it: a database whose
  counter row is deleted and whose events table lacks `expires_offset`,
  opened, is refused with a detail starting `no such column: expires_offset`.
