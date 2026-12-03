Commit: 96b10c2cb9c1257fbc57e366c415f633ee0a97c5
Verdict: fail

# Slice I1, rows before building (decision 24)

Scope: the rows `git diff 96b10c2^ 96b10c2 -- MAPPING.md` adds or changes. Go reference: `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`). MAPPING line numbers are of the file at 96b10c2. No code was read or run; the working tree's uncommitted changes were not looked at.

## Findings that change behaviour or the truth of a row

**R-1. `AtLeastSequence` of 0 is not "nothing" in Go's PostgreSQL store (MAPPING.md:52 `Delivery`, :59 `at_least_target`).**
The rows map Go's `AtLeastSequence` of 0 to `at_least: None` and say Go's `(0, true)` "asks a store for nothing either way". In Go a non-nil `AtLeastSequence` of 0 changes what the PostgreSQL store does:
- `postgresstore/store.go:239-241` `waitsBeforeStart` is true for it, so `QueryEvents` (store.go:200-201) skips `resolveLatestSchemaBoundaries` at open and the reader defers them to the first `Next` (store.go:247, `ordered_reader.go:125-134`).
- `postgresstore/at_least_sequence.go:68-78` `awaitAtLeast` gets `ok == true` from `store.AtLeastTarget` and runs `waitForTarget(ctx, 0)`: on the primary `refuseUncommitted` reads the sequence bounds (line 81 and the function after `primaryBoundsIfUp`); on a replica `proveOnReplica` reads the persisted watermark (lines 117-120). A failure of either query is the read's error.
So `Some(0)` and `nil` are observably different in Go (an extra query whose failure fails the read, and when latest-schema boundaries are resolved). The rows settle this on their own. What to change: either give `at_least` a type that can hold 0 (for example a bound from 0, as idiom finding W-3 allows: "an at-least or since bound that may be 0 is `Option<Seq>` or a separate `SeqBound`"), or send the difference to the founder and record it as a difference from Go; and correct the `at_least_target` note.

**R-2. A `ToSequence` of 0 or below does not "make every read return nothing" in Go (MAPPING.md:53).**
Go's two stores disagree. The memory store returns nothing (`memorystore/store.go:204`, `seq <= *ToSequence`). The PostgreSQL historical stream treats it as no upper limit: `postgresstore/historical_stream.go:69-75` ("upperLimit is ToSequence; 0 means no limit") passes it to `nextBatch`, which ignores a limit that is not above 0 (`ordered_reader.go:191-194`, `199`) and replaces `ToSequence` with the watermark in every batch query (`ordered_reader.go:247-248`); a negative value takes the same path. The latest-schema boundary query does apply `seq <= 0` (`latest_schema.go:29-30`). The row's statement is false, and this is a case where Go looks wrong and must be reported to Go and the founder, not described as settled. The row also says "`TIDY.md` asks the founder what slice B1's conversion does with one"; `TIDY.md` at 96b10c2 has no such entry (its only `ToSequence` mention is line 81, on the live-start bound). What to change: correct the note to state both stores' behaviour, add the founder question and the Go finding to `TIDY.md`.

**R-3. `stream_options` drops a configured `from_primary` / `at_least` where Go refuses the query (MAPPING.md:163, `sse.streamOptions`).**
Go's `streamOptions` sets `Stream = true` and keeps `FromPrimary` and `AtLeastSequence` (`sse/query_options.go:24-27`); `NewHandler`'s check runs on the configured options without `Stream` (`sse/config.go:99-103`), so it passes; then the store's `ValidateQueryOptions` refuses every connection's query (`internal/store/query_options.go:38-43`, called at `postgresstore/store.go:184-186`) and the stream ends with that error. The row makes Rust replace the configured `Delivery::Historical { from_primary, at_least }` with `Delivery::Live`, so the same configuration streams. That is the port deciding a behaviour where Go looks wrong; per `CLAUDE.md` it is to be reported, not settled. The row says "`TIDY.md` records it for the handler slice"; `TIDY.md` at 96b10c2 does not. The row also says it is checked against Go for "the 2972 cases, less those whose configured options have no form since slice I1": a configuration with `FromPrimary` or `AtLeastSequence` does have a form here, and Rust's result for it differs from Go's recorded one, so the statement is not true unless those cases are excluded too and counted. What to change: keep Go's result (the query carries both, or the refusal is kept) or send the choice to the founder; add the `TIDY.md` entry; state which golden cases are excluded and why.

**R-4. `EventMetadata` decoding now refuses Go's own zero event, and the row still claims the golden check (MAPPING.md:14).**
`golden/events.json` holds "zero metadata" (`"seq":0`) and "negative sequence" (`"seq":-1`), both encoded by Go. With `seq: Seq` neither decodes, yet the row still says the encoding is "checked against `golden/events.json`" with no exception (compare the buffer row at :297, which counts its excluded scripts). Refusing a `seq` below 1 is also a departure from Go's decoder; decision 18 names the type and its traits, not a refusal of decoded values below 1. What to change: name the two golden cases and what the test does with them, and record the refusal as a difference from Go for the founder (decision 22: the lead asks where a finding departs from Go's behaviour).

**R-5. `SeqRefMarker` row has five cells (MAPPING.md:92).**
`| ... | Exhaustive (decision 19): ... | Go's \`BatchIndex\` ... cannot be. | proposed |` — the old note became a fourth cell, so the status column reads as Go's note and `proposed` is a fifth column. Merge the two notes into one cell.

## Findings on decision 19 (`#[non_exhaustive]`)

