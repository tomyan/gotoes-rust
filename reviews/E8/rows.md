Commit: 05eac556698139ed3d105cb435404782a9c9b03b
Verdict: pass

This is the second confirm pass of slice E8's rows review (founder decision 24).

- The first pass was at 247945347bb6e17cb0bfe75bb7f5f1b71c0cd65b and found nine problems.
- The first confirm pass was at 54ad8a94ff1a764158f2a1de03445b44e2623f00. It resolved eight of them; finding 2 stayed open.
- This pass reads only the row that 05eac55 changes (`git diff 54ad8a9 05eac55 -- MAPPING.md`): the last sentences of the first row of the E8 section, `MAPPING.md:1017`.

The Go reference is `gotoesdev/gotoes` at `d9c89c7`. I did not read the uncommitted code and did not run the gate.

## Earlier findings

1. **A `from_primary` historical query and its text: resolved** at 54ad8a9 and unchanged.

2. **The erasure loop while the primary is down: resolved.** The row now says the following, and each part matches Go:
   - **The loop runs while the endpoint is marked down.** Go's `begin` starts it (`shared_reader.go:211-213`).
   - **Each run loads the persisted watermark first, and the load fails while the server does not answer.** This is Go's `eraseExpiredRun` (`erase_expired.go:52-55`).
   - **When the load succeeds, the expired erasure is refused before its `DELETE`.** This covers the server coming back between reconnect attempts and a check that failed. The text is `postgresstore: EraseExpiredEvents: ` followed by the endpoint's part, as Go's `refuseWriteIfReadOnly` writes it at the head of `EraseExpiredEvents` (`erase_expired.go:20-22`, `read_only.go:23-25`).
   - **Both failures go to the reader failure handler as a failed run.** This is Go's `eraseExpiredAndReport` (`shared_reader_erasure.go:63-83`).

   The cause's `source()` is an `EraseError` whose own `source()` is the `PrimaryUnavailable`, so the refusal can still be found along the chain, as Go's `%w` chain keeps `ErrPrimaryUnavailable`. The `EraseError` keeps kind `Other`, as its slice E7 row says. That is consistent: this `EraseError` reaches no caller as a returned error, only as the source of a reader failure's cause.

3. **The down refusal comes before validation: resolved** at 54ad8a9 and unchanged.

4. **A SQLSTATE shorter than two bytes: resolved** at 54ad8a9. It is reported in `TIDY.md` "2026-12-09, slice E8" item 2.

5. **"down since" written in UTC: resolved** at 54ad8a9. It is recorded as a difference from Go, with `TIDY.md` item 3.

6. **Health after a check that fails: resolved** at 54ad8a9. The row states that one outage entry holds exactly one of the two conditions, with the outage's `since`.

7. **The citation of `TIDY.md`: resolved** at 54ad8a9. The cited entry is now item 4.

8. **Rows 733 and 941: resolved** at 54ad8a9.

9. **The name `PrimaryUnavailable`: resolved** at 54ad8a9. The row gives a reason that holds: it follows `gotoes::EventAlreadyExists` and `gotoes::EventNotFound`, which `gotoes_postgres::Error` holds (`MAPPING.md:907`).

## New problems

None. The change adds no public item and changes no signature.
