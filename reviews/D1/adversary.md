Commit: a3f79b2846f2fee1530b34479e6deeb197090b1f
Verdict: capped

# Test-adversary review of slice D1, confirm of round 2 (after the cap)

Merge note: a3f79b2846f2fee1530b34479e6deeb197090b1f merges origin/main into
slice-D1. Outside `reviews/` and `TIDY.md`, `git diff 0ee8654 a3f79b2`
changes only `FACTORY.md` and `scripts/commit-check`, one line each, and
those lines come from main's c4c2ae5 (a slice ID may start with two capital
letters). Neither `crates/gotoes-projection` nor any other crate changes. The
findings below, made at 0ee8654, therefore hold at a3f79b2: survivor C-8
stands, as entered in `TIDY.md`, "2026-12-05, slice D1", item 9.

Reviewed: 0ee8654ffdfbe3374263d7b9c7f6416562734863 (`git diff 9c528eb 0ee8654`).
That commit adds a test for R2-12 in `tests/projection/traits.rs`. It also
moves `Rollup`'s serde derive onto a private `RollupJson` (`remote =
"Rollup"`), and `Rollup`'s `Serialize` and `Deserialize` implementations
call it. As the brief asks, I tried wrong implementations of the changed
serde code only. Each variant was applied in a fresh worktree and run with
`timeout 300 cargo nextest run -p gotoes-projection --no-fail-fast`. The
baseline runs 60 tests, all passing.

## R2-12 re-run

`WriteError::existing_seq` reading only the `Store` arm is now refused by
`traits::a_stream_error_passes_on_its_source_and_sequence`.

## Variants of the changed serde code (`src/rollup.rs`)

| # | Variant | Caught by | Class |
|---|---------|-----------|-------|
| C-1 | `Deserialize` calls `RollupJson::deserialize(deserializer)` without `ObjectOnly` | `rollup::tests::an_array_of_the_fields_is_refused`, `rollup::tests::deserialize_named_on_the_type_refuses_an_array` | caught |
| C-2 | `through_seq` loses `with = "through_seq"` | 6 tests, among them `rollup::tests::no_sequence_is_written_and_read_as_zero` | caught |
| C-3 | `state` loses `deserialize_with = "present"` | `rollup::tests::absent_and_null_fields_and_bad_values_are_refused` | caught |
| C-4 | `state` declared first in `RollupJson` (field order) | `rollup::tests::the_json_has_gos_field_names_in_gos_order` | caught |
| C-5 | `#[serde(default)]` on `through_sequence` | `rollup::tests::absent_and_null_fields_and_bad_values_are_refused` | caught |
| C-6 | `#[serde(default)]` on `projection` | same | caught |
| C-7 | `version` given a default of 1 | same | caught |
| C-8 | `deny_unknown_fields` added to `RollupJson` | none (nor any doc test) | (b) |

## Surviving variant

### C-8. `Rollup` refuses a field it does not have (class (b))

```diff
@@ struct RollupJson (src/rollup.rs)
 #[serde(
-    remote = "Rollup",
+    remote = "Rollup", deny_unknown_fields,
     bound(serialize = "S: Serialize", deserialize = "S: Deserialize<'de>")
 )]
```

No test caught it. Area A of `MAPPING.md` (line 20) says that a field the
type does not have, met while decoding JSON, is "ignored", as Go's decoder
ignores it. With the variant, `Rollup<S>` refuses
`{"projection":"p","version":1,"through_sequence":0,"state":3,"extra":1}`.
An author could add the attribute in the belief that stricter decoding is
correct; it takes no intent to defeat a test. The crate's own writer never
adds a field, so the result changes only for a rollup written by another
writer: class (b). The loader decodes through `Stored`, not `Rollup`, so
`Loader::fast_load` is unaffected.

Test needed: in `src/rollup/tests.rs`, decoding that JSON as `Rollup<u32>`
must succeed, with `state` 3.

## Class (c) variants that passed

None.

