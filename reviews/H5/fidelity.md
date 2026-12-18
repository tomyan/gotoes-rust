Commit: a8b3909d7b659736e456f14b758f6215924a513d
Verdict: pass

# Slice H5 fidelity review

Base `bb90c39`. Go reference `/home/user/gotoes` at `d9c89c7`. The slice's own commits are `80cc408` (the opt-in) and `d51f675` (`deploy/`). The merge `a8b3909` brings in only `GO-FINDINGS.md` and `TIDY.md` from main, and no code or tests.

## Go tests covering the behaviour

There are none. I searched the Go repository myself:

- **Server binary:** none. The `main.go` files are under `examples/`, `workflows/testdata/`, `docs/scripts/checkgosnippets` and `internal/testutil/pgclean`. None of them serves HTTP. There is no `cmd/` directory.
- **Listening:** no non-test Go source calls `http.ListenAndServe`, creates an `http.Server{}` or calls `net.Listen`. The only `Listen` matches are PostgreSQL `LISTEN`, in `postgresstore/shared_reader.go` and `postgresstore/notification_listener.go`.
- **Loopback or trust:** no loopback check (`IsLoopback`), listen-address rule or trust option. The `127.0.0.1` and `localhost` matches are test fixtures (`net.Listen("tcp", "127.0.0.1:0")` in `postgresstore` tests, PostgreSQL DSNs) and `internal/testutil/pgreplica`. The words "trust" and "untrusted" appear only in comments.
- **Environment variables:** `os.Getenv` reads only `DATABASE_URL`, `SKIP_POSTGRES_TESTS`, and the test helpers' sweep and replica variables. Nothing is named `GOTOES_*` (the `_gotoes_system` match is a namespace).
- **Containers:** the only Go-side container file is `docs/Dockerfile`. It is the documentation site (node and vite), not a server image.

So there is no Go test function or table case to map, and nothing is missing or weakened. MAPPING.md records the behaviour as "the port's own" ("Off loopback with an explicit opt-in (slice H5)", Go column "none", `PLAN.md` decision 89). The test file headers say "No Go test: Go has no server binary at `d9c89c7`", as CLAUDE.md asks of new tests.

| Go test | Status |
|---|---|
| (none at `d9c89c7`) | not applicable: no Go server binary, listen-address rule or trust option. MAPPING row "Off loopback with an explicit opt-in (slice H5)", Go column "none (`PLAN.md` decision 89, amending decision 9)" |

## Existing Rust tests changed by the slice (no weakening)

- **`refusal.rs` `given_an_address_that_is_not_loopback_then_the_binary_exits_with_status_2`:** now removes the variable from the environment. It still asserts the exact standard error, which now has the added sentence the row requires, plus exit status 2 and empty standard output. Nothing was loosened.
- **`refusal.rs` `given_an_address_already_in_use_then_the_binary_exits_with_status_1`:** now removes the variable from the environment. The assertions are unchanged.
- **`src/address/tests.rs` `given_an_address_that_is_not_loopback_then_it_is_refused`:** the exact message now has the added sentence. The other assertions are unchanged.
- **`src/address/tests.rs` `given_an_argument_that_is_not_utf8_...`:** the call now passes `None` for the variable. The assertion is unchanged.
- **`tests/support/binary.rs` `Running::start`:** refactored onto `spawn`. It still runs on `127.0.0.1:0` and still requires the `listening on` line within the deadline. It now removes the variable, which makes the H1, B1 and H4 binary tests independent of the caller's environment.

No test was deleted, ignored or skipped.

## New Rust tests, checked against the approved MAPPING row

Every new assertion matches a clause of the H5 row (or of B1's row as H5 amends it):

- **`given_the_opt_in_then_it_is_gotoes_dev_server_trust_set_to_every_caller`:** the row's variable name and its one value.
- **`given_every_caller_then_any_address_is_accepted`:** "Set to `every-caller`: any socket address is accepted". With no argument, the default stays `127.0.0.1:8080` (B1's row). `[::ffff:127.0.0.1]` is treated as not loopback. This follows the row's definition of loopback (`127.0.0.0/8`, `::1`) and Rust's `Ipv6Addr::is_loopback`.
- **`given_another_value_then_it_is_refused_whatever_the_address`:** "Set to any other value (the empty value, `trust`, `true` or `1`, a different case ...): refused ... whatever the address". It asserts the exact message with the value in `Debug` form.
- **`given_a_wrong_argument_and_a_wrong_value_then_the_argument_is_refused`:** "The arguments are checked first ..., then the variable, then the address."
- **`given_a_value_that_is_not_utf8_then_it_is_refused_with_its_bytes_replaced`:** the row's U+FFFD replacement (`to_string_lossy`).
- **`given_a_bound_address_then_a_warning_is_given_only_when_it_is_not_loopback`:** the exact warning text, written for an address that is not loopback and never for a loopback one.
- **`refusal.rs` `given_another_value_of_the_opt_in_then_the_binary_exits_with_status_2`:** exit status 2, the exact standard error and empty standard output, for an address that is not loopback and for a loopback one.
- **`trust.rs` `given_every_caller_and_0_0_0_0_then_the_binary_warns_listens_and_answers`:** "binds it and then, before the `listening on` line ..., writes [the warning] ... where `<address>` is the address bound (the port the system chose for port 0)". After that the binary serves as before: an append is answered 200 with `{"seq":1}`.
- **`trust.rs` `given_a_loopback_address_without_the_opt_in_then_the_binary_writes_no_warning`** and **`given_a_loopback_address_with_every_caller_then_the_binary_writes_no_warning`:** "A loopback address writes no warning, whether the variable is set or not."

No Rust test asserts behaviour that neither Go nor the approved row supports.

## Observations (do not affect the verdict)

1. One clause of the row has no test: "A bind that fails writes no warning, only the failure of H4's row (exit status 1)". In code, `serve` binds before it calls `trust_warning`, so a failed bind returns before any warning is written. That is correct by construction, but a mutation that moved the warning before the bind would only be caught by the ordering assertion in `trust.rs` (warning after the bind, with the bound port). It would not be caught for the failure path. This is a coverage gap against the row, not a fidelity gap against Go.
2. Nothing tests `deploy/` (Dockerfile, compose file). There is no Go counterpart. The image sets `ENV GOTOES_DEV_SERVER_TRUST=every-caller` with `CMD ["0.0.0.0:8080"]`, and the compose file publishes on `127.0.0.1:8080`, as the row and decision 89 describe.

## Run

I ran `timeout 600 cargo nextest run -p gotoes-dev-server` in a scratch worktree at `a8b3909`, with its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=2`. The build took about 59 s, and the 40-test run took 0.56 s: 40 passed, 0 skipped. I removed the worktree and the target directory afterwards.
