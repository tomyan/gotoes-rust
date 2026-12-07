Commit: cc555ae2ffadae75f13cd0abe85715b580a42365
Verdict: pass

Rows review of slice E5b (founder decision 24), round 2. It checks the five round-1 findings, made at 906eb9473433d03f8c401f9653e213aac9999a93 and committed at aa3a648, against cc555ae. It also reads every row that `git diff 906eb94 cc555ae -- MAPPING.md TIDY.md` changes. Requirements: `PLAN.md` decisions 67 and 68.

## Round-1 findings against cc555ae

1. **The lead's record (resolved).** `MAPPING.md` line 950 now says the lead confirmed the consequences on 2026-12-07 and is to record them under decision 67 in `PLAN.md`. That statement is true of the tree: `PLAN.md` is outside what this slice may change. The record in `PLAN.md` is still owed by the lead.
2. **The pass-throughs (resolved).** Row 954 now sorts every public method into five kinds:
   - the same call with the same arguments;
   - `query_events`, which wraps the stream it returns;
   - the four by-value `with_*` steps, which unwrap the core and wrap it again;
   - `new`, `builder` and `build`, where `build` gives its pool to the core's crate-private constructor;
   - `append_event_from_snapshot`, whose `build` is replaced by a closure that wraps each stream before calling it.

   This matches what the code needs. The trait asks `B: FnMut(Self::EventStream) -> F` (`crates/gotoes/src/store.rs:138`), and the core calls `build` with its own stream (`src/store/snapshot.rs:34,45`). A wrapping closure over a `Send` `build` is `FnMut + Send`, so the core's bound is met. Nothing else is listed as added, so the cold review can check the code against this list.
3. **Stale rows (resolved).** Lines 760 (`with_clock`), 775 (`discard` and `'static`), 853 (`ConsistentSnapshotStore`), 899 (the builder) and 903 (`start`'s bound) are now `replaced`. Each says what changes and that the rest stands.
4. **TIDY E2c item 3 (resolved).** The item is now "In part answered": only the public-trait sentence is answered, by decision 67. Discarding the connection, and the future dropped outside a runtime, stay the founder's to confirm.
5. **The gate's feature stages (resolved).** Two places now cover them:
   - a row in the E5b section (line 961, "unchanged by this slice");
   - `TIDY.md` "2026-12-07, slice E5b" item 1, which hands their removal and `FACTORY.md`'s "Feature forms" line to the lead.

   Once the feature is gone, cargo still accepts `--no-default-features`, so the stages build the default crate and pass. The row says so. `FACTORY.md:53` stays inaccurate until the lead acts, and the TIDY item records that.

## New findings

None. The changed rows add no public item and name no `S`, no public `ConnectionSource` and no feature `deadpool` outside rows marked `replaced`.

Observation, outside this slice's rows: line 767 (`Store.AddEvent`, slice E2c) still reads `impl<S: ConnectionSource, C: Clock> PostgresStore<S, C>` and is still `proposed`. Since slice E3, `add_event` has not been a public inherent method (line 847; `public-surface.txt` lists no `pub fn add_event`). So the row was already stale before slice E5b, and row 954 (1) now states the public path. The lead may want it marked `replaced` too, but it does not change this slice's surface.

Not run: `scripts/check full`, since cc555ae changes only `MAPPING.md`, `TIDY.md` and this review.
