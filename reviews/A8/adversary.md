Commit: 6d59a5426236f6efcbcce7f0141cafffe6124869
Verdict: capped

# Slice A8: test adversary, round 2

Round 2 of 2 (the cap). Reviewed 6d59a5426236f6efcbcce7f0141cafffe6124869
against the round-1 report's commit 164be11 (`git diff 164be11 6d59a54`).
Each attempt was applied to a scratch worktree at the commit and run with
`timeout 580 cargo nextest run -p gotoes --no-fail-fast` (424 tests;
all pass at the commit). Paths are under `crates/gotoes/`.

## Summary

The four round-1 survivors (P1 to P4, `EventBatch::push` dropping the
owner, erasure or origin) are now caught by
`batch::tests::given_events_with_every_optional_value_when_prepared_in_a_batch_then_each_value_is_kept`.
The lazy `EventBatch::prepare` iterator and its end after a refusal held
against every variant tried. One variant of the new doubling loop
passed: plain `*=` in place of `saturating_mul`, which panics only when
`max_backoff` is above half of `Duration::MAX` and only after a wait of
more than 2^62 seconds. That is class (b). Round 2 is the last round, so
the verdict is `capped`.

## Round-1 survivors, retried

| # | Wrong implementation (round-1 diff, unchanged) | Caught by |
|---|---|---|
| P1 | `push` rebuilds the params with `EventParams::new` and copies only owner, namespace and id | `batch::tests::given_events_with_every_optional_value_when_prepared_in_a_batch_then_each_value_is_kept` |
| P2 | `push` sets `erasure: None` | the same test |
| P3 | `push` sets `origin: Default::default()` | the same test |
| P4 | `push` sets `owner: None` | the same test |

## New behaviours: attempts that were caught

### i1. The iterator does not end after a refusal

```diff
-            refused = prepared.is_err();
+            let _ = &mut refused;
             Some(prepared)
```

Caught by `batch::tests::given_a_refusal_when_the_iterator_is_advanced_past_it_then_it_has_ended`.

### i2. Every event is prepared on the first advance (eager, stopping at the first refusal)

```diff
-        let mut events = self.events.into_iter().enumerate();
-        let mut refused = false;
-        std::iter::from_fn(move || {
-            if refused {
-                return None;
-            }
-            let (position, params) = events.next()?;
+        let mut all = Vec::new();
+        for (position, params) in self.events.into_iter().enumerate() {
             let prepared = prepare_at(position, params, default_owner, now, markers)
                 .map_err(|cause| PrepareError::new(position, cause));
-            refused = prepared.is_err();
-            Some(prepared)
-        })
+            let refused = prepared.is_err();
+            all.push(prepared);
+            if refused {
+                break;
+            }
+        }
+        all.into_iter()
```

Caught by `batch::tests::given_a_batch_when_prepared_then_each_event_is_prepared_only_when_the_iterator_reaches_it`.

### i3. The refusal is not yielded; the iterator just ends

```diff
             refused = prepared.is_err();
-            Some(prepared)
+            prepared.is_ok().then_some(prepared)
```

Caught by `batch::tests::given_a_refusal_when_the_iterator_is_advanced_past_it_then_it_has_ended`,
`given_a_refusal_at_one_position_...`, `given_a_reference_to_its_own_position_...`
and `given_a_batch_from_one_event_an_iterator_or_an_extension_...`.

### d1. The doubling loop has no early stop at `max_backoff`

```diff
         for _ in 1..count {
-            if wait >= self.max_backoff {
-                break;
-            }
             wait = wait.saturating_mul(2);
         }
```

Caught (by nextest's 10 s timeout) by
`backoff::tests::given_a_long_run_of_errors_then_the_doubling_saturates_at_the_longest`
and `given_a_longest_wait_far_above_the_first_then_the_wait_doubles_past_32_doublings_as_gos_does`,
which call `backoff(u32::MAX)`.

### d2. One doubling too many

```diff
-        for _ in 1..count {
+        for _ in 0..count {
```

Caught by eight `backoff::tests` tests, among them
`given_consecutive_errors_then_each_wait_doubles_up_to_the_longest`.

The round-1 back-off variants (limit `>=`, cap before doubling, limit
checked before `StreamClosed`, count reset after each error) test the
code that this round did not change, and I did not run them again.

## Attempts that passed

### d5. The doubling overflows and panics in place of saturating (class b)

```diff
--- a/crates/gotoes/src/backoff/options.rs
+++ b/crates/gotoes/src/backoff/options.rs
             if wait >= self.max_backoff {
                 break;
             }
-            wait = wait.saturating_mul(2);
+            wait *= 2;
```

Caught by: none (424 passed). `Duration`'s `*=` panics on overflow. The
early stop keeps `wait` below `max_backoff` before each doubling, so an
overflow needs `max_backoff` above `Duration::MAX / 2` and a wait above
`Duration::MAX / 2` (for example `initial_backoff` of
`Duration::MAX / 2 + 1 ns` with `max_backoff` of `Duration::MAX`, at the
second consecutive error). The only test with a huge maximum, `huge` in
`given_a_long_run_of_errors_...`, sets `initial_backoff` to
`Duration::MAX` too, so it stops before doubling; `options(1, u64::MAX)`
sets a maximum of `u64::MAX` ms, far below `Duration::MAX / 2`. Under
the system clock the panic comes only after the previous wait, which is
longer than 2^62 s, so no application reaches it; on a clock an
application controls, it does. The variant is a plain mistake, made
without intent, on inputs outside any realistic use: class (b).

Test needed: in `src/backoff/tests.rs`, with `max_backoff` set to
`Duration::MAX` and `initial_backoff` set to `Duration::MAX / 2` plus one
nanosecond (or a small `initial_backoff` and a count past 100), assert
that `backoff(2)` (or `backoff(200)`) is `Duration::MAX`.

## Class (c) variants that passed

None.

## Entries for TIDY.md

- `reviews/A8/adversary.md`, variant d5, class (b): `BackoffOptions::backoff`
  doubling with `wait *= 2` in place of `wait.saturating_mul(2)` passes;
  it panics when `max_backoff` is above `Duration::MAX / 2` and the wait
  passes `Duration::MAX / 2`. Test that would refuse it: in
  `crates/gotoes/src/backoff/tests.rs`, options with `max_backoff` of
  `Duration::MAX` and `initial_backoff` of `Duration::MAX / 2 + 1 ns`,
  asserting `backoff(2) == Duration::MAX`.
