Commit: 53b0720600977621873f2e639e6b2bdc921aa7f4
Verdict: pass

# Cold review of slice P8: the SQL text of erasure, and the notification an append sends

First pass. Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (the checkout's HEAD, and the commit
in `golden/SOURCE`).

No finding changes behaviour on an input the store can produce, the public
API, or the truth of a statement in the diff. Four notes follow; none blocks.
Note 1 is a decision that belongs to the founder and is already written in
the mapping row it concerns.

## What I ran

- `scripts/check full`: exit 0 ("full gate passed").
- The golden file, regenerated with the commands in the generator's header
  (generator copied to `postgresstore/zz_gen_test.go` in the Go checkout, run
  with `DATABASE_URL` unset, copy deleted): `cmp` reports the output identical
  to `golden/postgres_erasure.json`. `git status` of the Go checkout is clean
  afterwards.
- `cargo mutants` over `src/erasure/*.rs`, `src/notification.rs` and
  `src/bound_statement.rs` (output directory outside the repository): 20
  mutants, 15 caught, 5 unviable, none missed. This is the figure the commit
  message gives.
- `git status` of the Rust repository after all of this: only `reviews/P8/`
  is untracked.

## What I compared with Go, and found the same

- `erase_expired_statement` (`src/erasure/expired.rs:39-58`) against
  `postgresstore/erase_expired.go:23-40`: refusal for a batch size below 1
  with the text of line 24; SQL text with Go's line breaks and tabs; arguments
  `ErasableBefore(now)`, watermark, batch size in that order. The refusal
  comes before anything is built, as in Go (after Go's read-only refusal,
  which the mapping leaves to the slice that runs the statement).
- `erasure_overdue_statement` (`expired.rs:67-81`) against
  `erase_expired.go:85-91`: text and the two arguments.
- `erase_aggregate_statement` (`src/erasure/aggregate.rs:16-32`) against
  `postgresstore/erase_aggregate.go:47-66`: scope check first, text, four
  string arguments in order.
- `validate_erase_scope` and `EraseScopeError` (`src/erasure/scope.rs`)
  against `internal/store/erase.go:8-20`: only the empty string is refused,
  the first empty parameter in Go's order is named, the four texts are Go's.
- `EXPIRED_ERASURE_INTERVAL`, `EXPIRED_ERASURE_MARGIN`, `erasable_before`
  (`src/erasure/expiry.rs`) against `internal/store/erase_expired.go:17-29`;
  `ERASURE_BATCH_SIZE` against `postgresstore/shared_reader_erasure.go:33`.
- `notification_channel`, `NOTIFY_SQL`, `notify_statement`
  (`src/notification.rs:16-39`) against
  `postgresstore/notification_channel.go:21-48`: the channel is the table
  name; nothing for no sequences; otherwise one statement with the channel
  and the highest sequence in decimal, both strings.
- `listen_statement` and `quote_identifier` (`notification.rs:44-53`) against
  lib/pq v1.10.9 `notify.go:280` (`"LISTEN " + QuoteIdentifier(channel)`) and
  `conn.go:1656-1662` (cut at the first NUL, each `"` doubled). The store
  passes `notificationChannel()` to the listener
  (`postgresstore/shared_reader.go:314`,
  `notification_listener.go:82`).
- "Go reads no payload": `.Extra` is read only in Go test files; the reader
  receives with `case _, open := <-notifications`
  (`postgresstore/shared_reader.go:383, 404`).
