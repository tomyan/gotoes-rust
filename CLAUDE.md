# Agent notes

Rust port of GoToES. Read `PLAN.md` (what and in what order) and `FACTORY.md` (how) before changing anything.

## Rules

- **Go is the reference for behaviour.** The Go code is `gotoesdev/gotoes`. Port from merged `main` only, and record the Go commit in the slice's commit message. Where Go leaves a behaviour open, or looks wrong, stop and report it; do not settle it in Rust.
- **Go is the reference for behaviour, not for API shape:** the public API follows Rust idiom.
- **Public surface is approved before it is built.** A public item must match its row in `MAPPING.md`. Anything outside the approved rows stops and goes to the founder.
- **Work in slices**, through the loop in `FACTORY.md`: red, green, refactor, commit, push, review, merge.
- **The gate decides.** `scripts/check fast` before every commit, `scripts/check deep` before every push; the hooks do both once `scripts/install-hooks` has run. Judge a run by its exit code. Never pass `--no-verify`.
- **Do not relax a check to get green.** No `#[allow]`; `#[expect(lint, reason = "...")]` only where the reason is true. Do not raise a limit in `clippy.toml` or `scripts/` without recording it in `FACTORY.md`. Do not skip, ignore or loosen a test.
- **No test-only behaviour in library code.** No options, flags or timing knobs that exist for tests.
- **Every wait has a deadline**, and the code says where the number came from.

## Tests

- Always run tests with a timeout. The suite runs in under 30 seconds; `scripts/check` enforces it.
- Tests live in `tests.rs`, `*_tests.rs` or a `tests/` directory, never beside the code they test in the same file.
- A ported test names the Go test it came from in a comment.

## Writing

British spelling. Plain and literal: state what the code does, with no metaphor. "Fail hard", never "fail loudly". Examples use the delivery-quote domain the Go repository uses (quotes from carriers).
