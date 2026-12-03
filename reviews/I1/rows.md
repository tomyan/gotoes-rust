Commit: 5b2b624e512ad7caf62a0d9f99ff7da7a1cf633b
Verdict: pass

# Slice I1, rows before building (decision 24), confirm pass

First round: 96b10c2cb9c1257fbc57e366c415f633ee0a97c5, verdict fail, findings R-1 to R-13 below. This pass checks each one against 5b2b624 (`git diff 96b10c2 5b2b624 -- MAPPING.md TIDY.md`), and checks the rows that changed for new findings. Go reference: `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`). No code was read or run. The uncommitted changes in the working tree were not looked at.

## First-round findings and their status

**R-1. A Go `AtLeastSequence` of 0 is not "nothing" in Go's PostgreSQL store (`Delivery`, `at_least_target`). Resolved.**
At 5b2b624 a Go `AtLeastSequence` of 0 has no form. The `Delivery` row cites the Go lines where the PostgreSQL store changes the read (`postgresstore/store.go:200-201,239-241`, `at_least_sequence.go:68-81,117-120`; I checked them again). `TIDY.md` "2026-12-03, slice I1" item 1 sends the choice to the founder. The `at_least_target` row no longer claims that Go's `(0, true)` asks for nothing. The `ValidateQueryOptions` row lists the case among those with no form.

**R-2. A `ToSequence` of 0 or below does not "make every read return nothing" in Go. Resolved.**
The row now states what each Go store does: the memory store returns nothing (`memorystore/store.go:204`), and the PostgreSQL historical stream reads with no limit (`historical_stream.go:69-75`, `ordered_reader.go:191-194,247-248`). `TIDY.md` item 2 sends the choice to the founder, and "Findings to report to Go" item 3 reports it to Go.

**R-3. `stream_options` drops a configured `from_primary` / `at_least` where Go refuses the query. Resolved.**
The row now states the difference from Go and cites `sse/query_options.go:24-27` and `internal/store/query_options.go:38-43`. Decision 17 rules out keeping both options beside a live delivery, so some behaviour must be built until the founder answers. `TIDY.md` item 5 gives the founder the two options and names who decides. The golden check now says which cases assert the difference instead of Go's result. Its closing sentence, "A configuration with no form here is one Go's settings refuse", is true of the 2972 golden cases it follows: the generator's typical values are `to = 9` and `atLeast = 7` (`golden/gen/sse_gen_test.go.txt:148`), so no case holds a zero bound. It would not be true of every configuration: Go's settings accept an `AtLeastSequence` of 0 or a `ToSequence` of 0 or below. Read in its place, it states a fact about the checked cases. Wording it as "each of these cases with no form here" when the code is built would remove the doubt. This changes nothing that is built.

**R-4. `EventMetadata` decoding refuses Go's own zero event, and the row claimed the golden check without exception. Resolved.**
The row names the two cases of `golden/events.json` that are refused, "zero metadata" and "negative sequence". `TIDY.md` item 3 asks the founder about refusing a `seq` below 1, a departure from Go's decoder, together with the buffer scripts that are lost.

**R-5. The `SeqRefMarker` row had five cells. Resolved.**
The two notes are now one cell.

**R-6. `Delivery::Historical` was exhaustive with a reason that said it would grow. Resolved.**
The variant is now `Delivery::Historical(HistoricalRead)`. `HistoricalRead` is `#[non_exhaustive]`, derives `Default`, and has `const fn` `with_from_primary` and `with_at_least`. That is decision 19's shape for an options type. The row says openly that this departs from decision 17's written form, and why. `from_primary: bool` stays until phase G ports Go's `ReadFrom`, and the row gives that reason. Accepted.

**R-7. `EventMetadata` was exhaustive although the row said it grows. Resolved by referral.**
The row no longer gives this as a decision 19 reason. It says the type stays exhaustive until the founder answers `TIDY.md` item 4, which sets out both choices.

**R-8. `Filter`'s `#[non_exhaustive]` was deferred without a record. Resolved.**
`TIDY.md` item 6 records the move to slice I6 and the reason, and the row cites it.

**R-9. `patch_seq_ref_markers` still takes `&[i64]`. Resolved by plan.**
`TIDY.md` item 7 plans the change to `&[Seq]` into slice I6, and the `Seq` row says so.

**R-10. `Start::LatestN(u32)` held a second form of `Beginning`. Resolved.**
The variant is now `LatestN(NonZeroU32)`. The cited lines are correct: `memorystore/store.go:121,232`, `postgresstore/live_start.go:44` and `ordered_reader.go:161` for `LatestN`; `memorystore/store.go:198,230` and `postgresstore/query_builder.go:40` for `SinceSequence`.

**R-11. `TryFrom<i64>` returned an error with a variant it could not return. Resolved.**
`TryFrom<i64>` now returns `SeqOutOfRange`, and `FromStr` returns `ParseSeqError` (`NotAnInteger`, `OutOfRange(SeqOutOfRange)`). `gotoes::Error` wraps both, and both implement `StoreError` with kind `Other`.

**R-12. `StoreErrorKind` had no `Display`. Resolved.**
It now has `as_str` (a `const fn`) and `Display`, and the row states the text: the variant's name in snake case.

**R-13. The row did not say which `with_*` methods are `const fn`. Resolved.**
The row names `with_delivery` and `with_to_seq` as `const fn`. It says `with_start` is not, and gives the true reason: assigning a `Start` drops the old one, which can hold a `String`.

## New findings

None. The rows changed at 5b2b624 (`EventMetadata`, `Filter`, `Start`, `Delivery` and `HistoricalRead`, `ToSequence`, the `with_*` methods, `ValidateQueryOptions`, `AtLeastTarget`, `Seq`, `SeqOutOfRange`, `ParseSeqError`, `StoreErrorKind`, `gotoes::Error`, `SeqRefMarker`, `stream_options`) were checked again against item 4 of the review instructions, and against items 2 and 3 where a row says what an item does. The founder points they depend on are all in `TIDY.md` "2026-12-03, slice I1", items 1 to 5. Each row stays proposed until the founder answers them. The idiom is checked again on the built code.
