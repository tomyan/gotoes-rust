Commit: 42f9ce3c6d2b8e4cd1cd7b7f1c5a3b87390ede74
Verdict: pass

## Confirm pass (round 2)

Reviewed `git diff 81f5183 42f9ce3` (fixes `20d6db1`, `9e25c1c`, `42f9ce3`).

Gate: `scripts/check fast` at 42f9ce3, in a scratch worktree with its own target directory (`CARGO_BUILD_JOBS=2`), exited 0: 3369 tests run, 3369 passed, 26.1 s. The worktree has been removed. The deep gate passed on the push of 42f9ce3, as the brief reports; I did not rerun it.

Round-1 findings:
1. Fixed. `crates/gotoes-client/src/stream/resend.rs:215-216`: `unknown_delivery`'s doc comment is now directly above `fn unknown_delivery` (`:217`). `start_after` (`:204-206`) keeps only its own two-line doc. No code changed.
2. Fixed. `MAPPING.md:309` now says the rule is `gotoes::EventMetadata::is_erasable` with the margin in `gotoes::expired_erasure` (slice T24, decision 109), and that the private copies were the state before. This agrees with `crates/gotoes-memorystore/src/erasure.rs`.
3. Fixed. The five `ScriptedStream` method rows in "The scripted stream (slice T24)" now say the methods carry no `#[must_use]` of their own, because the type carries it and `clippy::double_must_use` refuses it on the methods. This matches `crates/gotoes-testkit/src/scripted.rs`, which does not change. `TIDY.md` "2026-12-31, slice T24" item 11 records the change to the approved rows for the founder.

The fixes add no new problem:
- The new test `support_tests::given_the_first_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it` (`crates/gotoes-testkit/src/contract/support_tests.rs:68-85`) mirrors the second-stream test. It appends to `scope-a` and expects the panic text naming `a`. This kills a `nothing_more_from_any` (`support.rs:215-231`) that keeps only the last stream's poll, as the adversary's S1 describes. The wait is still bounded by `WINDOW` through `tokio::time::timeout`. Like the second-stream test, it does not close the store before the panic.
- `TIDY.md` item 11 says what the three commits do. Its statement that fidelity passed matches `reviews/T24/fidelity.md` at 81f5183.

Not a finding on the commit: the working tree I was started in has an uncommitted change to `reviews/T24/fidelity.md`. I did not make it and did not touch it.

## Round-1 report (at 81f5183, verdict fail)


Cold review of slice T24 at 81f5183 against origin/main at 2025617 (`git diff 2025617 81f5183`, 23 commits), Go reference `8fb72a1`.

Gate: `scripts/check full`, run in a scratch worktree with its own target directory (`CARGO_BUILD_JOBS=2`), exited 0: format, structure, lints, tests (3368 run, 3368 passed, 3 slow, 26.9 s beside other builds), doc tests, docs and dependencies. The worktree has been removed.

What I checked and found to agree:
- The erasure rule against Go `internal/store/erase_expired.go:16-28` and `memorystore/erase_expired.go:55-75`:
  - `gotoes::expired_erasure::{MARGIN, INTERVAL, erasable_before}` and `EventMetadata::is_erasable` (`crates/gotoes/src/store/expired_erasure.rs`, `crates/gotoes/src/event.rs:136-154`) match Go. The comparison is strict `<`, the result is in UTC, and the saturation is the same as in both removed copies.
  - The memory store computes `erasable_before` once for each event, where Go computes it once for each run. Both use the same `now`, so the result is the same.
  - PostgreSQL's statements and health still take `erasable_before(now)`.
  - The loops sleep `INTERVAL`. The PostgreSQL loop's earlier `unsigned_abs()` of one minute is the same value.
  - The golden test still compares both constants with Go's recorded values.
