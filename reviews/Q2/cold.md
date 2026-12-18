Commit: 09f8049cea193b26ee1c5e96a693b2f72ea49291
Verdict: fail

Cold review of slice Q2 against base b68b223. There is no Go reference for this slice (GO-FINDINGS.md 31). The reference is founder decision 90, PROTOCOL.md sections 2, 6, 7 and 12 (gotoes-meta 10cf4de), and the approved rows in MAPPING.md, "The start window, and resuming a cut-off `latest_n` query to a fixed end (slice Q2)".

Gate: `scripts/check full` in a scratch worktree at 09f8049, with its own CARGO_TARGET_DIR, exited 0 (2999 tests run, 2999 passed, 0 skipped; test stage 25.2 s). The two probes below were run in that worktree and then deleted with it.

## Findings

1. **A historical `LatestN` window on PostgreSQL can leave out an event the stream then delivers, so the client drops the latest event.**
   - Where: `crates/gotoes-postgres/src/store/latest_window.rs:29` reads the window with `latest_n_start_query` straight from the table. That read has no bound at the contiguous watermark. `crates/gotoes-postgres/src/ordered_reader/start.rs:26-27` and `:83` (`end_at_window`) then bound the read at the window's last sequence. The batches are read at or below the reader's contiguous watermark, so they wait for a lower sequence that is still in flight, and deliver it once it commits.
   - What goes wrong: the window counts `c` events, but the stream delivers more than `c`. The row says otherwise: "It counts what the stream delivers ... so that the stream delivers exactly the window". So do `LiveStart::window`'s documentation (`crates/gotoes/src/live_start.rs:64-71`) and PROTOCOL.md section 6 ("The events the response will send").
   - The query route writes the store's window as it is when there is no filter/map. The client, with its default strategy, then stops after `count` events without reading further (`crates/gotoes-client/src/stream/historical.rs`, `next`). So a caller of `latest_n` = 2 receives the two oldest of the three events and never sees the latest one.
   - How I know: I added a probe test to `read_tests/historical_start_tests.rs`. It appends q1 (seq 1), holds an append open in its own transaction (seq 2, the existing `ReadTable::hold`), and appends q3 (seq 3). It then queries `LatestN(2)` historically, asks for `window()`, commits the held append 50 ms later, and drains the stream. Output:
     - `window: Some(Events { count: 2, first: seq 1, last: seq 3 })`
     - `delivered: [1, 2, 3]`
   - The memory store does not have this problem: its window and events are taken under one lock. A live PostgreSQL stream does not have it either, because its window query is bounded by the open bound, which is the contiguous watermark.

2. **A live PostgreSQL stream that has ended at its limit answers `start_after` and `window` with `NotSupported`, and the error text says "the start of a snapshot's stream".**
   - Where: `crates/gotoes-postgres/src/store_stream.rs:187` drops the live read and leaves `State::Ended`. `crates/gotoes-postgres/src/store_stream/start.rs:101` (`other =>`) answers `Ended` with `snapshot_start()`. `known` is set only for a historical read (`first_of`) and a historical `Now` read (`of_now`).
   - What goes wrong:
     - The trait says "Every call that succeeds gives the same window, before and after the stream has delivered events", and that `NotSupported` is given only "for a stream that is not a query's (a snapshot's)" (`crates/gotoes/src/live_start.rs:57-59` and `:69-70`).
     - `gotoes_postgres::QueryStream`'s own documentation (`crates/gotoes-postgres/src/postgres_store/stream.rs:91`) says the same.
     - The memory store's row requires "A live read that has ended at its limit still answers both", and the memory store does answer.
     - So the two stores differ, and the PostgreSQL error text is false: the stream is a live query's, not a snapshot's.
   - How I know: I added a probe test to `live_tests/limit_tests.rs`. It stores 3 events, starts the store, and opens a live `LatestN(2)` stream with limit 2. `window()` before reading gave `Ok(Some(Events { count: 2, .. }))`. After both events, and after the stream had ended, `window()` and `start_after()` each gave `Err("the start of a snapshot's stream is not supported")`.

3. **`gotoes_postgres::Error::NotSupported`'s documentation still names "the start of a stream that is not live".**
   - Where: `crates/gotoes-postgres/src/error.rs:78-79`.
   - What goes wrong: the `LiveStart` row says the operation text "becomes `the start of a snapshot's stream`, and `Error::NotSupported`'s documentation in each store says so". The memory store's documentation was changed (`crates/gotoes-memorystore/src/error.rs:96-100`); the PostgreSQL store's was not. A historical PostgreSQL stream no longer gives that error, so the documentation states something the code does not do.

4. **The test kit's window cases do not check `start_after`, which their row says they do.**
   - Where: `crates/gotoes-testkit/src/contract/window.rs`.
   - What goes wrong: the row (MAPPING.md line 247) says the cases check "`window` and `start_after` of a historical and a live `LatestN(n)` query with fewer than, exactly and more than `n` events stored; with a `limit` below the count; with filters ...", and that "a store whose window or start a case gets wrong fails the suite". The cases call only `stream.window()` (`window_and_events`); none calls `start_after`.
   - The only new kit check of a historical start is one `LatestN(1)`-over-two case in `contract/live_start.rs` (`historical`). That case is chosen so that both stores agree; its comment says the stores' rules differ.
   - So the row's statement about what the suite checks is not true of the code.

## Checked without a finding

- `gotoes::StartWindow`, `gotoes::WindowEnd`, `LiveStart::window`, `gotoes_client::RetryStrategy` with `with_top_up_to_n`, `Client::query_events_with`, and the rename of `UnsupportedReason::NotLive` to `SnapshotStart` match their rows: derives, `const fn`, `#[must_use]`, `#[non_exhaustive]` and the reasons given for exhaustiveness. The public-surface files list nothing outside the rows.
- Memory store: the historical and live window, the historical `start_after` (including `Now`), and answers after the stream has ended or reached its limit.
- Query route:
  - the start line: `after` is null for time, interval and latest-schema starts, and 0 for `None`;
  - `window` is present only with `latest_n`;
  - an error before the 200, and a sequence above 2^53 − 1, are answered before the 200;
  - with a filter/map, the held events are counted within the route's limit, and `Visible::poll_next` counts the held events against `remaining`, so no more than the limit is sent.
- Stream route: the start frame's `data:` line, and how its errors are sent.
- Client:
  - the start line's checks (null or integer `after`, window shape and bounds, a second start line);
  - the start frame's `data:` checks;
  - the default resume to the window's last sequence, including before the first event;
  - `top_up_to_n` and its fallback to slice Q1's rule;
  - ending at the count without reading further;
  - the `NotSupported` of a snapshot's stream.
- The `#[expect(clippy::missing_fields_in_debug)]` reasons hold: each stream's `Debug` row says what it writes.
