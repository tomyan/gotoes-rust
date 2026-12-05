Commit: b6f5fd803a85f943b32f001e4766fd649d463be0
Verdict: pass

This is the second confirm pass of the rows review of slice K1 (founder decision 24). It checks `b6f5fd8` against the one finding still open at `a766e29`. Between the two commits, the only change to `MAPPING.md` is the `wait_timeout` clause of the `Settings` row (`git diff a766e29 b6f5fd8 -- MAPPING.md`), and `TIDY.md` is unchanged. The gate was not run, because no code exists to judge. The untracked `crates/gotoes-client/` is outside this review.

## Finding 9, resolved

The first pass asked what `timeout_ms` is sent when `wait_timeout` in milliseconds does not fit the wire. The `Settings` row now says that a `wait_timeout` whose milliseconds exceed `i64::MAX` is sent as `i64::MAX`, the largest value a server reading a 64-bit integer accepts, and that the server then caps it (section 9). With the clauses already in the row, the conversion is now fully stated:

- a fraction of a millisecond is dropped;
- the value saturates at `i64::MAX`;
- the attempt's deadline, `request_timeout` plus `wait_timeout`, saturates at `Duration::MAX`.

A `Duration` that saturates this way is accepted under section 9's cap, so it does not produce a 400.

## Earlier findings

Findings 1 to 8 and 10 to 14 were resolved at `a766e29`, as the first confirm pass recorded. `b6f5fd8` does not change their rows. Each new public row has been checked for idiom (item 4). Every question the rows decide where `PROTOCOL.md` or Go leaves the answer open is recorded for the founder in `TIDY.md`, "2026-12-05, slice K1": the library, the retries and their alternatives, the defaults, zero in `Settings`, client-made IDs, `origin`, the health reading, and the batch's form. No finding is open.

The review of the built slice checks idiom again, on the code.
