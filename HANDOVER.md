# Handover, 2026-11-29

State of the Rust port when work stopped on 2026-11-29, written by the lead session. `PLAN.md` says what is built and in what order, `FACTORY.md` how. Each slice built in a cloud session has its own note under `handover/` on its `slice-<ID>` branch, if that session pushed one.

## Where the code is

| Branch | Holds | State |
|---|---|---|
| `main` (`3d7dd43`) | slices A2, A3, A4: event model JSON, filters, query options | merged through the guarded merge; cold, fidelity and adversary reviews passed; CI green |
| `slice-A6` (`279dfe0`) | sequence reference markers (`gotoes` crate, `seq_ref`) | cold and fidelity passed at `a0bb7cf`; adversary last run at `55919d5`: no class (a) or (b) survivor, three class (c) |
| `slice-A7` (`b050f3c`) | health types, reserved-key rule (`gotoes` crate) | cold and fidelity passed at `2bd4d1b`; adversary last run at `61a8b96`: no class (a), one class (b) since fixed, class (c) and two gaps in the surface check |
| `slice-C1` (`79c471e`) | read-filter rules (`gotoes-authorise` crate, new) | cold and fidelity passed at `41922ba`; adversary last run at `2ea8700`: no class (a), class (b) survivors since given tests; not re-run |
| `slice-A5` (`b9640b6`) | idempotency classification, JSON equality (`gotoes` crate) | fidelity passed at `4742460`; cold and adversary failed there; `b9640b6` holds the builder's fixes, which no reviewer has seen, and the mutation gate was not run on it |
| `ccr-db1906cb-kak5qg` | the shared branch: A2 to A4 plus whatever the cloud sessions pushed (S1, P1, P2, P3, P8, P9 have commits) | mixed: slices at different review stages, merged on top of each other by the sessions |
| `slice-S1`, `slice-P1` to `slice-P5`, `slice-P7` to `slice-P9`, `slice-W1`, `slice-W2` | one cloud session's slice each, if that session pushed after being asked to | see `handover/<ID>.md` on the branch |

A5, A6 and A7 are based on `e7ad7e3` or `f599af3`, which are ancestors of `main`'s code; C1 on `f599af3`. None is rebased onto `main`. They conflict with each other only in shared records: `MAPPING.md`, `LEDGER.md`, `crates/gotoes/src/lib.rs`, `crates/gotoes/public-items.txt`, `crates/gotoes/public-surface.txt`, `crates/gotoes/tests/public_api.rs`, `golden/gen/main.go`.

## What each slice covers

| Slice | Go source | Rust |
|---|---|---|
| A2, A3, A4 | `internal/event`, `internal/store` filter matching and query options | `gotoes`: `Event`, `EventMetadata`, `Origin`, `ErasureConfig`, `Filter`, `matches_filters`, `QueryOptions` |
| A5 | `internal/store/idempotency.go` | `gotoes`: `equal_json`, `idempotency_conflict_reason` |
| A6 | `internal/store/seq_ref_{markers,find,patch}.go` | `gotoes`: `SeqRefMarkers`, `find_seq_ref_markers`, `patch_seq_ref_markers` |
| A7 | `internal/health`, `internal/store/reserved_key.go` | `gotoes`: `Health` and its enums, `refuse_reserved_key` |
| C1 | `authorise/filters.go` | `gotoes-authorise`: `validate_read_grant`, `validate_client_filters`, `intersect_read_filters` |
| S1 | `sse` frames, `Last-Event-ID` resume, close reasons, config rules | `gotoes-server` |
| P1 | `postgresstore` table names, schema SQL text | `gotoes-postgres` |
| P2 | filter SQL (`query_match.go`), reader error classes | `gotoes-postgres` |
| P3 | append statement SQL text | `gotoes-postgres` |
| P4 | gap marker and checkpoint rows, the no-wait fill text | `gotoes-postgres` |
| P5 | schema check comparison | `gotoes-postgres` |
| P7 | the store's buffer | `gotoes-postgres` |
| P8 | erasure SQL text, notification payload | `gotoes-postgres` |
| P9 | `ReaderError`, its log-level rule, back-off | `gotoes-postgres` |
| W1 | `PROTOCOL.md` sections 2, 4, 5, 8 to 11 | `gotoes-protocol` |
| W2 | `PROTOCOL.md` sections 2, 6, 7 | `gotoes-protocol` |

Everything is pure logic: types, validation, SQL text, record formats, one data structure. Nothing connects to a database, runs a task or opens a socket. By Go line count about 16% of the port is written or was being written; 1.5% is on `main`.

## Decisions taken by the founder on 2026-11-29

Recorded in `PLAN.md` section 1 (twelve decisions) and, since then:

