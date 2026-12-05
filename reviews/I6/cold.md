Commit: 1c47b1f5b3c605f4e5882a05a7786fb5e46a025d
Verdict: pass

## Confirm pass at `1c47b1f`

`1c47b1f` follows the merge `64c0d22`. `git diff 64c0d22 1c47b1f -- . ':!reviews'` changes two lines only: the `ErasureConfig` row of `MAPPING.md` (line 17) and `TIDY.md` "2026-12-05, slice I6" item 4 (line 349). Between `1c47b1f` and `HEAD` (`527c956`) only `reviews/I6/adversary.md` and `reviews/I6/fidelity.md` change (`git diff 1c47b1f HEAD --stat`), so no code, row or public item changed after `1c47b1f`.

`scripts/check full` was run with the machine idle (load average 1.3, no other build). It ended with "full gate passed", exit code 0. The tree differed from `1c47b1f` only in `reviews/I6/adversary.md` and `reviews/I6/fidelity.md` (the changes since committed as `527c956`), which the build does not read.

Status of the findings of the confirm pass on `64c0d22`:

1. **Fixed.** `TIDY.md:349` now cites `src/append.rs:117,136` and `src/time_text.rs:66`. `git grep -n 'ErasureConfig' 1c47b1f -- crates/gotoes-protocol/src` shows the struct literals at exactly those lines: `append.rs:117` (`Ok(Some(ErasureConfig { expires_at }))`), `append.rs:136` (`ErasureConfig { expires_at }.serialize(serializer)`) and `time_text.rs:66` (`let erasure = ErasureConfig {`). The tests named alongside them ("and its tests") hold further literals, at `append/tests.rs:37,246,265,282`.
2. **Fixed.** Both texts now give the reason in the past tense: slice I6 kept its change to `gotoes-protocol` to the `KnownName` list ("one list" in the row) because slice I3 was changing the crate at the time. That is true as far as the repository shows:
   - Slice I6's whole change to `gotoes-protocol` (`git diff a2189b5 916b998 -- crates/gotoes-protocol`) is `wire_name.rs`, where `KnownName::from_name` for `IdempotencyConflictReason` replaces its two-item list with `name.parse().ok()`.
   - Slice I3 was changing the crate at the same time: its commits to `gotoes-protocol` (`c055225`, `cdf5565`, `96b6e37` at 03:12-03:13, `5100690` at 03:22 on 2026-12-05) come just before slice I6's main commit `06bbed6` (03:35), and reached this branch only with the merge `64c0d22`.
   - The brief itself is not in the repository, so the statement that the brief set this limit rests on the lead; the observable part, that slice I6 changed only that list in the crate, holds.
   - The plan, adding `#[non_exhaustive]` and `ErasureConfig::at` in the next slice that changes `gotoes-protocol`, is unchanged, and the row stays `proposed` with the deferral recorded, as `reviews/I6/rows.md` finding 6 accepted.

No new findings.


## Earlier round: confirm pass on the merge `64c0d22` (verdict fail)

`64c0d22` merges `origin/main` at `e2e18a6` (slices I3 and T5) into `slice-I6` at `916b998`. Between `dd367a7` and `916b998` there are only three commits, and they change only `reviews/I6/`.

### How the merge was checked

- **Each side's changes, line by line.** For every file outside `reviews/`, the sorted added and removed lines were compared in two pairs:
  - slice I6's own diff (`git diff a2189b5 916b998`) against what the merge adds to main (`git diff e2e18a6 64c0d22`);
  - main's diff (`git diff a2189b5 e2e18a6`) against what the merge adds to slice I6 (`git diff 916b998 64c0d22`).

  Both pairs touch the same files, and their lines are the same in every file but one, `crates/gotoes-postgres/src/append/prepared.rs`. In the other three files both sides changed (`MAPPING.md`, `TIDY.md`, `database_tests/append_tests/order_tests.rs`), neither side lost a line.
- **`prepared.rs`.** Line 11 is `use gotoes::{EventKey, PreparedEvent, seq_refs_as_written};`. That combines main's T5 change (import `EventKey` and `PreparedEvent` from `gotoes`, with the crate's re-exports removed) with I6's change (`seq_refs_as_written` in place of `patch_seq_ref_markers`). The body, `prepare_batch_event` (`:83-92`), is I6's call to `seq_refs_as_written(..., position)`, word for word.
- **`TIDY.md`.** `git show --remerge-diff 64c0d22` shows the following:
  - Entries 1, 3, 4, 5 and 10 of "2026-12-05, factoring review cbd0def" are main's (T5).
  - Entries 2 and 9 carry I6's "**Done** by slice I6".
  - Entry 11 keeps I6's two "done" marks.
  - The sections "2026-12-05, slice I6", "slice I3" and "branch tidy-T5" are all present, and their text is unchanged.
