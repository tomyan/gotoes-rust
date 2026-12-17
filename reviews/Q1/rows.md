Commit: 182b159d6ae036e217f7dfe7bbb756ab73eebbbd
Verdict: fail

Confirm pass of the rows-first review (founder decision 24) of slice Q1. Reviewed: `git diff 8eb8f1a 182b159 -- MAPPING.md TIDY.md` and the Q1 rows, the six reshaped rows and the area B query-request rows as they stand at 182b159. Line numbers are of `MAPPING.md` at 182b159. No code exists yet; `scripts/check` was not run. The first round was at 8eb8f1a551f546924693f83667609a3fe8fc0b8c.

## Earlier findings, checked at 182b159

1. **`TIDY.md` entry missing: fixed.** `TIDY.md` "2026-12-17, slice Q1" is now committed (items 1 to 6), and the references at lines 216, 220, 223 and 225 resolve to it.
2. **Earlier rows contradicting the new ones: fixed.** A "Reshaped by slice Q1" note is now on line 273 (memory store `QueryStream`, a live read ends at its limit), line 448 (`Last-Event-ID` keeps `limit`; `stream_end` at the limit), line 1133 (`retry_deadline` counted from each interruption), line 1145 (retries after a 5xx and after a cut-off), line 1156 (a 5xx or a cut-off is no longer the stream's item at once) and line 1159 (`is_terminated` after a cut-off once nothing remains). Each note agrees with lines 220 to 226.
3. **Open choices not recorded: fixed, except one residue (new finding A below).**
   - (a) Deadline from each interruption: `TIDY.md` item 2, and line 225 states the cost.
   - (b) The client now reads each response to `done` or `stream_end` (lines 225 and 226). It ends without one only when nothing remains, which is `TIDY.md` item 3.
   - (c) A `limit` of 0 is refused: `TIDY.md` item 4.
   - (d) The store's live stream ends at `limit` but not at `to_seq`: `TIDY.md` item 5, cited at line 220.
   - (e) The server now counts `limit` after the filter/map. With a filter/map the store is asked with no limit (line 223, `TIDY.md` item 6). For a query with `limit`, this makes the client's remaining count equal the server's.
4. **Wire `limit: Option<i64>` without a reason: fixed.** Line 1120 now states the reason: so that the conversion refuses an out-of-range value as `invalid_query_options` with its text, not decoding as `invalid_request`.
5. **Error texts naming `QueryOptions.Limit`: fixed.** Line 1122's texts now name "the query option limit", the wire field, and say why.

## New finding

### A. A resumed `latest_n` query under a filter/map does not keep decision 87's count, though line 223 says the counts now agree (behaviour; truth of a statement)

Line 223 says: "The limit counts the events the caller is sent, so that the client's count of what remains (below) is the server's". `TIDY.md` item 6 says the change keeps decision 87's "exactly the original count". That holds for `limit`. It does not hold for `latest_n`:

- `LatestN(n)` is resolved by the store over events before the filter/map, and the server is "asked with no limit" when a filter/map is present (line 223).
- The original query therefore sends the events of the latest n that pass the filter/map, say k of them, with k ≤ n.
- After a cut-off with r events received, line 225 resumes with `since_sequence` = the last event and `limit` = n − r. That limit is counted after the filter/map (line 223).
- The resumed request reads every event after the last one received, the rest of the window and then events appended since. It yields up to n − r, which can be more than the k − r that remained.
- So a resumed `latest_n` query under a filter/map can yield events appended after the first response, even when n events existed then, and more events in all than the uninterrupted query would have sent.

Decision 87 accepts appended events only "if fewer than n existed". The same arithmetic, applied to a filtered window, gives a result the decision does not describe. The rows follow decision 87's formula, so this is the decision's interaction with authorisation, and it is the founder's to settle, not the slice's. Record it in `TIDY.md` item 6. Qualify line 223's "so that the client's count of what remains is the server's" and item 6's "exactly the original count" so that they cover `limit` and not `latest_n` under a filter/map, or state what the slice does instead. With no filter/map (no authorisation, or a read scope without one) the counts agree, since the window is n stored events and the resume yields exactly those.

## Checked and found consistent at 182b159

- Line 221 (memory store): after its limit, a live read drops its registration, so a later close does not reach it; before that, `StreamClosed` is yielded as before. This agrees with the note on line 273.
- Line 226 (client live stream): it ends at `stream_end`. A connection that closes after `limit` events is not reopened, because a request with limit 0 cannot be written. This agrees with lines 223 and 448.
- Line 225: an error line after the last event is still seen. The 0-remaining case ends with `None` and no error, and `TIDY.md` item 3 says so.
- Lines 52 and 56 (`QueryOptions`, `with_limit`) are unchanged since the first round and idiomatic.
