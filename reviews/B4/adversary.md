Commit: 6ebf3908d033772d46d237878818c6a9d87df086
Verdict: pass

# Test adversary, slice B4, round 2 (confirmation on the final commit)

## History

| Commit | Result |
|---|---|
| `1cc2a8d` (round 1) | Failed on S1 to S4. |
| `67e72f8` (round 2) | All four refused; passed. |
| `67eebae` (confirmation) | V1 (class a) and V2 (class c) survived; capped. |

## What changed since `67eebae`

Outside `reviews/`, `6ebf390` changes two things:
- It adds the test `wait_tests::given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits`.
- It changes one word of MAPPING.md.

No library code changed.

## Method

Each attempt was applied in a scratch worktree at `6ebf390` and run with `timeout 900 cargo nextest run -p gotoes-server --no-fail-fast`. All 225 tests pass on the unchanged commit. The diffs are to `crates/gotoes-server/src/routes/read.rs`.

## Results

| Variant | Diff | Caught by |
|---|---|---|
| V1 (a): the late-error check against the requested time | `if started.elapsed() < limit` -> `if requested.is_none_or(\|r\| started.elapsed() < r)` | `wait_tests::given_a_store_error_then_it_is_measured_against_the_limit_the_route_waits` |
| V1, second form: the requested time, or the limit when none | `if started.elapsed() < limit` -> `if started.elapsed() < requested.unwrap_or(limit)` | the same test |
| V2 (c): the late-error check bounded by the default | `if started.elapsed() < limit` -> `if started.elapsed() < limit.min(gotoes_protocol::DEFAULT_WAIT_TIMEOUT)` | the same test |

The other variants of `67eebae`'s report are unaffected, because the library code is the same, and the tests that refused them are unchanged. They are:
- `<=` in place of `<`;
- the comparison removed;
- the system clock;
- `!limit.is_zero()`;
- an instant plus the limit, and `timeout_at`;
- the store's text in the late 408.

## Class (c) variants that passed

None.

## Verdict

Pass. No class (a), (b) or (c) variant passes on `6ebf390`.
