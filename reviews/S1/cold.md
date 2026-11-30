Commit: d8e026b96975114752b5c3ad0a1bda4c1989f3c6
Verdict: pass

Cold review of slice S1 (crate `gotoes-server`: frames, `Last-Event-ID` resume, observation values, stream settings) as copied onto main: `git diff a5feaf3 d8e026b`, against Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514` (on `origin/main`; nothing under `sse/` changed between it and `origin/main`). Made afresh; it replaces the report for `4ffe206`.

No difference in behaviour from Go was found, the public surface matches the rows of `MAPPING.md`, and the finding of the last round is fixed. One note on a statement is listed below; it does not fail the review, for the reason given.

## What was run

- `scripts/check full` at `d8e026b`, working tree clean, `CARGO_TARGET_DIR` unset: exit code 0 ("full gate passed").
- In a scratch clone of the Go checkout at `9bdd029`: `golden/gen/main.go` run as `scripts/gen-golden` runs it, output to a scratch directory; every file it writes, `sse.json` included, is byte for byte the committed file. `golden/gen/sse_gen_test.go.txt` run with the commands in its header: `sse_internal.json` is byte for byte the committed file.
- A Go program and a Rust program formatting a string type with a width and a precision (note 1).

## Earlier finding, checked against this commit

1. `MAPPING.md` and a test comment said Go has no counterpart to `Display` honouring a width and a precision: fixed. `MAPPING.md:141` now says `Display` honours them "as Go's `fmt` does for a string type (`%20s`, `%.3s`); no Go test or golden table records it", and `observability/tests.rs:71-73` says the same. See note 1 on the comment.

## The copy onto main

- The diff from `a5feaf3` touches only `Cargo.lock` (the new crate), `LEDGER.md` (one S1 row), `MAPPING.md` (the "Area S" section alone), `golden/gen/main.go` (imports and `sseCases`/`sseConfigError` alone), `golden/sse.json`, `golden/sse_internal.json`, `golden/gen/sse_gen_test.go.txt`, `crates/gotoes-server/**` and `reviews/S1/**`. Nothing from another slice came across.
- `FACTORY.md` is unchanged from main; its line on hand-run generators (`FACTORY.md:121`) covers `sse_gen_test.go.txt`, which names its Go commit in `LEDGER.md` as that line asks.
- No conflict marker in any committed file (`git grep` for `<<<<<<<`, `=======`, `>>>>>>>` at line start, outside `reviews/`).
- `public-surface.txt` and `public-items.txt` agree with the source; the gate's structure check passes on them.

## Checked and found to match Go

- `heartbeat_frame` (`frame.rs:16-18`) and `event_frame` (`frame.rs:30-35`) against `heartbeatFrame` and `eventFrame` (`sse/protocol.go:10-18`): the same bytes for every recorded case; neither escapes nor refuses anything.
- `stream_options` (`resume.rs:48-66`) against `streamOptions` (`sse/query_options.go:24-36`): `stream` set first, an empty value treated as no header, `str::parse::<i64>` in place of `strconv.ParseInt(s, 10, 64)` (both base 10, ASCII digits, one optional sign, no underscores, range-checked), negative refused, status 400 and `invalid Last-Event-ID`. Go returns an empty `QueryOptions` with the refusal; Rust returns only the refusal, which carries the same information.
- `resume_after` (`resume.rs:72-80`) against `resumeAfter` (`sse/query_options.go:40-48`): the same six assignments.
- `CloseReason` and `ObservationType` values against `sse/observability.go:13-31`; `Observation` against `:36-40`.
- `DEFAULT_MAX_CONNECTION_DURATION`, `DEFAULT_WRITE_TIMEOUT` against `sse/config.go:58`, `:62`; `with_defaults` (`settings.rs:73-81`) against `withDefaults` (`sse/config.go:65-73`); `validate` (`settings.rs:90-97`) against `validate` and `validateQueryOptions` (`sse/config.go:75-104`): heartbeat before the query options, Go's text, the store's error as `source` as `%w` makes it. The rules that need a store or resolver, and the negative-duration rules, are recorded as later or left out (`MAPPING.md:149`, `:153`).
- The counts in `MAPPING.md` (2909, 1044, 3180) are the lengths the table tests assert and the golden files hold.
- Public items: the 12 names in `public-items.txt` and every `pub` line of `public-surface.txt` correspond to a row of `MAPPING.md:136-153`, with the derives stated at `MAPPING.md:132`. Every row is `proposed`.
- No `#[expect]`, no `allow`, no wait, and no swallowed or defaulted failure in the crate's library code.
- Every Go test a Rust comment names exists in `sse/` at `9bdd029` (`TestNewHandler_GivenIncompleteConfig...` is named by prefix in `MAPPING.md:145`; the full name is in `config_test.go:14`).

## Notes (not counted)

1. Default alignment of a width. `observability/tests.rs:71-73` says Go's `fmt` pads these types with `%20s` and that `Display` "honours a width and a precision in the same way". With a width alone the two put the padding on opposite sides: Go's `%20s` right-aligns, Rust's `{:20}` left-aligns a `Display` that calls `Formatter::pad`. Run here: Go printed `[        stream_ended]` for `%20s`; Rust printed `[stream_ended        ]` for `{:20}`. The Rust counterpart of `%20s` is `{:>20}`, which is what the test uses. I do not count it: both statements claim that a width and a precision are honoured, which is true, and the side of the default padding is a property of each language's format syntax, not of this crate. If the lead wants the record exact, `MAPPING.md:141` could add that Rust's default alignment for a width is left where Go's is right.
2. `StreamSettings` holds `std::time::Duration`, which can exceed Go's `time.Duration` (about 292 years); `settings/tests.rs:178` keeps `Duration::MAX` as a limit. Nothing in this slice uses the values; the handler slice must not overflow when it adds one to a clock. This is the slice's handover finding 7.
3. `MAPPING.md:138` (non-UTF-8 header refused by the handler slice) and `MAPPING.md:145` (the handler must trim the header value as Go's HTTP server does) are promises about code not yet written. Go's server does trim leading and trailing spaces and tabs from header values, so the second is accurate.
4. Handover finding 2 (configured `FromPrimary` or `AtLeastSequence` passes `NewHandler` and is refused on every connection) is Go's behaviour, reproduced and not recorded in `MAPPING.md`. It is for the founder with the handler slice.