- The Go tests the Rust test comments name all exist at the stated files, and
  the statements quoted from them (`batch size %d is below 1` for 0 and -1;
  ten minutes, four minutes, an hour; `table=events`, `channel=events`;
  `fmt.Sprintf("LISTEN %s", pq.QuoteIdentifier(channel))`; the erase-scope
  table's values) are what those tests hold.
- Design text (`docs/design/event-storage.md`, "Notifications are wake-ups",
  "Erasure", "Event Erasure"): one notification per append carrying the
  highest sequence; every minute; batches of 1,000; five minutes after expiry;
  at or below the persisted watermark. Nothing in the slice contradicts it.

Public surface: every item is `pub(crate)`; `lib.rs` adds three private
`mod` lines and no `pub use`; the crate still exports nothing. The items, their
signatures and their derives match the rows of "Erasure SQL and notifications
(slice P8)" in `MAPPING.md`. Those rows are `proposed`, not approved (note 3).

`#[expect]`: the three new `cfg_attr(not(test), expect(dead_code, ...))` in
`src/lib.rs:12-35, 45-52` give the reason "used by the store, which later
slices add; until then only its tests use it". That holds: nothing outside the
tests calls these modules, and the gate shows the lint fires in the non-test
build. No `allow` in any spelling in the diff.

No wait, no connection, no driver: the only new dependency is `time`.

## Notes (not blocking)

1. `crates/gotoes-postgres/src/erasure/expiry.rs:27-34`, `erasable_before`
   returns a different instant from Go's for a `now` within five minutes of
   the earliest time `OffsetDateTime` holds, or whose UTC form is past the
   latest. Go (`internal/store/erase_expired.go:27-29`) returns
   `now.UTC().Add(-ExpiredErasureMargin)` for every `time.Time`; Rust returns
   `PrimitiveDateTime::MIN` or `MAX` in UTC and reports nothing. This is a
   value put in place of one that cannot be held, in the function that decides
   what a `DELETE` removes. I checked its direction: at the low end the result
   is later than the true one only by instants no `OffsetDateTime` expiry can
   hold, and at the high end it is earlier, so fewer rows are due; no clock
   reads either range; for every other `now` the result is exact (13 golden
   cases including years 1 and 9999, and the 44 expiry cases). The behaviour
   is stated in the doc comment, tested in `expiry_tests.rs:47-83`, and
   written in the `store.ErasableBefore` row of `MAPPING.md`. It is the
   slice's own decision where the Rust type cannot follow Go, so it is the
   founder's to accept or to change to a refusal when approving that row. I
   do not fail the slice for it because it was reported in the row and not
   hidden.

2. `MAPPING.md`, the section's first paragraph: "Each is checked byte for
   byte, text and arguments, against `golden/postgres_erasure.json`". For the
   statement of `EraseExpiredEvents` the first argument is not in the file as
   Go sent it: Go reads the clock, and the generator replaces the argument
   with `time:now-margin` after checking that it lies between
   `store.ErasableBefore` of the times before and after the call and is in
   UTC (`golden/gen/postgres_erasure_gen_test.go.txt`, `p8CheckClockArgument`).
   The Rust test (`erasure/golden_tests.rs:142-181`) puts the 13 recorded
   `ErasableBefore` results in its place. The chain holds; the sentence is
   slightly wider than what is compared. The generator's own comment says
   what is done.

3. Process, outside the diff. `PLAN.md` has no slice `P8` (its phases are A
   to H; time-based erasure SQL would fall under E7), although `FACTORY.md`
   says each slice has an ID from `PLAN.md`; `P2` and `P3` were merged the
   same way. `PLAN.md` section 6 says mapping rows are approved before an
   area is built; these rows are `proposed`. Nothing here is public, so my
   check 3 has no public item to compare, but the lead should not read this
   pass as the founder's approval of the rows.

4. `FACTORY.md`, "Records": "The exception is `golden/sse_internal.json`".
   `golden/postgres_erasure.json` is a further file `scripts/gen-golden` does
   not write (it has its own generator test and header commands), as
   `postgres_append.json` and `postgres_query.json` already were before this
   slice. The sentence was untrue before this commit and this commit adds one
   more file to what it leaves out.

## Not checked

- The commit message's red count ("25 of the 28 tests failed" with stubs). The
  slice does have 28 tests; I did not rebuild the stubs.
- The generator's comment that 32 bytes is the longest table name
  `validateTableName` accepts. The 32-byte name is accepted (the generator
  builds a store on it); I did not show that 33 is refused. It is a comment
  about Go in the generator and no Rust code depends on it.
- Whether each Go test in the six named test files has a Rust equivalent: the
  fidelity reviewer's question. I did not read `reviews/P8/fidelity.md`.
