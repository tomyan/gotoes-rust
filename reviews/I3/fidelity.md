Commit: 5100690fcbbbc4517a30c0eb5e041c57cc595d05
Verdict: fail

Fidelity review of slice I3 (idiom pass of `gotoes-server`, and decision 31's removal of limits from `gotoes-protocol`), at 5100690 against base a2189b5. Go checkout `/home/user/gotoes` at d9c89c7, read only.

Run: `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-server -p gotoes-protocol`: 190 tests run, 190 passed, 0 skipped (0.57 s).

## Finding that fails the slice

**F1. The golden stream table skips 36 cases it could check, and the stated reason does not cover them (weakened).** `crates/gotoes-server/src/table_tests.rs`, `given_each_configuration_and_last_event_id_then_the_stream_options_are_gos`, builds the header with `HeaderValue::from_str`, which accepts only visible ASCII and tab (http 1.x `is_valid_ascii`). The 90 cases it counts as `NOT_A_HEADER` are five IDs times the 18 masks with a form:

- `"\n"`, `"7\n"`, `"\x00"` (54 cases): no `HeaderValue` can hold them. Justified.
- `"٧"` (U+0667) and `"７"` (U+FF17) (36 cases): `HeaderValue::from_bytes` holds them, and the slice's own `resume/tests.rs` (`given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text`) builds exactly these two values that way. These are the inputs of the `LastEventIdNotText` path. Go answers 400 `invalid Last-Event-ID` for them.

At base a2189b5 the table test passed the ID as `&str` and checked all 36 against Go. At this commit they are skipped. The assertion message ("the IDs no header holds") and the `MAPPING.md` row for `sse.streamOptions` ("whose header value `HeaderValue` can hold (it cannot hold a line feed or a NUL ...)") both give a reason that is false for these 36. The hand test covers the same two inputs and the same result, but only for `QueryOptions::default()`, not for the 18 configured masks. Fix: build the header with `HeaderValue::from_bytes(id.as_bytes())` so that only the LF and NUL IDs are skipped. The counts would then be `NOT_A_HEADER = 54` and `REFUSED = 522`. I recomputed both independently from `golden/sse_internal.json`.

## Lesser findings (do not fail on their own)

**F2. The `MAPPING.md` count is wrong.** The `sse.streamOptions` row says the function is "Checked against Go for the 2972 cases of `golden/sse_internal.json` whose configured options have a form here and whose header value `HeaderValue` can hold". 2972 is the table's total. Of those, 2040 have no configured form and 90 are skipped as not a header, so 842 are checked. After the F1 fix, 878 would be checked.

**F3. Rust tests assert behaviour that no Go test or Go source supports.** Each item below is recorded in `MAPPING.md` or `TIDY.md`, so none is unsanctioned. I list them because the brief asks for them.
- `StreamRequestError::FromPrimaryOnLiveQuery` and `AtLeastSequenceOnLiveQuery` give status 500 (`resume/tests.rs`, `request_error/tests.rs`, and `table_tests.rs` through `want_for`). Go has no status for these: it answers 200 and then closes with `stream_error`. Rust also refuses them before authorisation. Open for the founder in `TIDY.md` 2026-12-05 items 1 and 2.
- `request_error/tests.rs::given_a_width_then_the_text_is_written_as_it_is` asserts that `Display` ignores a width. No Go basis. It is also the reverse of `ObservationKind`/`CloseReason`, whose `Display` honours width and precision (`observability/tests.rs::given_a_width_or_a_precision...`). That second behaviour is Rust-only too, though it matches Go `fmt` on string types. `MAPPING.md` records it.
- `StreamSettings::DEFAULT_HEARTBEAT` is 15 s. Go has no default heartbeat. The value comes from `PROTOCOL.md` section 11 and decision 31.
- `NonZeroDuration`, `ZeroDurationError` ("duration must be greater than zero"), and `Error`'s texts ("stream request refused", "duration refused") have no Go basis. They come from decisions 4 and 23 (b).
- `RequestLimits` and its defaults (16 MiB, 1000, 60 s) have no Go basis. They come from `PROTOCOL.md` section 11 and decision 31.
- `gotoes_protocol::wait_timeout(requested, cap)`: `given_a_cap_below_the_default_then_the_default_is_lowered_to_it` has no Go basis. See `TIDY.md` 2026-12-05 item 3.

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
| `sse_internal.json` `stream` (2972) | **weakened** | `given_each_configuration_and_last_event_id_...`. `WITHOUT_FORM` 2040 (954 masks × 2, plus masks 31, 95, 1023 × 44) is justified. `HISTORICAL_REFUSED` 120 is checked by status and text. `NOT_A_HEADER` 90 is justified for only 54; see F1 |
| `sse_internal.json` `resume` (1044) | ported | `given_each_configuration_and_sequence_...` through `with_start`. `RESUME_WITHOUT_FORM` 959 and `RESUME_BELOW_ONE` 9 (masks 0, 1, 136 × sequences 0, -5, `i64::MIN`) are justified: `streamOptions` never passes a negative sequence, and sequence 0 is covered by the stream table's `"0"`, `"-0"`, `"+0"` IDs |
| `sse.json` `close_reasons`, `observation_types` | ported | `given_each_close_reason_...`, `given_each_observation_type_...` |
| `sse.json` default limits | ported | `given_the_default_limits_then_they_are_gos` |
| `sse.json` `config` (3180) | ported | `given_each_configuration_then_go_accepts_exactly_those_that_can_be_built`. `CONFIG_WITHOUT_FORM` 2916 is asserted to be refused by Go (with the heartbeat's text when the heartbeat is zero, with `SSE QueryOptions: ` otherwise). `CONFIG_ZERO_HEARTBEAT` 73 is asserted to be refused with the heartbeat's text. Every other configuration must be accepted by Go (exact `""`). I recomputed both counts. Before the slice, the error texts were compared exactly. They are now compared by prefix, because the Rust errors that the texts were compared against are left out (row `Config.validate ...`) |

### gotoes-protocol

No Go test covers this crate's limits (Go has none). `wait_timeout(requested, cap)` keeps every earlier case with `cap` = 60 s (`limits/tests.rs`, `tests/public_api.rs`). The tests of the removed constants moved with them: `RequestLimits` to `gotoes-server` (`limits/tests.rs`, `public_api.rs`), and the filter limits to `gotoes_authorise::ReadGrant::MAX_BRANCHES` / `MAX_SELECTOR_VALUES` (64 and 100, asserted in `read_filters/attack_tests.rs`). The 15 s heartbeat moved to `StreamSettings::DEFAULT_HEARTBEAT` (`settings/tests.rs`). Contrary to the brief, `wait_timeout` is not the only change in this crate: six constants were removed. Each removal follows decision 31 and its rows.
