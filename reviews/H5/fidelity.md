Commit: 4164c50811eefd1a285e8bca74307c308f935c6a
Verdict: pass

# Slice H5 fidelity review (confirm)

Base `bb90c39`. Go reference `/home/user/gotoes` at `d9c89c7`. The first round passed at `a8b3909`. This round reads `git diff a8b3909 4164c50 -- . ':!reviews'`, which covers commits `92a85ac` and `4164c50`. I read the diff only and ran no tests.

## Go tests covering the behaviour

There are none; this is unchanged from round 1. Go at `d9c89c7` has:

- no server binary and no `cmd/` directory;
- no `http.ListenAndServe`, `http.Server{}` or `net.Listen` in non-test code (the only `Listen` matches are PostgreSQL LISTEN);
- no loopback check, listen-address rule, trust option or `GOTOES_*` variable;
- one container file, `docs/Dockerfile`, which builds the documentation site and not a server image.

| Go test | Status |
|---|---|
| (none at `d9c89c7`) | not applicable: Go has no server binary, listen-address rule or trust option. MAPPING row "Off loopback with an explicit opt-in (slice H5)", Go column "none (`PLAN.md` decision 89, amending decision 9)" |

## Changes since a8b3909

- **`tests/refusal.rs` `given_another_value_of_the_opt_in_then_the_binary_exits_with_status_2`:** this test is widened, not weakened. The loop now runs over the values `"true"` and `""`, each with the addresses `0.0.0.0:8080` and `127.0.0.1:0`. It asserts exit status 2, the exact standard error with the value in `Debug` form, and empty standard output. This matches the row: "Set to any other value (the empty value, ...) ... whatever the address", and "The empty value is refused too, not read as unset". All the earlier assertions remain.
- **`tests/refusal.rs` `given_a_value_of_the_opt_in_that_is_not_utf8_then_the_binary_exits_with_status_2`:** this test is new. It sets `every-caller\xff` and asserts exit status 2 and the exact standard error with `"every-caller\u{fffd}"`. This matches the row's "a value that is not UTF-8" and its `OsStr::to_string_lossy` replacement. Until now the binary's own `var_os` path was untested; only `listen_address` had a unit test.
- **`tests/refusal.rs` `given_every_caller_and_an_address_in_use_then_the_binary_writes_no_warning_and_exits_1`:** this test is new and closes gap 1 of round 1. It holds `0.0.0.0:<port>` itself, then runs the binary on that address with `every-caller`. It asserts exit status 1, a standard error that starts with `cannot listen on <address>: `, and exactly one line, so no warning is written. This matches the row: "A bind that fails writes no warning, only the failure of H4's row (exit status 1)". A mutation that moved `trust_warning` before the bind would now fail this test.
- **MAPPING.md:** the wording of the H5 row changes in one place. "Each sequence of bytes that is not UTF-8 replaced by one U+FFFD" becomes "its bytes that are not UTF-8 replaced by U+FFFD as `OsStr::to_string_lossy` replaces them". The row now describes what the code does (`to_string_lossy`) and no longer promises one U+FFFD per sequence. No test asserts the old wording, and both the unit test and the binary test use one invalid byte, so test and row agree. The behaviour is unchanged.
- **`deploy/Dockerfile.dockerignore`:** this is now an allow-list: `*`, then `!Cargo.toml`, `!Cargo.lock`, `!rust-toolchain.toml`, `!crates`, and `crates/*/target`. No Go counterpart and no tests are involved. `.cargo/` holds only `mutants.toml`, so leaving it out does not change the build. TIDY.md records a rebuild with `--no-cache` after the change.
- **`deploy/README.md`:** the description of the ignore file is updated to match.

No test was deleted, ignored, skipped or loosened. No Rust test asserts behaviour that neither Go nor the approved row supports.

## Remaining observation (does not affect the verdict)

`deploy/` is still checked only by hand (TIDY.md item 6). TIDY.md item 7 proposes a CI image build to the lead. There is no Go counterpart.
