Commit: 677519f4d20f5ff3b52ce8093a1ff6d85990687e
Verdict: fail

Second confirm cold review of slice W1 (`gotoes-protocol`).
- The fix: 677519f on 8c0e026.
- The whole slice: `git diff 3fa1939..677519f`, outside `reviews/`.
- References: `PROTOCOL.md` at gotoes-meta 095fe02; Go `gotoesdev/gotoes` at d9c89c7.

`scripts/check full` at 677519f exits 0, with 769 tests run and 769 passed. `cargo nextest list -p gotoes-protocol` lists 109 tests. Both numbers match the commit message.

I confirmed the behaviours below with probe tests. I built them in a copy of the tree outside the worktree.

## Earlier findings

### A. The `# Errors` doc of `ErrorBody::decode` asked for a non-empty `kind`

Fixed.
- `crates/gotoes-protocol/src/error.rs:46` now reads "a string `kind`".
- A probe shows that `{"error":{"kind":"","message":"m"}}` with status 400 decodes to `Unknown { status: 400, kind: "" }`. The doc, the paragraph above it and the MAPPING §10 row all agree with this.

### B. The reader test claimed escaped field names that it did not have

Fixed.
- In `crates/gotoes-protocol/tests/public_api.rs:254-255`, the request strings now write `id` for `id` and `seq_refs` for `seq_refs`. The test compares the result with the unescaped JSON value. It also asserts that no `\` is left in the encoding (`:276`).
- The comment at `:250-251` ("The field names in the request are written with JSON escapes") is now true.
- The commit message corrects the record of 8c0e026. One flaw remains in it. In the message as stored, the escapes have lost their backslashes, so it reads "(id for id, seq_refs for seq_refs)". This does not change behaviour, and a commit message cannot be amended after review.

### C. W6 was cited for the 64-bit rule

Fixed. `src/batch.rs:88` and `src/batch/tests.rs:275` now cite "W6 and W17".

## New finding

### D. TIDY.md says that `gotoes::Event` accepts `metadata.seq` written twice. It refuses it.

- The text is `TIDY.md:78`, which 677519f added. It reads: "`gotoes::Event` reads `metadata.seq` written twice without refusing it, although area A refuses a field written twice; probably the input buffered by `#[serde(remote = "Self")]`". The commit message repeats the claim.
- I probed with an event that has every metadata field and `origin`.
  - `{"metadata":{"seq":1,"seq":2,...},"data":1}` is refused with "duplicate field `seq`". The same happens with the repeat written last, with the repeat written as `"seq"`, and with `data` placed first.
  - The section 8 example values (`"seq":12346,"seq":12347`) are refused the same way.
  - All of these are refused whether decoded with `from_str`, `from_slice` or `from_reader`, and also as `Event<serde_json::Value>`.
  - `owner`, `data` and `metadata` written twice are also refused.
- `crates/gotoes/src/event.rs:20-175` buffers nothing. Each `Deserialize` impl calls the code that serde derived for `remote = "Self"` through `ObjectOnly`, and that code refuses a field it has already read. `crates/gotoes` is not changed by this slice.
- The claim also contradicts the MAPPING §8 row that the same commit amended. That row says `gotoes::Event` "refuses a field written twice", which is what the code does.
- The TIDY entry would send the owner of area A after a defect that does not exist. It is a statement that the code does not bear out, so the verdict is fail.
- The fix is a text change: remove item 1 of that entry, or correct it. The claim comes from the fidelity review at 8c0e026 (N8). That review needs the same correction, which is for whoever runs the fidelity confirm.

## The rest of the fix, checked

- **New tests.**
  - `src/seq_ref/tests.rs:248-270` checks a negative `batch_index` after the marker's range and after its repeat. This matches the order that section 5 sets (range, repeat, position). It also matches Go's refusal of `batchIndex < 0` (`internal/store/prepare_batch_event.go:27`).
  - The test helper's index type is now `i64`, to match `SeqRef::batch_index`.
  - `src/append/response_tests.rs:101` and `:107-116`, and `src/batch/tests.rs:454-457`, test a first `null` and a last `null` under W18.
- **TIDY items 2 and 3** are true as stated.
  - `{"seq":7.0}`, `{"seq":1e0}` and `{"seq":-0}` are refused by `AppendResponse`, and `{"seqs":[-0]}` by `BatchResponse`.
  - Go's `encoding/json` leaves an `int64` unchanged on `null`.
  - Both points are recorded for the founder, not settled silently. The slice's reading of a last `null` follows W18 together with section 2's `null`-as-absent. It does not follow Go's `encoding/json`, and TIDY says so.
- **MAPPING.**
  - The §8 row defers the range check and W18 for the event object to B4 (`GET /v1/events/{seq}`) and B3 (streams).
  - Open point 14 names B1 for the server's `internal` answer.
  - Each of these slices is the one `PLAN.md` section 7 phase B gives that work to. No public item changes.
- **Golden file.** "unchanged at 095fe02" holds. The first confirm review established that 095fe02 changes no example.
- **Public surface.** Neither `public-items.txt` nor `public-surface.txt` changes in 677519f. The whole slice's public items are the ones the first confirm review read against the MAPPING area B rows, and they still match them.
- **Gate.** The slice adds no `#[allow]` and no `#[expect]`, and changes nothing in `clippy.toml` or `scripts/`.
- **Minor point, not a finding.** The third case of `given_a_negative_batch_index_then_the_marker_is_checked_first` (`src/seq_ref/tests.rs:265-269`) does not assert the position. The first two cases do.
