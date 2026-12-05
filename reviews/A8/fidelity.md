Commit: 6596e54aa3764df15ec1239d73a9d1e384d948a1
Verdict: pass

# Slice A8: test fidelity review

Base `795ec5c`. This review is of `6596e54`.

- `b2bef91` renames the trait method `get_event_by_seq` to `event_by_seq`. The rename reaches `store.rs`, `public-surface.txt`, the `MAPPING.md` row for `EventStore.GetEventBySeq`, the two test stores and their callers. No assertion changes, and no test is added or removed.
- `6596e54` then merges `origin/main` at `9dfc22e` (tidy-T6 in `gotoes-protocol` and `gotoes-authorise`, and a factory commit). `git diff 7f39cd6 6596e54 -- crates/gotoes` is that rename only.
- Every test passes at `6596e54` (379 unit tests plus the integration test binaries).
- The line references below were checked again at `6596e54`.

Before these, `7f39cd6` merges `origin/main` at `ea462d8` (the sixth factoring review and slice M1, `gotoes-memorystore`) into slice-A8. `git diff 0cf83dd 7f39cd6 -- crates/gotoes` is empty. That merge adds section "Store core (slice M1)" to `MAPPING.md` beside A8's section. The memory-store entries in the table below now cite M1's rows. Before it, `0cf83dd` merged `origin/main` at `7c6238d` (slice C2, `gotoes-authorise` only) into slice-A8, and `git diff fba54fa 0cf83dd -- crates/gotoes` is empty. In `MAPPING.md`, that merge replaces the row "`authorise.Client`, the resolvers, ...: later slices of area C" with "`authorise.Client`, `NewClient`, ...: a later slice of area C (the client), on the store traits of slice A8" (not yet mapped). The `authorise/client_test.go` entry in the table now cites that row. The commit before it, `fba54fa`, merges `origin/main` at `2b013f6` (slices E2b and I7) into slice-A8. The previous pass, on `6d59a54`, is committed at `1a7334f`; that commit fixed the finding from the review of `d22b6c8`. Go reference: `/home/user/gotoes` at `d9c89c7`. `cargo test -p gotoes` at the reviewed commit (CARGO_BUILD_JOBS=4, under `timeout 600`): every test passes (379 unit tests plus the integration test binaries).

A8's part of the merge (`git diff 6d59a54 fba54fa -- crates/gotoes`) only changes how `EventBatch::prepare` is called:
- It takes E2b's `&mut BatchContext` in place of the separate default owner, time and `SeqRefMarkers`.
- `batch/tests.rs`, `store/tests.rs` and `tests/public_api_store.rs` build a `BatchContext` from the same values they passed before.
- Each of those files has the same number of tests as at `6d59a54` (10, 10 and 5), and no assertion was changed or removed.
- The back-off, clock, erase scope, stream state and manual clock files are unchanged.
- The `MAPPING.md` row for `EventBatch::prepare` now gives the `BatchContext` signature.
- The line references below were checked again at `fba54fa`.

No Go test is missing or weakened, and no Rust test asserts behaviour against Go's source.

## Go tests and their status

