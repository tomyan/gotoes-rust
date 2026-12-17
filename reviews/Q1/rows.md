Commit: 8eb8f1a551f546924693f83667609a3fe8fc0b8c
Verdict: fail

Rows-first review (founder decision 24) of slice Q1. Reviewed: `git diff 8eb8f1a^ 8eb8f1a -- MAPPING.md` (base c82bcf6) against `PLAN.md` decision 87, the existing K1/K2/M2/B3 rows the new rows change, and Go `d9c89c7` (`internal/store/store.go` `QueryOptions`: no limit; no client resume). Line numbers are of `MAPPING.md` at 8eb8f1a. No code exists yet; `scripts/check` was not run, as instructed.

The core shape is sound: `QueryOptions::limit: Option<NonZeroU32>` with a `const fn with_limit`, `Default` meaning no limit, the wire `limit` refused below 1 and above `u32::MAX`, and the stated order of application (the first `limit` of what the start, filters and `to_seq` select; with `LatestN(n)`, the oldest `limit` of the latest n). The resume arithmetic (`since_sequence` = last yielded, `limit` = min(n, limit) less yielded) matches decision 87 (b). The findings below are about records that contradict the new rows, choices decision 87 leaves to the founder that are made but not recorded at this commit, and one idiom point.

## Findings

### 1. The rows cite a `TIDY.md` entry that is not in the commit (truth of a statement)

Line 218 (subsection preamble) says the `PROTOCOL.md` text "is in `TIDY.md` ("2026-12-17, slice Q1")". Line 223 (server row) sends the authorisation counting to "`TIDY.md`, "2026-12-17, slice Q1", for the founder". `git show 8eb8f1a:TIDY.md` has no such heading. The entry exists only as an uncommitted, staged change in the working tree (`git status`: `M  TIDY.md`), so at the reviewed commit both references point at nothing, and the founder cannot approve the rows and the protocol text together as line 218 asks. Commit the entry with the rows.

### 2. Existing rows are left contradicting the new ones (truth of a statement; completeness)

The new rows change behaviour that earlier rows still describe the old way, and none of those rows is annotated "reshaped by slice Q1" as this file does elsewhere:

