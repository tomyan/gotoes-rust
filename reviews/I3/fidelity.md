Commit: 80e17d92a41323904a35f3a37c24c31932e4a050
Verdict: pass

Confirmed on the merge commit 80e17d9, which merges origin/main at 54f6a9d (branch tidy-T5) into slice-I3 at 9b3ffc0. `git diff 54f6a9d 80e17d9 -- crates` has the same 29 files and the same 1659 insertions and 757 deletions as `git diff a2189b5 9b3ffc0 -- crates`. The two diffs differ only in blob hashes and in two context lines of `crates/gotoes-protocol/src/lib.rs` and `crates/gotoes-protocol/public-surface.txt`, where main renamed `crate_error`/`error` to `error`/`error_body`. So no test of slice I3 was lost. `git diff a806511 9b3ffc0 -- crates MAPPING.md golden` is empty. `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server -p gotoes-protocol` at 80e17d9: 190 run, 190 passed, 0 skipped. The verdict stands.

Confirmed on 51eaeed, which holds TIDY.md item 6 of "2026-12-05, slice I3". `scripts/review-check` refuses any change outside `reviews/` after the reviewed commit, so each reviewer confirms on the commit that holds that entry. `git diff a806511 51eaeed` changes only `TIDY.md` and `reviews/`; no code, test, golden table or `MAPPING.md` row changed. The verdict below was reached at a806511 and stands. Item 6 records the adversary's surviving mutant: a tab in `Last-Event-ID` refused as `LastEventIdNotText` in place of `InvalidLastEventId`. Go has no such variant, and both variants give Go's 400 and `invalid Last-Event-ID`, so the item changes no Go behaviour that the tests must keep.

Second-round fidelity review of slice I3 at a806511, base a2189b5. The first round was at 5100690 (fail: F1, with lesser findings F2 and F3). Go checkout `/home/user/gotoes` at d9c89c7, read only. I read `git diff 5100690 a806511 -- crates MAPPING.md`.

Run: `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server -p gotoes-protocol`: 190 tests run, 190 passed, 0 skipped.

## First-round findings

- **F1 (fail): answered.** `table_tests.rs` builds the header with `HeaderValue::from_bytes(id.as_bytes())`. The 36 cases of `"٧"` and `"７"` are checked against Go again: they reach `StreamRequestError::LastEventIdNotText` and are compared by status (400) and text (`invalid Last-Event-ID`). Only the 54 cases holding a line feed or a NUL are skipped, and each of them is asserted to be refused by Go. I recomputed from `golden/sse_internal.json`: `NOT_A_HEADER` = 54 and `REFUSED` = 522, matching the constants.
- **F2: answered.** The `MAPPING.md` row for `sse.streamOptions` now says 878 of 2972 cases (2972 − 2040 − 54 = 878), and gives the reason for the 54 skips correctly.
- **F3: unchanged, and each point is recorded in `MAPPING.md` or `TIDY.md`.** The following are asserted without Go basis:
  - status 500 for the historical-read refusals (`TIDY.md` 2026-12-05 items 1 and 2);
  - `StreamRequestError`'s `Display` ignores a width, while the name enums honour width and precision;
  - `DEFAULT_HEARTBEAT` is 15 s (`PROTOCOL.md` section 11, decision 31);
  - the texts of `NonZeroDuration`, `ZeroDurationError` and `Error` (decisions 4 and 23 (b));
  - `RequestLimits` (decision 31);
  - `wait_timeout` lowering the default to a lower cap (`TIDY.md` item 3).

## Changes since the first round

- `request_error/tests.rs` gains a `LastEventIdNotText` row (400, `invalid Last-Event-ID`, no source). This matches Go, whose `ParseInt` refuses such bytes with the same 400 and text.
- `non_zero_duration/tests.rs` and `table_tests.rs` now name the Go config tests they stand for (`TestNewHandler_GivenIncompleteConfig_...` case "non-positive heartbeat"; `TestNewHandler_GivenConflictingStartSelectors_...`). This follows the `CLAUDE.md` rule.
- The doc-comment changes in `limits.rs`, `observability.rs`, `request_error.rs` and `resume.rs` change no behaviour. The new wording (a tab is text, then refused by `Seq::from_str` as `InvalidLastEventId`) agrees with `resume/tests.rs`, which refuses `"\t"` and `"\t7"`. It also agrees with Go, whose `ParseInt` refuses them with the same 400.

Nothing is missing or weakened.

## Go tests and their status

