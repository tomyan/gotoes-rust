Commit: 50874b4cb4fb5a98d9014e25d3d1efdb9d50af81
Verdict: fail

## Cold review of slice I5b at `50874b4`

Base `ba372f0`. Go reference `/home/user/gotoes` at `d9c89c7`. I read `CLAUDE.md`, the `MAPPING.md` rows the slice touches, `TIDY.md` "2026-12-04, slice I5b", `reviews/I5b/rows.md`, and all of `git diff ba372f0 50874b4`. I compared the code with Go's `postgresstore/buffer.go`, `buffer_stats.go`, `shared_reader_failure.go` (`readerProblem.record`, `checkpointRetryAt`) and `health_evaluate.go` (`problemEscalated`, `erasureOverdueAlerting`).

`scripts/check full` exits 0 ("full gate passed").

### What I checked and found correct

- Buffer, `Option<Seq>` in place of Go's 0. `None < Some(_)` gives Go's `position < floor` (`buffer.go`; `reader_buffer.rs:130`), and `first_above`'s `Some(seq) <= position` gives Go's `Seq > seq` search (`buffer.go:59-61`; `event_buffer.rs:105-108`). Eviction sets `Some(evicted seq)` as Go's `buffer.go:51` does. Prefill takes `seq - 1` and reads 1 as `None`, which is Go's 0; the subtraction cannot overflow because `Seq >= 1`. `stats` builds `held` from the front and back entries, where Go sets `OldestSeq` and `NewestSeq` only when there are entries (`buffer.go:80-87`). `ReaderBuffer::stats` adds the watermark.
- `EventBuffer`'s fields and `ReaderBuffer::buffer` are now private (TIDY a0fbc58 entry 6). Nothing in `buffer/` is `pub(super)` except a test helper.
- `ReaderProblem::record` matches Go's `record` (`shared_reader_failure.go:34-45`). It sets `since` once, counts attempts, and resets `back_off` when the attempt progressed. It carries both clock readings into `ReaderFailure`.
- `problem_escalated` and `erasure_overdue_alerting`. For readings taken out of order, `saturating_duration_since` gives zero, which is below both thresholds. Go's negative duration is below them too, so the results are the same.
- The default log writes the watermark as `Int(0)` for `None`, as Go writes 0.
- `StoreError` with kind `Other` for `TableNameError`, `ApplySchemaError` and `Error`. `Error` delegates to the error it holds. Go returns no sentinel from these paths.
- Public surface: `public-items.txt` and `public-surface.txt` match the rows (`ReaderFailure` with `age()`, `BufferStats { held, watermark }`, the three `StoreError` impls). `ReaderErrorCause` moved unchanged into `reader_error/cause.rs`. No test was removed (I compared `#[test]` counts per file).
- Every golden case left out is recorded in `TIDY.md` "2026-12-04, slice I5b", item 2: the buffer goes from 53 to 51 scripts and from 1958 to 1881 steps, 21 reads at a position below 0 are skipped, and 3 of the 15 reader-error records are left out.

### Findings

1. **`MAPPING.md:302` (the row "Go's buffer driven with sequences of 0 and below") does not describe what the replay does.** The row says the replay "runs the scripts whose entries, positions, floors and watermarks are all at 0 or above, reading 0 as `None`, and counts them; the others have no Rust form."
   - What the code does: `has_rust_form` (`crates/gotoes-postgres/src/buffer/tests/golden.rs:226`) keeps a script when its entries are at 1 or above and its `Cover` watermarks are at 0 or above. It does not look at positions or floors.
   - Scripts with reads below 0 are still run. `run` (`golden.rs:168`) skips those reads, and `check` skips their read comparison (`golden.rs:221`). The test counts 21 such reads in the 51 scripts it runs (`golden.rs:262`).
   - It also silently drops erased sequences below 1 from `Erase` steps (`golden.rs:180-185`). Neither the row nor `TIDY.md` mentions this. It changes nothing in Go's results, because no entry is below 1.
   - `TIDY.md` item 2 describes the run correctly. The row was written before the code (it is the same as at `141796b`), and the code went another way.
   - Fix: change the row to say what the test does: scripts whose entries are at 1 or above and whose covered watermarks are at 0 or above are replayed; reads at a position below 0 inside them are not made, but the state after each is still compared.

2. **`MAPPING.md:310` still says the Rust values are held to Go's by "15 whole records".** Since this slice, 3 of the 15 (`records/12-14`, watermark -3) are filtered out:
   - in `reader_error_log/table_tests.rs:126-131`, which asserts `(15, 12)`;
   - in `database_tests/reader_error_tests.rs:141-144`.

   The sentence says the golden file holds Go's values "for ... 15 whole records". That is true of the file, but not of what the Rust values are held to. Fix: say 12 of the 15, with the reason, as `TIDY.md` item 2 does.

3. **`crates/gotoes-postgres/src/reader_error.rs:103-104`: the doc of `ReaderFailure::age` says "It decides whether the default log writes the attempt at Warn or at Error."** That holds only for a recoverable read, fill or checkpoint attempt, and for an erase attempt whose overdue age is `Unknown`. The code (`reader_error_log.rs`, `default_log_level` and `erasure_overdue_alerting`) does not read the age in two cases:
   - for `Next::Stopped`, which is always Error;
   - for an erase attempt with a measured age, where the level comes from `overdue` and `previous`.

   The default log is also crate-private, and the store does not call it yet. This is a public doc comment that says more than the code does. Fix: say "for a recoverable attempt of the reader or the checkpoint, and for an erasure run that could not measure its overdue age".

### Not findings

- The checkpoint, gap marker, erasure and append sequences are still `i64`. The brief and `TIDY.md` items 1 to 3 say this is deliberate, and the founder questions there are well-formed. I found no place where the slice decides those questions in code.
- `instant_of` in the tests adds up to about 27 years to an `Instant`. This is test-only, and it works on Linux.

All three findings are about the truth of statements, two in `MAPPING.md` and one in a public doc comment. I found no difference from Go and no public item outside the approved rows.