- **Main's code that uses items I6 changed.** Main does not touch `crates/gotoes`. Where main's diff uses `gotoes` items, it moves `use` lines only, from `crate::append::{EventKey, PreparedEvent}` to `gotoes::`, with `Origin`, `SeqRefMarker`, `SeqRefError`, `IdempotencyConflictReason`, `patch_seq_ref_markers` and `find_seq_ref_markers` named unchanged.
  - Main's diff contains no `Filter`, `Owners`, `EventMetadata`, `check_reserved_key`, marker-error or `idempotency_conflict_reason` code.
  - Main's new `gotoes-server` and `gotoes-protocol` code uses `Seq`, `QueryOptions`, `Start`, `Delivery`, `HistoricalRead`, `StoreError` and `StoreErrorKind`. Slice I6 changes none of these.
  - Main's only use of `patch_seq_ref_markers` is the conflicting import, and the merge replaced it.
  - `public-items.txt` and `public-surface.txt` merged with no conflict, and the gate checks them.
- **Stale names.** None of `OWNER_WILDCARD`, `refuse_reserved_key` or the old marker variants appears in `crates/`. Where `MAPPING.md` and `TIDY.md` name them, they do so only as history.
- **Gate.** `scripts/check full` at `64c0d22`:
  - The first run failed in the tests step: three tests got SIGTERM at the 30-second budget (`Summary [29.226s] 746/1069`). At the time, another `cargo`/`rustc` build was running on the machine, with load average 8.3 on 4 CPUs.
  - Run again once the machine was idle, the gate ended with "full gate passed", exit code 0.

  I take the first failure as caused by load, not by the merge. The lead may wish to rerun the gate once more to confirm.

### Findings

1. **`TIDY.md:349`** ("2026-12-05, slice I6", item 4) cites lines that are wrong after the merge. It says `gotoes-protocol` builds `ErasureConfig` with struct literals at `src/append.rs:120,139` and `src/time_text.rs:49`. Those numbers were true at `dd367a7`. T5's `time_text` refactor moved the literals, and at `64c0d22` they are at `src/append.rs:117,136` and `src/time_text.rs:66` (`git grep -n "ErasureConfig {" 64c0d22 -- crates/gotoes-protocol/src`). Correct the line numbers, or cite the functions instead.
2. **`MAPPING.md:17`** (the `ErasureConfig` row) and **`TIDY.md:349`** give a reason that no longer holds. They leave `ErasureConfig` exhaustive because "slice I3 is changing that crate at the same time" / "slice I3 is changing that crate now". With this merge, slice I3 is on main and in this branch, so the reason as written is false.
   - The plan still stands: the next slice that changes `gotoes-protocol` adds the attribute.
   - What has changed is the reason that this slice does not add it. That reason now has to be something like "slice I6 does not change `gotoes-protocol`", or the slice adds `#[non_exhaustive]` and `ErasureConfig::at` now, which is what `reviews/I6/rows.md` finding 6 asked for.
   - Rewording is the smaller change. Adding the attribute changes public API and needs the row's change approved.

Neither finding changes behaviour. Both are statements that the merge made untrue. Slice I6's behaviour, rows and public items are otherwise intact after the merge, and the conflicts are resolved correctly.

## Earlier round: confirm pass at `dd367a7` (verdict pass)



The first round reviewed `a0e5fe7`. This confirm pass reviews `dd367a7`. It checked `git diff a0e5fe7 dd367a7 -- . ':!reviews'`, and that diff changes only these places:

- two `MAPPING.md` rows: the `DrawMarkerError`/`RandomSourceError` row (line 100) and the `ParseConflictReasonError` row (line 187);
- the doc comment of `PrepareCause::MarkerSource` (`crates/gotoes/src/prepare/error.rs:94-96`).

The only other commit in the range, `b821322`, adds `reviews/I6/` files and nothing else. No code, test or public item changed.

`scripts/check full` was run at `dd367a7` on a clean tree. It ended with "full gate passed", exit code 0.

Status of the first round's findings:

