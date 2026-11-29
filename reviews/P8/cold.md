Commit: f4ef155922755cda9c0226f354dd559b968b7e62
Verdict: pass

# Cold review of slice P8: the SQL text of erasure, and the notification an append sends

Second confirm pass. The first pass reviewed
53b0720600977621873f2e639e6b2bdc921aa7f4 and the first confirm pass
da8f284f54efef40e3d3a6c2639167f7e4ffb52a. Base
895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (the checkout's HEAD, and the commit
in `golden/SOURCE`).

The slice's commits are 53b0720, 289f525, a2bfd0b and 44e46b3. The `merge:`
commits between base and f4ef155 bring other slices' work (table names and
schema, `go_quote`, slice S1) and are not reviewed here, nor are the `docs:`
commits of review reports.

No finding changes behaviour on an input the store can produce, the public
API, or the truth of a statement in the diff. Two notes remain from the
earlier passes; neither blocks. Note 1 is a decision that belongs to the
founder and is written in the mapping row it concerns.

## What changed since da8f284

Library code of the slice, `git diff da8f284 f4ef155` over
`src/bound_statement.rs`, `src/erasure.rs`, `src/erasure/{aggregate,expired,expiry,scope}.rs`
and `src/notification.rs`: one change, in a2bfd0b.
`notification::notification_channel` is removed and `notify_statement`
(`crates/gotoes-postgres/src/notification.rs:13, 29`) calls
`table_name::notification_channel`
(`crates/gotoes-postgres/src/table_name.rs:165-167`), which the table-name
slice added. That function returns its argument unchanged, as the removed one
did and as Go's `Store.notificationChannel` does
(`postgresstore/notification_channel.go:21-23`). The statement
`notify_statement` builds is therefore the same as at da8f284. Every other
library file of the slice is byte for byte what it was.

44e46b3 changes tests, the generator, the golden file and one sentence of
`MAPPING.md`, and no library code, as its message says.

`src/lib.rs` gained three `mod` lines (`go_quote`, `schema`, `table_name`)
from the merged table-name slice; the three `mod` lines of this slice and
their `expect` are unchanged.

## What I ran

- `scripts/check full` at f4ef155 with a clean working tree (`git status`
  empty before and after, HEAD f4ef155 before and after): exit 0, "full gate
  passed", 259 tests run and passed. Run twice; both exit 0.
- The golden file, regenerated with the commands in the generator's header in
  a scratch copy of the Go checkout (`git archive HEAD`, generator copied to
  `postgresstore/zz_gen_test.go`, `DATABASE_URL` unset): the Go test passes
  and `cmp` reports the output identical to `golden/postgres_erasure.json`.
  The Go checkout was not written to; its `git status` is clean.
- Not run again: `cargo mutants`. The first pass ran it on the library files
  (20 mutants, 15 caught, 5 unviable, none missed). The one library change
  since replaces a call to an identity function with a call to another
  identity function.

## What I compared with Go again, and found the same

I read each library file of the slice again against the Go source.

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
  (`src/erasure/expiry.rs`) against `internal/store/erase_expired.go:14-29`;
  `ERASURE_BATCH_SIZE` against `postgresstore/shared_reader_erasure.go:31-33`.
- `NOTIFY_SQL` and `notify_statement` (`src/notification.rs:17-33`) against
  `postgresstore/notification_channel.go:43-48`: nothing for no sequences;
  otherwise one statement with the channel and the highest sequence in
  decimal, both strings.
- `listen_statement` and `quote_identifier` (`notification.rs:38-47`) against
  lib/pq v1.10.9 (the version in Go's `go.mod`) `notify.go:280` and
  `conn.go:1656-1662`: cut at the first NUL, each `"` doubled. The
  `unwrap_or(name)` at `notification.rs:45` cannot be reached: `split` always
  yields a first piece.

Public surface: every item of the slice is `pub(crate)`; `lib.rs` has
private `mod` lines and no `pub use`. The items and signatures match the rows
of "Erasure SQL and notifications (slice P8)" in `MAPPING.md`. The row for
`Store.notificationChannel` and `maxIdentifierBytes` (`MAPPING.md:138`) now
points to the table-name rows (`MAPPING.md:64, 73`), which name
`table_name::MAX_IDENTIFIER_BYTES: usize` and
`table_name::notification_channel(&str) -> &str`; the code has both with
those types. The lines `public-surface.txt` gained since da8f284 are the
table-name slice's.

`#[expect]`: the `cfg_attr(not(test), expect(dead_code, ...))` on
`mod bound_statement`, `mod erasure` and `mod notification` still holds:
nothing outside the tests calls these modules, and the gate passes, so the
lint fires in the non-test build. `notification` now uses one function of
`table_name`; `table_name`'s own `expect(dead_code)` (another slice's) still
fires in both builds, as the passing gate shows. No `allow` in any spelling
in the slice's files.