## Bound beyond every size the tests use

Round 1 variant 7 (SHA-256 writing the bit length as 32 bits) is unchanged.
It is listed in round 1 below and does not fail the slice.

## Entries for TIDY.md

- `reviews/D1/adversary.md`, confirm of round 2, variant C-8: adding
  `deny_unknown_fields` to `RollupJson` passes the suite, so `Rollup<S>`
  would refuse a field it does not have, which Area A says is ignored.
  Class (b). Test that would refuse it: decoding
  `{"projection":"p","version":1,"through_sequence":0,"state":3,"extra":1}`
  as `Rollup<u32>` succeeds with `state` 3, in `src/rollup/tests.rs`.

---

# Earlier rounds (history)

The round 2 report (written at
`Commit: 9c528ebb36a62c3b7316d97a88644d6e25bf6717` with `Verdict: capped`)
and the round 1 report it contains follow unchanged.


# Test-adversary review of slice D1 (`gotoes-projection`), round 2 of 2

Reviewed: 9c528ebb36a62c3b7316d97a88644d6e25bf6717 (`git diff 0ad8a5e 9c528eb`).
That commit adds `tests/projection/adversary.rs` and
`traits::a_held_store_errors_reason_and_position_pass_through`. It also
makes `Rollup` and the loader's `Stored` decode from a JSON object only
(`src/object_only.rs`), and it makes `FoldError`, `FastLoadError` and
`WriteError` pass on a held store error's conflict reason and batch
position. Each variant was applied in a fresh worktree and run with
`timeout 300 cargo nextest run -p gotoes-projection --no-fail-fast`. The
baseline runs 59 tests, all passing. The one survivor was also run against
the doc tests, and none refused it.

This is the last round (the cap is two rounds), and one variant of class (b)
still passes, so the verdict is `capped`.

## Round 1 survivors, re-run

| Round 1 variant | Caught by at 9c528eb |
|---|---|
| 1. live query replaced by a historical one | `adversary::the_loader_delivers_an_event_appended_after_it_opened` |
| 2. `rollup_id` given version 1 | `adversary::a_write_carries_the_configured_version` |
| 3. rollup records version 1 | `adversary::a_write_carries_the_configured_version` |
| 4. no check for an empty origin actor | `adversary::the_configuration_checks_the_projection_then_the_actor` |
| 5. actor checked before projection | `adversary::the_configuration_checks_the_projection_then_the_actor` |
| 6. `Stored::state` without `present` | `adversary::a_stored_rollup_without_its_state_is_refused` |
| 7. SHA-256 length as 32 bits (bound rule) | still passes; listed below, does not fail the slice |

## New variants of the changed code

| # | Variant | Caught by | Class |
|---|---------|-----------|-------|
| R2-1 | `ObjectOnly::deserialize_struct` forwards to `deserialize_struct` (arrays accepted again) | `rollup::tests::an_array_of_the_fields_is_refused`, `errors::a_rollup_of_another_state_type_is_refused` | caught |
| R2-2 | `Stored` decodes without `ObjectOnly` | `errors::a_rollup_of_another_state_type_is_refused` | caught |
| R2-3 | `Rollup` decodes without `ObjectOnly` | `rollup::tests::an_array_of_the_fields_is_refused` | caught |
| R2-4 | `FoldError::conflict_reason` returns `None` | `traits::a_held_store_errors_reason_and_position_pass_through` | caught |
| R2-5 | `FoldError::batch_position` returns `None` | same | caught |
| R2-6 | `FastLoadError::conflict_reason` returns `None` | same | caught |
| R2-7 | `FastLoadError::batch_position` returns `None` | same | caught |
| R2-8 | `WriteError::conflict_reason` reads only the `Store` arm | same | caught |
| R2-9 | `WriteError::batch_position` reads only the `Store` arm | same | caught |
| R2-10 | `FoldError::existing_seq` returns `None` | `traits::a_stream_error_passes_on_its_source_and_sequence` | caught |
| R2-11 | `WriteError::kind` gives `Other` for the `Fold` arm | `errors::another_refusal_and_a_fold_error_are_write_errors` | caught |
| R2-12 | `WriteError::existing_seq` reads only the `Store` arm | none (nor any doc test) | (b) |

