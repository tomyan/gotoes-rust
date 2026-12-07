Commit: 906eb9473433d03f8c401f9653e213aac9999a93
Verdict: fail

Rows review of slice E5b (founder decision 24), on `git diff origin/main...906eb94` (`MAPPING.md`, `TIDY.md`). Requirements: `PLAN.md` decisions 67 and 68. Code read for completeness: `crates/gotoes-postgres` (`public-items.txt`, `public-surface.txt`, `Cargo.toml`, `src/store.rs`, `src/store/*.rs`, `src/query_stream.rs`, `src/connection_source.rs`, `tests/*.rs`), `scripts/check`, `FACTORY.md`. Go reference for the test record: `/home/user/gotoes/postgresstore/shared_reader_failure_test.go`.

What holds. The new section adds no public item: `PostgresStore<C = SystemClock>` and `QueryStream<C = SystemClock>` lose `S`; `from_source`, the public `ConnectionSource` and the feature `deadpool` go; every other item keeps its name and shape. The idiom of what remains is unchanged from approved rows (private fields, defaulted clock parameter, `#[must_use]` stream, `Debug` without a bound on the stream). `Debug where C is` holds on the pool: `deadpool` 0.13.1 `managed/pool.rs:36-41` implements `Debug` for `Pool<Manager>`, and `deadpool-postgres` `lib.rs:132` for `Manager`. Row 7's sentence on dropping the store now matches decision 68. The `shared_reader_failure_test.go` record is right: Go has six tests (lines 39, 74, 140, 157, 175, 201); `live_tests/failure_tests.rs:89-91` ports the `LISTEN` half of `TestSharedReader_WhenItFails_*` in the dropped-table test, and "the other three" are lines 74, 157 and 175.

Findings

1. The section cites a record that is not in the tree. `MAPPING.md` line 950 says "The lead recorded under decision 67 (2026-12-07) what follows from it: rustc refuses a public type generic over a crate-private trait, so the type parameter `S` goes ... and the cargo feature `deadpool` goes". At 906eb94, `PLAN.md` line 263 (decision 67) holds only the founder's text: drop `from_source`, and make `ConnectionSource` crate-private or remove it. Nothing about `S` or the feature appears there, and `git grep` finds no such record anywhere else in the tree. The removal of `S` and of the feature rests on that record. Either the record goes into `PLAN.md` under decision 67 with these rows, or the section must not say it is recorded there.

2. Row 954's claim that the wrappers only pass calls through is not true as written, and it does not name the adaptations the wrappers need. The row says each public method "calls the core's method of the same name with the same arguments and returns what it returns", and it lists `ConsistentSnapshotStore`. That cannot hold for `append_event_from_snapshot`. The trait asks `B: FnMut(Self::EventStream) -> F` (`crates/gotoes/src/store.rs:138`), so on the public type `build` takes the public `QueryStream<C>`. The core calls `build` with its own stream (`src/store/snapshot.rs:34` and `:45`, `build(QueryStream::of_events(snapshot))`). So the wrapper has to pass the core a different closure, one that wraps each stream before it calls `build`. The other mismatches:
   - `new` and `builder` have no core method of the same name: row 957 says `build` calls the core's constructor.
   - `with_clock`, `with_default_owner`, `with_warning_handler` and `with_buffer_bytes` take `self` by value, so each one unwraps the core and wraps the result again.
   - Row 955 mentions only that `query_events` wraps the stream.

   The lead asked that the wrappers add no behaviour of their own, so the row should list every adaptation exactly: wrapping the stream that `query_events` returns, wrapping the stream passed to `build`, unwrapping and rewrapping in the by-value steps, and `new`/`builder` reaching the core through `PostgresStoreBuilder::build`. "Same name, same arguments" should then hold for everything else, and the cold review can check the code against that list.

3. Rows that this change makes false are still `proposed`, while their siblings are marked `replaced`. Each one names `S`, the public trait or the feature:
   - line 760: `with_clock<D>(self, clock: D) -> PostgresStore<S, D>`. Row 954 gives a second, different signature for the same item.
   - line 775: the public `ConnectionSource` gains `'static` on `Connection` and a required method `discard`. Line 744's trait row is marked replaced (crate-private); this one is not.
   - line 853: `impl<S, C> gotoes::ConsistentSnapshotStore for PostgresStore<S, C>`. Line 847, its `EventStore` sibling, is marked replaced; this one is not.
   - line 899 (`PostgresStoreBuilder`): still says "with the feature `deadpool`" and "so a store from `from_source` takes them too". Line 898 (`new`) was edited to drop the feature; this row was not.
   - line 903 (`start`): still says "where `S: ConnectionSource + Clone + 'static`".

   Row 959's general sentence does not correct these rows. Each should be marked `replaced` or edited, as lines 741, 759, 847, 850, 898, 900 and 910 were.

4. `TIDY.md` "2026-12-05, slice E2c" item 3 is marked **Closed** without the founder. The item is "Founder, to confirm" and covers two things:
   - that the store discards the connection of a dropped append (decision 7);
   - that a future dropped outside a Tokio runtime discards its connection at once, while a running statement may finish.

   Adding a method to a public trait was only part of it. Decision 67 settles that part only. The confirmation of the behaviour stays the founder's. Mark only the public-trait sentence as answered by decision 67, and leave the item open.

5. The rows do not say what happens to the gate stage that exists only for the feature. `scripts/check:52-54` ("feature forms", `--no-default-features` clippy and doc) and `FACTORY.md:53` ("`gotoes-postgres` is also linted and documented without its default `deadpool` feature, because its other form of `PostgresStore` is compiled only then") describe a form that slice E5b removes. Once the feature is gone the stage only repeats the default build, and `FACTORY.md:53` will be false. `CLAUDE.md` asks that changes to `scripts/` be recorded in `FACTORY.md`. The rows, or the slice's `TIDY.md` entry, should say whether the stage goes and that `FACTORY.md:53` (and the `full` row of its table, line 28) changes with it. The rows must also cover every feature the change touches.

Not run: `scripts/check full`, since 906eb94 changes only `MAPPING.md` and `TIDY.md`.