### sse/config_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestNewHandler_GivenIncompleteConfig_...` / missing store | not applicable | Owed by the handler slice (`MAPPING.md` Area S row `sse.NewHandler`...; row `Config[C]: Store, ...`) |
| / missing subscriber resolver | not applicable | as above |
| / missing read-scope resolver | not applicable | as above |
| / missing data marshaller | not applicable | as above |
| / non-positive heartbeat | not applicable | A type rules it out (`NonZeroDuration`; row `Config.validate ...`). Exercised by `non_zero_duration/tests.rs::given_zero_then_it_is_refused` and by the 73 zero-heartbeat configurations in `table_tests.rs::given_each_configuration_then_go_accepts_exactly_those_that_can_be_built` |
| / negative maximum connection duration | not applicable | `std::time::Duration` cannot be negative (row `Config.validate ...`) |
| / negative write timeout | not applicable | as above |
| `TestNewHandler_GivenConflictingStartSelectors_...` / FromNow and LatestN | not applicable | `Start` holds one start (row `Config.validate ...`; Area A row `store.ValidateQueryOptions`). Every mask with no form is asserted to be refused by Go with `SSE QueryOptions: ` (`table_tests.rs`, 2916 configurations) |
| / FromNow and SinceSequence | not applicable | as above |
| / FromTime and FromInterval | not applicable | as above |

### sse/handler_resume_test.go

| Go test / case | Status | Rust |
|---|---|---|
| `TestHandler_GivenAnyInitialStartSelector_..._ThenStreamResumesStrictlyAfterIt`, the options part, all 7 `initialSelectorCases` (SinceSequence, FromNow, FromTime, FromInterval, FromLatestSchemaType, LatestN, FromNow with ToSequence 1000) | ported | `resume/tests.rs::given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start` (start is `AfterSeq(cursor)`, delivery `Live`, `to_seq` kept; the cleared selectors follow from the single `Start`). Go's `SinceSequence: 0` maps to `Start::Beginning`. The FromTime instant differs from Go's `time.Now() - 1h`, but the result does not depend on it |
| same test: first frame is the next granted event; exactly one query | not applicable | Owed by the handler slice (row `sse.NewHandler`...) |

### sse/handler_stream_test.go

| Go test | Status | Rust |
|---|---|---|
| `TestHandler_GivenInitialRewindAndLastEventID_..._ThenLastEventIDTakesPrecedence`, options part (first `SinceSequence` = seq1, reconnect = seq2, `Stream` on both) | ported | `resume/tests.rs::given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor` |
| same: frames delivered, no replay, two queries | not applicable | Owed by the handler slice |
| `TestHandler_GivenIdleStream_WhenHeartbeatElapses_...`, frame bytes, and no `id:` | ported | `frame/tests.rs::given_a_heartbeat_then_the_frame_is_a_comment_with_no_cursor`; `table_tests.rs::given_the_heartbeat_frame_then_it_is_gos` |
| same: written when the interval passes | not applicable | Owed by the handler slice |
| `TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_...`, frame holds `id: <seq>\n` and the data | ported | `frame/tests.rs::given_an_event_then_the_frame_holds_its_sequence_line_and_its_data` |
| same: live delivery after connect | not applicable | Owed by the handler slice |
| `TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_...` | not applicable | Owed by the handler slice (named in the row) |
| `TestHandler_GivenMatchingEvent_WhenFrameIsWritten_...`, exact frame | ported | `frame/tests.rs::given_an_event_when_the_frame_is_written_then_the_protocol_fields_match`; also the 206 golden frames with sequence 1 or more |
| same: Content-Type, Cache-Control, X-Accel-Buffering | not applicable | Owed by the handler slice |

### sse/handler_authorisation_test.go (resume options only)

