Commit: a3f79b2846f2fee1530b34479e6deeb197090b1f
Verdict: pass

Merge check at a3f79b2, the merge of origin/main (c4c2ae5) into slice-D1. Leaving out `reviews/` and `TIDY.md`, `git diff 0ee8654 a3f79b2` changes only `FACTORY.md` (step 4: a slice ID may start with one or two capital letters) and `scripts/commit-check` (its subject pattern now accepts `[A-Z]{1,2}`). `TIDY.md` gains only D1 item 9, the adversary's survivor C-8. Nothing in `crates/` or `MAPPING.md` changes. `CARGO_BUILD_JOBS=4 scripts/check full` at a3f79b2 exited 0 ("full gate passed"). The verdict of the confirm pass below at 0ee8654 stands.

Second confirm pass on slice D1 at 0ee8654 (`git diff 9c528eb 0ee8654`). Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at 0ee8654 exited 0 ("full gate passed"). Earlier rounds are kept below as history.

## Confirm-pass finding A, checked at 0ee8654

A. Public inherent `Rollup::serialize` and `Rollup::deserialize`: resolved.
   - `Rollup` no longer derives serde. The derive is on a private `RollupJson<S>` with `#[serde(remote = "Rollup")]` (`crates/gotoes-projection/src/rollup.rs:59-76`), so the inherent functions serde writes belong to a private type.
   - `Rollup`'s only `serialize` and `deserialize` are the trait impls. `deserialize` goes through `ObjectOnly` (`rollup.rs:77-89`).
   - The derive attributes are gone from `public-surface.txt`.
   - I re-ran my scratch program against 0ee8654, using `let mut de = serde_json::Deserializer::from_str(r#"["p",1,0,3]"#)`. `Rollup::<u32>::deserialize(&mut de)` and `serde_json::from_str::<Rollup<u32>>` both now return `Err("invalid type: sequence, expected struct Rollup")`.
   - The new test `deserialize_named_on_the_type_refuses_an_array` (`src/rollup/tests.rs`) covers this path and checks that an object still decodes.
   - `TIDY.md` D1 item 8 records the same pattern in `gotoes` for the founder.

No new finding. The diff to the crate changes only `rollup.rs`, its tests, `public-surface.txt` and one test in `tests/projection/traits.rs`.

---

# First confirm pass (9c528eb, verdict fail), kept as history


Confirm pass on slice D1 at 9c528eb (`git diff 0ad8a5e 9c528eb`). Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at 9c528eb exited 0 ("full gate passed"). Round 1 (0ad8a5e, verdict fail) is kept below as history.

## Round 1 findings, checked at 9c528eb

1. Array decoding: resolved for the `Deserialize` trait. `Rollup<S>` (`src/rollup.rs:71-77`) and the loader's `Stored<T>` (`src/loader/latest.rs:40-45`) now decode through a copy of `ObjectOnly` (`src/object_only.rs`). The copy is recorded as `TIDY.md` D1 item 7. Tests: `src/rollup/tests.rs` (`an_array_of_the_fields_is_refused`) and `tests/projection/errors.rs:170`, which shows the loader refusing an array as `DecodeRollup`. `serde_json::from_str::<Rollup<u32>>(r#"["p",1,0,3]"#)` now returns an error. But the fix introduces new finding A, below.
2. `conflict_reason` and `batch_position`: resolved. `FoldError`, `WriteError` and `FastLoadError` pass all four `StoreError` details through a private `held_store_error`. `Reduce`, `DecodeRollup` and `RollupThroughSeq` give `Other` and `None`. Rows 882, 893 and 898 say so. Tested in `tests/projection/traits.rs:82-119`.
3. Public impls outside the rows: resolved. Row 882 now lists `From<ReduceError<R>>`, and rows 882 and 893 state the `Display` bounds as built.
4. SHA-256 comment: resolved (`src/sha256.rs:1-5` now says what the row says).

## New finding