No wait, no connection, no driver.

## What a2bfd0b and 44e46b3 added, checked

- `MAPPING.md:140`, the new row for `notifyCommitted` running the statement,
  owed by slice E2. The three notification tests it names exist in
  `postgresstore/notification_channel_test.go` (lines 57, 70, 117), and
  `postgresstore/notify_failure_test.go` holds exactly three tests (lines
  108, 122, 138). What the row says of the warning (table, channel, highest
  sequence, batch size) is what `notification_channel.go:49-50` logs.
  `PLAN.md:151` says the same of what remains.
- Generator, `p8OddTables`: the five names added (` events `, `nul\x00name`,
  the empty name, `\tevents\n`, a name beginning with a byte order mark) are
  names `validateTableName` refuses (`postgresstore/table_name.go`: empty is
  refused, and only `[a-z_][a-z0-9_]*` passes), as the generator's comment
  and the sentence in `MAPPING.md:121` say.
- The case counts the Rust tests assert (30, 33, 93, 49, 54, 12) are the
  counts in the regenerated file: the gate passes against a file identical to
  my regeneration.
- `expiry_tests.rs:102-111`: two minutes after the earliest local time at
  offset -01:00 is 62 minutes after the earliest UTC time; less five minutes
  is 57 minutes after it. The expected value is right.
- `expired_tests.rs:57-68`: `BatchSizeBelowOne` and `EraseScopeError` write
  with `write!` and ignore the formatter's width and precision, so the test's
  statement holds for the code.
- `notification/tests.rs:154-168`: Go's `notifyCommitted` does not look at
  the table name (`notification_channel.go:36-48`), and the reference file
  records the notification of a store whose name was set to the empty string;
  the comment says so and does not say a store can be built on that name.
- `notification/tests.rs:66-80`: the filter drops the listen cases that have
  no table and the one for the empty name; the message says "less the empty
  name". The empty name's channel is compared in the notify cases.

## The earlier notes, against f4ef155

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
   range, and for every other `now` the result is exact; 44e46b3 adds a case
   just inside the low end at an offset west of UTC. The behaviour is in the
   doc comment, in `expiry_tests.rs`, and in the `store.ErasableBefore` row
   of `MAPPING.md`. It is the slice's own decision where the Rust type cannot
   follow Go, so it is the founder's to accept, or to change to a refusal,
   when approving that row. I do not fail the slice for it because it is
   reported in the row and not hidden.

2. `MAPPING.md`, "Each is checked byte for byte" and the clock argument.
   **Closed at da8f284; still closed.** The paragraph is unchanged in that
   part and still describes what `p8CheckClockArgument` and
   `erasure/golden_tests.rs` do.

3. Process. **Unchanged.** `PLAN.md:151` records `P8` as a slice cut out of
   phase E. The rows of `MAPPING.md` are still `proposed`. Nothing here is
   public, so my check 3 has no public item to compare; the lead should not
   read this pass as the founder's approval of the rows.

4. `FACTORY.md`, "Records", the hand-run golden files. **Closed at da8f284;
   still closed.** The paragraph names `postgres_erasure.json` as written by
   hand with its generator.

## Not checked

- The commit messages' red counts. I did not rebuild the stubs.
- The generator's comment that 32 bytes is the longest table name
  `validateTableName` accepts. No Rust code of this slice depends on it.
- The merged table-name slice beyond `notification_channel` and
  `MAX_IDENTIFIER_BYTES`: it has its own reviews.
- Whether each Go test in the named test files has a Rust equivalent, and
  whether a wrong implementation passes the tests: the fidelity reviewer's
  and the adversary's questions. I did not read their reports.
