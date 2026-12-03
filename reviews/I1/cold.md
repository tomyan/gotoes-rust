Commit: 52b805e827af5e7c508e834d889f6c1a26346d73
Verdict: fail

# Slice I1, cold review of the built slice

Base `6fbc6a0` (origin/main), commit `52b805e` (HEAD of `slice-I1`). Go reference `gotoesdev/gotoes` at `d9c89c7` (`/home/user/gotoes`): `errors.go`, `internal/store/store.go`, `internal/store/query_options.go`, `internal/store/lifecycle.go`, `memorystore/store.go`, `postgresstore/{query_builder,live_start,ordered_reader}.go`, `sse/query_options.go`.

`scripts/check full` run on `52b805e` in this clone: exit code 0 ("full gate passed").

## What was checked

- Each public item in the diff of `crates/gotoes/public-surface.txt`, `crates/gotoes/public-items.txt` and `crates/gotoes-server/public-surface.txt` against its row in `MAPPING.md`: `Seq`, `SeqOutOfRange`, `ParseSeqError`, `Start`, `Delivery`, `HistoricalRead`, `QueryOptions` and its `with_*` methods, `at_least_target`, `StoreErrorKind`, `StoreError`, `Error`, `ParseHealthError`, `Health::new`, `HealthReason::new`, the derives and `#[non_exhaustive]` added to `HealthState`, `HealthCondition`, `IdempotencyConflictReason`, `ReservedKeyError`, `SeqRefError`, and the server's `resume_after`, `stream_options` and `StreamSettingsError`. Every one matches its row: names, variants, derives, `const fn`, `#[must_use]`, and the `#[non_exhaustive]` attribute or a stated reason for its absence. Nothing is public that has no row.
- Behaviour against Go:
  - `at_least_target` against `AtLeastTarget` (`internal/store/query_options.go:68-78`).
  - `resolve_time_start` against `ResolveTimeStart` (`:52-63`).
  - `resume_after` with a sequence of 0 against Go's `SinceSequence` of 0. The memory store's cursor (`memorystore/store.go:198,230`) and the PostgreSQL store's start watermark (`postgresstore/ordered_reader.go:108-110`, `max(start, persisted, proven)`) both read it as no start, so `Start::Beginning` is the same.
  - `LatestN` of 0 as `Beginning` (`memorystore/store.go:121,232`, `postgresstore/live_start.go:44`, `ordered_reader.go:161`).
  - `StoreErrorKind` and the `is_*` methods against the sentinels, types and `Is*` functions of `errors.go`.
  - The kinds `SeqRefError` reports, through its `batch_index()`.
- Replays of the golden tables: `query_options/table_tests.rs` and `go_form_tests.rs`, the stream, resume and configuration replays in `gotoes-server/src/table_tests.rs` (whose counts are asserted), and the buffer replay (53 scripts, 1958 steps, asserted at `buffer/tests/golden.rs:240-241`).
- The places where Rust now differs from Go (an `AtLeastSequence` of 0, a `ToSequence` of 0 or below, a `seq` below 1, the configured historical read under `stream_options`). Each is stated in its `MAPPING.md` row and sent to the founder in `TIDY.md` "2026-12-03, slice I1", items 1 to 5. I do not count them as findings of this review. Note on item 5: as built, `stream_options` drops a configured `from_primary` and `at_least`, so it serves a stream where Go never does. Of the two choices item 5 offers, this one is further from Go's outcome. It stays the founder's to decide.
- Deferred idiom work: `resume_after(_, i64)`, the `i64` parse of `Last-Event-ID`, `StreamSettingsError` without `#[non_exhaustive]`, `Filter`, `EventMetadata`, `patch_seq_ref_markers(&[i64])` and `BufferStats`. Each is planned in `TIDY.md` (slices I3, I5 and I6, or "2026-12-03, slice I1" items 4, 6 and 7), and its row says so.
- No `#[expect]` or `allow` was added.

## Findings

**C-1. A public doc states something false at this commit: every crate's error implements `StoreError`.** `crates/gotoes/src/error.rs:92-93`: "An error of any GoToES crate, asked which of Go's error values it stands for. Each crate's error type implements it." Only the error types of `gotoes` implement it (`grep -rn "StoreError for" crates`: no hits outside `crates/gotoes/src` and its tests). These public error types of other crates do not: `ReadFilterError` (`gotoes-authorise/src/error.rs:110`), `ApplySchemaError`, `TableNameError`, `ReaderErrorCause` (`gotoes-postgres`), `ErrorDecodeError` and `SeqRefError` (`gotoes-protocol`), `StreamSettingsError` and `RequestRefusal` (`gotoes-server`). The `MAPPING.md` row is accurate ("The store trait's associated error type implements it (decision 4), in a later slice"); the rustdoc is not. Fix: say what holds now, for example "Each crate's error type is to implement it (decision 4); at this commit the error types of this crate do."

**C-2. `Seq`'s doc and its `MAPPING.md` row say Go's 0-for-none is `Option<Seq>` in Rust. At this commit it is not.** `crates/gotoes/src/seq.rs:16-17`: "Where Go uses 0 for "none", the Rust type is `Option<Seq>`." The `Seq` row of `MAPPING.md` (Sequences, slice I1) gives `BufferStats` before start as an example of Go's 0 for "none", "which is `Option<Seq>` here". In the code, `gotoes_postgres::BufferStats::oldest_seq` and `newest_seq` are `i64`, documented "zero when it holds none" (`crates/gotoes-postgres/src/buffer/stats.rs:13-16`), and `EventBuffer::stats` writes 0 for none (`crates/gotoes-postgres/src/buffer/event_buffer.rs:125`). The change is planned for slice I5 (`TIDY.md`, E-5). Fix: state it as the rule that new code follows and name the exceptions still open, or drop the claim until slice I5.

**C-3. A private comment says the function returns the held error "as a `StoreError`". It returns its kind.** `crates/gotoes/src/error.rs:194`: "The error held, as a standard error and as a [`StoreError`]." The function returns `(&dyn std::error::Error, StoreErrorKind)`, the error and its kind, not a `StoreError`. Fix: "The error held, as a standard error, and its kind."

No finding changes behaviour or public API. The three findings above concern the truth of what the documentation says, which is why the verdict is fail. Each is a one-line edit to a comment, a doc or a row.
