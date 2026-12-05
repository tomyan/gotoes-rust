Commit: ab97cde13d290bf0a989d1f87fbe44603be49126
Verdict: fail

Cold review of slice B2 (typed errors across the wire). Base 758acdb; reviewed
`git diff 758acdb ab97cde -- . ':!reviews/D1b' ':!crates/gotoes-projection/src'`
and how it sits with the merged slice D1b. Go reference: gotoesdev/gotoes at
d9c89c7.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at ab97cde exits 0 ("full gate
passed").

Checked and found right (no finding):
- The seven types' texts against Go's `errors.go` (lines 61-161): each
  `Display` in `crates/gotoes/src/error/go_types.rs` and `read_types.rs` is
  Go's format string, with 0 written for `None` where Go writes 0.
- The public items of `gotoes` (`public-items.txt`, `public-surface.txt`) and
  of `gotoes-memorystore` are those of the approved rows: the seven structs,
  `StoreErrorDetail`, `held_store_error`, `detail`, `EventMetadata::new` with
  four arguments and `with_origin`; the memory store's five reshaped variants,
  with no `From` for them.
- The change after the rows review (`existing_seq` and `conflict_reason` ask
  `held_store_error` first, then `detail`), `store_error.rs:197-228`, matches
  the MAPPING.md row as changed in c81a62d: a wrapper of an error that still
  overrides them (`gotoes_postgres::Error`, the projection's errors) passes
  them through unchanged.
- The server (`crates/gotoes-server/src/routes/error_body.rs:50-55, 68-91`)
  answers `event_not_found`, `sequence_not_committed`, `replica_behind` and
  `not_supported` with their fields, and `internal` when the detail is absent
  or of another kind than `kind()`. The client builds the same `gotoes` types
  back (`crates/gotoes-client/src/refusal_detail.rs`), gives
  `batch_position` (`refusal.rs:121-128`) and `conflict_reason` (through
  `detail`). The end-to-end tests in `crates/gotoes-server/tests/errors/`
  run `Client` over the routes over the memory store and a stand-in, with a
  stated deadline (`support.rs:25`).
- The memory store's methods return the same values in the new shape
  (`append.rs:190-196`, `query.rs:35, 75, 83-85`, `selection.rs:60`), with
  the same texts, kinds, sources and `existing_seq`/`conflict_reason`/
  `batch_position`.
- The client's choice for values the types cannot hold is reported to the
  founder (TIDY.md "2026-12-05, slice B2" item 1), not settled silently.

Findings

1. `crates/gotoes/src/error/store_error.rs:96-99`: the `StoreError` trait's
   documentation still says the data of `IsEventAlreadyExists` and
   `IsIdempotencyConflict` "is on the concrete error". Since this slice a
   caller reads it through the trait, with `detail()` (and the two provided
   accessors), as the slice's own MAPPING.md `StoreError` row now says
   ("which a caller reads through `detail()` (slice B2)"). The public
   documentation sends the reader away from the method the slice adds.

2. `TIDY.md:645` (slice B1 item 6), `TIDY.md:651` (slice B1 item 12),
   `TIDY.md:721-722` (factoring review 810a76f entries 3 and 4, findings 98
   and 99): this slice does what each asks (the four kinds answered with
   their fields; `conflict_reason` and `batch_position` on the client;
   `held_store_error`; one type per Go error used by the memory store), but
   none is marked done. `FACTORY.md:147` says `TIDY.md` holds findings not
   yet fixed, so these four entries now state open work that is done. The
   merged slice D1b marks its own items done (TIDY.md diff); B2 does not.

3. `MAPPING.md:196` (the `held_store_error` row: "which slices E3 and D1b
   change now") and `TIDY.md:741` (slice B2 item 3: "for D1b or the next
   slice that changes that crate"): after the merge in ab97cde, D1b has
   merged without giving `FoldError`, `WriteError` or `FastLoadError`
   `held_store_error` (`crates/gotoes-projection/src/fold/error.rs:75-101`,
   `writer/error.rs:60-78`, `loader/error.rs:60-80` still override the three
   accessors only). Both texts name a slice that is finished as the one doing
   the change. Name the next slice that changes `gotoes-projection` instead.
   Related, for the same TIDY item: each of those three types has a private
   inherent method also named `held_store_error` (`fold/error.rs:110`,
   `writer/error.rs:87`, `loader/error.rs:88`), which inside that crate
   shadows the trait method this slice adds, while the trait's own answer
   for those types stays `None`. The TIDY item should say so, so that the
   fix removes the inherent method, not only the overrides.

4. `MAPPING.md:878` (`gotoes_client::Refusal` row): "`conflict_reason`
   follows from `detail()`, so it is the known `reason` (B1 item 12), and
   `None` for another reason". For an `idempotency_conflict` body whose
   `reason` is one of Go's two and whose `sequence` is below 0,
   `conflict_reason()` is `None` (`refusal_detail.rs:29-34`: `none_at_zero`
   fails, so no `detail`), and the test asserts it
   (`crates/gotoes-client/tests/client/details.rs:143-149`, case at line
   106). The row's "so it is the known reason" is not true for that body.
   State that `conflict_reason` is also `None` whenever there is no
   `detail`, and include the lost reason in TIDY.md "2026-12-05, slice B2"
   item 1, which lists what the founder is asked about (it names the lost
   `detail`, not that a known reason is then not given).

Non-blocking (no change to behaviour, API or a statement today):

5. `crates/gotoes-memorystore/src/error.rs:148` and `:172`: `Display` ends
   with `_ => Ok(())` and `kind` with `_ => StoreErrorKind::Other`. Before
   the slice `kind` matched every variant (758acdb); now a variant added
   later that holds no `gotoes` type compiles with an empty text and kind
   `Other`. Both arms are unreachable today. Listing the variants that fall
   there (as `held()` does at `error.rs:116-122`) keeps the compiler's
   check.
