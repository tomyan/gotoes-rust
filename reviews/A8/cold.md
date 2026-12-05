Commit: 6d59a5426236f6efcbcce7f0141cafffe6124869
Verdict: pass

Cold review of slice A8, confirm pass (base 795ec5c, Go d9c89c7). The first round, at d22b6c8 and committed at 164be11, failed with two findings. The fixes are `git diff 164be11 6d59a54`. `CARGO_BUILD_JOBS=4 scripts/check full` on 6d59a54 exited 0 ("full gate passed"). The deep gate was not run here.

## Earlier findings

### 1. The back-off wait stopped growing below `max_backoff`: resolved

`BackoffOptions::backoff` (`crates/gotoes/src/backoff/options.rs:126-135`) now starts from `initial_backoff` and doubles it, as a `Duration`, `count - 1` times, stopping once it reaches `max_backoff`. It then caps the result at `max_backoff`.

- **It matches Go.** This is `min(initial x 2^(count-1), max)`, which Go's float product gives (`internal/stream/channel.go:62-67`), because doubling a `Duration` is exact.
- **The loop is bounded.** Each pass doubles the wait, and the loop stops once the wait reaches `max_backoff`. From an initial wait of at least 1 ns, that is fewer than 130 passes even for `count = u32::MAX`.
- **The test now gives Go's values.** `backoff/tests.rs:392-397` gives 2^32 ms at count 33 and 2^40 ms at count 41, and holds at the maximum for `u32::MAX`.
- **The descriptions are true.** The docs at `backoff.rs:41-42` and `options.rs:121-124`, and the row at `MAPPING.md:146`, now state the cap correctly.

### 2. `EventBatch::prepare` prepared the whole batch at once: resolved

`EventBatch::prepare` (`crates/gotoes/src/batch.rs:125-146`) now returns `impl Iterator<Item = Result<PreparedEvent, PrepareError>> + 'a`.

- **It prepares one event per advance.** The iterator calls `prepare_at` for the next event each time it is advanced, so a store can check each prepared event before the next is prepared. This is what Go's stores do (`memorystore/append.go:52-69`, `postgresstore/append_statement.go:94-104`).
- **It ends after a refusal.** After an `Err` item it yields `None`, so no later event is prepared.
- **The tests show both.** `batch/tests.rs:203-250` shows that the third event's marker is not drawn until that event is reached, and that the iterator ends after a refusal.
- **The row matches the code.** The row (`MAPPING.md:144`) and the public surface show the new signature, and `TIDY.md` item 7 is updated.
- **No public item was added outside the rows.**
- **Unchanged and out of scope:** `gotoes-postgres`'s `prepare_batch` (`crates/gotoes-postgres/src/append/prepared.rs:54`) still receives events that were all prepared first. The API no longer forces that, so the store slices can follow Go's order.

## Changed code checked

- **The new test of a batch event's optional values** (`batch/tests.rs:252-288`). It compares a batch event with the same event prepared alone. It asserts the owner, namespace, expiry (converted to UTC) and origin. It is correct.
- **Callers updated.** The two test store implementations collect the iterator (`store/tests.rs:146`, `tests/public_api_store.rs:101`).

## Findings

None.
