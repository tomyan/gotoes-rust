Commit: d50391953f7243fcdc9392be65db7b360c811a9c
Verdict: pass

Second confirm pass of the rows-first review (founder decision 24) of slice B1. The first pass reviewed `0280ac7` and the first confirm pass `4e7f4ee`. This pass reviews `cd4a99f`, read only from commits (`git show cd4a99f:MAPPING.md`, `git diff 4e7f4ee cd4a99f -- MAPPING.md TIDY.md`). `TIDY.md` items are those of "2026-12-05, slice B1".

Where a finding was a choice the protocol or Go leaves open, I checked that the row states what it chose and that a `TIDY.md` item gives the choice to the founder with its options, as the slice's brief asks. I did not re-judge the choice.

All 23 findings are resolved; there are no new findings. Findings 2 to 8 and 13 are resolved by stating the choice in the row and recording it in `TIDY.md`; the founder still has to answer those items.

## Earlier findings

1. **Resolved** at `4e7f4ee`; unchanged since. An `aggregate_type` that is present converts to `Some`, the empty type included, as Go's pointer does (`internal/store/filter_match.go:33`, decision 42).
2. **Resolved** at `4e7f4ee`. The single append goes through `add_event_batch` as a batch of one. The row states the reason and the difference in the PostgreSQL store's refusal texts, and `TIDY.md` item 4 gives the options.
3. **Resolved** at `4e7f4ee`. The refusal of an `at_least_sequence` of 0 and a `to_sequence` of 0 or below is now stated as a reading of its own. `TIDY.md` item 2 gives the founder the options.
4. **Resolved** at `4e7f4ee`. `latest_n` takes any `u32`. The row says that W2's copy of section 6 gave 1 to 100, and `TIDY.md` item 3 records it.
5. **Resolved** at `4e7f4ee`. A line feed or carriage return in an NDJSON line is written as a space, which keeps the JSON value (E5). `TIDY.md` item 10 records it.
6. **Resolved** at `4e7f4ee`. The batch route's 409s leave `position` out when the store gives none. `TIDY.md` item 5 records it.
7. **Resolved** at `4e7f4ee`. A known path with another method is answered 404 `not_found`. `TIDY.md` item 7 gives the options.
8. **Resolved** at `4e7f4ee`. Where the time rules live is stated as staying with 2026-11-29 item 2 and decision W16.
9. **Resolved** at `4e7f4ee`. The kinds answered `internal` until `PLAN.md` phase B step 2 are named in the row. `TIDY.md` item 6 records them, including that `sequence_not_committed` can be reached today.
10. **Resolved** at `4e7f4ee`. The error mapping no longer makes up values. It answers `internal` instead, except for the batch route's `sequence` 0, which stands for Go's in-batch repeat (decision 48).
11. **Resolved** at `4e7f4ee`. A marker repeated within one encoded event is refused with `PrepareCause::MarkerRepeated`.
12. **Resolved** at `4e7f4ee`. An expiry whose UTC form `time` cannot hold is answered 400 `invalid_request` by the routes.
13. **Resolved, by report.** The library sets no deadline on reading a request body or writing a response, and leaves the connection's deadline to the application; the waits row says so. The development binary sets none either. `TIDY.md` item 8 gives this to the founder with the options. Approving these rows accepts a binary without deadlines until that item is answered.
14. **Resolved** at `4e7f4ee`. The new dependencies have a row and `TIDY.md` item 9. `axum::Router` is stated as part of the public API.
15. **Resolved.** `QueryOptionsError` is a variant of `gotoes_protocol::Error` (the `QueryOptionsError` row), and the crate error's own row (W-4) now lists it.
16. **Resolved.** The wrappers that pass the new methods through are named in the two `StoreError` rows. Their own rows are updated (finding 21). `gotoes-client` is handled under finding 22.
17. **Resolved** at `4e7f4ee`. `stream` is no longer a field; a live query is converted by `into_live`.
18. **Resolved** at `4e7f4ee`. `from_interval` is a `Duration`, and the `i64` sequences are stated as an exception to decision 18.
19. **Resolved** at `4e7f4ee`. The renames are made (`QueryFilter`, `QueryRequestOptions`, the `...OnLiveQuery` variants), and `limits` returns its value.
20. **Resolved** at `4e7f4ee`. The `TIDY.md` section exists, and each cited item says what the rows cite it for.
21. **Resolved.** The four older rows now name the B1 additions:
    - the `StoreError` trait row lists `conflict_reason` and `batch_position`;
    - the `BackoffError` row passes all three details through from `Stream`, and gives `None` for each on `RetriesExceeded`;
    - the `SnapshotError` row passes all three through from `Store`, and gives `None` for each on `Build`;
    - the W-4 row (`gotoes_protocol::Error`) lists the `QueryOptions` variant and the `batch_position` of a `BatchSeqRefError`.
