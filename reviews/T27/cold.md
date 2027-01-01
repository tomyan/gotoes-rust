Commit: 63024c1e68cb304dd0484ff2f74db4668785e739
Verdict: pass

Cold review of slice T27 (base 71885f7a). The first round reviewed 02fc7d26.
This confirm pass reviews `git diff 02fc7d26 63024c1e`, which is e7220172 and
63024c1e, and then the whole slice `71885f7a..63024c1e` again. I did not run
the gate, timings or any test. The lead ran them and reports the fast gate
passing on both new commits, and 30 passing runs in a row of the two tests that
use the helper. T27 changes no Go-ported behaviour and no public item. It adds
no `MAPPING.md` row, no `#[allow]` and no `#[expect]`, and changes no limit or
deadline.

## Findings of the first round (02fc7d26)

1. **Resolved in e7220172. `after_back_offs` never moved the clock past a
   checkpoint back-off.** A checkpoint failure reports `RetryIn(delay)` but asks
   the clock for no sleep (`store/failure.rs:159-166`). It sets
   `RetryAt::At(at + delay)`, which line 138 compares with the clock. The first
   version waited for a sleep that never came, so
   `given_a_store_read_only_at_start_when_its_reader_records_a_checkpoint_later_then_the_store_is_ok`
   could fail at `REPORTED`.

   Now `back_offs_tests.rs:32-36` waits for the asked sleep only when the
   failure's step is `ReaderStep::Read` or `ReaderStep::Fill`. For any other
   step it moves the clock as soon as it sees the failure, as the code at base
   did. The split is right:
   - Every failure through `handle_read_failure`, the only path that reports
     and then sleeps, takes its step from `ReadError::reader_step`, which gives
     only `Fill` or `Read` (`error/read/class.rs:40-48`). So the reader
     back-off race stays fixed.
   - `checkpoint_if_due` takes `at` before it computes `checkpoint_retry` and
     before it calls `report` (`failure.rs:153-166`). So a move made once the
     failure is seen always lands after the retry time was fixed.
   - An `Erase` failure's back-off is advanced at once, as before the slice.

   The helper's doc (lines 7-21) now says what the code does. It still cannot
   hang: it runs inside `polled` under `REPORTED` (2 s, source stated at
   `live_tests.rs:71`). It cannot pass vacuously: it returns `done()`, and both
   callers assert on it.

2. **Resolved in 63024c1e. Measurements credited to the wrong change.**
   TIDY.md T27 item 5 now gives the opt-level change its own figure, 14.2 s to
   10.9 s. That matches the comment in `Cargo.toml` and FACTORY.md. Item 5 also
   notes that the 14.5 s to 12.1 s of item 7 is main against the head, which
   includes item 3. Item 4 describes the fix of finding 1 accurately.

## Checked, no finding

- db9b6601 `buffer/tests.rs` `payload`: byte for byte the same output as before
  (`ALPHABET[(first + i) % 26]`, length `size`).
- c4a3be83 `gotoes-sqlite/src/health/tests.rs`: `database()` is `#[cfg(test)]`,
  so the library is unchanged. The run still fails on the other connection's
  write lock, without the 1 s wait. `lock_tests` still checks the busy timeouts
  of 1000 ms and 0. No assertion changed.
- b2aa6b19 `Cargo.toml`: opt-level 1 for `gotoes-localstore` and
  `gotoes-sqlite`, in the same form as `gotoes`. Debug assertions and overflow
  checks stay on. It is not a gate limit, and FACTORY.md "Gates" records it.
- ad661070 PLAN decisions 115 and 116, and the lead's TIDY section:
  documentation only. I could not check the wording against the lead's text,
  which I do not have.
