Commit: 3b57524dd9bb524a77bd19053495b83ea8230f8a
Verdict: fail

Cold review of slice W1 (`gotoes-protocol`), commits aec63b9 and 3b57524 on 3fa1939.
References: `PROTOCOL.md` at gotoes-meta 0b2377b; Go `gotoesdev/gotoes` at d9c89c7.

`scripts/check full` at 3b57524 exits 0 (759 tests, 99 of them in `gotoes-protocol`).
Each behaviour below was confirmed by a probe binary built outside the worktree against the crate at this commit.

## Findings

### 1. Response decoders refuse a field written twice, including a field the protocol says to ignore

- `crates/gotoes-protocol/src/fields.rs:72-76, 117-124`: `Fields::read` refuses any object with a field written twice.
- `AppendResponse` (`src/append.rs:160-170`), `BatchResponse` (`src/batch.rs:105-116`), `HealthResponse` (`src/health.rs:45-50`) and `ErrorBody::decode` (`src/error.rs:48-73`, both the outer object and `error`) all decode through it.
- Observed results:
  - `{"seq":1,"x":1,"x":2}` as `AppendResponse` gives the error "field `x` is written twice".
  - `BatchResponse`, `HealthResponse` and `ErrorBody::decode` refuse the same kind of body in the same way. For `ErrorBody` the message is "field `error.x` is written twice".
- `PROTOCOL.md` section 2 says "A client must ignore a response field this document does not define". S7 says unknown fields are "ignored in responses", and W4 says the same. W1 refuses a field written twice "in a request" only.
- So refusing a duplicated *undefined* field breaks section 2.
- Refusing a duplicated *defined* field (`{"seq":7,"seq":8}`, tested in `src/append/response_tests.rs:60`, `src/health/tests.rs:162`, `src/error/decode_tests.rs:259-263`) is a rule the protocol does not set. The slice decided it on its own.
- The documentation says otherwise:
  - The doc comments on `AppendResponse` (`src/append.rs:146-153`), `BatchResponse` (`src/batch.rs:93-98`), `HealthResponse` (`src/health.rs:18-21`) and `ErrorBody::decode` (`src/error.rs:40-47`) list what decoding refuses. None of them lists a duplicated field, and each says an undefined field is ignored.
  - The MAPPING area B rows for §4 response, §5 response, §9 health and §10 error body say the same.

### 2. A malformed or out-of-range `marker` or `batch_index` is `invalid_request` where the protocol gives `invalid_seq_ref`

- `src/batch.rs:84-85` decodes `marker` as `i64` and `batch_index` as `usize`. A value outside those types fails decoding, and the server answers that with `invalid_request`.
- Observed results:
  - `"marker": 99999999999999999999` gives "field `events[1].seq_refs[0].marker` must be an integer".
  - `"batch_index": -1` gives "... must be a non-negative integer".
  - `"batch_index": 18446744073709551616` gives the same.
- `PROTOCOL.md` section 5 reserves `invalid_request` for a value "that is not an integer in JSON number form". All three values are integers in JSON number form.
- Section 5 also says the batch "must" be refused with `invalid_seq_ref` when a marker "is outside the range" or the index "names its own position or a later one". `99999999999999999999` and `18446744073709551616` fall under those rules.
- The W7 order breaks as well. Decoding runs over the whole batch before `validate_seq_refs`, so a reference in event 5 with an over-large marker is reported (as `invalid_request`) ahead of a structural fault in event 0. Section 5 says the first reference in request order is the one reported.
- For a negative `batch_index` the protocol text says nothing. Go refuses it in the same check as an index that is not earlier (`internal/store/prepare_batch_event.go:27`, `batchIndex < 0 || batchIndex >= position`), which is a sequence-reference refusal, not a shape refusal. Rust has decided this case itself.
- The MAPPING §5 request row documents the decoding rule ("`marker` not an integer that fits 64 signed bits; `batch_index` not a non-negative integer"). That row still disagrees with section 5, so either the protocol should be asked to settle it or the type should carry these values to `validate_seq_refs`.

### 3. An empty `state` or `condition` in a health response is refused, against W12

- `src/health.rs:53` and `:67` use `required_text`, which refuses `""`. Observed: `{"state":"","since":...}` gives "field `state` must not be an empty string".
- `PROTOCOL.md` section 9 says "`state` ... and `condition` ... are text, and a client must accept a value it does not know". W12 says "text and not checked by the client". An empty string is a value the client does not know, and refusing it is a check.
- The MAPPING §9 row records the refusal, but the protocol does not allow it.
- A related, smaller point: `ErrorBody::decode` refuses an empty `kind` (`src/error.rs:69`). Section 10 says "a kind it does not know ... [maps] to an error that carries the status, the kind if any". The result is `ErrorDecodeError` instead of `ErrorKind::Unknown { kind: "" }`. Both end in an untyped error, so the client's result differs only in shape. I list it for the author to decide.

### 4. The golden file does not hold every JSON example of `PROTOCOL.md`

- `PROTOCOL.md` at 0b2377b has 11 fenced `json` blocks. `golden/protocol_examples.json` holds 10 of them.
- I compared each block with the golden file as a JSON value: all 10 match exactly.
- The block not in the file is the section 6 query request (`{"filters": [...], "options": {...}}`).
- The file's `source` text and the test (`tests/examples.rs:72-83`) say truthfully that only sections 4, 5, 8, 9 and 10 are covered, and W1 does not model the query. This finding does not change behaviour.
- It is listed because the review brief requires the file to hold "the JSON examples of PROTOCOL.md exactly". Either the brief's scope or the file should say which applies.

### 5. Which Go commit the reasons came from (does not change behaviour)

- The slice commit records `Go: d9c89c7`, and `PROTOCOL.md` takes d9c89c7 as its reference.
- The new LEDGER row and the MAPPING §10 row still name `internal/store/idempotency.go` at `9bdd029`.
- The two constants are identical at d9c89c7 (`internal/store/idempotency.go:15-16`), so nothing is wrong in behaviour. The records should name one commit.

## Checked and found as stated

- Public surface: `public-items.txt` (28 names) and `public-surface.txt` match the area B rows: types, fields, derives, `name`, `status`, `decode`, `validate_seq_refs`, `wait_timeout_ms` and the constants. The `REASON_*` constants are named only in the Notes column of the §10 row, not in its Rust column.
- The `#[expect(clippy::ref_option)]` at `src/append.rs:125` holds: `serialize_with` passes `&Option<ErasureConfig>`.
- Request decoding works as the rows and section 2 describe:
  - unknown fields, duplicates, required/empty/null fields, `data: null` and CR/LF in `schema_type` are refused (E3);
  - `null` in an optional field is read as absent;
  - an offset time is accepted and written in UTC (W3);
  - `seq_refs: null` is read as no references;
  - `data` is kept as the bytes sent.
- `validate_seq_refs` follows the order range, repeat, index, in request order, and reports a repeat at its second use. The marker range is Go's `MinSeqRefMarker`/`MaxSeqRefMarker` (`internal/store/seq_ref_markers.go:33-36`).
- Success-response sequences are range-checked (S5, W14). Error-body sequences are not, and 0 decodes.
- The error kind table, its statuses (413 for `body_too_large`), and `position: Option` on both 409 kinds, left out when `None` (S4, W11), are as stated.
- The commit messages' counts are right: 759 workspace tests and 99 in the crate.
