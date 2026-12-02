Commit: 677519f4d20f5ff3b52ce8093a1ff6d85990687e
Verdict: fail

# Fidelity review of slice W1 (`gotoes-protocol`), third pass

Reviewed: branch `slice-W1-main` at `677519f`, the fix of `8c0e026` after the second fidelity review (`reviews/W1/fidelity.md` at `78b0af5`), which failed on F4 and F5. The diff `8c0e026..677519f` and its commit message were read.
Reference: `PROTOCOL.md` of gotoes-meta at `095fe02`, sections 2, 4, 5, 8, 9, 10 and 11 and the section 12 decisions that apply to this slice's types. Go `gotoesdev/gotoes` at `d9c89c7` where the protocol defers to Go. Slice IDs are those of `PLAN.md` section 7, phase B (B1 to B5).
Run: `timeout 300 cargo test -p gotoes-protocol`. 96 unit tests, 4 in `tests/examples.rs` and 9 in `tests/public_api.rs` pass: 109, as the commit message says.

The verdict is fail because of F6: the deferral of W18 and of the sequence range for the event object names B4 and B3, but not B1, whose client decodes the event objects of the historical query (section 6). F4 and F5 are otherwise resolved.

## The second review's findings

**F4 (W18 not held for the event object): resolved, by deferral.** The section 8 row of `MAPPING.md` now says that `gotoes::Event` refuses a field written twice and takes any `metadata.seq`, and that the client applies W18 and the range (S5, W14) where it decodes an event object. Nothing in this crate decodes an event object other than through `gotoes::Event`, so a deferral is the right form. See F6 for what it leaves out.

**F5 (deferrals named no slice): resolved for the slices named.** The section 8 row names slice B4 for `GET /v1/events/{seq}` and slice B3 for the events of a stream, citing `PLAN.md` section 7, phase B. B4 ("Batch, `GetEventBySeq`, ...") and B3 ("The stream route over Server-Sent Events; client streaming ...") are the right items for those two places. Note 14 of the open points names slice B1, "the first server append", for the server's `internal` answer above 2^53 - 1; B1 holds the server append, so that rule has a named slice.

## Findings

**F6. The event objects of a historical query are deferred to no slice (sections 2, 6, 8; W14, W18).** Section 6 says the 200 response of `POST /v1/events/query` is NDJSON whose `event` lines are each "an event object (section 8)", and section 2's response rules (a defined field written twice read as its last value; a sequence outside 1 to 2^53 - 1 refused) apply to them as to any success response. `PLAN.md` phase B item 1 gives "server append and historical query; client for both" to slice B1, so B1's client is the first code that decodes an event object from the wire. The section 8 row names only B4 (`GET /v1/events/{seq}`) and B3 (the events of a stream, which in phase B is the Server-Sent Events stream of item 3), and note 14 repeats "the event object of `GET /v1/events/{seq}` and of a stream". A reader of B1 finds no row giving it the two checks. Fix: add slice B1, for the `event` lines of a historical query (section 6), to the section 8 row and to note 14.

## Lesser notes (not counted in the verdict)

All three are in `TIDY.md`'s last entry.
- N1 (carried over; TIDY item 2). `{"seq":7.0}`, `{"seq":1e0}` and `{"seqs":[-0]}` are refused in responses. Section 2 does not settle these forms.
- N8 (carried over; TIDY item 1). `gotoes::Event` reads `metadata.seq` written twice without refusing it. This is area A.
- N9 (new; TIDY item 3). `append::response_tests::given_a_field_whose_last_value_is_null_then_it_is_absent` and the new row of `batch::tests::given_a_response_with_a_field_written_twice_then_the_last_value_counts` assert that `{"seq":7,"seq":null}` and `{"seqs":[4],"seqs":null}` are refused as "field ... is required". This reads W18 ("read as its last value") together with the crate's existing refusal of a `null` required response field. It is one reading of the text. Go's `encoding/json` would keep 7. These are the only Rust tests that assert behaviour the reference does not settle.
- N10. Note 14 says the server's `internal` answer comes "from slice B1". The batch append (B4) also issues sequences, so "from" has to mean B1 and every later slice that returns a sequence. That reading is natural, so this is not a gap.
- The second review's N6 is resolved. `given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string` now writes `"id"` and `"seq_refs"`, and asserts that no backslash survives encoding. N7 is resolved: the golden file's `source` now says the examples are unchanged at `095fe02`.

## JSON examples (W15)

`golden/protocol_examples.json` holds the ten examples of sections 4 (request, response, 409), 5 (request, response, stored data, 409), 8, 9 and 10. The diff `0b2377b..095fe02` of `PROTOCOL.md` touches only section 2's lenient-reading rule, two section 5 rules and W17 and W18. No example changed. `tests/examples.rs` pins the list of sections and types, decodes and encodes each example, and checks the stored data, the batch references and `position` of the two conflict examples. All of it passes.

## Rules and their tests

Only the rows that `677519f` changes are listed. Every other row of the second review's table stands (ported), and its tests still pass.

| Rule (section / decision) | Status | Rust test or `MAPPING.md` row |
|---|---|---|
| §5/W7/W17 order for one reference: range, repeat, then `batch_index`, with a negative index as not earlier | ported | `seq_ref::tests::given_a_negative_batch_index_then_the_marker_is_checked_first` (marker 1 with index -1 is `MarkerOutOfRange`; a repeat with -1 is `MarkerRepeated`; a fresh marker with -1 is `NotEarlier { batch_index: -1 }`); section 5 lists "range, repeat, position" |
| §5/W17 negative `batch_index` | ported | `batch::tests::given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier`, and the test above; Go `internal/store/prepare_batch_event.go:27` |
| §2/W18 defined field written twice in a response, last value | ported for `AppendResponse`, `BatchResponse`, `HealthResponse`, `ErrorBody` | as before, plus the `{"seq":null,"seq":7}` row (7) and the last-`null` rows (N9) |
| §2 request field names written with JSON escapes name the same field | ported | `tests/public_api.rs` `given_a_reader_or_a_value_then_each_type_decodes_as_from_a_string` |
| §8/§2/W18 event object: defined field written twice read as its last value | deferred: B4 (`GET /v1/events/{seq}`), B3 (stream); historical query not deferred (F6) | §8 row, note 14 |
| §8/§2/S5/W14 event object: `metadata.seq` outside 1 to 2^53 - 1 refused | deferred: B4, B3; historical query not deferred (F6) | §8 row, note 14 |
| §2 server answers `internal` rather than issue a sequence above 2^53 - 1 | deferred: B1 | note 14 |
| §8 event object example | ported | `tests/examples.rs` |

## Rust tests asserting behaviour the reference does not support

- `{"seq":7.0}`, `{"seq":1e0}` and `{"seqs":[-0]}` refused: N1.
- `{"seq":7,"seq":null}` and `{"seqs":[4],"seqs":null}` refused: N9.
- No other test does.
