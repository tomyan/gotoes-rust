Commit: 141796be84c582efa626485e5fab41ffa72b914b
Verdict: pass

## Second confirm pass at `141796b`

I read `git diff fceca22 141796b -- MAPPING.md TIDY.md`. The commit changes two rows of `MAPPING.md`; `TIDY.md` is unchanged. I checked both rows against Go at `d9c89c7` and against the open points of the first confirm pass. I did not review the uncommitted code in the working tree.

1. **Round-1 finding 5 (`BufferStats` and `Default`): resolved.** `MAPPING.md:284` now says that every field is public, so a caller can start from `Default` and set any field. That is true. `#[non_exhaustive]` is now justified only by growth ("Go's struct may grow"), and the untrue "only the store makes one" is gone from the row.
2. **C-1 (the floor): resolved.** `MAPPING.md:289` now says the buffer "holds every row in (floor, watermark] that is neither internal nor erased". That matches `buffer.go:20-26`.

None of the earlier findings is open, and the commit changes no other row. The verdict is pass.

## First confirm pass at `fceca22b93a238355e039d1593b5933d0743a4dd` (verdict: fail)

I read `git diff a23cfbd fceca22 -- MAPPING.md TIDY.md` and checked each round-1 finding against the rows at `fceca22`. I checked the new sentences against Go at `d9c89c7`. I did not review the uncommitted code in the working tree. Line numbers in `MAPPING.md` are those at `fceca22`.

Five findings are resolved. One is still open (round-1 finding 5), and one new sentence is untrue (C-1). Both change the truth of a row, so the verdict is fail. Each needs only a few words changed.

### Round-1 findings

