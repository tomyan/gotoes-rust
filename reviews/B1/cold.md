Commit: 16eb9b118a61665fa717ca4818b27a81f8d7621e
Verdict: fail

Confirm pass of the cold review of slice B1. The first pass was at `c868a96` (fail, eight findings). This pass reviews `226ac4486d0cca4ecb3fbc78c054272cd69880e9`. The branch head was then reworded to `16eb9b118a61665fa717ca4818b27a81f8d7621e` (the commit message of the old `9df21e8` only). The two commits have the same tree (`bfed106f7f01c570a5eb56495d16ac8eb98330ae`, checked with `git rev-parse <commit>^{tree}`), so this report names `16eb9b1`.

Scope: `git diff c868a96 226ac44 -- . ':!reviews'`, restricted to B1's changes. That is `68b5415` (the answers to the findings, and `ErrorKind::store_error_kind`), the tests in the reworded `853cd97` and in `16eb9b1`, and the B1 parts of `MAPPING.md` and `TIDY.md`. The merge `675fe03` brings no B1 code.

Gate: `scripts/check full` run in a separate worktree at `226ac44` exited 0 ("full gate passed"; 1630 tests passed, 0 skipped).

## Earlier findings

1. **Resolved.** `crates/gotoes-server/src/routes/query.rs:146-165` now treats the `internal` line written in place of an event that cannot be serialised as the last line. `line` (`query.rs:176`) returns `Err` with that line, and `line_for` ends the stream on it. A test with a scripted store covers it.
2. **Resolved.** `crates/gotoes-dev-server/src/main.rs` starts the store (`store.start()`), so that expired events are erased with their keys, and exits with status 1 if the store cannot start. The binary's row (`MAPPING.md:390`) now says so. `tests/serving.rs` runs the built binary on `127.0.0.1:0` and appends through it, which also shows that `start` works on the binary's runtime.
3. **Resolved.** The binary reads `std::env::args_os()`. `listen_address` takes `OsString`s and refuses an argument that is not UTF-8 as `NotAnAddress`, replacing the bytes that are not UTF-8 in the sentence. `tests/refusal.rs` checks exit status 2 for `127.0.0.1:\xff`, and the row states it.
4. **Resolved.** The crate documentation at `crates/gotoes-server/src/lib.rs:3-8` names the routes and `Server`, and lists what later slices bring.
5. **Resolved.** The doc comment now sits on `struct Lines`, and `enum Next` has only its own.
6. **Resolved by statement.** The clamp of a `batch_index` above `i64::MAX` is now stated in `EncodedPayload::new`'s documentation (`crates/gotoes/src/encoded_payload.rs:54-57`) and in its row, with the reason that `EventSeqRef::new` holds such an index the same way.
7. **Resolved.** The dependencies row (`MAPPING.md:389`) lists `time` and the development dependency `gotoes-memorystore`.
8. **Resolved for B1's own text.** The area B row, `options_tests.rs:5-8` and `table_tests.rs:6-9` now cite `query_options_at_least_test.go`, and say that `query_options_test.go` holds only `TestResolveTimeStart`. See also the first observation below.

## New findings

9. **The new row is in the wrong section, and the server row's pointer to it is false.** The row for `gotoes_protocol::ErrorKind::store_error_kind` is at `MAPPING.md:60`, in area A, "Query options (slice A4; reshaped by slice I1)", among the `gotoes` crate's rows. The item is in `gotoes-protocol` (`crates/gotoes-protocol/src/error_body/kind.rs:149`). The area S row for §10 errors (`MAPPING.md:388`) says the pairing is "area B, next subsection's last row", and the coordinator's brief says the same. The last row of area B, "Query request (slice B1)" (`MAPPING.md:777` onwards), is the `QueryOptionsError` row; the `store_error_kind` row is not in that subsection. Fix: move the row to area B, either the error-body rows or the last row of "Query request (slice B1)", so that the pointer is true.

10. **A public item added without a review of its row.** `ErrorKind::store_error_kind` is a new public item of `gotoes-protocol` (`public-surface.txt`, `kind.rs:149`). It came with its row in the same commit as its code (`68b5415`). The rows review of B1 (`reviews/B1/rows.md`) passed at `cd4a99f` and does not cover it. Founder decision 24 has a slice's public rows reviewed before they are built, and `CLAUDE.md` sends anything outside the approved rows to the founder. The lead's request is recorded (factoring finding 86; `TIDY.md` item 13), but there is no review of the row. My own check of the row against item 4 (idiom) finds no problem:
   - It is a borrowing method returning a `Copy` enum, `#[must_use]`.
   - The name does not stutter.
   - The mapping is many to one (every unpaired kind goes to `Other`), so a method fits better than `From`.
   - It agrees with Go: the twelve kinds section 10 names a Go error for are each paired with the `StoreErrorKind` of the same name, and the test checks the names (finding 64).

   The finding stands until the row is reviewed as a row, or the founder or lead accepts it as built.

## Observations (not counted against the verdict)

- `MAPPING.md:58`, area A's `store.ValidateQueryOptions` row, still says that "the Go tests of `ValidateQueryOptions` (`query_options_test.go`, `query_options_at_least_test.go`)" are ported in slice B1's conversion. This text was on `main` (`5e22f1b`) before B1 and is not in B1's diff. It is still the false citation of finding 8.
- `kind.rs:146-147` says "a client gives its error this kind". `gotoes-client` still uses its private copy in `refusal.rs` (`TIDY.md` item 13), so the sentence describes the intended use, not what the client does today.
- `crates/gotoes-dev-server/src/main.rs:47`: if `local_addr` fails, the binary reports the address it was given (port 0 included) rather than the port it bound. This is unlikely, but the row says the port bound is written.
- From the first pass, `error_body.rs:90` and `query.rs` still write an empty body (`unwrap_or_default()`) if the `internal` `ErrorBody` itself cannot be serialised. It cannot fail, so this is unreachable.
