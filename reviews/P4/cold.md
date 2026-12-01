Commit: 32c2352385c724277497e2bb2a0afc077f6aec30
Verdict: fail

# Cold review of slice P4: gap marker and checkpoint records

Reviewed: `git diff 32c2352^ 32c2352`, read against Go `gotoesdev/gotoes` at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/gap_fill.go`,
`watermark_checkpoint.go`, `persisted_watermark.go:88-123`,
`reader_error_class.go:36-63`, `query_match.go:92-100`, `contiguity.go:13-24`,
`internal/system/types.go`, `lib/pq` v1.10.9 `QuoteLiteral`, Go 1.24.7
`encoding/json` and `time`).

## What I ran

- `scripts/check full` at HEAD 32c2352 (working tree clean except the
  untracked `reviews/P4/` and `adv-P4/`): exit 0, 656 tests passed.
- The generator `golden/gen/postgres_records_gen_test.go.txt`, by the commands
  in its header, in a copy of the Go worktree at 9bdd029 with go1.24.7. The
  output equals `golden/postgres_records.json` in every section except the 38
  gap marker cases of kind "direct row" and "direct message", which hold
  Go's clock and a random ULID, as the header says. The 72 composed cases,
  the 38 checkpoints, the 133 loads, the 1,260 rows and the three text tables
  are identical.
- Go probes of `json.Unmarshal` into a copy of `system.GapFilledCheckpoint`
  for inputs outside the golden table (dotless i and capital dotted I in a
  field name, `1e2`, `-0`, a time then `null`, lone and doubled surrogates,
  year 0, `+23:59`, `.Z`, 30 February, hour 24, second 60). I read Go's
  `foldName`/`foldRune` (`encoding/json/fold.go`): a non-ASCII rune folds to
  an ASCII letter only for U+017F and U+212A, which is what
  `checkpoint_decode.rs:235-243` does. I found no decoding difference beyond
  the two the mapping states.

## Findings

### 1. The checkpoint error's id is not quoted as Go quotes it, and the mapping says it is (truth of a statement; behaviour)

`crates/gotoes-postgres/src/checkpoint.rs:74` and `:91` write the id with
`crate::go_quote::quote` (slice P1), which decides what is printable from
Rust's Unicode tables (`go_quote.rs:56-69`, Unicode 17 in Rust 1.97). Go
writes it with `%q` (`postgresstore/reader_error_class.go:52` and `:61`),
whose `strconv.IsPrint` is Unicode 15 in Go 1.24. For the characters assigned
in Unicode 16 and 17 the texts differ. Reproduced with U+1C89: Go 1.24.7
prints `watermark checkpoint "contiguous-Ᲊ" at sequence 3 in
quote_events claims sequence 5`; Rust 1.97 treats U+1C89 as printable by the
test `go_quote::is_printable` uses (`['a', c]` through `escape_debug`
returns 2 characters), so `quote` writes the character itself.

The P4 row for `malformedCheckpointError` (`MAPPING.md:348`) says "The text
is Go's word for word up to the cause", and the commit message says "with
Go's texts". That is not true for an id holding one of those characters.
The crate already holds a `%q` written from Go 1.24.7's table
(`schema_check/go_quote.rs`, slice P5), and `MAPPING.md:313` records that
which of the two the crate keeps is owed to the founder. This slice adds a
caller of the P1 one without saying so in its rows or in row 313. The
handover note (`handover/P4.md` at 2c95d2b, item 10) knows of the
difference; the mapping row does not state it.

Fix: either state the exception in the row at `MAPPING.md:348` (and name
this caller in row 313), or quote with the table-based `%q`; which `%q` to
keep is the founder's decision, not the slice's.

### 2. `PLAN.md` has no entry for slice P4 (record; does not change behaviour)

`PLAN.md:149-154` lists the slices cut out of phase E ahead of their order
(P3, P2, P8, P9, P7), each with what it takes from phase E and what remains.
P4 is not listed, and this commit does not add it, though it takes parts of
E.3 (the marker row and the no-wait message) and E.4 (the checkpoint values
and the reading of a stored checkpoint). `FACTORY.md` says each slice has an
ID from `PLAN.md`. P1 and P5 are also missing, so this is not new to P4.
The `MAPPING.md` rows name what remains for E3 and E4, so nothing is lost;
the plan does not say it.

## Checked and found as Go does

- `GapMarker::to_json`, `GapFilledCheckpoint::to_json` (`system.rs:73-106`):
  field order and names from `internal/system/types.go:16-27`; time through
  `format_utc` is Go's `RFC3339Nano` in UTC; strings through `json_string`
  escape `<`, `>`, `&`, U+2028, U+2029, use `\b`/`\f` (Go 1.22+) and lower-case
  hex, as `encoding/json` does.
- `YearOutOfRange` text equals `json.Marshal`'s for a year outside 0 to 9999
  (`time.Time.appendStrictRFC3339`; with a UTC time only the year check
  applies). `in_utc` (`go_time.rs:33-37`) checks only `year >= 0`; the upper
  bound comes from `OffsetDateTime` without the `large-dates` feature, which
  no crate in the workspace enables (`cargo tree --workspace -e features -i
  time`), and `go_time/tests.rs:100` would fail if one did.
- `EncodeError` texts equal `gap_fill.go:118` and `watermark_checkpoint.go:173`.
- `new_gap_marker_row` and `no_wait_fill_message` (`gap_marker.rs:43-94`)
  match `gap_fill.go:94-127`: id `gap-%d-<ulid>`, aggregate id `gap-%d`,
  `created` in UTC, detector `reader`, the message byte for byte (tabs and
  line breaks), every value through `quote_literal`.
- `quote_literal` (`literal.rs:13-19`) is `lib/pq` v1.10.9 `QuoteLiteral`,
  quotes doubled before backslashes, ` E'...'` with the leading space.
- `checkpoint_id` (`checkpoint.rs:28-30`): Rust `{:020}` puts the sign inside
  the width as Go's `%020d` does (`i64::MIN` and `-5` checked in the golden
  loads).
- `watermark_of_checkpoint` (`checkpoint.rs:104-121`) follows
  `persisted_watermark.go:115-122`: decode, then compare the id with
  `checkpointID` of the claimed sequence, character for character.
  `Error::source` is Go's `Unwrap` (cause only for the decode failure).
- `GapFilledCheckpoint::from_json` (`checkpoint_decode.rs`): zero value,
  `null` fields and payload, case folding, last-of-repeats, unknown fields,
  escape-free time, int64 range, nesting limit (Go's scanner refuses a parse
  state stack deeper than 10,000; a field value of depth 10,000 is level
  10,001 and is refused at `checkpoint_decode.rs:173`). The two stated
  differences (error text; four time forms refused) are as the row at
  `MAPPING.md:349` says.
- `is_internal_row` (`internal_row.rs:15-23`) is `query_match.go:94-100`.
- Every item is `pub(crate)`; signatures match the P4 rows of `MAPPING.md`
  (lines 333-353). `public-items.txt` is unchanged; the new
  `public-surface.txt` lines are the derives and impls of the new
  crate-private types.
- The new `#[cfg_attr(not(test), expect(dead_code, ...))]` attributes in
  `lib.rs` fire (the gate passes) and the reason holds: nothing outside a test
  build reaches the new modules until the store is added.

## Open for the founder, stated in `MAPPING.md` and not held against the slice

- A stored checkpoint whose time is one of the four forms Go's `time.Time`
  decoder accepts outside RFC 3339 is read by Go and refused here
  (`MAPPING.md:349`, after area A's "times in JSON: decoding"). In Go a
  refused checkpoint is an unrecoverable reader failure
  (`reader_error_class.go:69-73`), so the two stores behave differently on
  such a row.
- A negative watermark's id (`MAPPING.md:345`), a `null` or `{}` payload read
  as watermark 0, and the design document's one-field gap marker payload
  (`MAPPING.md:333`) follow Go's code; `handover/P4.md` (2c95d2b) lists them
  for the founder.
- All P4 rows are `proposed`, not approved.