1. **Resolved.** The erasure statements (`:264`, `:266`) have main's text again and keep Go's `i64`. The false sentences are gone.
2. **Resolved.** `BufferStats` (`:284`) and `ReaderFailure` (`:314`) now say `None` "while the reader covers no sequence", and name Go's start from the persisted watermark (`shared_reader.go:128-133`). That is what Go does.
3. **Resolved.** The rows no longer settle the case, and `TIDY.md` "2026-12-04, slice I5b" items 1 and 2 send it to the founder before slice E4. Their Go references are correct (`persisted_watermark.go:109-122`, `watermark_checkpoint.go:76-78`, `erase_expired.go:52-56`, `:81`). `golden/postgres_records.json` does hold a watermark of -5 and values of `i64::MIN`, as item 1 says.
4. **Resolved, with a new inaccuracy:** see C-1. "At or below which the buffer may lack rows" is now correct.
5. **Still open.** `MAPPING.md:284` now says: "any caller can make that value, and only the store makes one with entries or a watermark, since the struct is `#[non_exhaustive]`". That is untrue. `#[non_exhaustive]` forbids a struct literal outside the crate, not assigning a public field. Every field of `BufferStats` is `pub`, so a caller can write `let mut stats = BufferStats::default(); stats.entries = 3; stats.watermark = Some(seq);`. The row's last sentence still says "only the store makes one". Fix: say that a caller can make any value from `Default` by setting the public fields, and give `#[non_exhaustive]` only the reason that Go's struct may grow. The alternative is to drop `Default`. (`ReaderFailure`'s "only the store makes one" is true: it has private fields and no `Default`.)
6. **Resolved.** `lasted` is now `age` in every row that named it (`:314`, `:317`, and the `erasure_overdue_alerting` row).
7. **Resolved.** `retry_at` is gone. The row says the reader (slices E4 and E6) measures the checkpoint's back-off from `at`'s `Instant`, and that the overflow case is decided there.

### New finding

C-1. **The floor row says the buffer holds every row in (floor, watermark]** (`MAPPING.md:289`). Go's buffer holds "the non-internal rows in (floor, covered]", and "every row in (floor, covered] that is neither internal nor erased is an entry" (`buffer.go:20-26`). Gap markers and checkpoints are not held, and erased rows are dropped. Write "every row in (floor, watermark] that is neither internal nor erased".

### Note

The `TIDY.md` entry's items 3 and 4 are the lead's, and leave sequences in the append and notification code as `i64` until after slice A2c. No row of this slice depends on them. This does not change the verdict.

## Round 1, rows at `a23cfbde6f0b0eb0ac3a56ed3c29bf386b1b8592` (verdict: fail)

Rows review (founder decision 24) of slice I5b. I read `git diff ba372f0 a23cfbd -- MAPPING.md` (25 rows and the section paragraph changed), `PLAN.md` sections 10 and 11 (decisions 4, 19, 23, 25, 29, 30), `TIDY.md` "2026-12-03, idiom review b4b35f6" item 5 and "2026-12-03, slice I5a", and findings E-3 and E-5 of `reviews/idiom/2026-12-03-b4b35f6.md`. I checked each sentence that says what an item does against Go at `d9c89c7` (`/home/user/gotoes`). The code at `ba372f0` shows the state before the slice. Line numbers in `MAPPING.md` are those at `a23cfbd`. The working tree holds uncommitted changes to the crate; I did not review them.

Findings 1 to 3 change the truth of a row or leave a behaviour undecided, so the verdict is fail. Findings 4 to 7 are smaller.

### Findings

### 1. The erasure watermark is not the reader's watermark (`MAPPING.md:264`, also `:266`)

The row for `erase_expired_statement` says: "`watermark` is the reader's watermark, `None` before the reader holds any row". Go says otherwise. `Store.EraseExpiredEvents` is a public method, and its `watermark` is whatever the caller passes (`postgresstore/erase_expired.go:12-19`). The store's own erasure loop passes the **persisted** watermark, which is the checkpoint, not the reader's watermark: `eraseExpiredRun` calls `s.writeEndpoint().persistedWatermarkValue(ctx)` (`erase_expired.go:52-56`; the comment at `:18`, and `shared_reader_erasure.go:15`). `erasureOverdue` takes its `bound` from the same place (`erase_expired.go:81`). The persisted watermark is 0 when no checkpoint row exists (`persisted_watermark.go:109-110`), however many rows the reader holds. So `None` here means "no checkpoint recorded" in the store's loop, or the caller's own value in the public method. It does not mean "the reader holds no row". The `erasure_overdue_statement` row (`:266`) gives no meaning for `bound`, which is the persisted watermark. Rewrite both rows to name where the value comes from.

### 2. "None before the reader has read a row" is not what Go's zero watermark means (`MAPPING.md:284`, `:314`)

The `BufferStats` row says `watermark` "is `None` before the reader has read a row", and the `ReaderFailure` row says it "is `None` when the reader has read no row". Go's watermark is "the highest sequence whose rows the buffer has taken: every sequence at or below it has a committed row" (`shared_reader.go:79-84`). At startup the reader sets it to the persisted watermark with `r.cover(persisted)` before it proves or reads anything (`shared_reader.go:128-133`). So a reader that has read no row has a non-zero watermark whenever a checkpoint exists, and its `None`/0 means only that no sequence is covered yet. The doc comment already in the working tree's `buffer/stats.rs` repeats the claim. Say what Go's 0 means: no sequence covered (no checkpoint and nothing proven).

### 3. A watermark below 0 can reach Go's store; the rows say none can, and do not say what Rust does with one (`MAPPING.md:264`, `:266`, `:284`, `:314`; item 2)

The rows say "no Go store has such a watermark" (`:264`), and that the reference cases below 0 "have no Rust form" (`:264`, `:266`). Go accepts such a watermark in two places:
- The public `EraseExpiredEvents(ctx, watermark int64, batchSize int)` takes any `int64` from the application. A watermark of -1 erases nothing and returns success (`erase_expired.go:19-44`). If the Rust method takes `Option<Seq>`, that call has no form. Decision 25 covers Go's 0 for "no sequence", not a negative value from a caller. So this is a difference from Go, and the row should record it as one rather than say no store has such a watermark.
- The persisted watermark is read from a stored row. `loadPersistedWatermark` decodes `checkpoint_seq` as an `int64` and only requires the row's id to equal `checkpointID(checkpoint_seq)` (`persisted_watermark.go:115-122`), and `%020d` writes a negative value (`watermark_checkpoint.go:76-78`; `MAPPING.md:394` says so). A row whose `checkpoint_seq` is -5, with the id that matches it, loads as -5. Go then covers it as the reader's watermark (`shared_reader.go:133`) and binds it as the erasure bound (`erase_expired.go:52`, `:81`). Its `MAPPING.md` row (`:396`) still has `watermark_of_checkpoint` return `i64`.

Now that the reader's watermark and the erasure bound are `Option<Seq>`, some function turns a loaded `i64` into `Option<Seq>`. The rows do not say whether a loaded value below 0 is refused (for example as a malformed checkpoint) or read as `None`. That choice changes what the store does with a stored row Go accepts. It is the founder's to make, not the slice's: record it as a founder item, or keep the loaded value `i64` up to a stated, refusing conversion.

### 4. The floor's description is off by one (`MAPPING.md:289`)

"The floor is the sequence below which the buffer may lack rows." Go's floor is the sequence **at or below** which the buffer may lack rows. The buffer holds "the non-internal rows in (floor, covered]" (`buffer.go:20-26`), and eviction sets the floor to the sequence of the evicted entry (`buffer.go:51`), so the row at the floor itself is one the buffer lacks.

### 5. `BufferStats`: "only the store makes one" is untrue with `Default` (`MAPPING.md:284`)

The row gives `#[non_exhaustive]` with the reason "only the store makes one", and in the same row keeps `Default`, which any caller can use to make one (the working tree's doc example does: `BufferStats::default()`). Either state that `Default` is the one value a caller can make, and why it is public now that the accessor returns `Option<BufferStats>` (E-5 said `Default` is then not needed for "not started"), or drop the claim.

### 6. `ReaderFailure::lasted` is a verb where Rust names an accessor with a noun (`MAPPING.md:314`, `:317`; item 4)

Rust names a getter after the value it returns (the API guidelines' C-GETTER; `Instant::elapsed`, `SystemTime::duration_since`). `failure.lasted()` reads as a past-tense verb. A name such as `duration()` or `age()` says what it returns. The row also calls it "how long the problem has lasted", which suits either.

### 7. `retry_at` does not say what happens when the sum overflows (`MAPPING.md:317`; item 5)

`ReaderFailure::retry_at` (crate-private) is "`at`'s `Instant` plus the delay of `Next::RetryIn`". `Instant + Duration` panics on overflow, where Go's `Time.Add` does not panic. The method is defined for every step, including the erase step, whose `RetryIn` is the erasure interval, not the bounded retry delay. State whether it uses `checked_add`, and what `None` then means beside `Next::Stopped`, or limit the method to the checkpoint step, whose delay is at most `READER_RETRY_MAX`.

### Checked and found sound

- `BufferStats.held: Option<RangeInclusive<Seq>>` and `watermark: Option<Seq>`, not `Copy`, `#[non_exhaustive]`. These are E-5 and decision 25. They match Go's `eventBuffer.stats` (`buffer.go:80-87`): oldest and newest are both zero, or both set.
- The buffer rows (`first_above`, `drop_erased`, `stats`, `cover`, `prefill`, `read`, `BufferRead`) with `Option<Seq>`. `None < Some(_)` gives Go's ordering of 0 below every sequence, so `BelowFloor` comes out as Go's `position < floor` does. The prefill's floor of `None` for an oldest row at 1 is Go's 0.
- `ReaderFailure` (decision 30) with its private `Instant`s, `#[non_exhaustive]`, and `Debug, Clone` without `PartialEq` (decision 23 (c)). `problem_escalated(Instant, Instant)` and `erasure_overdue_alerting` on `lasted()`: `Instant` subtraction saturates at zero, which is below both thresholds, as Go's negative duration is (`health_evaluate.go:147-162`). The checkpoint back-off on `Instant`s matches Go's `At.Add(RetryIn)` and `time.Now().Before(...)` on the monotonic reading (`shared_reader_failure.go:69`, `:87`). This is decision 29.
- `reader_failure::Timestamp` and `Timestamp::now()`. Crate-private, and the only place a clock is read. `ReaderProblem` can still derive `Default`, since `since` is an `Option`.
- The default log writes the watermark as 0 for `None`, Go's text.
- `gotoes::StoreError` with `StoreErrorKind::Other` for `TableNameError`, `ApplySchemaError` and `Error` (decision 4; `TIDY.md` "2026-12-03, slice I5a" item 3). Go's `ApplySchema` returns a `validateTableName` error or the driver's error wrapped with `%w` (`apply_schema.go:25-38`), and neither is one of the seven sentinels of `errors.go:14-44`.
- `erase_expired_statement`'s `batch_size: i64`. The function is crate-private (module `erasure` is private), so item 4 does not apply.

### Note, not a finding

The rows call the callback "the reader error callback" (`:366`) and "the reader failure callback" (`:314`). Neither callback is built yet. Give it one name when its row is written. `ReaderErrorCause` keeps the old prefix beside `ReaderFailure`. `TIDY.md` named that pairing when the founder chose the rename, so I do not report it.
