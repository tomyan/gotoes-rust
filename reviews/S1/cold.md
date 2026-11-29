Commit: 90f0b05623aebb918657b48651e979de49fcba3f
Verdict: fail

Cold review of slice S1 (crate `gotoes-server`: frames, resume options, observation values, stream settings), diff `dda636c..90f0b05`, against Go `gotoesdev/gotoes` at `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`.

No difference in behaviour from Go was found, and the public surface matches the rows of `MAPPING.md`. The verdict is fail because of statements that are not true (findings 1 and 2); findings 3 and 4 are smaller statements of the same kind.

## What was run

- `scripts/check full` at the commit, working tree clean: exit code 0 ("full gate passed", 158 tests).
- Golden files regenerated in a copy of the Go checkout at `9bdd029`: `golden/gen/main.go` run as `scripts/gen-golden` runs it (output to a scratch directory), and `golden/gen/sse_gen_test.go.txt` run with the commands in its header. `sse.json`, `sse_internal.json`, `events.json`, `filter_contract.json`, `query_options.json` and `times.json` are byte for byte the committed files. `postgres_append.json` was not regenerated (not this slice).

## Findings

### 1. The documentation says a heartbeat is written when the stream has been idle; Go writes one every interval (fails the review)

- `crates/gotoes-server/src/frame.rs:11-13`: "The frame written when a stream has been idle for the heartbeat interval".
- `crates/gotoes-server/src/settings.rs:24-25`: `heartbeat` is "How long a stream is idle before a heartbeat frame is written."

Go: `sse/handler.go:90` creates `time.NewTicker(h.config.Heartbeat)` once, and `sse/handler.go:98-103` writes `heartbeatFrame` each time it fires. The ticker is never reset when an event frame is written (`sse/handler.go:104-126`), so a stream that is sending events still gets a heartbeat every interval. Nothing in Go's `sse/doc.go` or `sse/config.go` says "idle"; only a test name does (`handler_stream_test.go:53`), and that test only shows that an idle stream gets one.

The handler is not in this slice, so no code contradicts the sentence yet, but it states on a public item a behaviour that is not Go's, and it is the description the handler slice will be built from. Either it is a false statement (item 6) or the slice has settled the timing for itself (item 2).

### 2. `FACTORY.md` now says `golden/sse_internal.json` is the one golden file `scripts/gen-golden` does not write; there are two (fails the review)

`FACTORY.md:114`, the sentence this commit added: "`scripts/gen-golden` regenerates them. The exception is `golden/sse_internal.json` ...".

`golden/postgres_append.json` (present at the base commit) is also not written by `scripts/gen-golden`: `golden/gen/main.go` has no mention of it, the header of `golden/gen/postgres_append_gen_test.go.txt` says "scripts/gen-golden does not run it", and my run of the generator wrote five files, not including it. The sentence names one exception where there are two.

### 3. The crate's documentation says it is a port of more than it holds

`crates/gotoes-server/src/lib.rs:1`: "This crate is a port of the Go package `sse` and of the server the wire protocol specifies". `crates/gotoes-server/Cargo.toml:4`: "GoToES HTTP server: the event store boundary."

At this commit the crate holds the parts of `sse` that need no HTTP: no handler, no writer, no authorisation, and nothing from the wire protocol. `MAPPING.md:76` says so; the crate's own documentation does not.

### 4. The commit message counts 42 tests; there are 43

The message says "36 of the 42 tests failed ... The six that passed". `cargo nextest list -p gotoes-server` lists 43 (8 in each of `frame/tests.rs`, `resume/tests.rs`, `settings/tests.rs`, `table_tests.rs` and `tests/public_api.rs`, 3 in `observability/tests.rs`). So either the red run was made before one test was written, or one of the two numbers is wrong. A commit message cannot be corrected without a new commit; recorded so that the lead knows the red evidence does not cover every test in the commit.

## Checked and found to match Go

- `event_frame` (`frame.rs:29-34`) against `eventFrame` (`sse/protocol.go:12-18`): same bytes for the 148 recorded cases, including negative and extreme sequences, an empty schema type, nil and empty data, bytes that are not UTF-8, `%` verbs in the schema type, and line ends in either. Nothing is escaped or refused in either language.
- `heartbeat_frame` (`frame.rs:15-17`) against `heartbeatFrame` (`sse/protocol.go:10`).
- `stream_options` (`resume.rs:48-66`) against `streamOptions` (`sse/query_options.go:24-36`): `stream` set first, an empty value treated as no header, then the parse. Rust's `str::parse::<i64>` and Go's `strconv.ParseInt(s, 10, 64)` agree on all 34 recorded IDs (signs, leading zeros, white space, `1_000`, `0x7`, overflow in both directions, non-ASCII digits), for 21 configurations; status 400 and the message are Go's. I know of no input on which the two parsers differ in base 10.
- `resume_after` (`resume.rs:72-80`) against `resumeAfter` (`sse/query_options.go:40-48`): the same five fields cleared, the same four kept, for 1044 cases.
- The string values of `CloseReason` and `ObservationType` (`observability.rs:25-32`, `63-73`) against `sse/observability.go:13-31`.
- The defaults (`settings.rs:14`, `18`) against `sse/config.go:58`, `62`; `with_defaults` (`settings.rs:72-80`) against `withDefaults` (`sse/config.go:65-73`).
- `validate` (`settings.rs:89-96`) against `validate` (`sse/config.go:75-104`): heartbeat before query options, as in Go's switch; the texts are Go's for 3084 configurations. The rules that need a store, a resolver or a marshaller, and the two negative-duration rules, are recorded in `MAPPING.md:91` and `:95` as not here.
- Public items: `public-items.txt` (12 names) and every `pub` line of `public-surface.txt` correspond to a row of `MAPPING.md:80-94`, with the derives `MAPPING.md:76` states. No type derives `Default` or `Hash`. All rows have status "proposed", which `MAPPING.md:5` defines as built on the founder's instruction and awaiting approval; none is "approved".
- No `#[expect]`, no `allow`, no wait, no swallowed failure in the crate's library code. Each test that names a Go test names one that exists.

## Not this slice's to settle, for the handler slice

- `MAPPING.md:82` says a header value that is not UTF-8 "cannot be passed; the handler slice refuses it". That is a promise about code not yet written.
- Go's HTTP server trims white space around a header value before `Header.Get` returns it, so over HTTP ` 7` reaches `streamOptions` as `7`. The recorded cases set the header directly and so show ` 7` refused. Whether the Rust handler passes a trimmed value will decide whether it matches Go over the wire.
