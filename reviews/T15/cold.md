Commit: 7ad23398df5fb0c3e11da99faa2f20b048db4a70
Verdict: pass

Cold review of slice T15 (tidy: tenth factoring review, findings 124 and
130), base 1d3b20eb6df5c2ca3f50e8a4d46e928de1337162, Go reference
gotoesdev/gotoes d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 scripts/check full` was run twice on the commit.

- First run: exit 1. The test step reached its 30 s limit (nextest summary
  29.2 s) and three `gotoes-testkit` tests were stopped by SIGTERM
  (`contract::fault_tests::store_lifecycle_runs_its_close_cases`,
  `contract::fault_tests::snapshot_append_refuses_a_lock`,
  `memory_store the_memory_store_keeps_the_start_position_contract`). The
  run started straight after the build, with a load average of 8.7 on 4
  cores. None of the three tests, nor `gotoes-testkit`, is touched by the
  slice.
- Second run: exit 0, "full gate passed"; 2399 tests passed in 26.6 s.

This is judged as the suite's margin under the 30 s limit on this
machine, not as a fault of the slice. It is recorded here because the
margin is under 4 s; it is not a finding against T15.

## Findings

None that changes behaviour, public API or the truth of a statement.

## What was checked

1. Behaviour against Go. No behaviour change. The items moved verbatim:
   `FilterMap`, `BoxFuture`, `BoxError` and the answer alias from
   `routes/visible.rs` to `authorisation.rs:27-43`; `LONGEST_WAIT` and
   `after` from `routes/stream.rs` to `longest_wait.rs:13-18`, same value
   and body. `batch_allowed` (`routes/authorised.rs:63-68`) now calls
   `forbidden(BATCH_REFUSED)`, which is `ErrorBody::new(ErrorKind::Forbidden,
   message)` as before (`authorisation.rs:111-113`); same kind and text.
   The rename `gate` to `authorisation` and `Gate` to `Authorisation` is
   crate-private.
2. Decisions Go leaves open: none taken.
3. Public surface: `lib.rs` `pub use` list unchanged; no `MAPPING.md`
   change in the diff. New items are `pub(crate)` only.
4. Idiom: no public item added or changed.
5. Swallowed failures, waits: none added. The wait cap is unchanged.
6. `#[expect]`: none added.
7. Statements:
   - Finding 124's acceptance: import graph of the crate's top-level
     modules (non-test files) checked by search. `authorisation` imports
     only `crate::CallerResolver`; `write_timeout` imports
     `crate::NonZeroDuration` and `crate::longest_wait`; `longest_wait`
     imports nothing from the crate. `routes` imports `authorisation`,
     `longest_wait`, `write_timeout`, `frame`, `resume`, `one_line`; none
     of those imports `routes`. No module pair imports each other.
   - Finding 130: `tests/support/loopback.rs` holds
     `serve_on_loopback(router) -> SocketAddr`; `serve.rs` includes it by
     `#[path = "loopback.rs"]` (resolved relative to `support/`) and wraps
     it in a `Client`. `tests/protocol/target.rs` includes only
     `loopback.rs` and names no `gotoes_client`.
     `gotoes-client/tests/contracts/remote.rs` includes `serve.rs` across
     crates; its `served` list is now keyed by `client.base_url().clone()`.
     `Client::base_url` returns the `Uri` as given to `Client::new`
     (`gotoes-client/src/client.rs:99-136`), and `serve_router` builds that
     `Uri` from the same `http://{address}` string the old code parsed,
     so the key and the lookup in `Remote::served` are unchanged.
     `gotoes-client`'s dev-dependencies include `axum`, `gotoes-server`
     and Tokio's `net` (`crates/gotoes-client/Cargo.toml:30-40`), as
     `TIDY.md` states.
   - Module comments of `longest_wait.rs`, `authorisation.rs`,
     `loopback.rs` and `serve.rs` match what the code does. No stale
     reference to `gate.rs`, `gate::` or `routes::stream::LONGEST_WAIT`
     remains outside `reviews/` and the quoted entry text in `TIDY.md`.
   - `TIDY.md` entries 2 and 8 state what the commits do.
   - Source-file limit: `authorisation.rs` is 233 lines.
   - Commit kinds: four `refactor:` commits for non-test code (the
     renames also update `use` lines in `*_tests.rs`, which follow the
     moved items), one `test:` commit touching only test files, one
     `docs:` commit touching only `TIDY.md`. Each code commit records
     Go commit d9c89c7.
