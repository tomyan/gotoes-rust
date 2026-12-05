Commit: eb6277e1a9d62a82e831b9b35fd255512b7eb54a
Verdict: pass

This is the confirm pass of the rows-first review of slice TK1 (founder
decision 24). It covers the section "Area T: the test kit
(`gotoes-testkit` crate)" of `MAPPING.md` at eb6277e. Round 1 reviewed
3743e24 and failed it with 13 findings. The rows were changed at eb6277e
(`git diff 3743e24 eb6277e -- MAPPING.md`). The Go reference is `d9c89c7`
at `/home/user/gotoes`. Only the rows were reviewed; there is no code
yet.

## Round 1 findings and how eb6277e resolves them

1. The count of the start-position cases that were left out was wrong
   ("eleven"; Go has fifteen, `start_position_contract.go:316-362`).
   **Resolved.** The row says fifteen: ten pairs and five with `LatestN`.
2. The Deadlines paragraph gave 5 s for every read and left out Go's 3 s
   (start-position and latest-schema-type suites) and `closeWakeBound`,
   1 s. **Resolved.** The paragraph now lists each deadline with the
   cases that use it.
3. `caught_up` had no deadline (Go: 5 s, `reader_position.go:28`).
   **Resolved.** The suites call it under 5 s and fail when it has not
   returned by then. Both the Deadlines paragraph and the row say so.
4. `buffered` could not tell a store with no buffer from a buffered
   store whose buffer is empty. **Resolved.** The associated constant
   `HAS_BUFFER` says whether the store has a buffer; it is fixed by the
   store's type, as Go's nil or non-nil `Buffered` is. `buffered` is
   called only when `HAS_BUFFER` is true, and `None` then means the
   buffer is empty.
5. `BehindConsumerBoundBytes` was not exported. **Resolved.**
   `BEHIND_CONSUMER_BOUND_BYTES: usize` (64 KiB) has its own row and is
   public.
6. The snapshot-append case contradicts the builder rule in Go's
   `gotoes.go:83-84` and in slice A8's trait documentation.
   **Resolved as a report.** The row states the contradiction, ports
   Go's case as Go has it, and sends the point to the founder
   (`TIDY.md`, "2026-12-05, slice TK1"). Porting the Go test unchanged
   while reporting the conflict leaves Go as the reference and does not
   settle the question in Rust.
7. The rows did not say which runtime the suites need. **Resolved.**
   The suites need `#[tokio::test(flavor = "multi_thread")]`, and the
   racing case fails at once on a single-thread runtime. A
   single-thread runtime is now refused, not accepted with a silent
   pass.
8. The caller named for `requested_sleeps` could not use the kit.
   **Resolved.** The row now names `gotoes-memorystore`'s lifecycle
   tests, which read it at eb6277e (`src/lifecycle/tests.rs`). It names
   `gotoes`'s tests only for when they become integration tests.
9. `assert_value_type` dropped `'static`. **Resolved.** The bound now
   includes `'static`, and the row gives the reason.
10. `FromNowStart` had Go's name, and `from_now_start` was a provided
    method. **Resolved.** The enum is now `NowStart`, named for
    `Start::Now`, and `StoreFactory::NOW_START` is an associated
    constant. The enum stays `#[non_exhaustive]` as a kind enum.
11. The suite functions were named as nouns. **Resolved.** They are now
    `assert_start_position`, `assert_latest_schema_type`,
    `assert_time_erasure`, `assert_reserved_keys`,
    `assert_seq_ref_encoding`, `assert_snapshot_append`,
    `assert_store_lifecycle`, `assert_behind_consumer` and
    `assert_stream_ordering`. Each is named for a check that panics.
12. The `advance` row did not say that Go's `Advance` with a negative
    duration moves the clock back. **Resolved.** The row now states it,
    and states that a `Duration` cannot express it.
13. The seeded markers of the random seq-ref case were dropped.
    **Resolved as a report.** The row states the loss and why (no trait
    lets a test choose a store's markers), and sends it to the founder
    (`TIDY.md`, "2026-12-05, slice TK1").

The round 1 note on the stand-in store is also answered: the deferral
row now puts it to the founder through the same `TIDY.md` entry.

## The new row: `ManualClock::with_start_instant`

`ManualClock::with_start_instant(self, instant: Instant) -> Self`,
`#[must_use]`, has no Go form. It has a caller now:
`gotoes-memorystore`'s test "given a clock behind the system's ..."
(`src/lifecycle/tests.rs:400-402`) uses that crate's private
`ManualClock::behind` (`src/manual_clock_tests.rs`), and this method
replaces it. Go's `Mock` has no monotonic time apart from its wall time,
so this decides nothing that Go leaves open. A method that consumes
`self` and returns the changed value is idiomatic Rust for setting an
optional property, and it does not need a second constructor.

## Findings

None that changes behaviour, the public API or the truth of a statement.

## Notes for the built slice (to be checked in the cold review)

- Three rows cite `TIDY.md`, "2026-12-05, slice TK1": snapshot append,
  seq-ref encoding and the stand-in store. That entry does not exist at
  eb6277e. The coordinator says the slice writes it. The cold review
  should check that it is there and that it puts all three points (the
  builder contradiction, the unseeded markers and the stand-in
  deferral) to the founder.
- `with_start_instant` on a clone. The `ManualClock` row says "a clone
  is the same clock: it shares the time and the sleeps". If the start
  instant is held per handle, as in the existing private clocks,
  `clock.clone().with_start_instant(i)` gives a handle that shares the
  time moved with `clock` but returns a different `instant`. The
  method's documentation should say whether the start instant is shared
  or belongs to the handle, so that the claim about clones stays true.
- The dependency row adds `rt-multi-thread` to the kit's normal
  dependencies. The kit itself needs only `rt` to refuse a
  single-thread runtime (`Handle::runtime_flavor`). With the feature on
  the kit, a store crate gets the multi-thread runtime through Cargo's
  feature unification without asking for it. If that is the intent, the
  slice should say so in `Cargo.toml` or the row's notes. Otherwise the
  feature belongs in the callers' development dependencies.
- The cold review should check that the racing case's refusal of a
  single-thread runtime is a check that fails, with a message that
  names the reason, and not a skip.
