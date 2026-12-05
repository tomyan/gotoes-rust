Commit: 5100690fcbbbc4517a30c0eb5e041c57cc595d05
Verdict: fail

Cold review of slice I3 (the idiom pass of `gotoes-server`, and decision 31's removal of the section 11 limits from `gotoes-protocol`). I compared 5100690 with base a2189b5 against Go at d9c89c7 (`sse/query_options.go`, `sse/config.go`, `sse/observability.go`, `sse/config_test.go`, `internal/store/query_options.go`). I checked `MAPPING.md` area S, the new "Server limits (slice I3)" section, the §2 and §9 rows of the protocol, `TIDY.md` "2026-12-05, slice I3", and `reviews/I3/rows.md` (pass at 434a8ee). I also read the `http` 1.6.0 source of `HeaderValue::to_str`.

Gate: `CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` on a clean tree at 5100690 exited 0 ("full gate passed").

What holds: the public surface (`public-surface.txt`, `public-items.txt`) matches the approved rows item for item. The removed protocol constants are referenced nowhere outside `MAPPING.md`, `TIDY.md`, the reviews and handovers. `ReadGrant::MAX_BRANCHES` is 64 and `MAX_SELECTOR_VALUES` is 100, as the protocol's constants were. `stream_options` follows Go's order: it reads the header first (`sse/query_options.go:27-34`), and refuses `FromPrimary` before `AtLeastSequence`, with the texts of `internal/store/query_options.go:11-12,39-44`. The refusal's timing and status are recorded for the founder (`TIDY.md` items 1 to 3), as instructed. `ObservationKind` and `CloseReason` hold Go's strings. The defaults are Go's 5 min and 15 s. No new `#[expect]` was added.

## Findings

1. **The documentation says that every value that is not visible ASCII is `LastEventIdNotText`. A tab is not.** The claim is made in three places:
   - `crates/gotoes-server/src/resume.rs:20`: "A value that is not visible ASCII is refused".
   - `resume.rs:31-32`, the `# Errors` section: "`StreamRequestError::LastEventIdNotText` for a value that is not visible ASCII".
   - `crates/gotoes-server/src/request_error.rs:44-45`, the variant's documentation: "The `Last-Event-ID` header holds a byte that is not visible ASCII".

   The `stream_options` row at `MAPPING.md:197` also says "A value that is not visible ASCII (`HeaderValue::to_str` refuses it)". In `http` 1.6.0 (the version in `Cargo.lock`), `to_str` accepts every byte that `is_valid_ascii` accepts: `b >= 32 && b < 127 || b == b'\t'` (`src/header/value.rs:543-545`). A value that holds a tab, such as `"\t7"` or `"\t"`, both of which are cases in `resume/tests.rs`, passes `to_str`. `Seq::from_str` then refuses it, so the result is `InvalidLastEventId`, not `LastEventIdNotText`. The status and the text are the same, so what the client sees matches Go. What is wrong is the public documentation of which variant such a value gives, and the row's parenthesis. Earlier rows review finding 9 noted the tab, but the code's documentation states the opposite. Fix the documentation to say "a byte that `HeaderValue::to_str` refuses (outside visible ASCII, tab, and space)", or similar.

2. **The case count in the `stream_options` row is wrong.** `MAPPING.md:197` says "Checked against Go for the 2972 cases of `golden/sse_internal.json` whose configured options have a form here and whose header value `HeaderValue` can hold". But 2972 is the size of the whole `stream` table. Of those cases, `table_tests.rs` skips 2040 that have no form (`WITHOUT_FORM`) and 90 that no header can hold (`NOT_A_HEADER`), and checks the other 842. I counted this with `python3` on `golden/sse_internal.json`: `len(stream) == 2972`, and `2972 - 2040 - 90 == 842`. The row should say 842 of the 2972, or "the 2972 cases, less those ...", as the `resumeAfter` row does.

3. **The `as_str` documentation names a Go type that does not exist.** `crates/gotoes-server/src/observability.rs:26` says "The value Go's `ObservationKind` constant holds". Go's type is `ObservationType` (`sse/observability.go:10`, Go checkout at d9c89c7); `ObservationKind` is the Rust name. The `MAPPING.md` row maps `sse.ObservationType` correctly.

4. **The documentation describes a handler that does not exist yet, in the present tense.**
   - `crates/gotoes-server/src/limits.rs:13-16`: "A body over `max_body_bytes` is answered with 413 and kind `body_too_large`, a batch of more than `max_batch_events` with 400 ... and a wait's time limit is lowered to `max_wait_timeout`".
   - `request_error.rs:22-23`: "The handler answers with that status and the error's text, before any stream header".

   Nothing in the workspace enforces these limits or writes these answers. The "Server limits (slice I3)" section of `MAPPING.md` says so: "Nothing enforces them yet: the handler slices read them". The row itself says "is to be answered". The rustdoc should say the same, for example "is to be answered", or "the handler (a later slice) answers".

5. **Ported Go test cases are no longer named, against the `CLAUDE.md` rule that a ported test names its Go test.** At a2189b5, `settings/tests.rs` named two Go tests:
   - `TestNewHandler_GivenIncompleteConfig_WhenConstructed_ThenReturnsValidationError`, case "non-positive heartbeat";
   - `TestNewHandler_GivenConflictingStartSelectors_WhenConstructed_ThenReturnsTheStoresValidationError`.

   The slice removed both tests (see `git diff a2189b5 5100690 -- crates/gotoes-server/src/settings/tests.rs`). Their checks now live, as types and as the table test `table_tests.rs:455` (`given_each_configuration_then_go_accepts_exactly_those_that_can_be_built`). No file under `crates/gotoes-server` names either Go test now (`grep -rn TestNewHandler crates/gotoes-server` finds nothing). The handler row (`MAPPING.md:204`) lists only the cases for a missing store, resolver or marshaller as owed, so nothing records where the cases for "non-positive heartbeat", the two negative limits and the start-selector conflicts went. This changes neither behaviour nor API, but it breaks the traceability rule. Add the Go test names to the table test, or to the `NonZeroDuration` tests, with a note that the type now rules each case out.

Findings 1 to 4 make public documentation or a `MAPPING.md` row state something the code does not do, so the verdict is fail. Finding 5 is a breach of the `CLAUDE.md` rule that a ported test names its Go test; it does not affect the verdict.