22. **Resolved, by deferral.** The `batch_position` row states that `gotoes_client::Refusal` and `gotoes_client::Error` do not yet give `conflict_reason` or `batch_position`, and why. `TIDY.md` item 12 gives the exact change (`Refusal::conflict_reason` is the known `reason`; `Refusal::batch_position` is the `position` of the three kinds that carry one; `Error` passes both through, `Prepare` giving its position) to slice K2 or the next slice that changes `gotoes-client`. The gap is recorded as a stated limitation with a named owner, not an unstated one. Slice K2 is changing that crate in another session at the same time.
23. **Resolved.** Encoding now refuses an interval with a fraction of a millisecond, or one of more than `u64::MAX` milliseconds, instead of sending a different interval, as slice W2 did. `QueryRequestOptions` derives `Serialize`, so the field needs its own serialising function that can return an error; the cold review of the built slice should check that one is there.

## New findings

None.

## The row added after the second confirm pass: `ErrorKind::store_error_kind` (at `8cae22d`)

This section reviews one row and the text that points to it, read from commit `8cae22d`:
- the last row of area B, "Query request (slice B1)" (`MAPPING.md:787`), for `gotoes_protocol::ErrorKind::store_error_kind`. It was added in `68b5415` at the lead's request, for factoring finding 86, and moved to area B in `f49f644`;
- the changed sentence of the area S §10 row that points to it (`MAPPING.md:387`);
- `TIDY.md` "2026-12-05, slice B1", item 13.

The verdict on the first two lines covers all of slice B1's rows: findings 1 to 23 above, and this section, which has no finding.

**Idiom (item 4).** There is nothing to report.
- `store_error_kind(&self) -> gotoes::StoreErrorKind` borrows the kind and returns a `Copy` enum by value. It is `#[must_use]`.
- The name says what is returned and does not repeat the type it is on.
- A named method fits better than `impl From<&ErrorKind> for StoreErrorKind`. The conversion loses information: every unpaired kind becomes `Other`, an unknown kind included. Writing that as `From` would present it as a conversion that keeps the value.
- `#[non_exhaustive]` (decision 19) does not apply to a method. The enum it returns already carries it.
- The method sits on the type that owns the wire kinds. `gotoes-protocol` depends on `gotoes`, so it is the one crate that can state the pairing, as factoring finding 86 proposed.

**What the item does (item 2).** The pairing is taken from code already reviewed, not decided anew.
- The twelve pairs are finding 64's twelve shared names (`reviews/factoring/2026-12-05-cbd0def.md`, finding 64).
- Each wire kind pairs with the `StoreErrorKind` of the same name, and every other kind becomes `Other`. This is the table `gotoes-client` already applies (`crates/gotoes-client/src/refusal.rs`, `store_error_kind`, at `8cae22d`), so the client keeps its behaviour when the row is used there.
- `wait_timeout` becoming `Other` agrees with slice K1's row for the wait: Go's stores return the context's error.
- No pair is chosen that Go or the protocol leaves open.

**Surface (item 3).** The item has its own row. The §10 row of area S states truthfully that the server's direction is written separately: it needs the error's details, and it is tested against this pairing. The work that remains is the client's private copy of the table, which `TIDY.md` item 13 gives to slice K2 or the next slice that changes `gotoes-client`. Item 13 names the file, says to replace the copy with a call, and says finding 64's two lists stay written twice but are now tested to agree.

**Note, not a finding.** The row sits in the subsection "Query request (slice B1)", whose introduction describes the query body and its conversion, not error kinds. The other `ErrorKind` rows are in "Events, appends and errors (slice W1)". The row names its own subsection and the §10 row points to it correctly, so no statement is false. Only the grouping is odd.

## The merge of `main` into slice B1 (at `6437239`)

`6437239` merges `origin/main` at `f891219` (slice E2c, tidy-T8, the 280-line limit and the public-surface change) into slice-B1. Its first parent is `1d6164a`. The merge changes none of slice B1's rows, so the verdict above stands.

**What the merge changed.** I compared `c8209b9` (the commit of my last update) with `6437239`, reading only commits:
- **`MAPPING.md`:** the merge changes only area E. It points the E2c rows at their new section, rewrites four rows of slice E2a's append tests, and adds the section "The store's append (slice E2c)".
- **`TIDY.md`:** it adds the sections "2026-12-05, slice E2c", "2026-12-05, factoring review 5e22f1b" and "2026-12-05, branch tidy-T8", and rewords entries of other sections.

**What I checked is unchanged.** These are byte for byte the same before and after the merge:
- the three B1 sections ("Encoded payloads and the details of a store's error (slice B1)", "Routes and the development binary (slice B1)", "Query request (slice B1)");
- `TIDY.md` "2026-12-05, slice B1".

No hunk of the merge touches the older rows slice B1 changed: the `ValidateQueryOptions` errors, the `StoreError` trait, `BackoffError`, `SnapshotError` and `gotoes_protocol::Error`.