R2-1 to R2-11 are single edits at the line named in the table.

## Surviving variant

### R2-12. `WriteError::existing_seq` drops the `Fold` arm (class (b))

```diff
@@ impl StoreError for WriteError (src/writer/error.rs)
     fn existing_seq(&self) -> Option<Seq> {
-        self.held_store_error().existing_seq()
+        match self { Self::Store(e) => e.existing_seq(), Self::Fold(_) => None }
     }
```

No test caught it. The tests check that `WriteError::Fold` passes on the
stream error's `kind` (`errors.rs`), conflict reason and batch position
(`traits.rs`). They check `existing_seq` only through the `Store` arm
(`errors.rs`, lines 232 and 261) and through a bare `FoldError` and a bare
`FastLoadError` (`traits.rs`). The doc says the method returns "the held
error's", so `WriteError::Fold(FoldError::Stream(e))` should give
`e.existing_seq()`. An author who thinks only a store refusal names an
existing event could make this mistake without meaning to. It changes the
result only when the snapshot stream's error names an existing sequence. A
store's query stream does not give that error, so the input is outside
realistic use: class (b).

Test needed: in `traits::a_held_store_errors_reason_and_position_pass_through`,
or beside `traits::a_stream_error_passes_on_its_source_and_sequence`, require
`WriteError::Fold(FoldError::Stream(duplicate_at(7))).existing_seq()` to be
`Some(7)`.

## Bound beyond every size the tests use (does not fail the slice)

Round 1 variant 7, SHA-256 writing the message length in bits as 32 bits,
still passes. It is wrong only for messages of 512 MiB or more. The padding
tests cover a range of sizes (3 to 128 bytes, the FIPS examples, and one
million bytes). A test that would refuse it needs a message of 512 MiB or
more, which is too large for the 30-second suite.

## Class (c) variants that passed

None.

## Entries for TIDY.md

- `reviews/D1/adversary.md`, round 2, variant R2-12: `WriteError::existing_seq`
  returning `None` for `WriteError::Fold` passes the suite. Class (b). Test that
  would refuse it: `WriteError::Fold(FoldError::Stream(e)).existing_seq()`
  equals `e.existing_seq()` for a stream error that names a sequence
  (`ScriptedError` with `EventAlreadyExists` and `Some(seq)`), in
  `tests/projection/traits.rs`.

---

# Round 1 (history)

The round 1 report follows unchanged. It was written at
`Commit: 0ad8a5e7aa057c5bfce748553806ed701d25e9f8` with `Verdict: fail`.


# Test-adversary review of slice D1 (`gotoes-projection`), round 1 of 2

Reviewed: 0ad8a5e7aa057c5bfce748553806ed701d25e9f8 (the merge of slice
commit 979754f into main), against base 0aba94d. Go reference:
`projection/` at d9c89c7. Each variant was applied in a scratch worktree
and run with `timeout 120 cargo nextest run -p gotoes-projection` (53
tests). The baseline passes. Survivors were also run against the doc tests
(`cargo test -p gotoes-projection --doc`). `scripts/check full` runs those
doc tests, but the rule measures by `cargo nextest run`.

## Summary

