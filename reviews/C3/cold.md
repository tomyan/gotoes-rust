Commit: 54fea908d2c4d086b95cb492838b8b4ceac5f22d
Verdict: fail

Cold review of slice C3 at 54fea90, a merge of origin/main (slice B5) into the slice. The diff reviewed is `git diff 2da75c8 54fea90`. The Go reference is gotoesdev/gotoes `d9c89c7`: `sse/handler.go`, `sse/writer.go`, `sse/observability.go`, `sse/config.go`, `authorise/client.go` and `authorise/filter_map.go`, with their tests. The approved rows are `MAPPING.md` area S, "Authorisation, the observer and the write timeout (slice C3)" (`:438-462`), the S rows that point to it, and area C's row of `WriteGrant::stamp` (`:303`). The slice's choices are `TIDY.md` "2026-12-07, slice C3".

Gate: `CARGO_BUILD_JOBS=2 timeout 3000 scripts/check full` exited 0 ("full gate passed"). The working tree was at 54fea90, plus an uncommitted edit to `TIDY.md`: the founder's decisions on C3 items 2, 4, 5, 9 and 12, which is documentation only. That edit is not part of the commit reviewed.

What was checked and holds:
- Each route's order matches the row and `PROTOCOL.md` section 3 as the lead passed it on: 401 before the body is read; 400 and 413 next; filter limits as 400 before the scope is resolved; a filter naming owners, an empty intersection and a resolver's error as 403 with Go's prefixes; a batch refused 403 before its body is read; the wait resolves the caller only; health stays outside authorisation.
- The write path follows `client.go:96-126`: write scope, then origin, then the actor check. Owner, origin and namespace are replaced, and the request's owner is not read.
- `GET /v1/events/{seq}` follows `client.go:137-160`: a sequence below 1 gets 404 before the scope is resolved; then a historical read from the primary through the filter/map, and 404 for an event the read does not deliver.
- The filter/map stream follows `filter_map.go:48-72`: an event it leaves out is skipped, and its first error ends the stream and drops the store's stream.
- The stream route's order and close reasons follow `handler.go:39-127` and `:138-162`, with the differences the rows state.
- Public items match the rows (`public-surface.txt`), except F3.
- `#[non_exhaustive]` is on `EmptyOriginActor`. The listener and I/O types have private fields, as their row says.
- The one new `#[expect]` (`visible.rs`, `clippy::type_complexity`) gives a reason that holds.
- TIDY item 14 was checked against hyper 1.13 and tokio 1.54 (see F2).

## Findings

### F1. The start frame does hold the sequence of an event the caller cannot read (the truth of a statement)

These statements say the start frame never holds the sequence of an event the caller cannot read:
- `MAPPING.md:444`: "so the start frame never holds the sequence of an event the caller cannot read".
- `TIDY.md:906`, C3 item 5: "the stream route's start frame never holds its sequence". The founder's decision on item 5, in the uncommitted `TIDY.md` edit, was taken on this description.
- `crates/gotoes-server/src/routes/stream/start.rs:7-10`: "so the start never holds the sequence of an event the caller cannot read".

The code does not do that for the selectors other than "now". There `start_after` returns one below the first event the filter/map keeps (`start.rs:48`, `first.get() - 1`). That sequence can be an event the filter/map left out, or another owner's event.

The slice's own test shows it. In `crates/gotoes-server/src/routes/stream/authorised_tests.rs:218-236`, the filter/map drops sequence 3, and the test asserts the start frame `id: 3`.

No content leaks: the value is worked out from the next kept event, and does not depend on whether an event exists at that sequence. But the three statements are false. Either reword them (for a start from now, the newest kept event; for the other selectors, one below the first kept event, which may be any sequence) or change the rule. Item 5 should go back to the founder with the corrected description.

### F2. "A task's id is never reused" contradicts tokio's documentation, and the rule holds only for HTTP/1 (the truth of a statement; possible misreport)

These statements depend on task ids never being reused:
- `crates/gotoes-server/src/write_timeout.rs:30`: "A task's id is never reused."
- `TIDY.md:915`, C3 item 14: "Task ids are never reused, so another connection cannot be misreported".

tokio 1.54 documents the opposite (`tokio-1.54.1/src/runtime/task/id.rs:4-15`): "A task's ID may be re-used for another task only once both of the following happen: 1. The task itself exits. 2. There is no active JoinHandle". `axum::serve` drops the handle of each connection's task.

A record no stream response takes is pruned only when the next timeout is recorded (`write_timeout.rs:40-45`), so it can stay for any length of time. Under tokio's documented contract, a later connection that is given the same id and closed by its client would be reported as `WriteTimeout` (`frames.rs`, `Drop for Frames`). Today's tokio hands out ids from a counter, so this does not happen now, but the code relies on behaviour tokio does not promise, and the statement is false as written.

The `MAPPING.md:457` row and `write_timeout.rs:26-29` also say that `hyper` drops the response in the task whose write failed. That holds for HTTP/1, the only protocol `gotoes-server` enables (`axum` with `http1`). But Cargo feature unification can enable `axum`'s `http2` in an application. Under HTTP/2, `hyper` runs each response body in a task of its own, so `WriteTimeout` would be reported as `RequestCancelled`, and the record would be left behind.

Either state both limits (tokio's reuse contract and HTTP/1 only) in the row, TIDY item 14 and the comment, or key the record to the connection rather than the task. Item 14 is a change made after approval; it should reach the founder with these limits stated.

### F3. `WriteTimeoutIo`'s `Debug` differs from its row (public API)

`MAPPING.md:458` says `WriteTimeoutIo<T>` "derives `Debug`". `crates/gotoes-server/src/write_timeout.rs:143-153` implements `Debug` by hand instead. It has no `T: Debug` bound, and it writes `timeout` and `waiting` but not the connection. A derive would need `T: Debug` and would write the connection. The hand-written impl is the better shape, but the public impl is not the approved one. Correct the row so that it says what the impl writes, and why.

## Notes (no change asked)

- `MAPPING.md:458`, `write_timeout.rs:90-94`: `poll_shutdown` also starts and enforces the deadline. The row and the doc name only "write or flush".
- When the response is closed for `MaxDuration`, `Frames::drop` does not remove the task's timed-out record (`frames.rs`, `Drop for Frames`). The record is pruned later, as F2 says.
