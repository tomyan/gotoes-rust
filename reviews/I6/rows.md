Commit: a3f9de62f0ede778a798c0b9456d37ccb824ec09
Verdict: pass

Rows-first review of slice I6 (founder decision 24), second confirm pass, of `a3f9de62f0ede778a798c0b9456d37ccb824ec09`. This pass checks finding 9 against `git diff 548b4d4 a3f9de6 -- MAPPING.md TIDY.md`, which changes only the `Filter` row and TIDY "2026-12-05, slice I6" item 3; findings 1 to 8 were resolved at `548b4d4` and those rows are unchanged. The first confirm pass was of `548b4d46180f7577e854387c59e21a9ba1a7fb41`. The first round was of `7baba80526cacd5ed316399ca9f136777d89fca7`, and the first confirm pass checked its findings against `git diff 7baba80 548b4d4 -- MAPPING.md TIDY.md`. Go reference: `/home/user/gotoes` at `d9c89c7`. No code was reviewed and the gate was not run: only rows are under review, and uncommitted code in the working tree is not part of this pass. Line numbers are those of `MAPPING.md` at `548b4d4`.

## First-round findings

1. **`Filter` namespace `Some("")`: resolved.**
   - `with_namespace("")` now gives `None` (lines 38-39), which agrees with `Origin::with_agent` and `EventParams`.
   - `Some("")` is stated as a value in the `Filter` row, in the PostgreSQL row (line 269: `namespace = $n` with an empty parameter) and in `ReadGrant::narrow` (line 137, intersected as `aggregate_type` is). This agrees with Go's `intersectValue` for every form Go can write (`authorise/filters.go:129-139`).
   - It is sent to the founder as TIDY "2026-12-05, slice I6" item 3.
   - One statement in the new text is not true: see finding 9.
2. **The `Owners` rows against the PostgreSQL and authorise rows: resolved.**
   - Line 269 now writes no condition when `listed` is `None`, and `FALSE` for an empty `Only`.
   - Line 135 counts the owners as the length of `Only`'s list and refuses `Any` and an empty `Only` as having no owner. Line 136 accepts only `Any` and refuses every `Only` as naming owners.
   - The order of the checks matches Go: for a grant, selector limits, then owner present, then owner concrete; for a client, owners, then selector limits (`authorise/filters.go:27-38,46-53`).
3. **`From<Vec<String>> for Owners`: resolved.** The impl is removed from line 41. The row says that Go's reading of a list stays in the wire conversion and the tests.
4. **The bound of `PreparedEvent::prepare` (line 158): resolved.** It now reads `E: From<DrawMarkerError> + Into<Box<dyn std::error::Error + Send + Sync>>`.
5. **`EventParams` row (line 154): resolved.** It now says that both forms of "no erasure" stay, and that `prepare` reads `Some(ErasureConfig { expires_at: None })` as no erasure. This matches Go's `internal/store/append.go:82`.
6. **`ErasureConfig` left exhaustive: resolved, as a recorded deferral.** The row (line 22) now states that decision 19 asks for `#[non_exhaustive]` here. It gives a reason that holds: `gotoes-protocol` builds the type with struct literals, which I confirmed at `548b4d4` in `src/append.rs` (around lines 120 and 139) and `src/time_text.rs` (around line 49), and slice I3 is changing that crate. TIDY item 4 plans the attribute and `ErasureConfig::at` for the next slice that changes `gotoes-protocol`. This is the same form as the `Filter` deferral of TIDY "2026-12-03, slice I1" item 6.
7. **`DrawMarkerError` row's claim about `PrepareCause::IdRandom`: resolved.** The row (line 71) now says that `IdRandom` holds an `Arc<dyn std::error::Error + Send + Sync>` for the same reason, which agrees with row 159.
8. **`ParseConflictReasonError`'s "shaped as" claim: resolved.** The claim is removed. Line 92 now says that the text refused appears in `Display` and has no accessor.

## Finding of the first confirm pass

9. **Resolved at `a3f9de6`.** The `Filter` row now says that `Some("")` matches no event `prepare` made, and that it matches an event a caller built by hand as a `PreparedEvent` with the namespace `""`. TIDY item 3 says the same. Both statements are now true. The finding as first raised: **`Filter` row (line 38) and TIDY "2026-12-05, slice I6" item 3: "it matches no stored event" is not true in this port (item 7).**
   - The row argues: "no event a Go store prepares has the namespace `""`, so it matches no stored event". TIDY item 3 argues the same from `PreparedEvent::prepare`.
   - The premise holds for `prepare` (Go's `internal/store/append.go:40-42`).
   - But the `PreparedEvent` row (line 157) makes the type exhaustive, with public fields, so that a store's tests can build one directly, and says that one built by hand has had none of `prepare`'s checks. `gotoes-postgres`'s append takes that type, so a store can hold an event whose namespace is `""`, and a filter holding `Some("")` matches it.
   - What should change: in both places, say "matches no event prepared by `PreparedEvent::prepare`", or words to that effect. Do not claim it matches no stored event.

No finding remains. Everything else in the changed rows was checked and holds.
