Commit: a7e68fc13fd58a26f7a30cd99f2f53b035678ec1
Verdict: pass

Second confirm pass (founder decision 24) on slice D1's proposed rows at a7e68fc. I read `git diff e42abaf a7e68fc -- MAPPING.md TIDY.md` and checked the two findings of the first confirm pass. No code exists yet, so the gate was not run. The earlier rounds are kept below as history.

## First confirm pass findings, checked at a7e68fc

A. Absent or `null` rollup fields in the loader: resolved. The `Loader` row (MAPPING.md:857) now says each case. `projection`, `version`, `through_sequence` and `state` must be present. The first three must not be `null`, under the Area A rule (MAPPING.md:19). Whether `state` may be `null` is left to `R::State`. This now agrees with `Rollup`'s own `Deserialize` (row 844). The difference from Go, which reads each of these as its zero value, is recorded in `TIDY.md` "2026-12-05, slice D1" item 6, with its reason.

B. `Copy` on the crate error: resolved. `gotoes_projection::Error` (MAPPING.md:850) now derives `Debug, Clone, PartialEq, Eq`, and the row states why it is not `Copy`.

No new finding. The diff changes nothing else in the rows.

---

# First confirm pass (e42abaf, verdict fail), kept as history


Confirm pass (founder decision 24) on slice D1's proposed rows at e42abaf: `MAPPING.md` lines 832-861 and `TIDY.md` "2026-12-05, slice D1" (`git diff b9743e4 e42abaf -- MAPPING.md TIDY.md`). Go reference `gotoesdev/gotoes` at d9c89c7, `projection/`. No code exists; the gate was not run. Round 1 (b9743e4) is kept below as history.

## Round 1 findings, checked at e42abaf

1. `state: null`: resolved. The `Rollup` row refuses `state` absent only, and leaves `null` to `S`, as `Event::data` does.
2. Decoding differences: resolved, apart from what new finding A below covers. The loader reads the version as any `i64` and `through_sequence` as any `i64`, and `FastLoadError::RollupThroughSeq { through_seq: i64, seq }` covers Go's two cases with Go's text (`loader.go:88-90`). Versions above `u32::MAX` that cannot be written are `TIDY.md` D1 item 3.
3. `EventAlreadyExists` with no sequence: resolved. The row returns `WriteError::Store`, and `TIDY.md` D1 item 2 puts it to the founder. The claim that `gotoes-memorystore` always gives the sequence holds for a single-event snapshot append: `seq` is `None` only for an earlier event of the same batch (`crates/gotoes-memorystore/src/error.rs:73-77`, `append.rs:193`).
4. `Loader::next` after `None`: resolved. Every later call returns `None` without polling the stream. `Fold::apply_stream` also does not poll after `None`.
5. SHA-256: resolved. The statement is corrected, and `TIDY.md` D1 item 1 gives the founder both options, with `sha2` recommended.
6. Missing `TIDY.md` entries: resolved. Section "2026-12-05, slice D1" exists, and both rows cite it.
7. Crate error: resolved by a new `gotoes_projection::Error` row, whose reason for leaving the generic errors out holds (it matches `gotoes::SnapshotError` and `BackoffError`). See new finding B.
8. Shared store: resolved. The `Writer` row now says the store must be cheap to clone, and why it is held by value. The `Loader` row says why it borrows.
9. `'static` bound: resolved. `R::State: RollupState + Clone + Send + Sync + 'static`.
10. `Loader` parameters: resolved. It is now `Loader<S: EventStore, R: Reducer>`, and `Unpin` holds where `R` and `R::State` are.
11. Empty rollup schema: resolved. `Rollup<S>::SCHEMA_TYPE` asserts at compile time, both `Writer` and `Loader` use it, `RollupSchemaRequired` is gone, and `TIDY.md` D1 item 5 records the difference.
12. Waits in the tests: resolved. Every wait has 2 s. The blocking reducer uses `recv_timeout` on a multi-threaded runtime.
13. Wording: resolved ("once for each call of the builder").

## New findings

A. **What the loader does with an absent or `null` field of a rollup is left open** (MAPPING.md:857, the `Loader` row). The row says the rollup's payload "is decoded as Go decodes it, with the version any integer of `i64` and `through_sequence` any `i64`, and `state` as `R::State`". Go's decoder reads an absent or `null` `projection`, `version`, `through_sequence` or `state` as the zero value (`rollup.go:9-14`, `encoding/json`). A missing `through_sequence` is then 0, and the load starts from the beginning with the state set to `S`'s zero value. Rust has no zero value for an arbitrary `R::State`, so "as Go decodes it" cannot hold for `state`. For the other three fields, the row does not say whether it follows Go or the workspace rule that refuses an absent field (MAPPING.md:19), which `Rollup`'s own `Deserialize` follows (row 844). Two rows on the same document now point in different directions, and the slice would have to choose. State what the loader does with each field absent and `null`. Where it differs from Go, record it in `TIDY.md` D1, as item 3 does for versions.