| Go test (file) | Status | Rust test, or reason |
|---|---|---|
| `TestStreamToChannel` (`internal/stream/channel_test.go`) | ported | `backoff::tests::given_a_stream_of_events_then_each_is_passed_on_in_order_and_the_stream_ends`. Same three events with default options. Go checks only that three events arrive with no error. Rust also checks their order, that the stream then ends, and that the adapter asks for no wait, so it asserts more than Go. |
| `TestStreamToChannelWithError` (`internal/stream/channel_test.go`) | ported | `backoff::tests::given_a_stream_that_keeps_failing_and_a_limit_of_two_then_two_errors_then_retries_exceeded_end_it`. Same options as Go: retry limit 2, initial back-off 10 ms, longest 50 ms. It asserts the exact sequence (two errors passed on, then `RetriesExceeded`, then the end) and the waits asked for (10 ms, 20 ms). That matches `channel.go:37-88`. Go's text `max error retries exceeded` is checked in `given_each_back_off_error_then_its_text_source_kind_and_existing_sequence_are_its_errors`. |
| `TestChannelStream` (`internal/stream/channel_test.go`) | not applicable | `MAPPING.md` row "`stream.ChannelStream`, `NewChannelStream`, ...: none" says `TestChannelStream` tests `ChannelStream` alone and has no Rust form. |
| `TestRealProvider` (`timeprovider/provider_test.go`) | ported | `clock::tests::given_the_system_clock_when_read_then_the_time_is_between_two_reads_of_the_system_time`. It checks the same bracket and also checks that the offset is UTC. |
| `TestVirtualProvider` (`timeprovider/provider_test.go`) | not applicable | `MAPPING.md` row "`timeprovider.Mock`, ... `Mock.PendingTimers`: none in library code". This is test support, ported with `gotoes-testkit`. |
| `TestMockPendingTimersCountsTimersThatHaveNotFiredOrStopped`, all 7 cases (`timeprovider/mock_pending_timers_test.go`) | not applicable | Same row as `TestVirtualProvider`; the row names this test. |
| `TestMockAdvanceConcurrentWithTimerStopAndResetDoesNotDeadlock` (`timeprovider/mock_concurrency_test.go`) | not applicable | Same row as `TestVirtualProvider`; the row names this test. |
| `TestEventStore_GivenThePublicInterface_WhenInspected_ThenExposesOnlyAppendReadAndWaitMethods` (`strict_event_sourcing_test.go`) | ported | `QuoteStore`'s `impl EventStore` in `crates/gotoes/src/store/tests.rs` (comment at line 122). It writes exactly the five methods (`add_event`, `add_event_batch`, `query_events`, `event_by_seq` and `wait_for_sequence`, the fourth renamed from `get_event_by_seq` in `b2bef91`), and the trait has no provided methods, so a missing or extra required method fails to compile. A provided method added later would still compile, but the gate's `public-surface.txt` check (`scripts/structure-check`) records the trait's exact method list, so the two checks together are as strong as Go's reflection check. |
| `TestStrictEventSourcing_GivenAnIncorrectRecordedAddress_...` (`strict_event_sourcing_test.go`) | out of scope | It uses the memory store, so it belongs to `gotoes-memorystore` (PLAN.md phase A, step 3), as the brief states. M1's rows do not name it either. It reads through `QueryEvents`' stream, and M1 returns a `Vec`, so it falls to the slice that implements the store traits on the memory store. That is not A8's work. |
| `var _ gotoes.EventStore = (*MockStore)(nil)` (`periodic/lease_test.go`) | ported (trait side) | The trait half is covered: a type outside the crate implements `EventStore` (`CarrierStore`, `crates/gotoes/tests/public_api_store.rs`), and so does one inside it (`QuoteStore`). The Go type has no Rust form yet. |
| `var _ gotoes.EventStore = coordination.Config{}.EventStore` (`coordination/config_test.go`) | ported (trait side) | As above. `coordination` is not ported yet. |
| `var _ gotoes.EventStore = (*authorise.Client[string])(nil)` (`authorise/client_test.go`) | ported (trait side) | As above. The Go type goes with the `MAPPING.md` row "`authorise.Client`, `NewClient`, ...: a later slice of area C (the client), on the store traits of slice A8" (not yet mapped). |
| `var _ gotoes.EraserStore = (*memorystore.Store)(nil)` (`memorystore/erase_aggregate_test.go`) | ported (trait side) | `CarrierStore` and `QuoteStore` implement `EraserStore`. The store half belongs to the memory store. In `MAPPING.md` section "Store core (slice M1)", the row for `Store.EraseAggregateEvents` says that `gotoes.EraserStore` is slice A8's trait. The `AggregateScope` row says that the slice which implements the traits on the memory store replaces that type with `gotoes::EraseScope` (`TIDY.md`, "2026-12-05, slice M1", item 2). |
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` (`postgresstore/erase_aggregate_test.go`) | ported (trait side) | As above. The store half goes with the `MAPPING.md` row "`gotoes.EraserStore` implemented by the PostgreSQL store", which names this assertion. |
| `var _ gotoes.HealthReporter = (*memorystore.Store)(nil)` (`memorystore/health_test.go`) | ported (trait side) | `CarrierStore` implements `HealthReporter` in an external test crate and is used as `Arc<dyn HealthReporter>` (`public_api_store.rs:181,227`). The store half goes with the memory store. M1's row for the live tests lists `health_test.go` with the later memory-store slices. |
| `var _ gotoes.HealthReporter = (*postgresstore.Store)(nil)` (`postgresstore/health_lifecycle_test.go`) | ported (trait side) | As above. The store half goes with the PostgreSQL store's health (`MAPPING.md` Area E, "With `Health` (slice E6)"). |
| Go tests of `store.ValidateEraseScope` | none exist | No Go test calls it directly. The Go stores' erase tests reach it through `EraseAggregateEvents` and are ported with the stores (`MAPPING.md`: for the memory store, section "Store core (slice M1)", where `erase_aggregate_test.go` (4) is ported). Rust adds direct tests in `crates/gotoes/src/erase_scope/tests.rs`. They check each refusal with Go's exact text from `internal/store/erase.go`, check that the first empty value in Go's order is the one named, and check that values of white space are accepted, as Go's `== ""` accepts them. Each of these agrees with Go's source. |
| Go tests of `WorkflowEventBatch` | none exist | No Go test exercises the type on its own. Every use is through a store's `AddEventBatch` (the `workflows`, `periodic` and `postgresstore` tests), which are later work. Rust adds `crates/gotoes/src/batch/tests.rs`, which prepares each event as Go's stores loop over `batch.Events`. |

Missing: none. Weakened: none.

## Rust tests that assert behaviour Go does not support

None outstanding.

1. **The back-off doubling: resolved in `6d59a54`.** The previous review of `d22b6c8` failed this slice on this point. Before the fix, `BackoffOptions::backoff` capped the doubling factor at `u32::MAX`, so its test asserted 2^32 - 1 ms at the 33rd consecutive error, where Go's source gives 2^32 ms. Now `backoff` (`crates/gotoes/src/backoff/options.rs:126-135`) doubles the wait itself, saturating, and stops once the wait reaches `max_backoff`. The result is `min(initial x 2^(count-1), max)`, as Go's float product capped by `MaxBackoff` gives (`internal/stream/channel.go:62-67`). The new test `given_a_longest_wait_far_above_the_first_then_the_wait_doubles_past_32_doublings_as_gos_does` asserts:
   - 2^31 ms at the 32nd error, 2^32 ms at the 33rd and 2^40 ms at the 41st;
   - with a longest wait of 2^40 ms, that longest wait at count `u32::MAX`, where the loop stops early.

   These are Go's values. The `MAPPING.md` row now says the doubling stops once it reaches `max_backoff`, and the adapter's documentation dropped "saturating".
2. Recorded differences, not findings. Each of the following is a Rust-only assertion that `MAPPING.md` or `TIDY.md` records as an approved difference or as a type-range matter:
   - the zero back-off refusal (`given_a_zero_back_off_then_each_setter_refuses_it`; `TIDY.md` slice A8 item 4, and the `ZeroBackoff` row);
   - `huge.backoff(2) == Duration::MAX`, which is outside Go's `time.Duration` range;
   - the `SnapshotError` kind `Other` for a builder's error (the `SnapshotError` row and `TIDY.md`).
3. **`EventBatch::prepare` is now a lazy iterator (also in `6d59a54`).** The new tests are:
   - `given_a_batch_when_prepared_then_each_event_is_prepared_only_when_the_iterator_reaches_it`;
   - `given_a_refusal_when_the_iterator_is_advanced_past_it_then_it_has_ended`;
   - `given_events_with_every_optional_value_when_prepared_in_a_batch_then_each_value_is_kept`.

   They assert three things:
   - Each event is prepared only when the iterator reaches it. Go's stores call `PrepareBatchEvent` and check each event inside one loop (`memorystore/append.go:52-69`), so a later event is never prepared before an earlier one is checked.
   - The iterator ends after the first refusal, as Go's loop returns at the first refusal.
   - A batch keeps every optional value, compared with `PreparedEvent::prepare` alone.

   Each agrees with Go's source and with the updated `MAPPING.md` row. The existing tests still check the batch's earlier behaviour, now through `.collect()`.

   The other Rust-only tests check Rust-side properties: `Send` futures, `Unpin`/`Debug`, `Clock` through `&C`/`Arc<C>`, the `StreamState` builders and `source()` chains. None contradicts Go's source.

## Note (not a finding)

M1's row "`TestHistoricalStream_GetChannel` (`store_extended_test.go`), `read_bench_test.go`: with the stream type (slice A8) and its implementation on this store" (not yet mapped) is also a memory-store test. It reads a historical query through a stream's channel. A8 provides the stream type and the `ErrorBackoff` adapter that replaces the channel, and their own Go tests are ported above. That row's test needs the traits to be implemented on the memory store, which A8 does not do.


The `var _` assertions for the memory store's `HealthReporter`, the PostgreSQL store's `HealthReporter`, `coordination.Config` and `periodic.MockStore` have no `MAPPING.md` row that names them, unlike the PostgreSQL `EraserStore` assertion. The trait half is ported here. The type half needs to be carried by the slices that port those types.