| # | Variant | Caught by | Class |
|---|---------|-----------|-------|
| 1 | Loader opens a historical query, not a live one | none (nor any doc test) | (a) |
| 2 | Writer passes version 1 to `rollup_id`, not the configured version | none (nor any doc test) | (a) |
| 3 | Writer writes version 1 into the rollup, not the configured version | none (nor any doc test) | (a) |
| 4 | `WriterConfig::new` does not check for an empty origin actor | no nextest test; only the `WriterConfig` doc test | (a) |
| 5 | `WriterConfig::new` checks the actor before the projection | none | (b) |
| 6 | Fast load's `Stored` accepts an absent `state` | none | (b) |
| 7 | SHA-256 writes the bit length as 32 bits | none | bound beyond tested sizes (listed below) |
| 8 | Latest rollup read from the beginning, not `LatestN(1)` | `loader::a_fast_load_starts_at_the_newer_rollup_and_both_are_kept` | caught |
| 9 | `through_sequence >= seq` weakened to `>` | `errors::a_rollup_through_its_own_sequence_or_below_zero_is_refused` | caught |
| 10 | Duplicate taken as success whatever its kind | `errors::another_refusal_and_a_fold_error_are_write_errors` | caught |
| 11 | Live query always starts at the beginning | 5 tests (loader and writer) | caught |
| 12 | Boundary step leaves the position at `None` | `errors::a_rollup_is_loaded_with_any_version_and_through_zero_or_below_its_sequence` | caught |
| 13 | `Rollup::state` loses `present` | `rollup::tests::absent_and_null_fields_and_bad_values_are_refused` | caught |
| 14 | Only the first source schema type is checked for empty | `scope::tests::each_other_rule_is_refused_with_its_error` | caught |
| 15 | Fold position set to `max(position, seq)` | none; equivalent (the guard above makes `seq > position`) | not wrong |

## Surviving variants

### 1. The loader's query is historical (class (a))

```diff
-use gotoes::{Delivery, EventStore, QueryOptions, Seq, Start, StreamPosition, StreamState};
+use gotoes::{EventStore, QueryOptions, Seq, Start, StreamPosition, StreamState};
@@ Loader::fast_load
         let options = QueryOptions::default()
-            .with_start(start)
-            .with_delivery(Delivery::Live);
+            .with_start(start);
```

No test caught it. Every loader test reads exactly the number of steps that
history already holds, so a stream that ends after history gives the same
result. Go's `FastLoad` sets `Stream: true`, and `Loader` is documented as
"a live fold". An application that waits on `next()` for new quotes gets
`None` once history has been read. Forgetting the delivery option is an
easy mistake to make.
Test needed: open a fast load and read the steps for the existing events.
Then append a scope event and require `next_step` to return it, with its
sequence, within `DEADLINE`. Go's loader tests do not do this, so the new
test would not be a port.

### 2. The writer's rollup ID ignores the version (class (a))

```diff
@@ build (src/writer.rs)
     let id = rollup_id(
         config.projection(),
-        config.version(),
+        std::num::NonZeroU32::MIN,
         scope.owner(),
         through_seq,
     );
```

No test caught it. Every writer test uses version `NonZeroU32::MIN`, and
`assert_rollup_identity` computes the expected ID with version 1.
`rollup_id` itself is tested with several versions, but no test checks the
writer's call to it with any version other than 1. With this variant, a
version 2 writer whose rollup covers the same events as an existing version
1 rollup gets that rollup's ID. The store reports the event as already
appended, so the write returns the version 1 rollup's sequence and writes
nothing. A new version is the documented step after a reducer changes
(`Reducer` doc), so applications will send these inputs.
Test needed: write with a configuration of version 2 (or above). Require
the stored event's ID to equal
`rollup_id("counter_projection", 2, "scope-a", through)`, and require it to
differ from the version 1 ID.

### 3. The writer's rollup records version 1 (class (a))

```diff
@@ build (src/writer.rs)
     let rollup = Rollup {
         projection: config.projection().to_owned(),
-        version: config.version(),
+        version: std::num::NonZeroU32::MIN,
         through_seq,
         state: fold.into_state(),
     };
```

No test caught it, for the same reason as variant 2: the stored-JSON check
in `writer::a_fast_load_from_a_rollup_and_a_tail_matches_a_full_replay`
expects `"version": 1` and uses a version 1 configuration.
Test needed: the version 2 write of variant 2. It should also require
`written.rollup.version == 2` and `"version": 2` in the stored JSON.

