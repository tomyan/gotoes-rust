Commit: da8f284f54efef40e3d3a6c2639167f7e4ffb52a
Verdict: pass

# Cold review of slice P8: the SQL text of erasure, and the notification an append sends

Confirm pass. The first pass reviewed 53b0720600977621873f2e639e6b2bdc921aa7f4.
Base 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (the checkout's HEAD, and the commit
in `golden/SOURCE`).

The slice's commits are 53b0720 and 289f525. The two `merge:` commits between
base and da8f284 bring other slices' work and are not reviewed here.

No finding changes behaviour on an input the store can produce, the public
API, or the truth of a statement in the diff. Two notes remain; neither
blocks. Note 1 is a decision that belongs to the founder and is written in
the mapping row it concerns.

## What changed since the first pass

`git diff 53b0720 da8f284` over the slice's library files
(`src/bound_statement.rs`, `src/erasure.rs`, `src/erasure/{aggregate,expired,expiry,scope}.rs`,
`src/notification.rs`, `src/lib.rs`, `Cargo.toml`, `public-surface.txt`) is
empty. 289f525 changes tests, the generator, the golden file, `MAPPING.md`,
`PLAN.md` and `FACTORY.md` only, as its message says. I read the library
files again in full against the Go source all the same; the comparison is
below.

## What I ran

- `scripts/check full`: exit 0 ("full gate passed"). It ran on the working
  tree at 1de5e1e; `git diff --stat da8f284 HEAD` lists three files, all under
  `reviews/P8/`.
- The golden file, regenerated with the commands in the generator's header in
  a scratch copy of the Go checkout (`git archive HEAD`, generator copied to
  `postgresstore/zz_gen_test.go`, `DATABASE_URL` unset): the test passes and
  `cmp` reports the output identical to `golden/postgres_erasure.json`. The
  Go checkout itself was not written to; its `git status` is clean.
- Not run again: `cargo mutants`. The first pass ran it on the library files
  (20 mutants, 15 caught, 5 unviable, none missed) and those files have not
  changed.
- `git status` of the Rust repository afterwards: clean apart from this
  report.

## What I compared with Go, and found the same

- `erase_expired_statement` (`src/erasure/expired.rs:39-58`) against
  `postgresstore/erase_expired.go:23-40`: the refusal for a batch size below
  1 with the text of line 24, before anything is built; the SQL text with
  Go's line breaks and tabs; the arguments `ErasableBefore(now)`, watermark,
  batch size in that order. Go's read-only refusal (line 20) is left, by the
  mapping, to the slice that runs the statement.
- `erasure_overdue_statement` (`expired.rs:67-81`) against
  `erase_expired.go:85-91`: the text and the two arguments.
- `erase_aggregate_statement` (`src/erasure/aggregate.rs:16-32`) against
  `postgresstore/erase_aggregate.go:42-60`: scope check first, the text, four
  string arguments in order, unchanged.
- `validate_erase_scope` and `EraseScopeError` (`src/erasure/scope.rs`)
  against `internal/store/erase.go:8-20`: only the empty string is refused,
  the first empty parameter in Go's order is named, the four texts are Go's.
- `EXPIRED_ERASURE_INTERVAL`, `EXPIRED_ERASURE_MARGIN`, `erasable_before`
  (`src/erasure/expiry.rs`) against `internal/store/erase_expired.go:17-29`;
  `ERASURE_BATCH_SIZE` against `postgresstore/shared_reader_erasure.go:31-33`,
  whose comment does say "section 2.12, decided 2026-10-12; chosen, not
  measured".
- `notification_channel`, `NOTIFY_SQL`, `notify_statement`
  (`src/notification.rs:16-39`) against
  `postgresstore/notification_channel.go:21-48`: the channel is the table
  name as given; nothing for no sequences; otherwise one statement with the
  channel and the highest sequence in decimal, both strings.
