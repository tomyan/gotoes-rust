Commit: 5f4a202edb7e39da4677de838d5a183c15b61b44
Verdict: pass

Third pass (confirm) of slice SQS's rows (founder decision 24), at 5f4a202e. The first review was at 93b203dd (eight findings); the second, at 81de989f, left one open: the untrue part of finding 2. Between 81de989f and 5f4a202e, `MAPPING.md` changes in that one sentence only (`git diff 81de989f 5f4a202e -- MAPPING.md`). I checked each finding against the rows at 5f4a202e and the code they describe. I did not run the gate: this review covers rows only.

The verdict rests on the rows' idiom and on whether what they say is true. It does not settle who approves them; see finding 7.

## The findings, checked against 5f4a202e

### 1. The time refusal's text and when it happens: fixed (at 81de989f)

The server serialises the start's data once in `open_read`, before the 200. It answers a failure `internal` with today's text, `the start could not be written: a time cannot be written as RFC 3339 in UTC` (500 on the query route, `gotoes.error` on the stream route), and does not send the serializer's text. This matches `routes/window.rs:159-173` and `query.rs:54-57`.

### 2. Which tests change: fixed (at 5f4a202e)

The Area B intro now says three things:
- The `window_json` cases of `routes/window/tests.rs`, and every case of the client's `stream/window/tests.rs` (`read_window`), move to `gotoes-protocol`.
- The `window_of` case stays in the server.
- The clamp to year 0 stays tested in `routes/start_time_tests.rs`.

This matches the files:
- `routes/window/tests.rs` holds `window_json` cases at lines 25-45 and the `window_of` case at line 66. It has no `time_json` case, and the sentence no longer names one.
- `routes/start_time_tests.rs:38` tests the clamp.
- The route tests the intro names, `routes/query_start_tests.rs` and `routes/stream/start_tests.rs`, exist.

### 3. `StartAt`'s shape: fixed (at 81de989f)

`StartAt { Beginning, After(Seq), NoSequence }`, with `From<Option<Seq>>`. The row gives the reason for keeping it exhaustive.

### 4. `StartDecodeError` and the crate's error: fixed (at 81de989f)

It implements `gotoes::StoreError` with kind `Other`, and `gotoes_protocol::Error` gains `MalformedStart(StartDecodeError)` with a `From`. This is consistent with `ErrorDecodeError` and the W-4 row.

### 5. "A seed mismatch": fixed (at 81de989f)

It is removed. The errors listed are the ones `SqliteStore::open` can give.

### 6. Order, path form and message form: fixed (at 81de989f)

All three are stated, and they extend H5's order. The `sqlite: open: ` prefix is confirmed at `crates/gotoes-sqlite/src/open.rs:247-248`.

### 7. Points for the founder: stated in the rows; approval may need the founder

The section's intro lists (a), (b) and (c). For (c), the image is left unchanged and `deploy/README.md` does not suggest the variable, so the rows do not expose a durable store that checks no caller.

(a) and (b) are still choices these rows carry out if approved:
- (a) the development binary gains a store whose events outlive it;
- (b) it gains no PostgreSQL option, although decision 105 places SQLite "beside memory and PostgreSQL".

Decision 112 keeps for the founder any row that settles a behaviour the decisions leave open, and the scope of a component. So approval of these rows may need the founder, unless the founder has already agreed to (a) and (b). That decision is the lead's. It is not a defect in the rows, which state the points plainly.

### 8. Minor statements: fixed (at 81de989f)

- The sentence giving a purpose to the busy timeout is removed.
- The variable is `GOTOES_DEV_SERVER_SQLITE_FILE`, with its reason stated.

## New findings

None.