- Line 273 (`gotoes_memorystore::QueryStream`): "`FusedStream` (terminated once a historical stream has yielded its last event; a refused or live stream never is)". Line 221 now has a live read end with `FusedStream::is_terminated` true at its limit.
- Line 1159 (`gotoes_client::QueryStream`): `is_terminated` is true "after a historical response's `{"done": true}`, a live stream's `gotoes.stream_end`, or the last of events already read". Lines 225 and 226 add a fourth case: ending at `limit` (or at n for `latest_n`) without reading `done` or `stream_end`.
- Line 1156 (§6 historical query): "the request is made again as slice K1's `GET`s are (no response ...)"; "A status other than 200 ... is the stream's first item"; a body cut off, broken or silent "is `Error::Response`/`Error::Transport` ... after each the stream reads nothing more". Line 225 now retries and resumes after each of these and after a 5xx.
- Line 1145 (retries): "a response, of any status, never is [made again], except in opening and reconnecting a live stream", and "no attempt starts once `retry_deadline` has passed since the first". Line 225 retries a 5xx historical response and measures the deadline "from the interruption", starting again after an attempt that yields an event.
- Line 1133 (`Settings`): "`retry_deadline`: no attempt starts once this has passed since the first attempt started (retries row)". Same contradiction as above for a historical query.
- Line 448 (server §7 stream route) and line 486 (`CloseReason::StreamEnded`: "the store's stream ended, or `to_sequence` was reached"): the resume by `Last-Event-ID` keeping `limit`, and `stream_end` sent at the limit, are stated only in line 223. Line 486 is still true in substance (the store's stream ended), but line 448's list of what a `Last-Event-ID` resume keeps should name `limit`.

Each of these rows must say what Q1 changes, or the slice will land with rows that state the old behaviour.

### 3. Choices decision 87 leaves open, made by the rows and not recorded for the founder at this commit

Decision 87 fixes the option, the resume and the live behaviour; it does not settle the following. The rows settle each one. Each should be a numbered item in the `TIDY.md` entry for the founder, not only wording inside the proposed protocol text (the staged, uncommitted entry has only item 1, the protocol text):

a. **The retry deadline's start and reset** (line 225). Decision 87 says "up to `Settings::retry_deadline`". The row measures it "from the interruption" and starts the waits and the deadline again after any attempt that yields an event, so a slow, often-cut read has no overall bound. That differs from line 1133's and line 1145's definition ("since the first attempt started"). It may be the right choice, but it is a choice.

b. **A query with `latest_n` ends at n events without reading `{"done":true}`** (line 225: "A query with a limit, or with `latest_n`, ends (`None`) as soon as it has yielded that many events, without reading further"). This changes the uninterrupted behaviour of an existing `latest_n` query, which today reads to `done`. After this change, an error line or a malformed line after the n-th event is never seen. Decision 87 does not ask for it. The row's reason ("so that a response cut off after its last event is not sent again") justifies it, but it departs from section 6's rule that a response without `done` or `error` is cut off, and it needs the founder.

c. **`limit` of 0 is refused, while `latest_n` of 0 or below is unset** (line 1121, and line 220's reasoning). Decision 87 does not say what 0, a negative value or a value above `u32::MAX` means. The row refuses all three with `invalid_query_options`. That is reasonable, but it is the opposite of the reading section 6 v1 gives `latest_n` (0 or below is unset), so the founder should choose it.

d. **Where a live stream ends at the limit** (line 220: "A store's live stream does not end at `to_seq` (the server ends the response, slice B3's row); it does end at `limit`"). Decision 87 says a live stream with `limit` "ends after that many events as a stream that reaches `to_sequence` ends". In the store, a live stream does not end at `to_seq`, so making the store's stream end at `limit` is not "as" `to_sequence`. The wire result is the same (`gotoes.stream_end`), but in-process users of the stores see a difference the decision does not state. Record it.

e. **Authorisation** (line 223). The limit is counted before the read scope's filter/map. The row records that a caller can receive fewer than `limit` while more matching events exist. It does not record the second effect, which breaks decision 87's promise that "a resumed query yields exactly the original count". The client computes what remains from the events it received (line 225), not from what the server counted. After a cut-off on an authorised server whose filter/map dropped events, the resumed request asks for more than the server had left to count, so the resumed total differs from an uninterrupted query's. The same holds for a live reconnect (line 226). Say this in the row and in the founder item, or count the limit after the filter/map.

### 4. Wire `limit: Option<i64>` has no stated reason (idiom, item 4)

Line 1120 adds `limit: Option<i64>` to `QueryRequestOptions`. The row's reasons for `i64` cover the sequences ("Go gives 0 and negative values a reading") and `latest_n` (section 6 v1: "0 or below is unset"). Neither applies to `limit`, which has no Go reading and is refused below 1. An integer is kept where `NonZeroU32` fits. The likely reason is that a decode error is 400 `invalid_request` (line 435) while the conversion gives 400 `invalid_query_options` with a text, which line 1121 promises. State that reason in the row, or decode `limit` as `Option<NonZeroU32>` and accept `invalid_request`.

### 5. The error texts name a Go field that does not exist (truth of a statement; minor)

Line 1122: `QueryOptions.Limit must be 1 or above; it is 0` and `... must be at most 4294967295 ...`, "worded as the last two, since Go has no `Limit`". The earlier texts name real Go fields (`QueryOptions.ToSequence`, `QueryOptions.LatestN`). `QueryOptions.Limit` is a field of neither Go nor Rust (`limit`), nor of the wire (`limit`). "since Go has no `Limit`" explains why the texts are the port's own, not why they name `QueryOptions.Limit`. Either say the name is chosen to match the others' form, or name the wire field.

## Checked and found consistent

- `QueryOptions` row (line 52): `limit` added, `#[non_exhaustive]` kept, `Default` = no limit, derives unchanged. `with_limit` (line 56) is `const fn`, `#[must_use]`, takes `NonZeroU32` by value. Idiomatic.
- `NonZeroU32` matches `Start::LatestN`, and its reason (one type for the resume's arithmetic) holds.
- Combinations stated (line 220): every start selector (`Now` historical yields nothing), `LatestN` (the oldest `limit` of the latest n), `to_seq` (whichever comes first), `from_primary`/`at_least` unchanged, live (stored and appended events counted together, errors not counted).
- Refused values stated (line 1121): below 1 and above `u32::MAX`, with two `#[non_exhaustive]` error variants added to an already `#[non_exhaustive]` enum.
- Resume (line 225): same filters, `to_seq`, `from_primary`, `at_least`; `since_sequence` = last yielded; `limit` as decision 87 (b). A replayed first event is `Error::Response`; 4xx, error lines and malformed responses are not retried; future caller-chosen retry strategy deferred, as the decision says.
- Live reconnect (line 226): sends `limit` less yielded beside `Last-Event-ID`, as decision 87 says. The server keeps `limit` as sent (line 223), consistent with it.
- The preamble reports that decision 87 names `PROTOCOL.md` section 5 where the options table is in section 6, and does not settle it silently.
- PostgreSQL row (line 222): `LIMIT min(100, remaining)` keeps Go's `readBatchSize` of 100 as the upper bound.
- Test kit row (line 227) adds no public item.