A. **`remote = "Self"` adds public inherent `Rollup::serialize` and `Rollup::deserialize`, and that `deserialize` still accepts an array** (`crates/gotoes-projection/src/rollup.rs:45-49`). With `remote = "Self"`, serde's derive writes an inherent `impl Rollup<S> { pub fn serialize(..); pub fn deserialize(..) }`. The functions take the struct's visibility (`serde_derive-1.0.229/src/ser.rs:35-36`, `src/de.rs:50`, `#vis fn`), so for the public `Rollup` they are public, and they are not `#[doc(hidden)]`. These two public associated functions are in no row (`MAPPING.md:883` lists the derives, `Serialize`, `Deserialize` and `Payload`). An inherent function also takes precedence over the trait method of the same name. A caller who writes the usual `Rollup::<T>::deserialize(deserializer)`, with `serde::Deserialize` in scope, calls the inherent function, which does not go through `ObjectOnly`. I checked this with a scratch program built against 9c528eb, using `let mut de = serde_json::Deserializer::from_str(r#"["p",1,0,3]"#)`:
   - `Rollup::<u32>::deserialize(&mut de)` returns `Ok(Rollup { projection: "p", version: 1, through_seq: None, state: 3 })`.
   - `serde_json::from_str::<Rollup<u32>>` on the same text returns `Err("invalid type: sequence, expected struct Rollup")`.

   So a public path still decodes a rollup from an array, against Go and `MAPPING.md:21`, and the crate exposes public items that are not in its rows. `Stored<T>` (`src/loader/latest.rs:29`) is private, so its inherent functions are not exposed. Fix: put the `remote` derive on a private type (for example a private `RollupFields<S>` with `#[serde(remote = "Rollup")]`, or a private module that holds the derived functions), so that `Rollup`'s only `serialize` and `deserialize` are the trait impls. The same pattern is in `gotoes` (`crates/gotoes/src/event.rs:244-276`, `payload.rs:68`): `Event`, `EventMetadata`, `Origin` and `ErasureConfig` have the same public inherent functions, which are not in their rows. That is outside this slice; I note it so that `TIDY.md` can record it for the factoring (D1 item 7 already touches this code).

---

# Round 1 (0ad8a5e, verdict fail), kept as history


Cold review of slice D1 (`gotoes-projection`) at 0ad8a5e, a merge of origin/main (760c806) into the slice's code commit 979754f. Base 0aba94d (the rows commit). I read `git diff 0aba94d 979754f`, and `git diff 979754f 0ad8a5e` for what the merge brings in that affects the crate. Go reference: `gotoesdev/gotoes` at d9c89c7, `projection/` (`doc.go`, `fold.go`, `reducer.go`, `rollup.go`, `loader.go`, `writer.go` and the three test files). Rows: `MAPPING.md` Area D (lines 871-901 at 0ad8a5e); founder points: `TIDY.md` "2026-12-05, slice D1".

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` at 0ad8a5e exited 0 ("full gate passed").

Checked and found to agree with Go or with the rows: the fold and its skip rule (`fold.go:50-60`, `src/fold.rs`); the scope checks in Go's order and with Go's texts (`writer.go:270-292`, `src/scope.rs`); `WriterConfig`'s checks and texts (`writer.go:189-197`); `Writer::write`'s parameters, ID and duplicate branch (`writer.go:217-251`); the loader's boundary, start and first step (`loader.go:35-122`), with `Start::AfterSeq` for a non-zero `through_seq` and `Start::Beginning` otherwise; every later `next` after the end returns `None` without polling. `rollup_id` gives Go's IDs: I recomputed two of the test IDs with Python's `hashlib`, and the escaping case (`a<b>&c`, U+2028, U+2029, control characters, DEL) with a Go program holding a copy of `RollupID`; all match. The compile-time refusal of an empty `ROLLUP_SCHEMA_TYPE` holds for `Writer::write` too: a scratch program that calls `write` on such a state fails to build with "a rollup schema type must not be empty". All thirteen Go tests are ported and named, and every wait in them has the 2 s deadline. The three `#[expect]`s have true reasons.

## Findings