**R-6. `Delivery::Historical` is exhaustive with a reason that says it will grow (MAPPING.md:52).**
Decision 19 allows an exhaustive type only for a closed set or a plain value, with the reason in the row. The row's reason is that callers can write the variant, and it states that phase G adds Go's topology options to it, which will be a breaking change. That is the case decision 19 exists to prevent. What to change: make the historical options a `#[non_exhaustive]` struct with `Default` and `with_*` methods carried by the variant (`Historical(HistoricalOptions)`), or mark the variant `#[non_exhaustive]` with constructors; or take the exception to the founder. While the shape changes: `from_primary: bool` is a flag whose two values have names in Go's own text (served by the primary or by the store's read endpoint); an enum states it at the call site.

**R-7. `EventMetadata` is exhaustive although the row says it grows (MAPPING.md:14).**
The reason given ("a field Go adds is a compile error in every store that builds one") states that the type is neither a closed set nor a plain value, and that adding a field breaks every builder outside this crate, which is what decision 19 says to avoid by default. The alternative the row rejects, a ten-argument constructor, is not the only one: a builder, or a `#[non_exhaustive]` struct built from rows through a constructor taking a borrowed row-like struct, keeps additions non-breaking. Either use one, or take the exception to the founder as an explicit departure from decision 19.

**R-8. `Filter` stays exhaustive against the plan, and the deferral is not recorded (MAPPING.md:37).**
`TIDY.md`'s plan for I1 ("2026-12-03, idiom review b4b35f6", item 1, W-2) lists `Filter` among the types this slice marks. The row defers it to I6 with a reason, but `TIDY.md`'s I6 entry (A-2, A-3) does not say it now carries W-2 for `Filter`. Record the move in `TIDY.md`, or mark it in I1.

## Findings on Rust idiom and decision 18

**R-9. `patch_seq_ref_markers` still takes sequences as `&[i64]` (MAPPING.md:94).**
Decision 18: "Every public signature that takes or returns a sequence uses `Seq`." `seqs` are the sequences assigned to the batch (Go `internal/store/seq_ref_patch.go:18`, `seqs []int64`). I1 is the `gotoes` slice for W-3, and neither I1's rows nor `TIDY.md`'s I6 plan change it. Make it `&[Seq]` here, or record where it is done. (`resume_after(sequence: i64)` and `event_frame(sequence: i64)` in `gotoes-server` are planned for I3 in `TIDY.md`; not a finding.)

**R-10. `Start::LatestN(u32)` holds a second form of `Beginning` (MAPPING.md:51).**
The row maps `SinceSequence` of 0 or below to `Beginning` so that `AfterSeq` holds only a real sequence, but keeps `LatestN(0)`, which Go's stores treat as no selector (`memorystore/store.go:121`, `:232`; `postgresstore/query_builder.go:60`, `ordered_reader.go:161`, `live_start.go:44`), so `Start::LatestN(0)` and `Start::Beginning` mean the same thing. Use `NonZeroU32`, as `AfterSeq` uses `Seq`, and let B1's conversion map Go's 0 or below to `Beginning`.

**R-11. `TryFrom<i64> for Seq` returns an error type with a variant it cannot return (MAPPING.md:68-69).**
`SeqError::NotAnInteger` can only come from `FromStr`; the row itself says `TryFrom<i64>` returns only `BelowOne`. A caller matching the `TryFrom` result must handle a case that cannot happen. Give `TryFrom<i64>` its own error (for example a `SeqOutOfRange(i64)`-shaped type that `SeqError` wraps), as std separates `TryFromIntError` from `ParseIntError`.

**R-12. `StoreErrorKind` has no `Display` (MAPPING.md:77).**
A kind enum that callers log or put in a metric label is written as text; `std::io::ErrorKind` implements `Display`. Add it, with the text stated in the row.

**R-13. "each `const fn` where the types allow" does not say which (MAPPING.md:54).**
`with_start` cannot be `const`: assigning a `Start` drops the old one, which may hold a `String`, and a destructor cannot run in a `const fn`. State which of the three are `const fn` so the built item can be checked against the row.

## Checked and found sound

- `Seq`: private field, no `Default`, `FromStr` matching `strconv.ParseInt(text, 10, 64)` for base 10 and then refusing below 1, `From<Seq> for i64`, `get`, serde range. Matches decision 18.
- `Start` variants and `Beginning` for `SinceSequence` of 0 or below: Go's memory store (`memorystore/store.go:198`, `:230-231`) and PostgreSQL store (`query_match.go:74`, `ordered_reader.go:159-160`) read every event above a cursor of 0 or below, so it equals no selector.
- `resolve_time_start` on `Start`: as Go's `ResolveTimeStart` (`internal/store/query_options.go:53-65`).
- `StoreErrorKind` covers every sentinel and error type of `errors.go` (the two `*Error` types match `ReplicaBehind` and `SequenceNotCommitted`); the `is_*` set is one per sentinel plus Go's two `Is*` functions, as decision 4 asks.
- `gotoes::Error`, `ParseHealthError` (A-9), the A-8 derives, and the `#[non_exhaustive]` marks on `QueryOptions`, `Start`, `Delivery`, `Health`, `HealthReason`, `HealthCondition`, `IdempotencyConflictReason`, `SeqRefError`, `ReservedKeyError`, `SeqError`, `StoreErrorKind`. Exhaustive `Event`, `Origin`, `ErasureConfig`, `HealthState` and `SeqRefMarker` carry reasons that fit decision 19.
- The buffer row (:297): the scripts with entries at 0 or below cannot be built with `Seq`; the row says so and counts them.
