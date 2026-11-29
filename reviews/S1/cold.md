Commit: 4ffe2066f9faca501d943dc087012dbe8c8d700b
Verdict: fail

Cold review of slice S1 (crate `gotoes-server`: frames, resume options, observation values, stream settings), the slice's paths in `git diff dda636c 4ffe206`, against Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`. This replaces the report for `90f0b05` and was made afresh.

No difference in behaviour from Go was found and the public surface matches the rows of `MAPPING.md`. The verdict is fail because of one statement that is not true (finding 1). It is a statement in the record the founder approves from, and the correction is a few words in two places.

## What was run

- `scripts/check full` at the commit, working tree clean: exit code 0 ("full gate passed", 183 tests run, 183 passed).
- Golden files regenerated in a copy of the Go checkout at `9bdd029`: `golden/gen/main.go` run as `scripts/gen-golden` runs it, with output to a scratch directory, and `golden/gen/sse_gen_test.go.txt` run with the commands in its header. `sse.json`, `sse_internal.json`, `events.json`, `filter_contract.json`, `query_options.json` and `times.json` are byte for byte the committed files. `postgres_append.json` and `postgres_query.json` were not regenerated (not this slice).
- A Go test in the same copy that formats the two string types with a width and a precision (finding 1).

## Findings

### 1. `MAPPING.md` and a test comment say Go has no counterpart to `Display` honouring a width and a precision; Go does the same (fails the review)

- `MAPPING.md:108` (row `sse.ObservationType`, and by "As above" row `sse.CloseReason`, `MAPPING.md:109`): "`Display` honours a width and a precision, as the `Display` of `str` does; Go has no counterpart."
- `crates/gotoes-server/src/observability/tests.rs:71-72`: "Not from Go, which has no counterpart: `Display` honours a width and a precision".

Go's `CloseReason` and `ObservationType` are string types (`sse/observability.go:11`, `21`), and Go's `fmt` pads and cuts a string type exactly as it does a string. I ran this in package `sse` at `9bdd029`:

    fmt.Printf("[%20s][%-20s][%.3s]\n", CloseReasonStreamEnded, CloseReasonStreamEnded, ObservationEventSent)

and it printed `[        stream_ended][stream_ended        ][eve]`. That is the counterpart of `format!("{:>20}")`, `{:<20}` and `{:.3}`, which `observability.rs:37` and `:79` (`formatter.pad`) now give. So the behaviour the second commit added is Go's behaviour, and the record tells the approver it is an addition with nothing in Go to compare with. What is true is narrower: Go has no test of it, and the generated tables do not record it.

The code is right; only the two statements are wrong.

## Earlier findings, checked against this commit

1. Heartbeat described as written when the stream is idle: fixed. `frame.rs:11-14` and `settings.rs:24-26` now say one is written each time the interval passes, whether or not events were sent, which is what `sse/handler.go:90` and `:98-103` do (a ticker that an event does not reset).
2. `FACTORY.md` named one hand-written golden file: the slice's sentence now reads "One exception is `golden/sse_internal.json` ...", which is true. See the note below on the sentences after it, which are not this slice's.
3. Crate documentation claimed more than the crate holds: fixed in `lib.rs:3-6` ("So far it holds only the parts of `sse` that need no HTTP ..."). `Cargo.toml:4` still describes the crate as "GoToES HTTP server: the event store boundary", which is the crate's planned purpose (`PLAN.md:30`, `:34`) and not a statement of what it holds; not counted.
4. Commit message counted 42 tests for 43: the second commit's message records the difference and its cause. A pushed message cannot be changed; nothing further to check.

## Checked and found to match Go

- `event_frame` (`frame.rs:30-35`) against `eventFrame` (`sse/protocol.go:12-18`): the same bytes for the 206 recorded cases, including negative and extreme sequences, an empty and a 600-character schema type, nil and empty data, every byte value, 5 kB of data, `%` verbs, and line ends in either. Nothing is escaped or refused in either language.
- `heartbeat_frame` (`frame.rs:16-18`) against `heartbeatFrame` (`sse/protocol.go:10`).
- `stream_options` (`resume.rs:48-66`) against `streamOptions` (`sse/query_options.go:24-36`): `stream` set first, an empty value treated as no header, then the parse, then the same status and message. Rust's `str::parse::<i64>` and Go's `strconv.ParseInt(s, 10, 64)` agree on the 41 recorded IDs for 21 configurations (2909 cases, of which 609 refused); I know of no base 10 input on which the two differ.
- `resume_after` (`resume.rs:72-80`) against `resumeAfter` (`sse/query_options.go:40-48`): the same five fields cleared and the rest kept, 1044 cases.
- The string values of `CloseReason` and `ObservationType` against `sse/observability.go:13-31`; the two defaults against `sse/config.go:58`, `:62`; `with_defaults` (`settings.rs:73-81`) against `withDefaults` (`sse/config.go:65-73`).
- `validate` (`settings.rs:90-97`) against `validate` (`sse/config.go:75-104`): heartbeat before query options, as in Go's switch; Go's text for 3180 configurations, taken after the defaults as `NewHandler` does (`sse/handler.go:15-16`) and also without them. The rules that need a store, a resolver or a marshaller, and the negative-duration rules, are recorded in `MAPPING.md:116` and `:120` as elsewhere or left out.
- The counts stated in `MAPPING.md` (2909, 1044, 3180) are the counts in the golden files and in the generators.
- Public items: the 12 names of `public-items.txt` and every `pub` line of `public-surface.txt` correspond to a row of `MAPPING.md:103-119`, with the derives `MAPPING.md:99` states. No type derives `Default` or `Hash`. Every row is "proposed", which `MAPPING.md:5` defines as built on the founder's instruction and awaiting approval; none is "approved".
- No `#[expect]`, no `allow`, no wait and no swallowed failure in the crate's library code.
- Each Rust test that names a Go test names one that exists, with the values Go uses (`handler_resume_test.go:15-39`, `:71-91`; `handler_stream_test.go:12`, `:53`, `:70`, `:100`; `handler_authorisation_test.go:149-150`; `config_test.go:33`, `:56-68`), and each says which part is owed by the handler slice; `MAPPING.md:112` lists the same.

## Not this slice's, for the lead

- `FACTORY.md:114`, after the slice's sentence: "A second exception is `golden/postgres_append.json` ... `scripts/gen-golden` rewrites neither hand-written file". At this commit there are three hand-written files: `golden/postgres_query.json` (slice P2, written by `golden/gen/postgres_query_gen_test.go.txt`) is not named. Those sentences came from the `docs:` commit `ead5048`, and P2 added the third file without changing them.
- `StreamSettings` holds `std::time::Duration`, which reaches far beyond Go's `time.Duration` (about 292 years). `validate` accepts a heartbeat or limit Go cannot express, and `settings/tests.rs:178` shows `Duration::MAX` kept as a limit. Nothing in this slice uses the values; the handler slice will add them to a clock and must not overflow. `MAPPING.md:115` mentions only that the type cannot be negative.
- `MAPPING.md:105` says a header value that is not UTF-8 is refused by the handler slice, and `MAPPING.md:112` that the handler must trim the header value as Go's HTTP server does. Both are promises about code not yet written.