B. **`gotoes_projection::Error` derives `Copy`** (MAPPING.md:850, the new crate-error row). The enum is `#[non_exhaustive]` because it is meant to grow (decision 19). `Copy` holds today only because both wrapped errors are fieldless. Any later variant that holds a `String`, an `Arc` or a store error would force `Copy` to be removed, which breaks callers. `gotoes::Error`, the precedent the row cites, derives `Debug, Clone, PartialEq, Eq` and not `Copy` (MAPPING.md:82). Drop `Copy` from the crate error. (`ScopeError` and `WriterConfigError` are fieldless sets of refusal reasons, where `Copy` is the usual choice; I raise no finding on those.)

---

# Round 1 (b9743e4, verdict fail), kept as history


Rows-first review (founder decision 24) of slice D1's proposed rows: `MAPPING.md` lines 830-859 at b9743e4 (section "Area D: projection (`gotoes-projection` crate)"), the only change of `git diff b9743e4^ b9743e4`. Go reference `gotoesdev/gotoes` at d9c89c7, package `projection/`. No code exists; the gate was not run. Each row was checked for Rust idiom (item 4) and, where it states behaviour, against Go (items 1 to 3), and against the A8 traits in `crates/gotoes/src/store.rs`.

## Findings

1. **A rollup whose state's JSON is `null` can be written and not loaded** (MAPPING.md:844). The row says decoding of `Rollup` "refuses an absent field or `null`". Applied to `state`, a state whose `Serialize` writes `null` (an `Option<T>` state at `None`, a unit struct, anything decision 35 lets a payload be) is appended by `Writer::write` and then refused by `Loader::fast_load` as `DecodeRollup`. Go decodes `"state":null` into `S` (`rollup.go:13`, with `encoding/json`), so a Go loader reads what its writer wrote. The row must say that `state` must be present and that whether `null` is accepted is `S`'s to decide (as `Event::data` does with its `present` deserializer, `crates/gotoes/src/event.rs:30-37`), or send the refusal to the founder.