1. **Fixed.**
   - Each of the two rows now says that the type is not `#[non_exhaustive]` because its one field is private, so the attribute would change nothing.
   - The code still matches: `RandomSourceError(getrandom::Error)` is at `draw_error.rs:66` and `ParseConflictReasonError(String)` at `idempotency.rs:80`. Both fields are private.
2. **Left, accepted.**
   - Commit `a0e5fe7` still does not name the Go commit. It has already been made.
   - The slice's main commit, `06bbed6`, names `d9c89c7`, and `a0e5fe7` ports nothing.
   - This needs no change.
3. **Fixed.**
   - The doc now says that the variant holds either the source's own error or the refusal of a value the source returned (out of range, or a marker already handed out, eight times in a row), in the source's error type.
   - That is what the code does. `SeqRefMarkers::draw` (`markers.rs:126-137`) returns the source's error unchanged, or a `DrawMarkerError` converted with `.into()` into `E`. `prepare.rs:210-212` then wraps that `E` in `MarkerSource`.

No new findings.

## First round (at `a0e5fe7`)

Cold review of slice I6 at `a0e5fe7` against base `a2189b5` (origin/main), Go reference `d9c89c7`. The rows were reviewed before building (`reviews/I6/rows.md`, pass at `5f8764f`).

## Gate

`scripts/check full` was run on a tree at `a0e5fe7` with no changes (only the untracked `.claude/worktrees/`). It ended with "full gate passed", exit code 0.

## What was checked

- **Filter matching and SQL.**
  - `Filter::matches` and `Owners::matches`/`listed` (`crates/gotoes/src/filter.rs:94-145`) were compared with Go's `MatchesFilter`/`matchesOwners` (`internal/store/filter_match.go:30-40`). `Owners::Any` is Go's empty list. An `Only` holding `*` anywhere matches every owner. `None` for the namespace is Go's `""`.
  - `filter_conditions` (`crates/gotoes-postgres/src/filter_sql.rs:37-61`) was compared with Go's `filterConditions` (`postgresstore/query_builder.go:86-104`). It writes the same conditions in the same order. Wildcard and `Any` give no condition.
  - The two states Go cannot write are the empty `Only`, which writes `FALSE`, and `Some("")`, which writes `namespace = $n`. Matching, SQL and intersection treat them the same way. The `Filter` and `Owners` rows record them, and they go to the founder in TIDY "2026-12-05, slice I6" items 2 and 3.
- **Read-grant rules.**
  - `validate_read_grant`, `validate_client_filters` and `validate_selector_cardinality` (`crates/gotoes-authorise/src/read_filters.rs:192-275`) were compared with `authorise/filters.go:20-71`. The order is the same and so are the refusals.
    - A grant refuses `Any` with Go's empty-list text, and it refuses an empty `Only` with that same text.
    - A client refuses every `Only`.
    - The owner count is 0 for `Any`.
  - The intersection (`intersection.rs`) reads the namespace through `intersect_optional_value`. With `None` it gives the same results as Go's `intersectValue` with `""`.
  - The tests that replay Go's filters convert Go's lists with `go_owners` and `with_namespace`, which read `[]` and `""` as Go does. `property_tests.rs:51` is one example.
- **Marker drawing.**
  - `SeqRefMarkers::draw` (`crates/gotoes/src/seq_ref/markers.rs:126-137`) follows Go's `SeqRefMarkers.Next` (`internal/store/seq_ref_markers.go:77-93`): the source's error is returned unchanged, then the range check, then a repeat is drawn again, with at most 8 draws.
  - The three `DrawMarkerError` texts (`draw_error.rs:26-43`) match `seq_ref_markers.go:48,84,92` word for word.
  - `source()` returns the `RandomSourceError`, as A-6 asked. Writing the cause's text in `Display` and also returning it from `source()` is the crate's existing convention (`PrepareError`, `DecodeError`) and follows Go's `%w` text, so it is not raised here.
  - `SeqRefError` now holds only refusals of a reference, and its kind is always `InvalidSeqRef`.
- **Patching.**
  - `seq_refs_as_written` (`crates/gotoes/src/seq_ref/patch.rs:47-54`) is Go's `SeqRefsAsWritten` (`internal/store/seq_ref_patch.go:61-67`): positions `0..position` through the same patch.
  - `gotoes-postgres`'s `prepared.rs` calls it where it used to build the list of positions itself.
  - `patch_seq_ref_markers` takes `&[Seq]`. The cases with a sequence below 1 go through the private `patch`, as the row says.
