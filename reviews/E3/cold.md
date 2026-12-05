Commit: ba269e406ce23226fb575362bc10c5432f063a2c
Verdict: pass

Third confirm round on slice E3, at ba269e4. I read
`git diff f27d751 ba269e4 -- crates/gotoes-postgres MAPPING.md TIDY.md`.
The rest of the diff is main's, merged at e6a98f4 and aa80dda.

`scripts/check full` (`CARGO_BUILD_JOBS=4`) exited 0. The tests:
1958 run, 1958 passed, 1 slow, 0 skipped, with the database tests run.

## Round 2 finding (f27d751), checked at ba269e4

1. **Resolved.** At f27d751, a source's failure wrote its cause twice
   when the error came from deadpool.
   - The fix: `Failure::Connection` is now written with the source's own
     text (`src/error/read.rs:141-144`). `chain_text` stays for `Scan`,
     where a `tokio_postgres::Error`'s text leaves out its cause.
   - `basic_tests.rs`
     (`given_a_source_that_cannot_connect_then_the_read_names_the_call_and_the_cause_once`)
     uses a pool on a closed port. It asserts the call's text and the
     pool's, and that `error connecting to server` appears once.
   - `seam_tests.rs` checks the texts of the fill, the identity lookup
     and `event_by_seq` with a source that refuses.

## Changes since f27d751

- **Refactor `d2dd1f0`.** The persisted watermark is now its own
  `Arc<PersistedWatermark>` in `StoreParts`. Every path that builds,
  moves or clones `StoreParts` carries it: `new`, `with_clock` and
  `handle`. So streams still share it with the store, and nothing else
  changes.
- **Tests `331b658` and `2bdf4c5`.** They add the adversary's round-2
  cases: a mended first row, every refused at-least poll, and the texts
  of a refused source. `read_all` gets a 3 s deadline. No library code
  changes.
- **`TIDY.md` E3 item 10.** It records what the slice takes from the
  eighth factoring review and what it leaves:
  - taken: the `dead_code` expectations. `lib.rs` keeps them only on the
    eleven modules my round-1 check found still dead, `bound_statement`
    included (two of its variants).
  - left, each with its reason: finding 99's in-crate copy, finding 85's
    `held()`, finding 87's joined retry, and finding 104's `seq` copies.

## Findings

None.

Note, not a finding: the test stage took 28.8 s in this run, against the
gate's 30 s limit (`scripts/check`, `run_tests`). The suite is close to
its limit. The cause is the whole workspace, and no single E3 test.

## Record of earlier rounds

- **Round 1 (0353d0b), fail, 7 findings.** All were resolved at f27d751,
  finding 3 only in part:
  1. a first row that does not scan ended the stream with no error;
  2. the stream's error rules had no test;
  3. a missing connection lost Go's text for each call;
  4. `#[expect(dead_code)]` reasons were false after the slice;
  5. the `wait_for_sequence` cadence was documented as Go's ticker;
  6. the at-least check ran again after a later step failed;
  7. `store.rs` docs had been made untrue.
- **Round 2 (f27d751), fail, 1 finding.** The text added for finding 3
  wrote a deadpool source's cause twice. Resolved at ba269e4.