1. **A rollup is decoded from a JSON array; Go refuses one** (`crates/gotoes-projection/src/rollup.rs:43`, `src/loader/latest.rs:27`). `Rollup<S>` and the loader's private `Stored<T>` derive `Deserialize`. A derived `Deserialize` for a struct also accepts an array of its fields in order. Go's `encoding/json` refuses an array for a struct: a Go program unmarshalling `["p",1,0,{}]` into a copy of `Rollup` returns `json: cannot unmarshal array into Go value of type main.Rollup`. The workspace's rule says the same (`MAPPING.md:21`, "decoding a JSON array where an object is expected | refused | As Go's decoder does"), and `gotoes` enforces it with `ObjectOnly` (`crates/gotoes/src/object_only.rs`), which is `pub(crate)` and so not used here. I checked both paths with a scratch program built against this commit. `serde_json::from_str::<Rollup<u32>>(r#"["p",1,0,3]"#)` returns `Ok(Rollup { projection: "p", version: 1, through_seq: None, state: 3 })`. A rollup event stored with the payload `["p",1,1,7]` is accepted by `Loader::fast_load`, and the first `next` sets the state to `St(7)`; Go's loader would refuse it. The `Rollup` row (`MAPPING.md:883`) says the JSON "is Go's", and the `Loader` row (`MAPPING.md:895`) cites the workspace's decoding rules. Both decoders must refuse an array (as `ObjectOnly` does), with a test.

2. **After the merge, the crate's `StoreError` impls do not pass through `conflict_reason` or `batch_position`** (`src/fold/error.rs:76-96`, `src/writer/error.rs:55-75`, `src/loader/error.rs:56-72`). The merge brings in slice B1's two provided methods of `StoreError` (`crates/gotoes/src/error/store_error.rs:175,186`). B1 also brings the rule that "the errors that hold another `StoreError` and pass its kind through pass this through too" (`MAPPING.md:177`; also `:178`), which `SnapshotError` and `BackoffError` follow (`crates/gotoes/src/store/snapshot_error.rs:66-80`). `FoldError::Stream`, `WriteError::Store`, `WriteError::Fold` (through `FoldError::Stream`) and `FastLoadError::ReadRollup` pass through the held store error's kind and `existing_seq`, and nothing else. `conflict_reason` and `batch_position` fall back to the trait's default, `None`. The case is reachable. A `write` whose rollup ID is already stored with a different payload (for example, from a reducer that is not deterministic) is refused by the store as `IdempotencyConflict`, with a reason. `write` returns that refusal as `WriteError::Store`. The `WriteError` reports kind `IdempotencyConflict` but gives no `conflict_reason`, which is the combination the server's error mapping treats as a 500 (`MAPPING.md:387`). Pass both methods through wherever the kind is passed through, and update rows 882, 893 and 898, which name only kind and `existing_seq`.

3. **Public impls outside the approved rows** (`src/fold/error.rs:48`, `:54`; `src/writer/error.rs:32`). (a) `impl<E, R> From<ReduceError<R>> for FoldError<E, R>` is public and is not in the `FoldError` row (`MAPPING.md:882`), which lists the variants, the derives, `Display`, `Error` and `StoreError` only. (b) `Display` for `FoldError` and `WriteError` is implemented where `E: Display, R: Display`. The rows (`MAPPING.md:882`, `:893`) say "implements `Display` ... where `E` and `R` implement `std::error::Error + 'static`". `CLAUDE.md` says a public item must match its row. Either add the `From` impl and the wider bounds to the rows, or remove the `From` impl and narrow the bounds.

4. **The SHA-256 module's comment states something untrue** (`src/sha256.rs:1-2`). "The workspace has no SHA-256 dependency": `sha2` is in the workspace's dependency graph (`Cargo.lock`, through `postgres-protocol`). This is the false premise the first rows review found (round 1, finding 5). The row was corrected to "no crate of the workspace depends on a SHA-256 crate ... `sha2` is in `Cargo.lock` already" (`MAPPING.md:894`, `TIDY.md` D1 item 1), but the code comment still says the old thing. Reword it as the row does.
