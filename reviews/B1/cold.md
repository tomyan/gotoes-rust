Commit: 8cae22d3db618161715394467a0a9d9ceab0bc32
Verdict: pass

This is the third confirm pass of the cold review of slice B1, rewritten now that the rows review of the `store_error_kind` row exists. The earlier passes were:

- `c868a96`: fail, findings 1 to 8;
- `16eb9b1` (the same tree as `226ac44`): fail, findings 9 and 10;
- `8cae22d`, before that rows review: fail, finding 10 open.

This pass reviews `8cae22d`. Neither the row nor the code has changed since: `git diff 8cae22d -- MAPPING.md TIDY.md crates` is empty in the working tree, and `HEAD` is `8cae22d`.

What I ran:

- `git diff 16eb9b1 8cae22d -- . ':!reviews'`, which touches only `MAPPING.md`, `TIDY.md` and a 4-line doc comment in `kind.rs`;
- `git show` and `grep` over `8cae22d`;
- a reading of `reviews/B1/rows.md` in the working tree.

I did not run the gate again, because no code changed. The last run, `scripts/check full` at `226ac44` (the same tree as `16eb9b1`), exited 0, with 1630 tests passed and 0 skipped.

## Earlier findings

1 to 8. **Resolved** at `226ac44`, as the previous passes recorded. Nothing since has changed the code they concern.

9. **Resolved** at `f49f644`. The `ErrorKind::store_error_kind` row is the last row of area B, "Query request (slice B1)" (`MAPPING.md:787`). The §10 row of area S points to it there, and the pointer is true.

10. **Resolved.** `reviews/B1/rows.md` (working tree, not yet committed) reads `Commit: 8cae22d3db618161715394467a0a9d9ceab0bc32` and `Verdict: pass`. Its section "The row added after the second confirm pass" reviews the `store_error_kind` row, the §10 sentence that points to it, and `TIDY.md` item 13. It checks the row for idiom, for what the item does, and for public surface, and has no finding. That agrees with my own check in the earlier pass:

    - the method borrows `self` and returns a `Copy` enum;
    - it is a named method rather than `From`, because the mapping loses information;
    - it pairs the twelve kinds of finding 64 by name, and every other kind becomes `Other`;
    - it chooses no pair that Go or the protocol leaves open.

    The rows review notes that the row's subsection is an odd place for it. That changes no statement, and I do not count it.

## Observations, not counted against the verdict

- `crates/gotoes-dev-server/src/main.rs:47`: if `local_addr` fails, the binary reports the address it was given, not the port it bound.
- `error_body.rs` and `query.rs` keep `unwrap_or_default()` fallbacks for writing the `internal` `ErrorBody`. Writing that body cannot fail, so the fallbacks are never reached.
- `TIDY.md` item 15 records the adversary's two capped survivors as tests still owed: the development binary that starts its store, and a repeated marker checked against every earlier reference. The code at `8cae22d` behaves correctly in both cases.

## New findings

None.
