Commit: 5c3fc20b7e2a5a4651827b7f396313183e6329e7
Verdict: fail

Confirm pass of the cold review of slice C2 at 5c3fc20. The earlier pass was at 2c14824 (verdict pass). This pass reviews the change since then outside `reviews/` (`git diff 2c14824 5c3fc20 -- . ':!reviews'`): new tests in `src/write_scope/tests.rs`, one import removed from an example in `src/filter_map.rs`, and `TIDY.md` "2026-12-05, slice C2" item 3 extended. Go reference: gotoesdev/gotoes d9c89c7.

## Gate

`CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` at 5c3fc20 exited 0 ("full gate passed").

## Earlier notes, checked against 5c3fc20

- **Unused `Infallible` import in the first example of `EventFilterMap`.** Resolved: it is removed (`src/filter_map.rs:34-36`). The example still compiles; the doc tests pass.
- **The documentation of `WriteIntent.schema_type`.** Unchanged. It was a note, not a finding, and is left to the client slice.

All other conclusions of the pass at 2c14824 still hold. No library code changed apart from the comment of that example: `git diff 2c14824 5c3fc20 -- crates/` touches only `src/filter_map.rs` (two documentation lines) and `src/write_scope/tests.rs`.

## The new tests (`src/write_scope/tests.rs:163-220`)

Each one matches Go:
- `given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent`: Go sets the grant's namespace whenever it is not `""` (`client.go:123-125`), whatever the caller sent.
- `given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept`: Go replaces the whole origin (`authoritative.Origin = origin`, `client.go:122`).
- `given_an_actor_of_white_space_then_it_is_stored_as_given`: Go refuses only `origin.Actor == ""` (`client.go:115`).
- `given_white_space_then_the_intent_and_the_grant_keep_it`: Go compares only with `""`. The Rust `non_empty` also refuses only the empty string (`src/write_scope.rs:187-189`).

## Finding

**F1. `TIDY.md:389` cites the wrong lines of `filter_map.go`.** The new text says the adapter "skips an event for which it returns `None` and reads the next (the `continue` of `filterMapStream.Next`, `filter_map.go:65-67`)". At d9c89c7:
- lines 65-66 are `return gotoes.Event{}, gotoes.StreamState{}, err` and `}`, the return after a callback error;
- the `continue` is on lines 67-69 (`if !include {`, `continue`, `}`).

I checked with `grep -n "continue\|if !include" authorise/filter_map.go` in the Go checkout at d9c89c7, which gives 67 and 68. The client slice is told to port this behaviour from the cited lines, and the citation points at the error path instead. Fix: `filter_map.go:67-69`.

No other finding. The rest of the extended item 3 is true:
- Go's `TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent` does read the second event on its first `Next` (`filter_map_test.go:36-53`).
- The included and transformed events are read through the stream in `filter_map_test.go:15-34,55-76`.