| Go test / case | Status | Rust |
|---|---|---|
| `TestHandler_GivenInvalidLastEventID_...` / `not-a-sequence` | ported | `resume/tests.rs::given_an_invalid_last_event_id_then_the_request_is_refused_with_400` (status 400, and Go's text) |
| / `-1` | ported | as above |
| same: no query made | not applicable | Owed by the handler slice |
| `TestHandler_GivenInvalidReadGrant_...` (7 cases), `TestHandler_GivenUnauthenticatedRequest_...`, `TestHandler_GivenOwnerScopedGrant_...`, `TestHandler_GivenGrantFilterMap_...` | not applicable | Owed by the handler slice ("all of `handler_authorisation_test.go`") |

### Store refusals of FromPrimary and AtLeastSequence on a live query (decision 26)

| Go test | Status | Rust |
|---|---|---|
| `internal/store/query_options_at_least_test.go::TestValidateQueryOptions_GivenAtLeastSequenceOnALiveQuery_...` (exact text) | ported | `resume/tests.rs::given_a_configured_historical_read_then_the_request_is_refused_with_go_s_store_text` (exact text, AtLeast 7 in place of Go's 3; the refusal does not depend on the value); `request_error/tests.rs::given_each_refusal_...`; 120 golden historical cases |
| `postgresstore/primary_reads_test.go::TestPrimaryReads_GivenALiveQueryWithFromPrimary_...` (text contains) | ported | as above, with the full text (stronger than Go's `ErrorContains`). FromPrimary is checked first, as Go's `ValidateQueryOptions` orders them (case `both`) |
| `memorystore/from_primary_test.go::TestFromPrimary_GivenALiveQuery_...` (text contains) | ported | as above |
| `memorystore/from_primary_test.go::TestFromPrimary_GivenAHistoricalQuery_ThenItReadsAsWithout` | not applicable | A store read, not a stream request. Belongs to the store slices |
| `memorystore/at_least_sequence_test.go` and `postgresstore/at_least_sequence_test.go::TestAtLeastSequence_GivenALiveQuery_...` (exact text; not in the brief's list) | ported | as for the internal store test |
| `query_options_at_least_test.go`, other tests (negative; accepted with each selector); `query_options_test.go::TestResolveTimeStart_...` | not applicable | Area A row `store.ValidateQueryOptions`: ported with slice B1's conversion from the wire form |

### Golden tables

| Table / section | Status | Rust, and the skipped counts |
|---|---|---|
| `sse_internal.json` `heartbeat_hex` | ported | `given_the_heartbeat_frame_then_it_is_gos` |
| `sse_internal.json` `frames` (206) | ported | `given_each_event_then_its_frame_is_gos`. Skips 3 (sequences 0, -1, `i64::MIN`), which `Seq` cannot hold. Justified (row `sse.eventFrame`) |
| `sse_internal.json` `stream` (2972) | ported | `given_each_configuration_and_last_event_id_...`: 878 checked. `WITHOUT_FORM` 2040 (954 masks × 2, plus masks 31, 95, 1023 × 44) is justified. `NOT_A_HEADER` 54 (`"\n"`, `"7\n"`, `"\x00"` × 18 masks with a form) is justified: no `HeaderValue` holds them, and each is asserted to be refused by Go. `REFUSED` 522, including the 36 cases of `"٧"` and `"７"` (now read through `HeaderValue::from_bytes`, so they reach `LastEventIdNotText`), is compared with Go by status and text. `HISTORICAL_REFUSED` 120 is checked by status and text. I recomputed every count from the golden file |
| `sse_internal.json` `resume` (1044) | ported | `given_each_configuration_and_sequence_...` through `with_start`. `RESUME_WITHOUT_FORM` 959 and `RESUME_BELOW_ONE` 9 (masks 0, 1, 136 × sequences 0, -5, `i64::MIN`) are justified: `streamOptions` never passes a negative sequence, and sequence 0 is covered by the stream table's `"0"`, `"-0"`, `"+0"` IDs |
| `sse.json` `close_reasons`, `observation_types` | ported | `given_each_close_reason_...`, `given_each_observation_type_...` |
| `sse.json` default limits | ported | `given_the_default_limits_then_they_are_gos` |
| `sse.json` `config` (3180) | ported | `given_each_configuration_then_go_accepts_exactly_those_that_can_be_built`. `CONFIG_WITHOUT_FORM` 2916 is asserted to be refused by Go (with the heartbeat's text when the heartbeat is zero, with `SSE QueryOptions: ` otherwise). `CONFIG_ZERO_HEARTBEAT` 73 is asserted to be refused with the heartbeat's text. Every other configuration must be accepted by Go (exact `""`). I recomputed both counts. Before the slice, the error texts were compared exactly. They are now compared by prefix, because the Rust errors that the texts were compared against are left out (row `Config.validate ...`) |

### gotoes-protocol

No Go test covers this crate's limits (Go has none). `wait_timeout(requested, cap)` keeps every earlier case with `cap` = 60 s (`limits/tests.rs`, `tests/public_api.rs`). The tests of the removed constants moved with them: `RequestLimits` to `gotoes-server` (`limits/tests.rs`, `public_api.rs`), and the filter limits to `gotoes_authorise::ReadGrant::MAX_BRANCHES` / `MAX_SELECTOR_VALUES` (64 and 100, asserted in `read_filters/attack_tests.rs`). The 15 s heartbeat moved to `StreamSettings::DEFAULT_HEARTBEAT` (`settings/tests.rs`). Contrary to the brief, `wait_timeout` is not the only change in this crate: six constants were removed. Each removal follows decision 31 and its rows.