### 4. No check for an empty origin actor (class (a))

```diff
@@ WriterConfig::new
         if projection.is_empty() {
             return Err(WriterConfigError::EmptyProjection);
         }
-        if origin.actor.is_empty() {
-            return Err(WriterConfigError::EmptyOriginActor);
-        }
```

It passes `cargo nextest run`. In nextest, `EmptyOriginActor` is only ever
constructed directly (`public_api.rs`, `traits.rs`). Only the doc test on
`WriterConfig` (`src/writer/config.rs`, line 16) refuses the variant, and
only `scripts/check full` runs that doc test. With the variant, an
application that passes `Origin::default()` writes rollups with an empty
origin, which Go's `NewWriter` refuses.
Test needed: in the nextest suite,
`WriterConfig::new("counter_projection", NonZeroU32::MIN, scope, Origin::default())`
must return `Err(WriterConfigError::EmptyOriginActor)`.

### 5. The configuration checks in the wrong order (class (b))

```diff
@@ WriterConfig::new
         let projection = projection.into();
-        if projection.is_empty() {
-            return Err(WriterConfigError::EmptyProjection);
-        }
         if origin.actor.is_empty() {
             return Err(WriterConfigError::EmptyOriginActor);
         }
+        if projection.is_empty() {
+            return Err(WriterConfigError::EmptyProjection);
+        }
```

No test caught it, including the doc tests. Go's `NewWriter` checks the
projection first, and the method's doc says "`EmptyProjection` ..., then
`EmptyOriginActor`". The variant returns a different error only when the
projection and the actor are both empty. An author could write the checks
in either order without noticing.
Test needed: `WriterConfig::new("", NonZeroU32::MIN, scope, Origin::default())`
must return `Err(WriterConfigError::EmptyProjection)`. This is the
counterpart of `scope::tests::the_first_rule_broken_in_go_order_is_the_one_named`.

### 6. Fast load accepts a rollup with no `state` (class (b))

```diff
@@ struct Stored<T> (src/loader/latest.rs)
     through_sequence: i64,
-    #[serde(deserialize_with = "present")]
     state: T,
```

