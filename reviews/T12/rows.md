Commit: e94e802de06fb8c867de78c132d364108c136595
Verdict: pass

Confirm pass of slice T12's rows (`git diff 0a6dd01 e94e802 -- MAPPING.md TIDY.md`). The first round failed at 0a6dd01adb0a3925277610ba900303ffc94df3d4. Line numbers are of `MAPPING.md` at e94e802.

## Earlier findings

1. **Decision 55 did not reach `gotoes-postgres`.** Resolved by stating it. Row 80 now says no store returns `WaitTimeout` yet. `gotoes-postgres`'s `ReadError` (kind `Other`) is to return it for its `Timeout` in slice E5 or the next slice that changes that crate. The memory store's wait has no deadline. `TIDY.md` "2026-12-06, slice T12" item 2 records the deferral and its reason: slice E5 holds `gotoes-postgres`. Rows 826 and 833 still say `Error::Read` with kind `Other`, which is now consistent with rows 80 and 433. Decision 55 is therefore met in `gotoes`, `gotoes-protocol`, the server and the client, but not yet for the PostgreSQL store. That gap is recorded, not hidden.
2. **Row 433 claimed the PostgreSQL store returns `WaitTimeout`.** Fixed. The row now says that a store giving `WaitTimeout` is answered 408. It also says `gotoes-postgres` does not give that kind yet, so its 5 s deadline is still answered 500 `internal` until E5 or the next slice that changes it (TIDY item 2).
3. **`StreamSettings` without `Copy`.** Resolved by referral. Rows 380 and 417 state that it does not derive `Copy` and that `stream_settings` still returns a borrow until the founder decides. Row 417 gives the reason: these are public items that decision 52 did not name, and decision 56 sends such changes to the founder. `TIDY.md` "2026-12-06, slice T12" item 3 exists, recommends deriving `Copy` and returning by value, and is marked for the founder.
4. **Two rows gave different counts.** Fixed. Rows 407 and 926 both say thirteen names. Row 944 is consistent with them: twelve kinds that section 10 names a Go error for, plus `wait_timeout` since slice T12.

## New findings

None. The changes since 0a6dd01 touch only the statements above and the new `TIDY.md` entry. I found no other behaviour or public-item change.

`scripts/check full` was not run, because this reviews proposed rows only, before code.
