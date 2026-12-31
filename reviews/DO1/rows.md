Commit: db67e682ab22fdc809f8a87a53615b41ae0a07c4
Verdict: fail

Rows review of slice DO1 (founder decision 24). Base 51cd00f. Rows reviewed:
`MAPPING.md` lines 163 (`Clock`), 165 (`SystemClock`), 166 (`gotoes::Instant`,
new), 169 (new dependencies, slice DO1), 1319 (`ManualClock`) and 1321
(`ManualClock::with_start_instant`).

## Choice of the re-export: idiomatic, no finding

`pub use web_time::Instant;` at the `gotoes` root is idiomatic Rust: a crate
whose public signature (`Clock::instant`) returns a dependency's type exposes
that type itself, so that callers and implementers name it without a
dependency of their own and cannot get a second, mismatched version. No
stutter, no Go shape. The type's traits are web-time's (on wasm:
`Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd`, with
`Add/Sub/AddAssign/SubAssign`, web-time-1.1.0/src/time/instant.rs:14, 76-120;
on native, std's), and decision 19 does not apply to a re-exported foreign
type, as the row says. It satisfies decision 95 (the return type is
`web_time::Instant`, by another path) and decision 107 (`web-time` stays a
dependency of `gotoes` alone; on native it is already compiled through `ulid`,
Cargo.lock:1323-1329, so native builds gain nothing).

Facts in the rows checked and true:
- web-time re-exports `std::time::*` off wasm (web-time-1.1.0/src/lib.rs:140-141)
  and its own type on `all(target_family = "wasm", target_os = "unknown")` (lib.rs:134-144).
- web-time 1.1.0 is in Cargo.lock through ulid 3.0.0 (Cargo.lock:1323-1329, 1461-1468).
- `gotoes` uses getrandom 0.3.4 (Cargo.lock:344); its CHANGELOG (0.3.4, lines 9-17)
  says the `wasm_js` feature alone now selects the backend, as quoted.
- time 0.3.55's `OffsetDateTime::now_utc` reads `js_sys::Date` with the
  `wasm-bindgen` feature on wasm (time-0.3.55/src/offset_date_time.rs:105-120).
- No other public row names the type and was missed: the rows at 728, 731, 736,
  740, 938-945 and 1110 are gotoes-postgres (native only); the remaining uses
  of `std::time::Instant` with `Clock::instant` (gotoes-memorystore and
  gotoes-sqlite `lifecycle.rs`, test clocks) are private.

## Findings

1. Row 165 (`SystemClock`) says something untrue about the cause of the panic.
   "`sleep` panics there, as `tokio::time::sleep` does with no runtime" makes the
   missing runtime the cause. It is not. tokio 1.54.1 `src/time/sleep.rs:123-124`:
   `sleep` first computes `Instant::now() + safe_delay(duration)` with tokio's
   `Instant`, which is `std::time::Instant::now()`, and that panics on
   wasm32-unknown-unknown with or without a runtime. No runtime a Workers
   application could provide makes `SystemClock::sleep` work there. Restate it:
   `sleep` panics on that target because `tokio::time::sleep` reads
   `std::time::Instant::now()`.

2. Row 165 settles a behaviour that decisions 95 and 107 leave open (review
   item 2; decision 112 sends such a row to the founder). The row decides that
   on wasm32-unknown-unknown `SystemClock` compiles, with a working `now` and
   `instant` and a `sleep` that panics. Neither decision says so. The decision
   matters because `MemoryStore<C: Clock = SystemClock>` (row 302),
   `SqliteStore<C: Clock = SystemClock>` and `OpenOptions<C = SystemClock>`
   (rows 367-368) and both `QueryStream`s default to it: a Workers application
   that calls `SqliteStore::open_in_memory()` compiles and panics at run time at
   the first wait, where an absent `SystemClock` on that target would fail at
   compile time. The alternatives (leave it as the row has it; leave
   `SystemClock` out on that target, with what that does to the stores'
   default parameter; or give it a working sleep) are the founder's choice,
   not this slice's. If the row stands, it should also say that `SystemClock`'s
   documentation states the panic (a `# Panics` section), since clippy's
   `missing_panics_doc` does not see a panic inside tokio.

## Notes that do not change the verdict

3. Row 169 turns the features on for `cfg(all(target_arch = "wasm32", target_os = "unknown"))`,
   while web-time switches on `target_family = "wasm"` (lib.rs:134) and time's
   `Date` path on `target_family = "wasm"` too. On wasm64-unknown-unknown (tier 3)
   `Instant` would be web-time's while time's feature is off, so `now` would
   panic. The rows say wasm32 throughout, so this is consistent with what they
   claim; worth one sentence if the slice means wasm32 only.

4. Row 166: "with the same methods and trait implementations" is true of the
   signatures. web-time's wasm `Instant` is a `Duration` from the performance
   time origin (instant.rs:15, 66-73, 96-102), so `Sub<Duration>` panics and
   `checked_sub` returns `None` for any instant before that origin, which on a
   Worker is close to the present; std's native origin is usually boot. Code
   that counts a clock back (as `with_start_instant`'s tests do, a clock
   "behind the system's") behaves differently there. A clause would make the
   row complete.

5. Row 166 lists the crates that name the type through `gotoes` (testkit,
   memory store, Durable Object adapter) but not `gotoes-sqlite`, whose
   private `lifecycle.rs` (lines 10, 175, 196) holds `Clock::instant` results
   as `std::time::Instant` and will need the same change to build on wasm, the
   store decision 95's spike was about. The list reads as examples, so not a
   finding of the row.
