Commit: 67764248c5d6522a2ffdac0705d717294dc38614
Verdict: pass

Cold review of slice T26, confirm pass. The whole slice was read again as it
stands (`git diff 0de3613e 67764248`, 40 files), with the fixes since round 1
(`git diff 07bcfe8e 67764248`: commits 0306b4f, cb8e580, 6776424). Go
reference `8fb72a1`; Go has no Durable Object store, and the one Go-derived
behaviour the slice tests (the listener's connect time, L6) is unchanged
since round 1, where it was checked against `pq`'s listener as
`postgresstore/notification_listener.go:65` uses it.

Gate: `scripts/check full` in a scratch worktree of 67764248 with its own
`CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=4`, `node_modules` symlinked: exit 0
("full gate passed"; "workers: every check passed"). The lead's deep gate log
at 67764248 also ends "deep gate passed" (mutation: 17 mutants, 10 caught, 7
unviable). Worktree and target directory removed.

Public surface: unchanged since round 1. The only public change in the slice
is the removal of the `#[expect(clippy::manual_async_fn)]` on
`DurableObjectStore::run_alarm`, signature unchanged; the `gotoes::Instant`
row in `MAPPING.md` is the row approved in `reviews/T26/rows.md`. No
findings under items 3 and 4.

## Round-1 findings

1. **The version check decided on "exit" before the output was read.**
   Fixed. `requireTool` (`scripts/workers-check.mjs:110-129`) no longer races
   `spawnTracked`'s `exited`; it races a promise resolved on the child's
   `"close"` event, which Node emits after the process has exited and its
   stdio streams have ended, against `"error"` and the deadline, and tests
   `output.includes(expected)` only after that. The deadline kill of the
   process group is unchanged, and `spawnTracked`'s own `"exit"` handler
   still removes the child from `running`. The comment at `:115-116` says
   what the code does.

2. **The `.cargo/mutants.toml` comment and `FACTORY.md`'s mutation gate,
   part (a), said the crate's tests do not run the shared `common/` code.**
   Fixed. `.cargo/mutants.toml:13-17` and `FACTORY.md` (Mutation gate, (a))
   now say the crate's tests run parts of `common/` (its two test modules,
   and the crate's tests of the erasure run, the statements' table names,
   the earliest expiry's decoding, the stream and the binding) but on no
   real database, so most of its mutants would survive there while
   `gotoes-sqlite`'s tests catch them. That matches the `common::` uses in
   `crates/gotoes-durableobject/src` listed in round 1; the exclusion's
   reason is stated truly.

## Other changes since round 1

- `calls` (`scripts/workers-check.mjs:227-246`): now fails hard when any
  stage of `STAGES` has no calls listed, not only "check". `byStage` is
  built from `STAGES`, so every stage is tested; the comment and the
  `FACTORY.md` workers paragraph say so.
- `store/run_tests.rs`: three new tests, with a fake alarm storage that
  refuses every set once `refuse` is called: the next alarm is set after the
  fired one is deleted (read again, not taken from cached state); a refused
  alarm after a successful erasure returns the refusal with the due quote
  erased; a failed run (delete or earliest-expiry read refused) with a
  refused retry returns the run's error. Each agrees with `run` in
  `store.rs:113-133`, whose body is unchanged. The module comment names
  V3 to V5 of `reviews/T26/adversary.md`.
- `store/tests.rs`: a new test that `earliest_expiry` refuses nanoseconds
  -1 and 1,000,000,000 with the `row::at` detail, prefixed "the earliest
  expiry is not a time", as `store.rs:138-150` does; recorded in `TIDY.md`
  ("2027-01-01, slice T26", new entry 2).
- `TIDY.md` item 4 records the first round's findings and fixes as above.

## New findings

None.