- **Origin and EventMetadata.**
  - The `Origin::agent` JSON was compared with Go's `Agent string \`json:"agent,omitempty"\`` (`internal/event/event.go:16-19`): an absent agent or `""` decodes as `None`, and both `None` and `Some("")` are left out when encoded.
  - The PostgreSQL parameter writes `""` for both (`append/parameters.rs:43`), which is Go's column value.
  - `EventMetadata::new` moves each field of `EventKey` into the field of the same name (`event.rs:118-145`).
- **Erasure.** The citations for the two forms of "no erasure" were checked against the Go source: `memorystore/append.go:128-131`, `postgresstore/event_scan.go:70-73`, `memorystore/store.go:142,195`, `postgresstore/query_match.go:86-89` and `internal/store/append.go:82`. Each says what the row and `TIDY.md` say. A-4's question (whether to keep both forms) is sent to the founder, not settled in the code.
- **Idempotency.**
  - `IdempotencyConflictReason::as_str`, `FromStr`, and `Display` with `pad` were checked.
  - `gotoes-protocol`'s `KnownName` now uses `parse`, so its list is gone. Because `WireName` writes a known reason through the reason's own `Display`, a width is now applied to a known reason as it is to an unknown one.
  - `idempotency_conflict_reason` takes two `EventContent`s and compares in Go's order. Its one caller, in `append/result.rs:137`, passes the prepared side first, as before.
- **`check_reserved_key`.** It is a rename only.
- **Public surface.**
  - `public-items.txt` and `public-surface.txt` were checked against the rows, and every new or changed item matches its row:
    - `Filter`, its setters, `Owners`, `Origin::new` and `with_agent`;
    - `EventMetadata::new` and `with_erasure`;
    - `EventContent`, `ParseConflictReasonError`, `DrawMarkerError` and `RandomSourceError`;
    - `Error::DrawMarker` and `Error::ParseConflictReason`;
    - `seq_refs_as_written` and `check_reserved_key`.
  - `OWNER_WILDCARD` and `refuse_reserved_key` are removed.
- **Lint exceptions.**
  - The `#[expect(clippy::ref_option)]` on `no_agent` (`event.rs:199`) has a true reason: serde's `skip_serializing_if` passes `&Option<String>`.
  - The `#[expect(non_snake_case)]` on the test fixture `TransitionCompleted` (`fixture_tests.rs:11`) has a true reason.
  - The `should_implement_trait` exception went with the rename to `draw`.
- **Documentation.** The claims in the docs I checked hold. These are the `Filter` and `Owners` docs, `Origin`, `ErasureConfig`, `go_quote.rs` (whose two users are the marker refusal and `registry/error.rs`) and `filter_sql`'s comment on `FALSE`.

## Findings

None of these findings changes behaviour, the public API, or the truth of a statement.

1. **`ParseConflictReasonError` and `RandomSourceError` rows (`MAPPING.md` lines 187 and 100) give no reason for having no `#[non_exhaustive]`** (item 4, decision 19).
   - Both are public error types with no `#[non_exhaustive]`: `crates/gotoes/src/idempotency.rs:80` and `crates/gotoes/src/seq_ref/draw_error.rs:67`.
   - Their only field is private, so the attribute would change nothing. The code is therefore correct.
   - Decision 19 asks for the reason to be stated in the row, as the `Seq` row and the `ReadGrant` row state it ("Decision 19's attribute would change nothing: the field is private"; "it has no public field"). These two rows do not state it.
   - Fix: add the same sentence to each row. This changes text only.
2. **Commit `a0e5fe7` is a `slice(I6):` commit and does not name the Go commit** (CLAUDE.md: "record the Go commit in the slice's commit message").
   - The slice's main commit, `06bbed6`, does name it: "Ported against Go commit d9c89c7".
   - `a0e5fe7` changes only test helpers and `TIDY.md`, so nothing in it is ported.
   - This is recorded for completeness. It needs no change unless the lead reads the rule as applying to every `slice(ID):` commit.
3. **`PrepareCause::MarkerSource`'s doc ("The marker source failed; this is its error"), `crates/gotoes/src/prepare/error.rs:94`, is not exactly what the code does.**
   - The variant also holds `DrawMarkerError::MarkerOutOfRange` and `MarkerSourceRepeats`. `draw` makes those itself, as described in its row, and converts them into the source's error type. They are not failures of the source.
   - This was already the case before this slice, with the same variants under `SeqRefError`. This slice renames the error, so it is the natural place to correct the wording, for example to "Drawing a marker failed: the source's error, or a refusal of what it returned".
