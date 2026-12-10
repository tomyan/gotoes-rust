Commit: 1f9062f2dedd3b38c36695f6e61331a65fa0dffa
Verdict: fail

Reviewed against base c3e09e3 and Go d9c89c7 (`/home/user/gotoes`).

Gate: `scripts/check full` exited 0 on the first run. The test stage
reported `Summary [25.429s] 2641 tests run: 2641 passed, 0 skipped`, and
the stage took 27 s in all.

No library code changed and no public item was added. `axum`,
`gotoes-client` and `gotoes-server` were added under
`[dev-dependencies]` only. All ten kit suites, with `assert_all_stores`,
run on the store embedded. Go runs `RunWithAllStores` on
`PostgresClientServerFactory` (`internal/testutil/harness.go:77-90`), and
`assert_all_stores` runs through the server here too. The one duplicate
removed ("Given more events than one page", 250 events) is in the kit at
`crates/gotoes-testkit/src/contract/ordering.rs:131-134` against
`READ_BATCH_SIZE` 100 (`crates/gotoes-postgres/src/ordered_reader.rs:24`).

## Findings

1. **The documentation of `RunningClock::sleep` and TIDY.md "2026-12-10,
   slice E9" item 3 say something the code does not do.**
   `crates/gotoes-postgres/src/database_tests/kit_tests.rs:81-83` says a
   sleep "Ends once this clock has passed `duration` from now: when the
   real time or a move of the suite's clock, or both together, have taken
   it there". TIDY.md line 1164 says it "ends when real time, a move of the
   suite's clock, or both together, take it to its end".

   Neither statement holds for "both together". `sleep_until`
   (`kit_tests.rs:55-66`) races `tokio::time::sleep(left)` against
   `self.manual.sleep(left)`. `ManualClock::advance` wakes a sleep only
   once the manual clock alone reaches the sleep's end
   (`crates/gotoes-testkit/src/clock.rs:103-122`, `pending.end <= elapsed`).
   Take a sleep of 10 s, with the suite's clock moved on by 9.99 s at once.
   `RunningClock::instant()` passes the end about 10 ms later, but the
   manual sleep is not woken and the Tokio sleep runs on for the full real
   10 s. Only then does the loop see that it is past the end and return.
   The sleep is never early, but it can end up to the whole duration late.

   Fix one of two things. Either make the code end the sleep at the
   combined point, for example by re-arming the real sleep in short steps
   or after each wake of the manual clock. Or make both statements say
   that a sleep ends when real time alone or a move of the suite's clock
   alone reaches the end, and never before.

2. **The documentation of `Served` and TIDY.md item 4 claim more than the
   code does when the server is stopped.**
   `crates/gotoes-postgres/src/database_tests/served_kit_tests.rs:26-30`
   says that making a new store "stops the server of the one before, which
   then drops it". TIDY.md line 1165 says a case that made two stores
   "would find the first one's server stopped and fail on a refused
   connection, not pass".

   `Serving::drop` (`served_kit_tests.rs:43-46`) aborts only the
   `axum::serve` accept task. axum 0.8 serves each accepted connection on a
   task of its own (`tokio::spawn` in axum's `serve/mod.rs`), and each of
   those tasks holds a clone of the router, which holds an `Arc` of the
   store. `gotoes_client::Client` pools keep-alive connections
   (`crates/gotoes-client/src/client.rs:22`, `:108`, hyper-util's legacy
   client). So after the abort:
   - the earlier client's pooled connections still reach the earlier
     store;
   - that store is not dropped until those connections close;
   - only a new connection is refused.

   Worse, `caught_up`, `buffer`, `start` and `close` ignore their `_store`
   argument and act on whichever store was made last (`:68-73`, `:87-108`).
   A case that made two stores would therefore not fail reliably on a
   refused connection. It could pass while waiting on, or closing, the
   wrong store.

   No kit case today makes two stores (each case calls `factory.store` or
   `factory.unstarted` once), so the run is not affected. The two
   statements are still untrue as written. Either make them say what the
   code does, or make the factory refuse a second store, or check that
   `_store` is the client it served.

## Checked, not findings

- **Start-position suite not run through the server.** The cause is the
  start frame of `gotoes-server`'s stream route, against a store whose
  stream from now starts at its reader's position. Go's server has no such
  frame (`internal/eventserver/server.go:152-300`), so this is a Rust-side
  protocol decision. The suite fails in some runs and passes in others, so
  `should_panic` cannot hold it at its failure, and the author could not
  change server library code. It is recorded for the founder (TIDY.md item
  1), as the brief asks.
- **Behind-consumer and stream-ordering suites not run through the
  server.** They were left out for the test budget, with measurements, as
  the brief allows (TIDY.md item 2). Both run on the store embedded.
- **Lifecycle suite through the server.** It is held at its first close
  case with `should_panic`, as `gotoes-client`'s `tests/contracts/lifecycle.rs`
  holds it (TIDY.md "2026-12-07, slice B5" item 1).
- **Time-based cases on `RunningClock`.** The time erasure and start-time
  cases tolerate the store's clock running ahead of the suite's, because
  the expiry is set one minute before the clock's time and the windows are
  inclusive. All pass.
- **Go suites the kit does not have.** Go also runs
  `RunStreamLifecycleContract`, `RunPayloadIsolationContract`,
  `RunPayloadDecodeContract` and `RunExternalRegistryContract` on
  PostgreSQL. The kit has no suite for them, so the brief does not reach
  them.