**Note, not a finding on B1's rows.** The merge brings in E2c's `gotoes_postgres::Error`, which holds `IdempotencyConflict { seq, reason }` and `Prepare(gotoes::PrepareError)`. At `6437239` it does not override `conflict_reason` or `batch_position`: `git grep` finds neither in `crates/gotoes-postgres/src`. So `conflict_reason` and `batch_position` give `None` for a PostgreSQL conflict, and for a PostgreSQL error held in a wrapper, although the error holds the reason and the position.

This is the gap finding 22 found in `gotoes-client`, and for that crate `TIDY.md` "2026-12-05, slice B1" item 12 gives the change to a named slice. No entry does the same for `gotoes-postgres`. The PostgreSQL store does not implement `EventStore` yet ("2026-12-05, slice E2c", item 6), so no route of slice B1 can reach it today, and no row of slice B1 says something false about it. Record it beside item 12, for the slice that implements `EventStore` on the PostgreSQL store or the next slice that changes `gotoes-postgres`.

## `latest_n` and the check against `PROTOCOL.md` version 1 (at `b230813`)

This section reviews three commits, reading only commits:
- `d6c25fe` changes the area B rows "Query request (slice B1)" and `TIDY.md` "2026-12-05, slice B1" items 1, 3 and 11;
- `bf8de20` and `b230813` merge `main` (slice K2, tidy-T9).

**What was checked.** The B1 sections of `MAPPING.md` and `TIDY.md` at `b230813` are byte for byte those of `d6c25fe`, so the merges changed none of them. The B1 section of `PROTOCOL.md` version 1 (gotoes-meta `fa21491`) was not attached to this review. I read its two lines as the lead quoted them in the brief, and the area B introduction and `TIDY.md` item 1 quote them the same way:
- `latest_n`: "integer | LatestN; 0 or below is unset, as the stores treat it";
- an empty `aggregate_type` is a value.

The verdict on the first two lines covers all of slice B1's rows: findings 1 to 23, the `store_error_kind` row, and this change. There is no new finding.

**Behaviour.** The change follows Go and version 1:
- `QueryRequestOptions::latest_n` is now `Option<i64>`. This holds every integer version 1 allows and is the width of Go's `int` `LatestN`.
- The conversion reads 0 or below as no selector. This is how Go's stores read it: `memorystore/store.go:121,232`, and the area A `Start` row.
- A `latest_n` that is present is still counted by the rule against combining start selectors, whatever its value, as Go's `ValidateQueryOptions` counts a non-nil `LatestN` (`internal/store/query_options.go:36`).
- An empty `aggregate_type` was already kept as a value (finding 1).

My first-round finding 4 asked for the range 1 to 100 of W2's copy of section 6 to be reported. Version 1 has no such range, so the rows now follow the protocol and that finding no longer applies.

**Decision left open.** `LatestNTooLarge(i64)` refuses a `latest_n` above `u32::MAX`, which Go would pass to its store. That is a choice of this port, because `Start::LatestN` is a `NonZeroU32`. The row states it, and `TIDY.md` item 3 gives the founder three options: refuse, read it as `u32::MAX`, or widen `Start::LatestN`. The check is placed after Go's four rules and the port's two earlier refusals. So a request that also breaks one of Go's rules is answered with Go's error, as Go answers it.

**Idiom.** There is nothing to report.
- `latest_n: Option<i64>` mirrors the wire field, as the sequence fields do. Version 1 makes 0 or below a valid value, so the type must hold it for a request to decode and encode back to itself.
- The new variant follows `ToSequenceBelowOne(i64)`. It carries the value that was sent, and the enum keeps `#[non_exhaustive]`.
- No public item is added outside the rows.

**`TIDY.md` item 11.** It records that K2, now on `main`, writes the same section 6 JSON with private types (`gotoes-client/src/query.rs`). It proposes one place for them in `gotoes-protocol`, and leaves the change to the next slice that changes `gotoes-client`. Since K2's types are private, no public item is written twice.

**Note, not a finding.** Items 12 and 13 still name "slice K2 or the next slice that changes `gotoes-client`". K2 has merged without either change, so only "the next slice that changes `gotoes-client`" remains. Since K2, `Client` implements `EventStore` (`gotoes-client/src/store.rs`), so item 12's gap (`Refusal` giving `None` for `conflict_reason` and `batch_position`) could now be reached by a server built over a client store. The PostgreSQL gap noted after the merge at `6437239` is recorded as item 16.

## Re-check at `d503919`

`git diff b230813 d503919 -- MAPPING.md` is empty, so no row changed and the verdict stands. Every `TIDY.md` change is in an entry, not a row:
- **"2026-12-05, slice B1" items 12 and 13:** they now name only the next slice that changes `gotoes-client`. Item 12 also says that `Client` implements `EventStore`, which answers the note on the change at `b230813`.
- **"2026-12-05, slice B1", the adversary entry:** two survivors are added on where `LatestNTooLarge` is checked. The order the row states (after Go's rules and the port's two refusals) is unchanged; the survivors are tests still to add.
- **Other sections:** "2026-12-05, branch tidy-T10" is new, and entries of "2026-12-05, factoring review 5e22f1b" are marked.