- **The adversary review's pass rule.** It passes when no wrong implementation of class (a), a plausible careless mistake affecting inputs applications send, or class (b), one affecting only unrealistic inputs, passes. Class (c), a deliberate and contrived edit, is listed and does not fail a slice. In `.claude/agents/test-adversary.md` and `FACTORY.md`, "Raising a limit", on `main`.
- **Per-slice branches** named `slice-<ID>` may be pushed.

## Waiting for the founder

1. **`MAPPING.md` rows.** Every row of every slice is `proposed`. Decision 10 says the founder approves the public surface per area. The rows on `main` for A2 to A4 were built on the instruction to start and never approved.
2. **`PROTOCOL.md`** (`gotoesdev/gotoes-meta`, branch `ccr-db1906cb-kak5qg`) is a proposal. Its section 12 lists seven points that are Go decisions. W1 and W2 were built against it as written.
3. **Findings about Go.** Each builder listed points where Go's behaviour was open, surprising or looked wrong. They are in the builders' final reports and in the `handover/<ID>.md` notes; nobody has collected them. The ones from the slices built in the lead session:
   - Go's time decoder accepts four forms outside RFC 3339 (a comma before the fraction, a one-digit hour, an offset of 60 minutes, an offset of 24 hours); Rust refuses them.
   - The comments on `Filter.Owners` ("empty = current owner") and `Filter.Namespace` ("required") disagree with `MatchesFilter`.
   - `LatestN`'s comment says at most 100; `ValidateQueryOptions` does not enforce it.
   - `EqualJSON`: a repeated key is last-wins, all invalid UTF-8 compares equal, numbers `big.Rat` refuses compare as text, and the answers for extreme exponents depend on the Go version. So different stored bytes can be an "identical retry".
   - The reserved-key rule is an exact, case-sensitive match; `System` or `"system "` are accepted.
   - Read-filter rules: `intersectReadFilters` does not validate the grant; de-duplication is partial; identical conjunctions are not merged; "concrete owner" means only not `""` and not exactly `"*"`.
   - Sequence reference markers: the whole-token rule refuses a marker inside a JSON string when a listed character is beside it; `sort.Slice` is not stable, so which marker an error names is not defined for equal span starts.
   - Go's `fmt` applies width and precision to an error's text; the Rust error types ignore them (C1) or apply them (A7 names): the two slices differ and one rule is needed.

## Faults in the factory, known and not yet fixed

- **The mutation gate mutates everything since the factory base**, not the slice's own changes, because `scripts/lib.sh`'s `base_commit` falls back when `origin/main` lacked the factory. `main` now has it, so a branch rebased on `main` gets the right base. On the shared branch the gate ran over 350 mutants and five minutes.
- **`scripts/mutation-gate` gives wrong results when `CARGO_TARGET_DIR` is set and shared**: it left mutated build artefacts behind, and one run reported a mutant missed that is caught. Run it with the variable unset. Two builders found this independently.
- **`scripts/public-surface` does not record** the methods of a `pub trait` body, non-derive attributes such as `#[doc(hidden)]`, enum variants, or a signature past its first line. `FACTORY.md` lists the last two; the first two are from the A7 adversary review.
- **Reference tables over package-private Go functions are run by hand** (`golden/gen/*_gen_test.go.txt`), outside `scripts/gen-golden`, which neither regenerates nor checks them. The `FACTORY.md` line saying so is on `slice-C1`, not yet on `main`.
- **Nothing makes `main` move only through `scripts/merge-slice`.** Branch protection with required checks is a repository setting.
- **One shared branch for many sessions does not work.** Every push runs a gate of several minutes, and another session's push lands in that time. Sessions lost the race up to seven times. One branch per session.

## Next, in order

1. Read each `handover/<ID>.md` and confirm every cloud slice is on a `slice-<ID>` branch. A session that did not push still holds its commits in its own container until that is reclaimed.
2. Fix the mutation gate's base and its target directory, and extend `scripts/public-surface`, as one `factory:` change on `main`.
3. Land the slices one at a time: rebase onto `main`, resolve the shared records, run the three reviewers on the rebased commit under the new pass rule, `scripts/merge-slice`. Suggested order: A6, A7, C1, A5 (the `gotoes` crate and its neighbour), then S1, then the `gotoes-postgres` slices P1 to P9, then W1 and W2 after `PROTOCOL.md` is agreed. A factoring review is due after five slices (`scripts/review-check` counts them).
4. Collect the findings about Go into one document for the founder, and get the `MAPPING.md` rows approved per area.
5. The next areas need design approval before anyone builds them: payload typing, the error type, the store and stream traits, the clock, then the memory store (`PLAN.md`, phase A).
6. `PLAN.md` still numbers the phase A slices as first written; the IDs used since (A2 to A7, C1, S1, P1 to P9, W1, W2) are in this file and in each slice's `MAPPING.md` section. Bring `PLAN.md` into line.
