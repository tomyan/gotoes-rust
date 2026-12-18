Commit: 4164c50811eefd1a285e8bca74307c308f935c6a
Verdict: pass

# Test adversary, slice H5, round 2

Round 2 of 2. Base `bb90c39`. In round 1 (at `a8b3909`) V1 and V2 passed.
Commit `92a85ac` adds tests for both, and a test that a non-loopback bind
that fails writes no warning. I ran each variant in a fresh worktree with
its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`, using
`timeout 120 cargo nextest run -p gotoes-dev-server --no-fail-fast`. The
unmodified commit passes all 42 tests.

## Round 1 survivors, re-run

### V1: `std::env::var` in place of `var_os` (round 1 class b)

```diff
-    let trust = std::env::var_os(address::TRUST_VARIABLE);
+    let trust = std::env::var(address::TRUST_VARIABLE).ok().map(std::ffi::OsString::from);
```

Caught by `refusal::given_a_value_of_the_opt_in_that_is_not_utf8_then_the_binary_exits_with_status_2`.
The test fails by timing out: the binary treats the value as unset and
listens on `127.0.0.1:0`, so `output()` never returns, and nextest stops
the test at its 10 s timeout. That is a failure, but a slow one with no
clear message. The test could spawn the child and wait with a deadline, but
it refuses the variant as it stands.

### V2: empty value treated as unset in `main` (round 1 class a)

```diff
-    let trust = std::env::var_os(address::TRUST_VARIABLE);
+    let trust = std::env::var_os(address::TRUST_VARIABLE).filter(|value| !value.is_empty());
```

Caught by `refusal::given_another_value_of_the_opt_in_then_the_binary_exits_with_status_2`.
The binary on `0.0.0.0:8080` gave the `NotLoopback` sentence in place of the
`UnknownTrust` sentence.

## New variant

### V12: warning written before the bind, naming the requested address

```diff
-    if let Some(warning) = address::trust_warning(bound) {
-        report(&format!("gotoes-dev-server: {warning}"));
-    }
 ...
+    if let Some(warning) = address::trust_warning(address) {
+        report(&format!("gotoes-dev-server: {warning}"));
+    }
     let listener = TcpListener::bind(address)
```

Caught by `trust::given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers`
(the port in the warning is 0) and by
`refusal::given_every_caller_and_an_address_in_use_then_the_binary_writes_no_warning_and_exits_1`.

## Round 1 variants re-run as a check

| # | Wrong implementation | Caught by |
|---|---|---|
| V4 | `trust_warning(address)` after the bind | `trust::given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers` |
| V9 | warning after the `listening on` line | `trust::given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers` |
| V10 | a warning line whenever the variable is set | `trust::given_a_loopback_address_with_every_caller_then_the_binary_writes_no_warning` |

I did not re-run V3 and V5 to V8 or V11 at this commit. They change
`src/address.rs`, which is unchanged since `a8b3909`, and its unit tests are
unchanged too, so the round 1 results still hold (all caught).

## Class (c) variants that passed

None.
