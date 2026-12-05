Commit: a766e29ad81511e5f000c82dd6a72e6c0555144e
Verdict: fail

Confirm pass of the rows review (founder decision 24) of slice K1. It checks the fourteen findings of the first pass (of `114c938`) against `a766e29`: `MAPPING.md`, section "HTTP client, the requests that are not streams (slice K1, `gotoes-client` crate)", the §8 row and open point 14 of area B, and `TIDY.md`, "2026-12-05, slice K1" (`git diff 114c938 a766e29 -- MAPPING.md TIDY.md`). The gate was not run: there is no code to judge. The untracked `crates/gotoes-client/` is outside this review.

Thirteen findings are resolved. One part of finding 9 is not, and it leaves a behaviour unstated, so the verdict stays `fail`. A one-sentence change to the `Settings` row answers it.

## Open

### 9. What `timeout_ms` is sent for a very large `wait_timeout` (row §2, §9, `Settings`)

Resolved: the row now says the conversion drops a fraction of a millisecond, and that `request_timeout` plus `wait_timeout` saturates at `Duration::MAX`.

Not resolved: what the client sends when `wait_timeout` in milliseconds does not fit the wire. That is the first pass's "what is sent for a `Duration` whose milliseconds exceed 2^53 − 1 or `i64::MAX`". `Duration::MAX` is about 1.8 × 10^22 ms. `with_wait_timeout` accepts any `Duration`, so a caller can set such a value, and the row does not say whether the client:

- saturates, and at which value (`i64::MAX`, or 2^53 − 1 so that a JavaScript-style reader reads it exactly);
- refuses the value before sending; or
- sends the digits as they come.

If the client sends the digits, a server that reads `timeout_ms` into a 64-bit integer refuses the request with 400 `invalid_request`, and the wait fails. If it saturates, the server caps the value and the wait runs (section 9). Which happens is a behaviour of the client, and the row should state it.

What to change: one sentence in the `Settings` row. For example: "a `wait_timeout` whose milliseconds exceed `i64::MAX` is sent as `i64::MAX`, which the server caps (section 9)". Or name the bound chosen and why.

## Resolved

1. **Retries.** The header and the retries row now say the retry is the slice's own and not in `PROTOCOL.md` or Go. `TIDY.md` item 2 sends it to the founder with three alternatives and both results a caller sees.
   - The append row returns the sequence as success when the client made the event's ID and the answer is to a later attempt. That is sound: no other append can hold a ULID this call just made, and it is what an embedded store returns to one `AddEvent`.
   - A caller-given ID still gets `Error::Refused`, recorded as 2(a).
   - A batch is sent again only when no connection was made, so a stored batch's `Vec<Seq>` cannot be lost. Recorded as 2(b).
2. **`TIDY.md` and the library.** The section "2026-12-05, slice K1" now exists. Item 1 sends `hyper` against `PLAN.md` section 4's `reqwest` to the founder, and the header says so. The other citations (defaults, zero, client-made IDs, origin, health) each have their item (3 to 7).
3. **Go's client.** The header now states what Go does: an identical retry returns success with the stored sequence (`server.go:103-107`, `idempotency_test.go:18-28`), and every 409 becomes `ErrIdempotencyConflict` (`client.go:89-97`). Checked against Go at `d9c89c7`.
4. **Base URL joining.** The rule is stated: the trailing `/` characters of the base path are removed, then `/v1/...` is appended. It gives the two worked examples, `/v1/events` and `/quote-store/v1/events`.
5. **`Error::BaseUrl`.** Added, with `From`. The row says `Client::new` returns `BaseUrlError`, which converts into `Error`.
6. **`BaseUrlReason`.** A `#[non_exhaustive]` enum `SchemeNotHttp`, `NoHost`, `UserInformation`, `Query`, through `BaseUrlError::reason`, with the order of the checks stated.
7. **Response bodies.** `ResponseError::body(&self) -> &[u8]` keeps the bytes. `Display` replaces bytes that are not UTF-8. `Settings::max_response_bytes` bounds every response; a longer body is `Error::Response` with nothing kept. The 32 MiB default comes from section 11's request limit and goes to the founder (`TIDY.md` 3).
8. **`Settings`.**
   - Renamed from `ClientSettings`.
   - The constants are associated (`Settings::DEFAULT_*`).
   - There is no copy of `gotoes_protocol::DEFAULT_WAIT_TIMEOUT`; `Default` uses the protocol's constant.
   - The `with_*` methods are `#[must_use] const fn`.
   - Zero against decision 23 (b) is stated in the row and sent to the founder (`TIDY.md` 4).
10. **§8 row.** It now names K1 for `GET /v1/events/{seq}`, and so does open point 14.
11. **Test fixture.** The test row now says the tests run against a test server in the test code, since no server of these routes exists.
12. **Decision 19.** `Refusal`, `ResponseError`, `EncodeError` and `TransportError` each state that their fields are private, so the attribute would change nothing. `BaseUrlReason` carries it.
13. **Health.** The order at 503 is stated: health body, then error body, then `Error::Response`. Accepting a state that does not match the status is stated and sent to the founder (`TIDY.md` 7).
14. **Runtime and one form.** The header states that the client needs a Tokio runtime with its I/O and time drivers. The batch has one form, `append_batch(BatchRequest)`. `existing_seq` is left to the slice that implements the store traits (`TIDY.md` 8). Neither row is conditional now.

## Checked in the rewritten rows, no finding

- `append_batch(&self, request: gotoes_protocol::BatchRequest)`. Taking the wire type is explained: A8's `EventBatch` is not on `main`, and references can be encoded only through `gotoes`'s preparation. Whether the method stays public is recorded for the trait slice (`TIDY.md` 8). Sending the batch without a client-side check is recorded (`TIDY.md` 9).
- `EncodeError` now covers a year below 0. That is right for `time` without large dates, whose range is −9999 to 9999, so 10000 and above cannot be held. `From<serde_json::Error>` was dropped from the public surface.
- `get_event_by_seq`: `gotoes::Seq` refuses a sequence below 1, and the client refuses one above `MAX_SEQUENCE`, which together give section 2's range.