- Finding 165: `query_match.rs` now calls `metadata.is_expired(now)`, which is the same rule (`<=`) as the removed `expired_at`.
- Finding 164: `query::resolve` and `Started::of` (`crates/gotoes-memorystore/src/query.rs:118-137`, `stream.rs:60-73`) build the same selection, resolved start and `Started` as the two removed copies. The live path still turns a refusal into `QueryStream::refused(Error::NotSupported(..))`.
- `gotoes-sqlite` has no change in the diff, and builds and passes in the gate.
- `ScriptedStream` (`crates/gotoes-testkit/src/scripted.rs`) matches its rows in type, bounds, `Unpin`, `Send`, `Debug` and behaviour, with one exception (finding 3).
- The four moved streams keep their answers and items:
  - the server's `Items` takes them from `Starts`;
  - `PacedStream` and `PulledStream` answer `Ok(None)`, and `PulledStream` still counts drops, through `CountsDrop`;
  - the projection's stream answers `Err(NotSupported)` for all three, and still panics when polled after its end.
- The client refactors of findings 153 and 154 parse and compute the same values as before:
  - `fields::sequence` and `sequence_text` against the old `parse_id`, `read_after` and `end`;
  - `smaller_of` and `below` against the old `min` and `first.seq - 1`.
- `MAPPING.md` rows `:667`-`:669` and `:1132` (PostgreSQL) were updated, as the rows review asked.

## Findings

1. **A doc comment now sits on the wrong function** (item 7).
   - Where: `crates/gotoes-client/src/stream/resend.rs:204-217`.
   - Commit `b30034b` (finding 154) inserted `start_after` and `below` between `unknown_delivery`'s doc comment and `unknown_delivery`.
   - Result: `start_after` now has a four-line doc that begins "The refusal of a request whose delivery has changed, which a resend does not do: the options' delivery is kept." and then describes the start. `unknown_delivery` (`:217`) has no doc.
   - How I know: lines 204-210 at 81f5183, and the hunk at `resend.rs` in `git diff 2025617 81f5183`.
   - Fix: move lines 204-205 to just above `fn unknown_delivery` (`:217`).

2. **The memory store's erasure row in `MAPPING.md` still describes the private copies this slice removed** (item 7).
   - Where: `MAPPING.md:309`, the row for `Store.eraseExpired` and `erasable` in "Store core (slice M1)". It still says "The margin and `erasable_before` are private copies of `gotoes-postgres`'s (slice P8); both stores' copies belong in `gotoes`".
   - Why it is wrong: at 81f5183 the memory store has neither. `crates/gotoes-memorystore/src/erasure.rs` calls `EventMetadata::is_erasable`, and `gotoes-postgres`'s `erasure/expiry.rs` is deleted.
   - The slice updated the matching PostgreSQL rows (`:667`-`:669`, `:1132`), but not this one.
   - Fix: say that the rule is `gotoes::EventMetadata::is_erasable` and `gotoes::expired_erasure` (section "The erasure rule for stores (slice T24)"), as the PostgreSQL rows now do.

3. **`ScriptedStream`'s constructor and builder methods do not carry the `#[must_use]` their rows state** (item 3).
   - Where: `MAPPING.md` "The scripted stream (slice T24)". Its rows give `ScriptedStream::new`, `polled_by`, `with_start_after`, `with_window` and `with_start_time` each as "`#[must_use]`".
   - What the code has: `crates/gotoes-testkit/src/scripted.rs:41`, `:48`, `:61`, `:70` and `:79` carry no attribute. Only the type does (`:30`), and `public-surface.txt` shows none on the methods, where the kit's `ForwardingStore` builders carry `#[must_use]`.
   - Effect: none today. A discarded result still warns through the type's own `#[must_use]`, and adding the attribute to the methods would fire `clippy::double_must_use`.
   - So the code is the right shape and the rows say something the item does not have.
   - Fix: change the five rows to say the methods return the `#[must_use]` type and carry no attribute of their own. Do not add the attribute.

No other finding. I found no behaviour that differs from Go, and no public item outside the approved rows besides finding 3. I found no idiom finding on the new items, and no new `#[expect]`. I found no swallowed failure or wait without a deadline: `nothing_more_from_any` waits on `WINDOW` through `tokio::time::timeout`.
