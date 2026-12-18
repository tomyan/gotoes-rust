Commit: a8b3909d7b659736e456f14b758f6215924a513d
Verdict: fail

# Test adversary, slice H5, round 1

Base `bb90c39`. Worktree at the commit, own `CARGO_TARGET_DIR`, each
variant run with `timeout 120 cargo nextest run -p gotoes-dev-server
--no-fail-fast`. Unmodified: 40 passed.

The rule in `listen_address` and `trust_warning` is well covered by the
unit tests: every variant of the comparison, the order of checks or the
warning test was refused. Both variants that passed are in `main.rs`, at
the step that reads the variable. That step is covered only through the
binary, and the binary tests set the variable to `every-caller`, `true` or
leave it unset. The empty value and the non-UTF-8 value are tested only
against `listen_address` directly, so how `main` turns the environment into
`Option<OsString>` can be wrong without any test failing.

## Variants that passed

### V1: `std::env::var` in place of `var_os` (class b)

```diff
-    let trust = std::env::var_os(address::TRUST_VARIABLE);
+    let trust = std::env::var(address::TRUST_VARIABLE).ok().map(std::ffi::OsString::from);
```

No test caught it. A non-UTF-8 value is treated as unset: on loopback the
server starts when it should exit 2, and off loopback the refusal names the
wrong cause (`NotLoopback` in place of `UnknownTrust`). The brief requires
`var_os`, and `env::var(..).ok()` is the usual idiom, so an author could
write this without meaning to. Non-UTF-8 values in a variable do not occur
in realistic use, so this is class (b).

Test needed: a binary test (unix) that sets `GOTOES_DEV_SERVER_TRUST` to
`OsString::from_vec(b"every-caller\xff".to_vec())` with `127.0.0.1:0` and
asserts exit status 2 and the stderr
`gotoes-dev-server: GOTOES_DEV_SERVER_TRUST is "every-caller\u{fffd}"; its one value is every-caller, ...`.

### V2: an empty value treated as unset in `main` (class a)

```diff
-    let trust = std::env::var_os(address::TRUST_VARIABLE);
+    let trust = std::env::var_os(address::TRUST_VARIABLE).filter(|value| !value.is_empty());
```

No test caught it. `GOTOES_DEV_SERVER_TRUST=` with a loopback address
starts the server when it should exit 2. With a non-loopback address the
server refuses with the wrong sentence. Many programs treat an empty
variable as unset, so this is a plausible mistake. Empty values come up in
real deployments, for example a compose file with
`GOTOES_DEV_SERVER_TRUST: ${TRUST:-}`, and the slice ships
`deploy/compose.yaml`. That makes it class (a). The same rule placed inside
`listen_address` (V8) is caught. Placed in `main`, it is not.

Test needed: a binary test with `.env("GOTOES_DEV_SERVER_TRUST", "")` and
`127.0.0.1:0` (and `0.0.0.0:8080`) asserting exit status 2 and the stderr
`gotoes-dev-server: GOTOES_DEV_SERVER_TRUST is ""; its one value is every-caller, which listens on any address with no caller checked\n`.
You can extend `given_another_value_of_the_opt_in_then_the_binary_exits_with_status_2`
to loop over `""` as well as `"true"`.

## Variants that were caught

| # | Wrong implementation | Caught by |
|---|---|---|
| V3 | `if address.ip().is_loopback() { return Ok(address); }` before the trust match (variable checked only off loopback) | `address::tests::given_another_value_then_it_is_refused_whatever_the_address`; also `refusal::given_another_value_of_the_opt_in_then_the_binary_exits_with_status_2` (timed out: the binary listened) |
| V4 | `trust_warning(address)` in place of `trust_warning(bound)` (port 0 in the warning) | `trust::given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers` |
| V5 | warning on `bound.ip().is_unspecified()` in place of `!is_loopback()` | `address::tests::given_a_bound_address_then_a_warning_is_given_only_when_it_is_not_loopback` |
| V6 | `value.to_string_lossy().starts_with(TRUST_EVERY_CALLER)` | `given_another_value_then_it_is_refused_whatever_the_address`, `given_a_value_that_is_not_utf8_then_it_is_refused_with_its_bytes_replaced` |
| V7 | `value.to_string_lossy().trim().eq_ignore_ascii_case(..)` | `given_another_value_then_it_is_refused_whatever_the_address` |
| V8 | `Some(value) if value.is_empty() => false` in `listen_address` | `given_another_value_then_it_is_refused_whatever_the_address` |
| V9 | warning written after the `listening on` line | `trust::given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers` |
| V10 | a warning line written whenever the variable is set, loopback included | `trust::given_a_loopback_address_with_every_caller_then_the_binary_writes_no_warning` |
| V11 | lossy comparison that drops trailing U+FFFD | `given_a_value_that_is_not_utf8_then_it_is_refused_with_its_bytes_replaced` |

The literal diffs for V3 to V11 are as described in the table, each a
one-line or one-block edit to `src/address.rs` or `src/main.rs`.

## Class (c) variants that passed

None.
