Commit: 826574f621eed0016e8c6fe99cd7c93d37505bd7
Verdict: pass

Confirm pass. This reviews slice T24's proposed `MAPPING.md` rows (founder decision 24) at 826574f, against the first round's findings at 7d565cc (that report is committed at d23c30f). Diff read: `git diff 7d565cc 826574f -- MAPPING.md`. This was a read-only review: no gate or test was run. Line numbers are those of `MAPPING.md` at 826574f.

## First round (7d565cc, Verdict: fail), summary

1. The erasure constants and `erasable_before` were placed in `gotoes::query_rules`, a module whose name and header are about selecting, starting and windowing a query (items 4 and 7).
2. `ScriptedStream` was said to implement `Send` and `Unpin` with no bound, although its answers hold `E`.
3. The margin row was wrong in two ways:
   - It said only the PostgreSQL copy was a `time::Duration`; the memory store's was one too.
   - It argued from `OffsetDateTime - std::time::Duration`, an operator that panics on overflow and that a saturating `erasable_before` cannot use.
4. Two gaps in the move of the scripted streams:
   - `gotoes-projection`'s stream answers `Err(NotSupported)` to all three `QueryStart` methods, not the kit's default `Ok(None)`, and the rows did not say whether the move keeps that answer.
   - The server's `Refused` is not `Clone`, which `E: Clone` needs.
5. For the founder: decision 109 is narrowed (`gotoes-sqlite` deferred) and extended (`erasable_before` public).
6. For the founder: decision 111 is narrowed (four of the ten streams move; I checked the reasons for the six that stay and each holds).

## Each finding at 826574f

1. **Resolved.** The items are now in a public module of their own, `gotoes::expired_erasure`, declared in the private module `store` and re-exported by `pub use store::expired_erasure;` in the same way as `query_rules` (`:282`). Because the module's name now says what the items belong to, they drop Go's prefix: `MARGIN` and `INTERVAL` (`:286`-`:287`). `erasable_before` is at `:288`. The section introduction no longer promises to rewrite `query_rules`' header, so that header ("The PostgreSQL store ... does not use these rules", `crates/gotoes/src/store/query_rules.rs`) stays true. `is_erasable` (`:289`) and the store row (`:290`) refer to the new paths. No `query_rules::EXPIRED_*` path remains in `MAPPING.md`.
2. **Resolved.** `:1382` now states `Unpin` for every `E`, through an explicit `impl<E> Unpin`. This is sound: the type has no structural pinning, its items are a boxed function and its answers are plain values. It also states `Send` where `E: Send`, with the reason that the answers hold `E`.
3. **Resolved.** `:286` now names both private copies as `time::Duration`s. It rests the choice of `std::time::Duration` on the interval's type, and says `erasable_before` subtracts in nanoseconds and saturates. That matches both existing copies (`crates/gotoes-postgres/src/erasure/expiry.rs:27-34`, `crates/gotoes-memorystore/src/erasure.rs:72-80`).
4. **Resolved.** `:1378` now says each moved stream keeps its answers:
   - The server's `Items` takes them from its `Starts`, and `Refused` gains `Clone` in test code.
   - `PacedStream` and `PulledStream` keep `Ok(None)`, as they answer today (`routes/stream/support_tests.rs:289-303`, `write_timeout/tests/slow_reader.rs:52-66`).
   - The projection's stream keeps `Err(StoreErrorKind::NotSupported)` for all three, through the `with_` methods. That matches `tests/projection/scripted.rs:64-77` and `:120-125`.
5. **Unchanged; for the founder.** It goes to the lead with the rows.
6. **Unchanged; for the founder.** It goes to the lead with the rows.

## For the built slice (not a finding on these rows)

- `MAPPING.md:666`-`:668` (Area E, PostgreSQL's crate-private rows) still list `erasure::expiry::EXPIRED_ERASURE_INTERVAL`, `EXPIRED_ERASURE_MARGIN` and `erasable_before` as `time::Duration` items of `gotoes-postgres`, "to move to the `gotoes` crate when that store is ported". They are true at 826574f, but `:290` removes `erasure/expiry.rs`. The commit that builds the slice must update or retire those three rows, or they will describe items that no longer exist. The cold review will check this.

No other new or changed public row has a finding under items 2, 3 or 4.
