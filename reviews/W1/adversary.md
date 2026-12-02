Commit: 7103c526ed1169c4d174c8825164d581fead9720
Verdict: pass

# Slice W1: test adversary, confirm of 7103c52

`7103c52` changes only `MAPPING.md`, `TIDY.md` and the reports under `reviews/W1/` since `677519f`. `git diff --name-only 677519f..7103c52 -- . ':!reviews' ':!MAPPING.md' ':!TIDY.md'` is empty, so no source, test or golden file changed. The `MAPPING.md` edits add slice B1 to the slices that check an event object's sequence (the §8 row and point 14), and the `TIDY.md` edit withdraws one W1 entry. Neither changes behaviour. The attempts below were run at `677519f`, and they still apply.

At `7103c52`, `cargo nextest run -p gotoes-protocol --no-fail-fast` under a 300-second timeout runs 109 tests, and all 109 pass.

No wrong implementation of class (a), (b) or (c) passed.

---

The report of `677519f` follows unchanged. All the attempts in it were run at `677519f`.

# Slice W1: test adversary, round 2 confirm (the last)

I reviewed `677519f` against `PROTOCOL.md` at gotoes-meta `095fe02`. The round-2 report (`78b0af5`, of `8c0e026`) was `capped` on three class (b) survivors: N13, N14 and N25. `677519f` adds tests for them, changes the escaped-name reader test, and changes documents. I worked in a detached throwaway worktree of `677519f` under the scratchpad. I ran each attempt with `cargo nextest run -p gotoes-protocol --no-fail-fast` under a 300-second timeout, then reverted it. At `677519f` the crate has 109 tests, and all of them pass.

I made 8 attempts, and all 8 were caught. N13, N14 and N25 are now refused. No wrong implementation of class (a), (b) or (c) passed.

## The round-2 survivors, re-tried

### N13. A negative `batch_index` checked before the marker's range: caught

```diff
--- a/crates/gotoes-protocol/src/seq_ref.rs
+++ b/crates/gotoes-protocol/src/seq_ref.rs
@@ fn problem(
+    if batch_index < 0 {
+        return Some(SeqRefProblem::NotEarlier { batch_index });
+    }
     if !(MARKER_MIN..=MARKER_MAX).contains(&marker) {
```

Caught by `seq_ref::tests::given_a_negative_batch_index_then_the_marker_is_checked_first`.

### N14. A negative `batch_index` checked before the repeat: caught

```diff
@@ fn problem(
+    if batch_index < 0 {
+        return Some(SeqRefProblem::NotEarlier { batch_index });
+    }
     if !seen.insert(marker) {
```

Caught by `seq_ref::tests::given_a_negative_batch_index_then_the_marker_is_checked_first`.

### N14b. The marker added to `seen` first, then the negative index checked, then the repeat: caught

```diff
@@ fn problem(
-    if !seen.insert(marker) {
+    let fresh = seen.insert(marker);
+    if batch_index < 0 {
+        return Some(SeqRefProblem::NotEarlier { batch_index });
+    }
+    if !fresh {
         return Some(SeqRefProblem::MarkerRepeated { marker });
     }
```

Caught by `seq_ref::tests::given_a_negative_batch_index_then_the_marker_is_checked_first`.

### N25. In a response, a later `null` does not replace an earlier value: caught

```diff
--- a/crates/gotoes-protocol/src/fields.rs
+++ b/crates/gotoes-protocol/src/fields.rs
@@ impl<'de> Visitor<'de> for ObjectVisitor {
             let value = map.next_value::<Box<RawValue>>()?;
+            if value.get() == "null" && object.values.contains_key(&name) {
+                object.twice.get_or_insert(name);
+                continue;
+            }
             if object.values.insert(name.clone(), value).is_some() {
```

Caught by `append::response_tests::given_a_field_whose_last_value_is_null_then_it_is_absent` and `batch::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts`.

## Attempts on what 677519f changed

### N27. An earlier `null` is kept and a later value is ignored: caught

The reverse of N25: once a field has been written as `null`, a later value does not replace it.

```diff
@@ impl<'de> Visitor<'de> for ObjectVisitor {
             let value = map.next_value::<Box<RawValue>>()?;
+            if object.values.get(&name).is_some_and(|v| v.get() == "null") {
+                object.twice.get_or_insert(name);
+                continue;
+            }
             if object.values.insert(name.clone(), value).is_some() {
```

Caught by `append::response_tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts` (the new case `{"seq":null,"seq":7}`).

### E1. Field names borrowed as `&'de str` (round 1's M21): caught

```diff
-        while let Some(name) = map.next_key::<String>()? {
+        while let Some(name) = map.next_key::<&'de str>()? {
+            let name = name.to_owned();
```

Caught by `public_api::given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string`. The test now writes `"id"` and `"seq_refs"`, so this edit now fails from a string as well as from a reader.

### E2. Field names read as the text sent, with the quotes trimmed and no escapes decoded: caught

```diff
-        while let Some(name) = map.next_key::<String>()? {
+        while let Some(name) = map.next_key::<Box<RawValue>>()? {
+            let name = name.get().trim_matches('"').to_owned();
```

Caught by `public_api::given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string`, and by no other test.

## Not attempted

- **A later `null` treated differently for each response type** (for example kept only in `HealthResponse` or the `error` object of `ErrorBody`). All response types read objects through the one `ObjectVisitor`, which has no knowledge of the type. A different behaviour for one type would need a deliberate, per-type edit. Any edit to the shared visitor is caught by the `AppendResponse` and `BatchResponse` tests.
- **The edits to `MAPPING.md`, `TIDY.md`, `golden/protocol_examples.json`, the `# Errors` doc of `ErrorBody::decode`, and the comments that cite W17** change no behaviour.

## Class (c) variants that passed

None.

## Observations (not variants, do not affect the verdict)

- In `given_a_negative_batch_index_then_the_marker_is_checked_first`, the third case (`(A, 0), (B, -1)`) asserts the problem but not the position. The position comes from the loop in `validate_seq_refs` and not from `problem`, and other tests assert it, so this has no effect on the verdict.
- The escaped-name test covers escapes in requests only. Responses read their names through the same visitor, so E1 and E2 are caught for them as well.
