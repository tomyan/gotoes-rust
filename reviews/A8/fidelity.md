Commit: d22b6c8519bffa9672c1f1f34259b2aec76c462f
Verdict: fail

# Slice A8: test fidelity review

Base `795ec5c`. Go reference: `/home/user/gotoes` at `d9c89c7`. `cargo test -p gotoes` at the reviewed commit (CARGO_BUILD_JOBS=4, under `timeout 600`): every test passes (373 unit tests plus the integration test binaries).

No Go test is missing or weakened. The verdict is fail because of one finding (finding 1 below): a Rust test asserts a back-off wait that Go's source does not give, and no `MAPPING.md` row or `TIDY.md` entry records that difference.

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
| `TestEventStore_GivenThePublicInterface_WhenInspected_ThenExposesOnlyAppendReadAndWaitMethods` (`strict_event_sourcing_test.go`) | ported | `QuoteStore`'s `impl EventStore` in `crates/gotoes/src/store/tests.rs` (comment at line 122). It writes exactly the five methods, and the trait has no provided methods, so a missing or extra required method fails to compile. A provided method added later would still compile, but the gate's `public-surface.txt` check (`scripts/structure-check`) records the trait's exact method list, so the two checks together are as strong as Go's reflection check. |
| `TestStrictEventSourcing_GivenAnIncorrectRecordedAddress_...` (`strict_event_sourcing_test.go`) | out of scope | It uses the memory store, so it belongs to `gotoes-memorystore` (PLAN.md phase A, step 3), as the brief states. |
| `var _ gotoes.EventStore = (*MockStore)(nil)` (`periodic/lease_test.go`) | ported (trait side) | The trait half is covered: a type outside the crate implements `EventStore` (`CarrierStore`, `crates/gotoes/tests/public_api_store.rs`), and so does one inside it (`QuoteStore`). The Go type has no Rust form yet. |
| `var _ gotoes.EventStore = coordination.Config{}.EventStore` (`coordination/config_test.go`) | ported (trait side) | As above. `coordination` is not ported yet. |
| `var _ gotoes.EventStore = (*authorise.Client[string])(nil)` (`authorise/client_test.go`) | ported (trait side) | As above. The Go type goes with the `MAPPING.md` row "`authorise.Client`, ...: later slices of area C" (not yet mapped). |
| `var _ gotoes.EraserStore = (*memorystore.Store)(nil)` (`memorystore/erase_aggregate_test.go`) | ported (trait side) | `CarrierStore` and `QuoteStore` implement `EraserStore`. The store half goes with the `MAPPING.md` row "the memory store's `EraseAggregateEvents` ...: with the memory store". |
| `var _ gotoes.EraserStore = (*postgresstore.Store)(nil)` (`postgresstore/erase_aggregate_test.go`) | ported (trait side) | As above. The store half goes with the `MAPPING.md` row "`gotoes.EraserStore` implemented by the PostgreSQL store", which names this assertion. |
| `var _ gotoes.HealthReporter = (*memorystore.Store)(nil)` (`memorystore/health_test.go`) | ported (trait side) | `CarrierStore` implements `HealthReporter` in an external test crate and is used as `Arc<dyn HealthReporter>` (`public_api_store.rs:180,226`). The store half goes with the memory store. |
| `var _ gotoes.HealthReporter = (*postgresstore.Store)(nil)` (`postgresstore/health_lifecycle_test.go`) | ported (trait side) | As above. The store half goes with the PostgreSQL store's health (`MAPPING.md` Area E, "With `Health` (slice E6)"). |
| Go tests of `store.ValidateEraseScope` | none exist | No Go test calls it directly. The Go stores' erase tests reach it through `EraseAggregateEvents` and are ported with the stores (`MAPPING.md`, row of the memory store's `EraseAggregateEvents`). Rust adds direct tests in `crates/gotoes/src/erase_scope/tests.rs`. They check each refusal with Go's exact text from `internal/store/erase.go`, check that the first empty value in Go's order is the one named, and check that values of white space are accepted, as Go's `== ""` accepts them. Each of these agrees with Go's source. |
| Go tests of `WorkflowEventBatch` | none exist | No Go test exercises the type on its own. Every use is through a store's `AddEventBatch` (the `workflows`, `periodic` and `postgresstore` tests), which are later work. Rust adds `crates/gotoes/src/batch/tests.rs`, which prepares each event as Go's stores loop over `batch.Events`. |

Missing: none. Weakened: none.

## Rust tests that assert behaviour Go does not support

1. **The doubling stops at a factor of `u32::MAX`, below Go's longest wait (not recorded).** `backoff::tests::given_a_long_run_of_errors_then_the_doubling_saturates_at_the_longest` asserts:

   ```rust
   assert_eq!(options(1, u64::MAX).backoff(33), ms(u64::from(u32::MAX)));
   ```

   The implementation (`crates/gotoes/src/backoff/options.rs:124-130`) caps the factor at `u32::MAX` once there are 32 or more doublings:

   ```rust
   let factor = 1_u32.checked_shl(doublings).unwrap_or(u32::MAX);
   ```

   Go (`internal/stream/channel.go:62-67`) computes `min(InitialBackoff * 2^(n-1), MaxBackoff)` in float64, so the wait keeps doubling until it reaches `MaxBackoff`. With a 1 ms initial back-off and a longest wait above 2^32 ms, Go waits 2^32 ms (4294967296 ms) at the 33rd consecutive error, and 2^33 ms at the 34th. Rust waits 4294967295 ms at the 33rd error and at every error after it. Whenever `max_backoff` is above `initial_backoff * (2^32 - 1)` (with the default 10 ms initial back-off, a longest wait above about 497 days), Rust stops below the longest wait Go would reach.

   `MAPPING.md` says only "the doubling saturating rather than overflowing". That describes saturating at the top of `Duration`, not capping the factor at `u32::MAX`, and `TIDY.md` has no entry for this difference. Go's default options (10 ms, 5 s) are not affected. Under CLAUDE.md ("Go is the reference for behaviour"; do not settle a difference in Rust), the slice should do one of two things:
   - compute the factor so that the wait keeps doubling up to `max_backoff`, for example by saturating the `Duration` product over `2^doublings` held in a wider type, or by stopping as soon as the product reaches `max_backoff`, and assert Go's value (2^32 ms at the 33rd error);
   - or record the cap as a difference from Go in `MAPPING.md` and `TIDY.md` for the founder.

2. Recorded differences, not findings. Each of the following is a Rust-only assertion that `MAPPING.md` or `TIDY.md` records as an approved difference or as a type-range matter:
   - the zero back-off refusal (`given_a_zero_back_off_then_each_setter_refuses_it`; `TIDY.md` slice A8 item 4, and the `ZeroBackoff` row);
   - `huge.backoff(2) == Duration::MAX`, which is outside Go's `time.Duration` range;
   - the `SnapshotError` kind `Other` for a builder's error (the `SnapshotError` row and `TIDY.md`).

   The other Rust-only tests check Rust-side properties: `Send` futures, `Unpin`/`Debug`, `Clock` through `&C`/`Arc<C>`, the `StreamState` builders and `source()` chains. None contradicts Go's source.

## Note (not a finding)

The `var _` assertions for the memory store's `HealthReporter`, the PostgreSQL store's `HealthReporter`, `coordination.Config` and `periodic.MockStore` have no `MAPPING.md` row that names them, unlike the PostgreSQL `EraserStore` assertion. The trait half is ported here. The type half needs to be carried by the slices that port those types.