- `listen_statement` and `quote_identifier` (`notification.rs:44-53`) against
  lib/pq v1.10.9 (the version in Go's `go.mod`) `notify.go:280`
  (`"LISTEN " + QuoteIdentifier(channel)`) and `conn.go:1656-1662` (cut at
  the first NUL, each `"` doubled). The store hands `notificationChannel()`
  to the listener (`postgresstore/shared_reader.go:314`,
  `notification_listener.go:82`). The `unwrap_or(name)` at
  `notification.rs:51` cannot be reached: `split` always yields a first
  piece.
- The parameter types `Parameter`'s documentation states
  (`src/bound_statement.rs:9-17`) against `postgresstore/schema.go:41-50`:
  `seq` is `bigint`, `owner`, `namespace`, `aggregate_type` and
  `aggregate_id` are `text`, `erasure_expires_at` is
  `timestamp with time zone`.

Public surface: every item is `pub(crate)`; `lib.rs` has private `mod` lines
and no `pub use`; the crate exports nothing. The items, their signatures and
their derives match the rows of "Erasure SQL and notifications (slice P8)" in
`MAPPING.md`. `public-surface.txt` holds the derive and `impl` lines of the
new files and nothing `pub`.

`#[expect]`: the three `cfg_attr(not(test), expect(dead_code, ...))` on
`mod bound_statement`, `mod erasure` and `mod notification`
(`src/lib.rs:13-28, 45-52`) give the reason "used by the store, which later
slices add; until then only its tests use it". It holds: nothing outside the
tests calls these modules, and the gate passes, so the lint fires in the
non-test build. No `allow` in any spelling in the slice's files.

No wait, no connection, no driver: the only new dependency is `time`.

## What 289f525 added, checked

- Generator: `p8OddTables` (`Quotes`, `two words`, `quo"te`) are names
  `validateTableName` refuses (`postgresstore/table_name.go:40-61`: only
  `[a-z_][a-z0-9_]*` passes), as the generator's comment and the new test
  comment in `src/notification/tests.rs:135-137` say. The generator sets
  `s.tableName` on a store built on `events`; the statements it records are
  the ones Go's methods build from that field.
- The case counts the Rust tests assert (25, 28, 66, 32, 42, 8) are the
  counts in the regenerated file: the gate passes against a file identical
  to my regeneration.
- `expiry_tests.rs:90-100`: the latest time at offset -00:01 is one minute
  past the latest UTC time; less five minutes is four minutes before it. The
  expected value is right and the function returns it exactly.
- `expiry_tests.rs:34-38` names
  `TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant`
  in `postgresstore/erasure_test.go`: it exists (line 161) and uses a zone
  nine hours from UTC (line 164).
- `MAPPING.md`, the three new rows: the eight Go tests they name exist in
  the files named; both `erase_aggregate_test.go` files hold
  `var _ gotoes.EraserStore = (*...Store)(nil)`.

## The first pass's notes, against da8f284

1. `erasable_before` at the ends of `OffsetDateTime`'s range
   (`crates/gotoes-postgres/src/erasure/expiry.rs:27-34`). **Unchanged; still
   a note for the founder.** Go (`internal/store/erase_expired.go:27-29`)
   returns `now.UTC().Add(-ExpiredErasureMargin)` for every `time.Time`. Rust
   returns `PrimitiveDateTime::MIN` or `MAX` in UTC, and reports nothing,
   when the true result is outside the years -9999 to 9999. That is a value
   put in place of one that cannot be held, in the function that decides what
   a `DELETE` removes. Its direction: at the low end the result is later than
   the true one only by instants before any expiry PostgreSQL can hold; at
   the high end it is earlier, so fewer rows are due. No clock reads either
   range, and for every other `now` the result is exact (13 golden cases, 44
   expiry cases, and now the case just inside the high end). The behaviour is
   in the doc comment, in `expiry_tests.rs`, and in the `store.ErasableBefore`
   row of `MAPPING.md`. It is the slice's own decision where the Rust type
   cannot follow Go, so it is the founder's to accept, or to change to a
   refusal, when approving that row. I do not fail the slice for it because
   it is reported in the row and not hidden.

2. `MAPPING.md`, "Each is checked byte for byte" was wider than what is
   compared for the clock argument of `EraseExpiredEvents`. **Closed.** The
   paragraph now says the generator checks that argument lies between
   `store.ErasableBefore` of the times before and after the call, records it
   as `time:now-margin`, and that the Rust test puts each recorded result in
   its place. That is what `p8CheckClockArgument` and
   `erasure/golden_tests.rs:142-188` do.

3. Process. **Half closed.** `PLAN.md:151` now records `P8` as a slice cut
   out of phase E (a part of E.7 and E.5) and what remains of those slices.
   The rows of `MAPPING.md` are still `proposed`. Nothing here is public, so
   my check 3 has no public item to compare; the lead should not read this
   pass as the founder's approval of the rows.

4. `FACTORY.md`, "Records" named one hand-written golden file as "the
   exception". **Closed.** The paragraph now names `postgres_append.json` and
   `postgres_erasure.json` as hand-run as well, and says nothing checks that
   they were regenerated at the commit in `golden/SOURCE`.

## Not checked

- The commit messages' red counts. I did not rebuild the stubs.
- The generator's comment that 32 bytes is the longest table name
  `validateTableName` accepts. The 32-byte name is accepted (the generator
  builds a store on it); I did not show that 33 is refused. It is a comment
  about Go in the generator and no Rust code depends on it.
- Whether each Go test in the named test files has a Rust equivalent, and
  whether a wrong implementation passes the tests: the fidelity reviewer's
  and the adversary's questions. I did not read their reports.
