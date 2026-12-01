Commit: 6fce5f46db6149095ac8a4e698472af3ce2b3694
Verdict: pass

# Cold review of slice P8

Reviewed `git diff 57425ef61da747d931b653d44cd0ca99e102169a 6fce5f46db6149095ac8a4e698472af3ce2b3694`. The base is P1's reviewed head. The Go reference is `9bdd029850e897c1fc5c037eb7c7e7a2a98d2514`, as `golden/SOURCE` names it and every `slice(P8)` commit records.

## Gate

I ran `scripts/check full` (CARGO_TARGET_DIR unset) in a detached worktree at the commit. It exited 0. Tests: 466 run, 466 passed, in 14.5 s. `scripts/commit-check` also exited 0.

## Reference table

I regenerated `golden/postgres_erasure.json` from a clean Go worktree at `9bdd029` with the commands in the generator's header (go 1.24.7, lib/pq v1.10.9). `cmp` finds it byte for byte identical to the committed file. The generator calls Go's own `EraseExpiredEvents`, `erasureOverdue`, `eraseAggregateEvents`, `notifyCommitted`, `notificationChannel`, `store.ErasableBefore`, `store.ValidateEraseScope` and `pq.QuoteIdentifier`. It does not restate their logic. The clock argument check (`p8CheckClockArgument`) bounds the argument between `ErasableBefore(before)` and `ErasableBefore(after)` and requires UTC.

## Against Go, item by item

- `erasure/expired.rs:50`: the statement text matches `postgresstore/erase_expired.go:28-38`, with the table written twice and unquoted. The arguments are `$1` erasable-before, `$2` watermark and `$3` batch size, as at :40. The refusal for a batch size below 1 (`expired.rs:45-46`) and its text (`:24`) match :23-24.
- `erasure/expired.rs:73-79`: matches `erase_expired.go:87-91`, text and the arguments `erasableBefore` and `bound`.
- `erasure/expired.rs:14`: `ERASURE_BATCH_SIZE = 1000` matches `shared_reader_erasure.go:33`.
- `erasure/aggregate.rs:23-30`: the scope is checked before anything else, and the text and four text arguments match `erase_aggregate.go:42-60`.
- `erasure/scope.rs:39-54`: the same order and texts as `internal/store/erase.go:8-20`. Only `""` is refused.
- `erasure/expiry.rs:10,16,27-34`: the interval, the margin and `now.UTC().Add(-margin)` match `internal/store/erase_expired.go:17,22,27-29`.
- `notification.rs:17,24-33`: `SELECT pg_notify($1, $2)`, the channel taken from `table_name::notification_channel` (the table name as given), and the payload `fmt.Sprintf("%d", slices.Max(seqs))`. Nothing is sent for no sequences. This matches `notification_channel.go:43-48`.
- `notification.rs:38-47`: `"LISTEN " + QuoteIdentifier(channel)`. I checked it against lib/pq v1.10.9 `notify.go:280` and `conn.go:1656-1662` in the module cache: the name is cut at the first NUL and each `"` is doubled.

Every Go test a comment names exists at `9bdd029` in the file the comment gives. The aggregate test's values (`family-a`, `dino`, `child_log`) are copied from `postgresstore/erase_aggregate_test.go:88-91`.

## Mapping, plan, ledger, merge

- Every new `pub(crate)` item (`BoundStatement`, `Parameter`, the three erasure constants, `erasable_before`, `validate_erase_scope`, `EraseScopeError`, `BatchSizeBelowOne`, the three statement builders, `NOTIFY_SQL`, `notify_statement`, `listen_statement`) matches its row under "Erasure SQL and notifications (slice P8)" in name, signature and type. `quote_identifier` is private.
- The diff touches only P8 files. It adds the P8 line to `PLAN.md`, the P8 row to `LEDGER.md` and the P8 section to `MAPPING.md`, and leaves `FACTORY.md` unchanged. `lib.rs` adds only `bound_statement`, `erasure` and `notification`, each with the same `cfg_attr(not(test), expect(dead_code, ...))`. That reason holds: no library code uses these modules yet. `public-surface.txt` lists the new derives and impls. No conflict marker is in the tree.
- `6fce5f4` changes no library code, as its message says. It adds the generator cases (`;`, `.`, `-`, characters above U+FFFF, names of 64 and 300 bytes, U+1680 and U+00AD in scope parameters and channels, the ends of the watermark crossed with the ends of the batch size). It adds one expiry test for an offset with seconds and updates the case counts. The new counts match the regenerated table.

## Findings

None changes behaviour, public API or the truth of a statement.

## Notes (not blocking)

N1. `erasure/expiry.rs:29-33`: `erasable_before` turns an out-of-range result into `PrimitiveDateTime::MIN`/`MAX` in UTC. Go's `ErasableBefore` (`internal/store/erase_expired.go:28`) returns the true instant. This is a defaulted failure under review item 4, and the behaviour differs from Go. It is disclosed word for word in the doc comment and in the `store.ErasableBefore` row of `MAPPING.md`, and the handover lists it for the founder (Findings, 3). No real clock can reach it. It needs a `now` within five minutes of year -9999, or one whose UTC form is past year 9999. PostgreSQL's `timestamptz` cannot store an expiry in either gap. It stays open until the founder accepts the clamp or changes it to a refusal.

N2. `erase_expired_statement` takes `now` where Go reads the clock inside the method (`erase_expired.go:26`). The mapping row discloses this, and the handover lists it (Findings, 4).
