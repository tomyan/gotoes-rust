Commit: fb3c261b1208d98e8cc25ebd7075746b9eb65678
Verdict: pass

Confirm pass of the cold review of slice A2c. Round 1 failed 10c72f76 with five findings. This pass checks each finding against fb3c261b (`git diff 10c72f7 fb3c261 -- . ':!reviews'`), and reviews the other changes made since: the `ModeGuard` fix, the new tests, and the `EventSeqRef` row's note on field-name case.

`scripts/check full` at fb3c261b: exit 0 ("full gate passed"). The working tree was clean at that commit.

## Earlier findings

1. **Flaky ULID test: fixed.** The steps are now tested on `next_ulid`, given the bytes for each draw (`crates/gotoes/src/prepare/id/tests.rs`). Those tests do not touch the process-wide `LAST`. The prepare test (`prepare/tests.rs:262-276`) now asserts only the time part, and that two IDs differ. Both hold whatever other tests do to `LAST`. In round 1 the old test failed 14 times in 400 runs of `prepare::tests` at 16 threads. Now 300 runs of all `prepare::` tests at 16 threads gave 0 failures. The one test that still calls `new_ulid` (`id/tests.rs`, `given_ids_of_many_milliseconds_...`) uses times in 2030, which no other test uses. It asserts only that neighbouring random parts differ, and that holds even if `LAST` is changed between its calls.
2. **ULID step size: fixed.** I checked it against `/root/go/pkg/mod/github.com/oklog/ulid/v2@v2.1.0/ulid.go`. `Make` uses `DefaultEntropy()` (lines 131-148), which is `Monotonic(rng, 0)` over a `math/rand` source. With an `inc` of 0, `Monotonic` uses `math.MaxUint32` (line 558). `random()` returns `1 + Int63n(MaxUint32)` (line 629), so a step is from 1 to 2^32 - 1. `MonotonicRead` continues the last value only in its own millisecond (lines 596-605). `crates/gotoes/src/prepare/id.rs:63-72` computes `u64 % (2^32 - 1) + 1`, which is the same range. Because 2^64 ≡ 1 (mod 2^32 - 1), only the step 1 is drawn more often, by one value in 2^64. The MAPPING row states that bias, as at most one part in 2^32, which is a true upper bound. An overflow past 80 bits draws a new random part (`id.rs:52-60`). That is recorded in `TIDY.md` item 4, whose overflow estimate is now computed for steps up to 2^32. `id.rs`, the prepare row of `MAPPING.md` and `TIDY.md` item 4 now describe Go's step correctly. The case where Go's last random part is zero (it draws again, line 597) has probability 2^-80 and does not matter.
3. **`PreparedEvent` and a server building one by hand: fixed.** `prepare.rs:60-62` now says that a hand-built one has had none of Go's checks, which agrees with the row and `TIDY.md` item 1.
4. **"Decoded payload": fixed.** `prepare.rs:55-58` now says "the copy of the caller's payload with its references resolved".
5. **The Go test name: fixed.** `registry/tests.rs` now names `TestEvent_TypeSafety` for both its successful and its failed assertion.

## Changes since round 1

- `ModeGuard` (`crates/gotoes/src/payload/encoding.rs:27-63`). At 10c72f76, `finish` took `previous` and put it back, and then `Drop` ran and wrote `None` over it. That cleared the outer mode whenever a payload's `Serialize` prepared another event. The `restored` flag stops the second write. `encode_replacing` still restores only through `Drop`, which is correct. The new test, `reference_tests.rs`, `given_a_payload_that_prepares_an_event_while_encoded_when_prepared_then_its_own_references_are_kept`, covers the nested case.
- The `EventSeqRef` row now also records that Go matches `batch_index` whatever its case, and that Rust does not. That matches the rule the event model's row already states for field names that differ in case, so it is not a new decision.
- The other new tests (`payload/tests.rs`, `seq()`; `reference_tests.rs`, a payload that fails to encode after a reference; `registry/tests.rs`, Go's quoting of a schema type with a control character, and `Debug` order) change no library code.

## New findings

None.
