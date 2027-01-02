Commit: 81de989fe38d997d9df1a0be3429324283e9ea31
Verdict: fail

Confirm pass of slice SQS's rows (founder decision 24) at 81de989f, against the first review at 93b203dd (eight findings, kept below). Scope: `git diff 93b203dd 81de989f -- MAPPING.md`, in the sections "SQLite as a backend (slice SQS)" (Area S) and "The start line and the start frame's data (slice SQS)" (Area B). I checked the rows against the code at 81de989f. Slice SQ4's code changes between the two commits are outside this review. I did not run the gate: this review covers rows only.

Seven of the eight findings are fixed. Finding 2 is fixed only in part: one statement in it is still untrue, and that is the reason for the fail.

## The earlier findings, checked against 81de989f

### 1. The time refusal's text and when it happens: fixed

The StartData row now states three things:
- The server serialises the start's data once in `open_read`, before the 200 and before the stream's first item is read.
- The failure is answered `internal` with `the start could not be written: a time cannot be written as RFC 3339 in UTC`: 500 on the query route, `gotoes.error` in place of the start frame on the stream route.
- The serializer's text is not sent.

This matches today's `routes/window.rs:159-173` and `query.rs:54-57`. Because the same value is written again later, the later writing cannot fail on a time. The row now describes the failing case as "a date in UTC after 9999-12-31", which is the case that can happen.

### 2. Which tests change: fixed in part (still open)

The intro now names the unit tests that move. Two parts of what it says about `crates/gotoes-server/src/routes/window/tests.rs` are untrue:
- **It names `time_json`, but no case there tests `time_json`.** The file imports only `window_json` and `window_of` (line 10). Its cases test `window_json` (lines 25-45) and `window_of` (line 66).
- **It says the file moves "with every case [it holds]", but one case cannot move.** The case at line 66, `given_held_events_then_their_window_is_their_count_and_ends`, tests `window_of`. That function is the server's count of a window through the filter/map. These rows keep it in the server (`open_read` still builds the window), and it is private to `gotoes-server`, so `gotoes-protocol` cannot test it.

Fix: say that the `window_json` cases move and the `window_of` case stays in the server, and drop `time_json` from that parenthesis. The clamp to year 0 stays tested where it is, in `routes/start_time_tests.rs:38`.

The rest of the finding is fixed:
- The route tests named (`routes/query_start_tests.rs`, `routes/stream/start_tests.rs`, `gotoes-client/tests/client/`) exist.
- The client's `stream/window/tests.rs` does test `read_window`.

### 3. `StartAt`'s shape: fixed

`StartAt { Beginning, After(Seq), NoSequence }`, with `From<Option<Seq>>` (`None` is `Beginning`, `Some(s)` is `After(s)`). The row states that the route chooses `NoSequence` because it knows the request's start. The reason for keeping it exhaustive is stated.

### 4. `StartDecodeError` and the crate's error: fixed

It now implements `gotoes::StoreError` with kind `Other`, and `gotoes_protocol::Error` gains `MalformedStart(StartDecodeError)` with a `From`. This is consistent with `ErrorDecodeError` and with the W-4 row. `Error`'s text, kind and source are taken from the error it holds, as its other variants are (`crates/gotoes-protocol/src/error.rs:48-74`).

### 5. "A seed mismatch": fixed

It is removed. The list left (SQLite cannot open or create the file; not a database; a database this store did not write) matches the errors `SqliteStore::open` can give.

### 6. Order, path form and message form: fixed

- **Order.** Address argument, then `GOTOES_DEV_SERVER_TRUST`, then the new variable (empty refused, exit status 2), then the runtime, then open and start, then bind. This extends H5's order and matches `main.rs`'s structure.
- **Path form.** The path is written as `Path::display` writes it, with U+FFFD for bytes that are not UTF-8.
- **Message form.** `gotoes-dev-server: <path>: <Display>`. The row states that the reachable `OpenError` variants begin `sqlite: open: `; `crates/gotoes-sqlite/src/open.rs:247-248` confirms this for `Storage` and `Unusable`. `SeedMismatch`'s text does not begin that way, but the binary cannot meet it.

### 7. Points for the founder: answered in the rows

The section's intro now lists (a), (b) and (c) for the founder. For (c), the row makes no change to the image: `deploy/README.md` does not suggest the variable, and the row records why (the image trusts every caller on `0.0.0.0`). This removes the security exposure from the rows themselves.

(a) and (b) remain choices that these rows carry out if approved. The dev binary gains a persistent backend and PostgreSQL gets no option. So, under decision 112, approval of these rows is the founder's unless the founder has already agreed to (a) and (b). That routing is the lead's decision, and the rows state the points plainly, so it is not a defect in the rows.

### 8. Minor statements: fixed

- The unstated purpose given for the busy timeout is removed.
- The variable is now `GOTOES_DEV_SERVER_SQLITE_FILE`, with its reason stated ("named for its value, a file").

## New findings

None. The revised text quotes every refusal and written form as the code writes it (checked again against `start_line.rs`, `live/start.rs`, `stream/window.rs`, `frame.rs`, `query.rs`, `stream.rs`).