2. **Differences from Go in decoding a rollup, decided in the row and not sent to the founder** (MAPPING.md:844, 858). (a) A stored `version` of 0, below 0 or above `u32::MAX` is refused; Go's decoder accepts any `int`, and `FastLoad` never checks the version (`loader.go:68-95`), so Go loads such a rollup and Rust fails the load. `Writer` also cannot write a version above `u32::MAX`, which Go's `int` allows. (b) A `through_sequence` below 0 is refused at decoding, so it comes back as `FastLoadError::DecodeRollup` with the text `rollup event payload has the wrong projection state type`; Go refuses it after decoding with `rollup through sequence must precede its event sequence` (`loader.go:88-90`). Row 858 then describes `RollupThroughSeq` as "at or above its own event's sequence" only, so Go's other case of that error has moved to another variant and text. Other rows of this kind say "A difference from Go, in `TIDY.md`"; these do not, and `TIDY.md` has no D1 section. Either keep Go's behaviour (read the version as Go's `int` range, and route a negative `through_sequence` to `RollupThroughSeq`) or record each as a difference for the founder.

3. **`Writer::write` on an `EventAlreadyExists` with no sequence is left open** (MAPPING.md:851, 852). The row returns success "with the stored event's sequence (`existing_seq`)" in `WriteResult::seq: Seq`. `StoreError::existing_seq` returns `Option<Seq>`, is `None` by default, and is documented `None` where Go's `Sequence` is 0 (`crates/gotoes/src/error/store_error.rs:157-167`); A8's `ConsistentSnapshotStore` does not promise `Some` for a snapshot append. Go returns success with `Sequence` 0 in that case (`writer.go:106-108`), which `Seq` cannot hold. The row does not say what Rust does (return the error, or something else). That is a behaviour the port must not settle itself: state it and send it to the founder, or cite a guarantee from the trait.

4. **`Loader::next` after it has returned `None` is left open** (MAPPING.md:856). `EventStore::EventStream` is a `Stream`, not a `FusedStream` (`crates/gotoes/src/store.rs:74`), so polling it after `None` is unspecified (it may panic or yield again). Go's streams return `Done` again on every later `Next` (`internal/stream/slice_stream.go:61-62`), and Go's `Loader.Next` passes that on. The row must say that `next` returns `None` again without polling the stream once the stream has ended.

5. **SHA-256 written by hand, on a false premise** (MAPPING.md:854). The row says SHA-256 is written in the crate "because the workspace has no SHA-256 dependency". `sha2` 0.11.3 is already in the workspace's `Cargo.lock` (line 741), pulled in by `postgres-protocol` (line 608), so it is already built and already passes `deny.toml`. Hand-writing a cryptographic hash rather than taking a crate already in the tree is a decision for the founder, and the `TIDY.md` entry the row cites does not exist at b9743e4 (no D1 section, no mention of SHA-256). Put both options to the founder; correct the statement.

6. **Rows cite `TIDY.md` entries that do not exist** (MAPPING.md:846, 854). Row 846 says the rule that source schema types must not include a rollup schema is unchecked "(`TIDY.md`)"; row 854 cites `TIDY.md` for the dependency. `TIDY.md` at b9743e4 has no D1 entry, no mention of rollups or SHA-256. Either add the entries or drop the references.

7. **No crate error type** (whole section; decision 4, decision 43, idiom finding W-4). The crate adds six public error types (`ReduceError`, `FoldError`, `ScopeError`, `WriterConfigError`, `WriteError`, `FastLoadError`) and no `gotoes_projection::Error`. Decision 4 says each crate keeps its own error enum, and every other crate has one (`gotoes::Error`, `gotoes_client::Error`, ...). Several of these are generic over the store's and the reducer's errors, which may be a reason not to have one, but the rows must say so; as written they silently depart from the decision.

8. **`Writer`'s store: "or one it shares" is not possible** (MAPPING.md:850). `Writer::new` takes `store: S` where `S: ConsistentSnapshotStore`. `gotoes` has no `impl EventStore for &T` or `for Arc<T>` (the only implementations are `MemoryStore<C>` and `gotoes_client::Client`, `crates/gotoes-memorystore/src/traits.rs:24,126`, `crates/gotoes-client/src/store.rs:17`), so a caller cannot pass a shared or borrowed store; only a store that is itself a cheap handle works. The statement is untrue. It is also inconsistent with `Loader::fast_load(store: &S, ...)` (row 855), which borrows. Either borrow in both, or state that the store must be a handle that is cheap to clone, and drop "or one it shares".

9. **`Writer::write`'s bounds are short of what the trait requires** (MAPPING.md:851, 845). `append_event_from_snapshot` needs `P: Payload + Send + 'static` (`crates/gotoes/src/store.rs:136-138`); here `P` is `Rollup<R::State>`, so `R::State: 'static` is needed. `RollupState: Serialize + DeserializeOwned` does not imply `'static`, and the where-clause lists `RollupState + Clone + Send` only. The built signature will differ from the row. Add `'static` to `RollupState`'s supertraits or to the where-clause.

10. **`Loader<R, St>` is parameterised by the stream type** (MAPPING.md:855). The stream is held boxed, yet its concrete type is a type parameter, so a caller that stores a `Loader` must write `Loader<MyReducer, <MemoryStore as EventStore>::EventStream>`; `Writer` is parameterised by the store, in the other order (`Writer<S, R>`). Idiomatic and consistent: `Loader<S: EventStore, R>` holding `Pin<Box<S::EventStream>>` (or type-erase the stream and drop the parameter). The row also states `Unpin` unconditionally; as an auto trait it holds only where `R` and `R::State` are `Unpin`.

11. **`FastLoadError::RollupSchemaRequired` refuses a constant at run time** (MAPPING.md:855, 858). `ROLLUP_SCHEMA_TYPE` is an associated `const`; an empty one is known at compile time and can be refused there (`const { assert!(...) }`, stable on the pinned 1.97 toolchain), which removes a variant no correct program can reach. Note that Go's `Writer` does not refuse an empty schema (Go's registry accepts `""`, `internal/registry/registry.go:37-64`) and the row's `write` does not either, so a compile-time refusal for both would be a difference for the founder; refusing in `fast_load` only, as proposed, lets a `Writer` append rollups that no `Loader` of the same state type can load. Say which, and why.

12. **The tests row does not give every wait a deadline** (MAPPING.md:859). It names two deadlines (`appendWithin`'s 2 s, the loader's 2 s). Go's tests also wait with no deadline on `<-started` (`rollup_test.go:118, 428`), `<-written` and `<-writeErr` (125-126), `<-done` (435) and, inside the blocking reducer, `<-r.release` (265). CLAUDE.md requires a deadline on every wait. The blocking reducer is also a synchronous `reduce` that waits on another task, which blocks a runtime worker; the row should say how it is ported (a bounded blocking receive on a multi-threaded runtime, or similar) and with what deadline.

13. **"The state is cloned once into the result"** (MAPPING.md:851) is true only when the store calls the builder once; the same row says a store may call it more than once, each call building and cloning a rollup. Say "once per call of the builder".
