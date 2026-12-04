Commit: 34f288f5e59cd0ae4de9cc7ad719d2d3324f2ef9
Verdict: pass

Re-confirmed on 34f288f5e59cd0ae4de9cc7ad719d2d3324f2ef9 (2026-12-04). Outside `reviews/`, `git diff 647199c 34f288f` adds only `handover/I1.md`, and no code changes. I checked its statements about the slice against the repository: the commit list matches `git log 6fbc6a0..34f288f`, only `TIDY.md` and the note change outside `reviews/` after `8a9e75f`, and the counts match the tests (2040, 959, 2916 and 120 in `gotoes-server/src/table_tests.rs`; 53 scripts and 1958 steps; 70 in `query_options/table_tests.rs:141`). Its account of the reviews and of founder points 1 to 5 agrees with the reports and with `TIDY.md`. I did not re-measure the deep-gate figures it reports for `6d37f3f`. It says nothing untrue that I found.

Re-confirmed on 647199ca367dad0082311678c8fa5e8d410510ff (2026-12-04). Outside `reviews/`, `git diff 8a9e75f 647199c` changes only `TIDY.md`: the lead-in of "2026-12-03, slice I1" and a new item 8, which records the adversary's three capped round-2 survivors S1 to S3. The diff changes no code. Item 8 agrees with `reviews/I1/adversary.md` (round 2, verdict `capped`, S1 to S3, all class (a)) and with the code: `Deserialize for Seq` decodes through `i64::deserialize` (`crates/gotoes/src/seq.rs:91-97`), and no test pins the decode to the data model's `i64`. The review below, made at 8a9e75f, applies unchanged.

# Slice I1, cold review of the built slice, confirm pass

First round: 52b805e827af5e7c508e834d889f6c1a26346d73, verdict fail, findings C-1 to C-3 below. This pass reads `git diff 52b805e 8a9e75f` and checks each finding against `8a9e75f`. It also checks what else the diff changes: `MAPPING.md`, `crates/gotoes/src/{error.rs, seq.rs, seq/data_model_tests.rs, event/tests.rs, query_options/tests.rs}`, and the review reports under `reviews/I1/`. Go reference: `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`).

`scripts/check full` run on `8a9e75f` in this clone: exit code 0 ("full gate passed").

The diff changes no library code apart from three doc comments, and no public item. `public-surface.txt` and `public-items.txt` are unchanged. What the first round checked on the code still holds; it is summarised at the end.

## First-round findings and their status

**C-1. `StoreError`'s doc said every crate's error type implements it. Resolved.**
`crates/gotoes/src/error.rs:92-94` now reads: "Each crate's error type is to implement it: the error types of this crate do, and those of the other crates follow in their own slices." That is true at this commit: `StoreError` is implemented only in `crates/gotoes/src` and its tests.

**C-2. `Seq`'s doc and its row said Go's 0-for-none is `Option<Seq>` everywhere. Resolved.**
`crates/gotoes/src/seq.rs:17-23` now limits the claim to this crate and names `QueryOptions::to_seq` and `HistoricalRead::at_least`; both are `Option<Seq>`. The `Seq` row of `MAPPING.md` says the protocol follows in slice I2, and that `BufferStats` follows in slice I5 and holds `i64` with 0 for none until then (`crates/gotoes-postgres/src/buffer/stats.rs:13-16`). The docs gate resolves both intra-doc links.

Go's public fields `ToSequence` and `AtLeastSequence` are `*int64`, and their "none" is `nil`, not 0 (`internal/store/store.go:41,68`). The phrase "a value Go writes as 0 for none" still holds for Go's code, which writes them as 0 internally: `postgresHistoricalStream.upperLimit` ("ToSequence; 0 means no limit", `postgresstore/historical_stream.go:69-75`), and `AtLeastTarget` returns `(0, false)` (`internal/store/query_options.go:72-74`). So I do not count it as a new finding.

**C-3. The comment on `Error::held` said it returns the error "as a `StoreError`". Resolved.**
`crates/gotoes/src/error.rs:195` now reads "The error held, as a standard error, and its kind", which is what it returns.

## New in the diff

- `crates/gotoes/src/seq/data_model_tests.rs` is a test file, declared with `#[cfg(test)] mod data_model_tests;` in `seq.rs`. Its serializer accepts only `serialize_i64` and refuses every other method, so the test pins `Seq` to the `i64` of serde's data model. That matches the row ("`serde` as a JSON integer") and Go's `int64`. A second test checks that the serializer refuses a `u64`, so the first test cannot pass by accepting anything. The file holds a `macro_rules!` that is used only in the test. No library code changes.
- `crates/gotoes/src/event/tests.rs:50-71`: the cases "zero metadata" and "negative sequence" are still asserted to be refused. The list of refused cases is still checked to be exactly those two. Each is then compared byte for byte with Go's bytes, with `"seq":0,` or `"seq":-1,` replaced by `"seq":1,` (first occurrence only; the metadata comes before the payload). The `EventMetadata` row describes this in the same words.
- `crates/gotoes/src/query_options/tests.rs:125-126`: the comment naming Go's test `TestResolveTimeStart_..._ThenItUsesOneUTCInstant`, case FromTime, has moved from a test of `HistoricalRead`'s methods to the test of a time start, where it belongs. Nothing else changed.
- `MAPPING.md`: only the two rows above changed.

## Still holding from the first round

- Every public item matches its row in `MAPPING.md`.
- Behaviour matches Go for `at_least_target`, `resolve_time_start`, `resume_after` at sequence 0, `LatestN` of 0, the kinds of `StoreErrorKind` and the `is_*` methods.
- The places where Rust differs from Go are stated in their rows and sent to the founder (`TIDY.md` "2026-12-03, slice I1", items 1 to 5). As noted in the first round, `stream_options` dropping a configured historical read is the choice further from Go's outcome, and it stays the founder's to decide.
- The idiom work deferred to slices I3, I5 and I6 is recorded.
- No `#[expect]` or `allow` was added.

No finding remains.
