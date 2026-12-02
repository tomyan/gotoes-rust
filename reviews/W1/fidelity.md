Commit: 7103c526ed1169c4d174c8825164d581fead9720
Verdict: pass

# Fidelity review of slice W1 (`gotoes-protocol`), fourth pass

Reviewed: branch `slice-W1-main` at `7103c52`, the docs-only fix of `677519f` after the third fidelity review, which failed on F6. The commit message and `git diff 677519f..7103c52 -- . ':!reviews'` were read: the commit changes `MAPPING.md` (the section 8 row and open point 14) and `TIDY.md` (the W1 entry) and nothing else outside `reviews/`. No source or test changed, so the third review's table of ported rules stands as written for `677519f`.
Reference: `PROTOCOL.md` of gotoes-meta at `095fe02`. Slice IDs are those of `PLAN.md` section 7, phase B.
Run: `timeout 300 cargo test -p gotoes-protocol`: 96 unit tests, 4 in `tests/examples.rs`, 9 in `tests/public_api.rs`, all pass (109). `timeout 300 cargo test -p gotoes given_a_field_written_twice`: both tests pass.

## The third review's finding

**F6 (historical query deferred to no slice): resolved.** The section 8 row of `MAPPING.md` now names slice B1 for the event lines of a historical query (section 6), beside B4 for `GET /v1/events/{seq}` and B3 for the events of a stream. Open point 14 names B1, B4 and B3. `PLAN.md` phase B item 1 ("server append and historical query; client for both") is B1, so the slice is the right one.

## Every route that returns an event object

`PROTOCOL.md` at `095fe02` returns an event object (section 8) in three places. Each now has W18 (a field written twice read as its last value) and S5/W14 (`metadata.seq` outside 1 to 2^53 - 1 refused) deferred to a named slice:

| Route | Where the protocol says it | Slice named in the §8 row and note 14 | PLAN.md phase B item |
|---|---|---|---|
| `POST /v1/events/query`, each `event` line of the NDJSON | §6, line "Each `event` line is an event object (section 8)" | B1 | 1: server append and historical query; client for both |
| `GET /v1/events/stream?query=...`, the SSE `data` | §7, "`data` the event object (section 8) on one line" | B3 | 3: the stream route over Server-Sent Events; client streaming |
| `GET /v1/events/{seq}` | §9, "200 with an event object" | B4 | 4: Batch, `GetEventBySeq`, ... |

No other route of sections 4 to 11 returns an event object.

The server's `internal` answer rather than a sequence above 2^53 - 1 (section 2) is deferred to B1 "in every route that returns a sequence, the batch append of B4 among them". This settles the third review's N10.

## TIDY.md change

The withdrawal of the old TIDY item (my earlier note N8, that `gotoes::Event` accepts `metadata.seq` written twice) is correct. `crates/gotoes/src/event/tests.rs` `given_a_field_written_twice_when_decoded_then_it_is_refused` writes `"seq":12346,"seq":7` and asserts the error `duplicate field `seq``. It passes. N8 was wrong. The two remaining items (N1: `7.0`, `1e0`, `-0` refused; N9: a last `null` read as absent) are unchanged and remain open points for the founder.

## Findings

None. Nothing is missing or weakened.

## Lesser notes (not counted in the verdict)

- N1 and N9 stand as in the third review. They are in `TIDY.md`'s W1 entry, items 1 and 2.

## Rust tests asserting behaviour the reference does not support

Unchanged from the third review: the N1 forms (`{"seq":7.0}`, `{"seq":1e0}`, `{"seqs":[-0]}` refused) and the N9 rows (`{"seq":7,"seq":null}`, `{"seqs":[4],"seqs":null}` refused). Both are recorded in `TIDY.md` for the founder. No other test does this.
