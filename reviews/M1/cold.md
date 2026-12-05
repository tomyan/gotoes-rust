Commit: 9f51a75982ba8f07deee78a7fb599e6934914c16
Verdict: pass

This is the confirm pass of the cold review of slice M1, made again on 9f51a75. The pass at f365067235189ae5ce45b1a3e6c00ea81936fd75 is committed in 9f51a75 itself, and its verdict was pass. Finding 1 of the first round (a5995525) was fixed in f365067. The three observations were resolved there.

`CARGO_BUILD_JOBS=4 scripts/check full` exits 0 ("full gate passed").

## Changes since f365067

`git diff f365067 9f51a75` changes only test files under `crates/gotoes-memorystore/src` and files under `reviews/M1`. No library code, public item, `MAPPING.md` row or `TIDY.md` entry changes, so every statement checked at f365067 still holds.

- **`query/tests.rs:348-351`.** The test of a store that is not started now also reads the first event back by sequence. This adds an assertion and loosens nothing.
- **`erasure/aggregate_tests.rs:205-235`.** Neighbouring aggregates are kept when the erasure names the target. Each neighbour differs from the target in one part: either that part extends the target's, or it differs only in case. Go matches each part with `==` (`memorystore/erase_aggregate.go:15-18`). So the expected result agrees with Go: one event removed, every neighbour kept.
- **`query/latest_schema_tests.rs:261-294`.** The test appends later events whose schema types are `contract_boundary_v10` and `CONTRACT_BOUNDARY_V1`, and checks that neither becomes the boundary. Go compares the schema type with `!=` (`memorystore/latest_schema.go:12`). With no filters, the read returns the boundary and every later event, so `["boundary", "revised", "shouted"]` is Go's result.

No new findings.

## Note (no change asked)

- **The interval tests depend on timing.** This note stands from the pass at f365067. The interval tests (`query/start_tests.rs:147-150, 261-265`) use Go's 100 ms window after a 150 ms sleep. On a heavily loaded machine, more than 100 ms could pass between the last append and the read.
