Commit: 8c0e0262fac5e616cf42edc24df25139a2e82770
Verdict: fail

Confirm cold review of slice W1 (`gotoes-protocol`): the rework 8c0e026 on 3b57524, and the whole slice `git diff 3fa1939..8c0e026` outside `reviews/`.
References: `PROTOCOL.md` at gotoes-meta 095fe02 (W17 and W18 added to section 12; sections 2 and 5 amended); Go `gotoesdev/gotoes` at d9c89c7.

`scripts/check full` at 8c0e026 exits 0: 767 tests run, 767 passed. `cargo nextest list -p gotoes-protocol` lists 107. Both match the commit message.
The behaviours below were confirmed by a probe test, built in a copy of the tree outside the worktree.

## Earlier findings

1. **Response decoders refused a field written twice.** Fixed, as W18 decides.
   - `Fields` now carries a `Reading` (`src/fields.rs:66-73`). `read_response` is used by `AppendResponse` (`src/append.rs:163`), `BatchResponse` (`src/batch.rs:117`), `HealthResponse` (`src/health.rs:50`) and `ErrorBody` (`src/error.rs:62`). Nested objects inherit the reading through `optional_object` (`src/fields.rs:194`) and the health `reasons` (`src/health.rs:60-61`).
   - Requests still refuse a duplicate at every depth: the batch elements and references use `Reading::Request`, `src/batch.rs:69, 81`.
   - Probe results:
     - `{"seq":1,"x":1,"x":2}` gives seq 1.
     - `{"seq":7,"seq":8}` gives 8.
     - `{"seq":"x","seq":9}` gives 9.
     - `{"seq":7,"seq":9}` gives 9.
     - An error body whose `error` is written twice reads the last one, and that one alone decides whether the body is refused.
     - `seq_refs[0].marker` and `erasure.expires_at` written twice in a batch request are refused, naming the path.
   - The doc comments and the MAPPING rows for §4 response, §5 response, §9 and §10 now say this.
2. **`marker` and `batch_index` out of range.** Fixed, as W17 decides.
   - `SeqRef::batch_index` and `SeqRefProblem::NotEarlier::batch_index` are `i64`, matching the amended MAPPING rows and `public-surface.txt`.
   - A value outside i64 is refused at decoding, naming the field and the range. Probe: `99999999999999999999` gives "field `events[0].seq_refs[0].marker` must be an integer from -9223372036854775808 to 9223372036854775807".
   - A negative `batch_index` decodes and `validate_seq_refs` refuses it as `NotEarlier` (`src/seq_ref.rs:119`). This matches Go `internal/store/prepare_batch_event.go:27` (`batchIndex < 0 || batchIndex >= position`).
   - With W17, the values left at decoding are exactly those section 5 now calls `invalid_request`. The W7 ordering point therefore no longer applies to any integer that fits.
3. **Empty `state`, `condition` or `kind`.** Fixed.
   - Health uses `required(.., "a string")` (`src/health.rs:55, 72`). Probe: `{"state":"",...}` decodes with `state: ""`.
   - `ErrorBody::decode` reads `kind: ""` as `ErrorKind::Unknown { status, kind: "" }` (`src/error.rs:70`; probe confirmed).
   - One doc comment was left behind; see new finding A.
4. **Golden file lacks the section 6 query example.** Answered in the commit message: the query options are not this slice's types.
   - The file's `source` text and `tests/examples.rs` already say truthfully which sections are covered.
   - The examples did not change between 0b2377b and 095fe02: that commit changes prose lines only. So the file's "copied ... at 0b2377b" is still accurate.
   - I accept the answer.
5. **Go commit of the reasons.** Fixed. The LEDGER row and the MAPPING §10 row now name d9c89c7.

## New findings

### A. `ErrorBody::decode`'s `# Errors` section still says `kind` must be non-empty

- `crates/gotoes-protocol/src/error.rs:45-48` says decoding fails when the body is not an object "holding an `error` object with a non-empty string `kind`, ...".
- The code no longer checks this: `src/error.rs:70` takes `kind` with `required(.., "a string")`.
- The paragraph just above (`:40`) says the kind's text "may be empty". So does the MAPPING §10 row ("an empty one is a kind this crate does not know").
- The probe confirms that `{"error":{"kind":"","message":"m"}}` decodes to `Unknown { status: 400, kind: "" }` and is not an error.
- This is a public doc comment that states something the code does not do.

### B. The test comment and the commit message claim escaped field names that the test does not contain

- The commit message says: "A public-API test decodes each type ... with escaped field names in the requests."
- The test comment at `crates/gotoes-protocol/tests/public_api.rs:250-251` says "The field names in the request are written with JSON escapes, which name the same fields."
- The `append` and `batch` strings in that test (`:254-255`) contain no escape: no `\` appears anywhere in the file.
- No test in the crate uses a `\u` escape in a field name (`grep -rn '\\u00' crates/gotoes-protocol` finds nothing).
- The behaviour is right. My probe shows that `"aggregate_type"` is read as `aggregate_type`, and as a duplicate of it in a request. But the statement in the comment and in the commit message is false, and the case it names is untested.

### C. A minor citation (does not change behaviour)

- `src/batch.rs:88` and `src/batch/tests.rs:275` cite "section 5, W6" for the rule that a value must fit 64 signed bits.
- That rule is W17. W6 only says a malformed value is `invalid_request`.
- Section 5 at 095fe02 does state the rule, so the section citation is right and only the decision is wrong.
- The MAPPING row cites "W6, W17" correctly.

## Checked and found as stated

- **Public surface.** `public-surface.txt` changes only `batch_index: i64` in two places, plus the `Reading` derive, which is `pub(crate)`. Both `i64` changes match the amended MAPPING §5 rows. No new public item.
- **Commit message.** Its other claims hold:
  - the lenient reading and its nesting;
  - empty state and condition kept, empty kind read as Unknown;
  - MAPPING and LEDGER name d9c89c7 and 095fe02;
  - the open-points note for point 14;
  - the test counts.
- **Tests.** The new public-API test does decode the five `Deserialize` types from a string, a slice, a reader and a `Value`, and compares the results.
- **Section 5 ordering.** `validate_seq_refs` keeps the order range, repeat, index, in request order. A negative index is reported after the range and repeat checks of the same reference, which is the order section 5 sets (range, repeat, position).
- **Gate.** No `#[allow]`, no new `#[expect]`, no change to `clippy.toml` or `scripts/`.

Findings A and B are statements that the code and the tests do not bear out, so the verdict is fail. Both are fixed by changing text: drop "non-empty" at `src/error.rs:46`, and either add escaped names to the test or remove the claim from the comment (the commit message cannot be amended after review, so the next commit should correct the record).
