Commit: 54ad8a94ff1a764158f2a1de03445b44e2623f00
Verdict: fail

Confirm pass of slice E8's rows review (founder decision 24). The first pass was at 247945347bb6e17cb0bfe75bb7f5f1b71c0cd65b and found nine problems. This pass reads only the rows that 54ad8a9 changes: `git diff 2479453 54ad8a9 -- MAPPING.md TIDY.md`, which covers the E8 section of `MAPPING.md` (`:1017-1023`), rows `:733` and `:941`, and `TIDY.md` "2026-12-09, slice E8" items 2 to 4. Go reference: `gotoesdev/gotoes` at `d9c89c7`. I did not read the uncommitted code and did not run the gate.

## Earlier findings

1. **A `from_primary` historical query gets the wrong error text: resolved.** `MAPPING.md:1017` now gives `event_by_seq` and a historical query with `from_primary` the endpoint's part alone, as Go's `primaryReadEndpoint` does (`store.go:228-230`, `endpoint.go:70-72`).

2. **The erasure loop while the primary is down: not resolved. The new text says something Go does not do.** `MAPPING.md:1017` now says: "The erasure loop is not refused: it runs while the endpoint is down ... and each run fails at its persisted watermark's load, which goes to the endpoint first ...; Go's refusal inside `EraseExpiredEvents` comes after that load and is not reached while the endpoint is down."

   That last clause is untrue. In Go, "down" is the endpoint's mark (`reach.down`, `endpoint_reachability.go:68-76`), not whether the server answers at that moment. The load in `eraseExpiredRun` (`erase_expired.go:52-55`, through `persistedWatermarkValue`, `persisted_watermark.go:25-46`) succeeds whenever the server answers that query, or whenever the cached value is less than a second old. When it succeeds, `EraseExpiredEvents` refuses with `postgresstore: EraseExpiredEvents: ` followed by `primaryDownError` (`erase_expired.go:20-22`, `read_only.go:23-25`). The endpoint is marked down while the server answers in at least two cases:
   - **The server came back between reconnect attempts.** The back-off is 1 s doubling to a minute (`endpoint_reconnect.go:18-27`), so for up to a minute the endpoint is still marked down although the server answers.
   - **A reconnect reached the server and a check failed.** `markCheckFailed` leaves the endpoint down (`endpoint_reconnect.go:38-40`). For example, the table differs from the schema while the checkpoint read still works.

   In both cases Go refuses the run before any `DELETE`. Under the row, the Rust loop is "not refused", so it would go on to delete expired rows on an endpoint the store holds as down, including one whose table failed the schema check. That is a difference in behaviour, and the row states it as agreement with Go.

   To resolve it, either port Go's refusal at the start of the expired erasure run and state its text and how it is reported, or record the difference and raise it in `TIDY.md`.

3. **Which refusal comes first: resolved.** The row now says "Each refuses first, before the batch is prepared or any query is sent, as Go's `refuseWriteIfReadOnly` comes before validation". That matches `append.go:16`, `:34`, `snapshot_append.go:26` and `erase_aggregate.go:28`.

4. **A SQLSTATE shorter than two bytes: resolved.** It is now reported as `TIDY.md` "2026-12-09, slice E8" item 2, marked founder and a Go finding. `MAPPING.md:1018` names that entry. Building to the proposal while the question is open is how item 1 is handled too.

5. **"down since" written in UTC: resolved.** `MAPPING.md:1017` and `TIDY.md` item 3 now record it as a difference from Go, as slice E7's row does.

6. **Health after a check that fails: resolved.** `MAPPING.md:1021` now states Go's rule from `health_evaluate.go:62-64` and `health_inputs.go:239-253`:
   - there is one outage entry, with a flag for the latest attempt's case;
   - exactly one of `PrimaryUnreachable` and `EndpointCheckFailed` is held;
   - each carries the outage's `since`;
   - both the detail and the condition follow the latest attempt.

7. **A citation that did not exist: resolved.** `TIDY.md` item 4 now holds the reason `listener_deadline_live_test.go` is not ported. It also explains the newly unported first case of `endpoint_check_wait_internal_test.go`: Go's `select` can race a finished result against its own cancelled context, and a `biased` select cannot. The reason holds. `MAPPING.md:1023` cites item 4.

8. **Rows inconsistent with the section: resolved.** `MAPPING.md:733` is now `proposed`. `MAPPING.md:941` now points at the E8 section and says which test is ported and which is not, with its reason.

9. **The name `PrimaryUnavailable`: resolved by a stated reason.** `MAPPING.md:1017` now says the name follows the `gotoes` types the same enum holds (`Error::EventAlreadyExists(gotoes::EventAlreadyExists)`, `Error::EventNotFound(gotoes::EventNotFound)`, `MAPPING.md:907`). Those types are named for a single refusal; the crate's `...Error` types each cover a family of failures. That holds, and the type sits with them.

## New problems in the changed rows

None, apart from the untrue statement in finding 2. The commit adds no new public item, and no changed row changes a public signature.