No test caught it, including the doc tests. The approved `Loader` row says
`state` "must be present". The test that drops `state`
(`errors::a_rollup_of_another_state_type_is_refused`, third payload) uses
`CounterState`, and serde refuses an absent field of a struct type whatever
the attribute. Only a state type that may be absent in JSON (an `Option`,
such as the crate's own `Lowest(Option<u64>)` example) shows the
difference. With the variant, such a rollup loads as the `None` state and
gives no `DecodeRollup`. `Writer` never writes a rollup without `state`, so
the input comes only from another writer or from a damaged event. Leaving
the attribute off the second struct is an easy mistake; the attribute on
`Rollup` itself is tested.
Test needed: a fast load over a stored rollup
`{"projection":"p","version":1,"through_sequence":1}` for a state type
whose JSON may be `null` (for example `Option<i64>` or `Lowest`) must give
`FastLoadError::DecodeRollup`.

## Bound beyond every size the tests use (does not fail the slice)

### 7. SHA-256 writes the message length in bits as 32 bits

```diff
@@ fn padded (src/sha256.rs)
-    message.extend_from_slice(&bits.to_be_bytes());
+    message.extend_from_slice(&[0; 4]);
+    message.extend_from_slice(&(bits as u32).to_be_bytes());
```

No test caught it. The digest is wrong only for messages of 512 MiB or
more, which is far larger than any rollup-ID identity. The tests cover a
range of sizes: the padding cases of 3 to 128 bytes, the FIPS examples and
one million bytes. The rule therefore lets this variant through. A test
that would refuse it needs a message of 512 MiB or more, which is too slow
for the 30-second suite.

## Class (c) variants that passed

None. Variants of class (c) were not pursued: hard-coding the projection
name or origin to the values the tests use, or singling out one sequence.

## Variants caught

The test that refused each one is in the table above. Variant 15 is equivalent to the original and is shown only for completeness.

### 8. `latest_from_beginning`

```diff
@@ -50,7 +50,7 @@ where
         .filter()
         .clone()
         .with_schema_types([<Rollup<T> as Payload>::SCHEMA_TYPE]);
-    let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
+    let latest = QueryOptions::default().with_start(Start::Beginning);
     let mut events = pin!(store.query_events(vec![rollups], latest).await);
     let Some(item) = poll_fn(|context| events.as_mut().poll_next(context)).await else {
         return Ok(None);
```

### 9. `through_ge_to_gt`

```diff
@@ -59,7 +59,7 @@ where
     let stored: Stored<T> = serde_json::from_str(event.data.get())
         .map_err(|error| FastLoadError::DecodeRollup(Arc::new(error)))?;
     let seq = event.metadata.seq;
-    if stored.through_sequence < 0 || stored.through_sequence >= seq.get() {
+    if stored.through_sequence < 0 || stored.through_sequence > seq.get() {
         return Err(FastLoadError::RollupThroughSeq {
             through_seq: stored.through_sequence,
             seq,
```

### 10. `existing_ignores_kind`

```diff
@@ -152,7 +152,7 @@ where
 /// `Writer.Write`.
 fn existing<E: StoreError, R>(error: E) -> Result<gotoes::Seq, WriteError<E, R>> {
     match error.existing_seq() {
-        Some(seq) if error.kind() == StoreErrorKind::EventAlreadyExists => Ok(seq),
+        Some(seq) => Ok(seq),
         _ => Err(WriteError::Store(error)),
     }
 }
```

### 11. `start_from_beginning_always`

```diff
@@ -54,7 +54,7 @@ impl<S: EventStore, R: Reducer> Loader<S, R> {
         let start = boundary
             .as_ref()
             .and_then(|boundary| boundary.through_seq)
-            .map_or(Start::Beginning, Start::AfterSeq);
+            .map_or(Start::Beginning, |_| Start::Beginning);
         let options = QueryOptions::default()
             .with_start(start)
             .with_delivery(Delivery::Live);
```

### 12. `boundary_position_rollup_seq`

```diff
@@ -97,7 +97,7 @@ impl<S: EventStore, R: Reducer> Loader<S, R> {
     /// and position as they were.
     pub async fn next(&mut self) -> Option<Result<StreamState, FoldError<S::Error, R::Error>>> {
         if let Some(boundary) = self.boundary.take() {
-            self.fold.resume(boundary.state, boundary.through_seq);
+            self.fold.resume(boundary.state, None);
             let position = boundary
                 .through_seq
                 .map_or_else(StreamPosition::default, |seq| {
```

### 13. `rollup_state_optional`

```diff
@@ -53,7 +53,6 @@ pub struct Rollup<S> {
     pub through_seq: Option<Seq>,
     /// The projection's state after that event. It must be present in
     /// the JSON; whether it may be `null` is `S`'s to decide.
-    #[serde(deserialize_with = "present")]
     pub state: S,
 }
 
```

### 14. `schema_first_only`

```diff
@@ -125,7 +125,7 @@ fn check(filter: &Filter) -> Result<(), ScopeError> {
     if filter.schema_types.is_empty() {
         return Err(ScopeError::NoSourceSchemaTypes);
     }
-    if filter.schema_types.iter().any(String::is_empty) {
+    if filter.schema_types.first().is_some_and(String::is_empty) {
         return Err(ScopeError::EmptySourceSchemaType);
     }
     Ok(())
```

### 15. `fold_position_max`

```diff
@@ -132,7 +132,7 @@ impl<R: Reducer> Fold<R> {
             .reducer
             .reduce(&self.state, event)
             .map_err(|source| ReduceError { seq, source })?;
-        self.position = Some(seq);
+        self.position = Some(self.position.map_or(seq, |p| p.max(seq)));
         Ok(())
     }
 
```
