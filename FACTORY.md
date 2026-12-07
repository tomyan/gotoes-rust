# The factory

How a change gets from an idea to `main` in this repository. The aim is that a mistake is reported by a machine, within seconds where possible, and that what machines cannot check is checked by a reviewer that did not write the code. `PLAN.md` says what is built and in what order; this file says how.

## The loop

Work is cut into slices: the smallest change that adds one behaviour a person could observe. Each slice has an ID from `PLAN.md` (`A2`, `A2b`).

Before step 1, when a slice adds public rows to `MAPPING.md`, the rows come first (founder decision 24, 2026-12-03; `PLAN.md` section 10). The author commits the proposed rows in a `docs:` commit, and the cold reviewer reviews just those rows for Rust idiom (the checks under "Reviews") before any code is written. Its report is `reviews/<ID>/rows.md`, with the same first two lines as the other reports, naming the commit that holds the rows. Findings change the rows before building starts; a `fail` is answered by a confirm pass on the changed rows. The cold review of the built slice (step 5) checks idiom again, on the code. A slice that adds no public row has no `rows.md`. `scripts/review-check` does not require the report, because whether a slice adds a public row is not something the script can tell; when `reviews/<ID>/rows.md` exists it must say `Verdict: pass`.

1. **Red.** Port the Go tests for the behaviour, and write the tests Go did not need (cancellation by drop). Run them and see them fail for the reason expected.
2. **Green.** Write the least code that passes. `scripts/check fast` passes.
3. **Refactor.** With the tests green, make the code say what it does. Each refactoring is its own `refactor:` commit, which the commit rules stop from changing a test: it may move or rename a test file and change its imports, nothing more.
4. **Commit and push.** The `slice(ID):` commit holds the tests and the code together. A slice ID is one or two capital letters, a number and an optional lower-case letter (`E2c`, `TK1`); two letters since slice TK1, 2026-12-05. The pre-commit hook runs the fast gate; the pre-push hook runs the deep gate, including the mutation gate. CI runs the same script.
5. **Review.** Three reviewers, started with no knowledge of the author's reasoning, each write a report (below). Findings are fixed; each reviewer makes a confirm pass on the fixed commit.
6. **Merge.** `scripts/merge-slice ID` checks everything again and fast-forwards `main`.
7. **Replan.** Read the next slices in `PLAN.md` and change them if this slice taught something.

The hooks refuse to commit or push unless the working tree is exactly what is being committed or pushed, and then run the gate on it, so a commit that fails the gate is not pushed from a clone with the hooks installed. The proof that the tests could fail is the mutation gate, which is run by a machine on every push, and the test adversary, which looks for the wrong implementations a mutation tool does not generate.

## Gates

One script, three levels, cheapest checks first, stopping at the first failure. Success is the exit code.

| Level | Runs | When | Budget |
|---|---|---|---|
| `scripts/check fast` | format, structure, lints, tests | pre-commit hook; CI job `fast` | under 20 s warm; 3 s measured at slice A4 |
| `scripts/check full` | fast, doc tests, docs, dependency check | before asking for review | under 60 s warm |
| `scripts/check deep` | full, commit rules, mutation gate | pre-push hook; CI job `deep`; `merge-slice` | minutes, grows with the diff |

`scripts/install-hooks` installs the hooks, once per clone.

The budgets are targets, not yet measured against a workspace of real size. When the fast gate passes 20 s on the development machine, that is a defect to fix (split a crate, speed a test) before more slices are added.

The CI job `deep` has a time limit of 60 minutes (30 until slice E3, 2026-12-05). On E3's head 8e86c8a the mutation gate had 252 mutants in `gotoes-postgres`, whose tests start a PostgreSQL cluster; the gate runs half as many jobs as there are processors, two on a four-processor machine. GitHub cancelled the CI job at 30 minutes with the gate still running; on the development machine one run was still in the gate at 55 minutes while other work ran, and the run that landed E3 took 27 minutes in the gate. The limit stops a hung run; it does not judge the slice, so raising it loosens no check. Whether to split slices with diffs this size, or to run the gate on more jobs, is open.

### What each stage enforces

- **Format.** `cargo fmt --check`.
- **Structure** (`scripts/structure-check`). A source file has at most 280 lines (300 until factoring finding 95, 2026-12-05) and a test file at most 500. Tests live only in files named `tests.rs` or `*_tests.rs`, or under a `tests/` directory, so that the commit rules can tell whether a commit changed a test: outside those files the only attribute that may name `test` is `#[cfg(test)]` on the `mod tests;` line. `allow(...)` is refused on every line that is not wholly a `//` comment. Every crate's manifest must take the workspace lints. In a `lib.rs` the only line that may begin with `pub` is a `pub use`, whatever kind of item it would declare; the names its `pub use` statements re-export, globs and multi-line statements included, must be exactly those in the crate's `public-items.txt`; and `#[macro_export]` is refused. Every source line that holds the word `pub` outside a `//` comment, other than `pub(crate)` and `pub(super)`, and every line that begins `impl`, must also be a line of the crate's `public-surface.txt`, which `scripts/public-surface` writes; so must the rest of such a declaration when it runs past its first line, the attributes written above it (its derives among them), every line inside a `pub enum`, and the declarations at the top level of a `pub trait`. A derive or `impl` of a crate-private name is not recorded (factoring finding 92, 2026-12-05): a crate-private name is one the crate's source declares as a `struct`, `enum`, `trait` or `union` only without `pub`, and an `impl` is left out when its type, or for a trait impl its trait or its type, is such a name. No public line is lost by this: a crate-private type cannot appear in a public signature, because the `private_interfaces` lint is an error under `-D warnings` (checked on `gotoes-protocol` on 2026-12-05: a `pub fn` and a `pub` field naming the crate-private `Fields` were refused), and a crate-private trait cannot be used outside the crate. The names are compared as text, so an `impl` for an imported type that has the same name as a crate-private one would be left out; at the change none was. The intent is that nothing becomes public, and no public field or function changes the type written on its line, without one of those two files changing; the checks are text searches and the list of what they do not see is under "What is not checked by a machine".
- **Lints.** Clippy with warnings as errors, the `pedantic` group, and the limits in `clippy.toml`:

  | Limit | Value | Lint |
  |---|---|---|
  | Complexity of one function | 8 | `cognitive_complexity` |
  | Nesting depth | 4 | `excessive_nesting` |
  | Lines in one function | 40 | `too_many_lines` |
  | Arguments | 5 | `too_many_arguments` |

  Clippy has no cyclomatic complexity lint. `cognitive_complexity` is its nearest measure: it counts branches and adds weight for nesting. Library code may not `unwrap`, `expect`, `panic!`, `todo!`, `dbg!` or print. `unsafe` is forbidden. Every public item has documentation. A lint is relaxed only with `#[expect(lint, reason = "...")]` on the item it applies to; `#[expect]` fails the build when the lint stops firing, so a relaxation cannot outlive its cause.
- **Tests.** `cargo nextest`. A test still running after 10 s is killed. The whole run has 30 s after the build, which includes starting PostgreSQL for the tests that need it (below). nextest runs 8 tests at once (`test-threads = 8` in `.config/nextest.toml`), above the 4 cores of this container and of CI, because many tests wait on deadlines, channels or PostgreSQL rather than compute. The ninth factoring review (finding 111, 2026-12-06) measured 2186 tests at 29.1 s and 29.7 s with one thread per core, at the 30 s budget, and 23.5 s with 8 threads. The budget is not raised; each factoring review measures the run again. Slice T13 (2026-12-07, main c5e285a, 2397 tests, on a 4-core container with `RUST_BACKTRACE=1` set) measured `cargo nextest run --workspace --all-targets` at 21.7 s, 20.1 s and 21.0 s wall-clock before (150.3 s of test time, the mean of three runs) and 18.3 s, 18.0 s and 18.4 s after (126.7 s). Two changes, no case dropped: the kit's fault tests, most of which expect their case to panic, write the case's panic without a backtrace, which the standard hook resolved at about 70 ms a panic (15 s of test time); and `equal_json` stops at a left text that is not JSON (the idempotency tables, about 12% less processor time). The ten slowest after, in seconds (mean of three runs): `gotoes-postgres`'s back-off with and without progress 4.46, listener refused at start 3.56, refused fill each 1 s 2.45, call blocked on a lock 2.15; five of `gotoes`'s six deep-text idempotency shares 2.34 to 2.94; the kit's `snapshot_append_refuses_a_lock` 2.01 (`SNAPSHOT_WAIT_BOUND`). Before, the same list held all six deep shares (2.31 to 3.25) and not the kit's test. Test time by crate after: `gotoes-postgres` 62 s, `gotoes` 32 s, `gotoes-client` 15 s, `gotoes-testkit` 7 s (22 s before). The run is bounded by test time over the 8 threads (126.7 s / 8 is about 16 s), not by the cores (about 49 s of processor time over 4 cores), so a second spent waiting costs the run as much as a second of computing. `TIDY.md` "2026-12-07, slice T13" lists what is left. Slice T14 (2026-12-07) put `gotoes-client`'s `tests/client` on Tokio's paused clock: the crate's test time went from about 15 s to about 5.4 s (`tests/client` 12 s to 1.7 s), and its timing no longer depends on the load (`TIDY.md` "2026-12-07, slice T14").
- **Docs and doc tests.** Rustdoc warnings are errors. Examples in documentation are compiled and run.
- **Dependencies.** `cargo deny`: licences from the list in `deny.toml`, no yanked crates, no unknown registries or git sources, security advisories.
- **Commit rules** (`scripts/commit-check`).

  | Subject | Must |
  |---|---|
  | `slice(ID): ...` | add lines to a test file |
  | `refactor: ...` | add or delete no test file; in a test file, which it may rename or move, change only `use` and `mod` declarations and `#[path]` attributes; leave the number of tests as it was |
  | `tidy: ...` | change no test file |
  | `factory: ...` | change nothing under `crates/` or `golden/`, except a crate's `public-surface.txt` or `public-items.txt` |
  | `docs: ...` | change nothing under `crates/` or `golden/` |
  | `merge: ...` | be a merge commit |

  The rule for a `refactor:` commit is the founder's decision of 2026-12-03 (`PLAN.md` section 10, decision 15), made so that moving tests beside the code they test, or renaming a test file, does not need a `slice(ID):` commit. With rename detection (`git diff-tree -M`), each test file the commit touches must be renamed, moved or modified, never added or deleted, and must stay a test file. `scripts/test-lines-check` then compares the file before and after with every `use` declaration (to its `;`, over several lines if need be), every `mod name;` declaration, and every `#[path = "..."]` attribute taken out; what remains must be the same, line for line, blank lines included, except a blank line beside one of those declarations (or in a run of blank lines that touches one), which may be added or removed with it (the lead's decision, 2026-12-05: a refactor that adds an import often adds the blank line that separates a group). A test file that is not Rust source, such as a reference file under `golden/`, must be unchanged. The number of tests is counted twice, before and after the commit, by text search over `crates/` with `git grep`, and both counts must be equal: the lines of test files that match the pattern the structure check uses to recognise a test attribute (`TEST_ATTRIBUTE_PATTERN` in `scripts/lib.sh`), less those that are only `#[cfg(test)]`; and the declarations `mod name;` that bring a test file into the build, which are those written in a test file and those of a module named `tests` or ending in `_tests`. The second count is there because the rule lets a `mod` line change, and removing one stops a test file being compiled while every test attribute stays in place. A `tidy:` commit still changes no test file. A `test:` commit changes test files and nothing else under `crates/` or `golden/` (founder decision 47, 2026-12-05): it is for a change to tests alone, such as building fixtures another way, which a `refactor:` commit may not make and which has no behaviour for a slice to add.

  Only a `factory:` commit may change the gate's own files: `scripts/`, `.github/`, `.config/`, `.cargo/`, `.claude/`, `deny.toml`, `rust-toolchain.toml`, a `clippy.toml` or `rustfmt.toml` in any directory, and the `[workspace.lints]` table of the root `Cargo.toml`. These are the ways found so far in which a commit of another kind could loosen the checks it runs under; the list is not proven complete.

- **Mutation gate** (`scripts/mutation-gate`). `cargo mutants` edits each changed function in turn (replaces a body with a default, flips an operator, swaps a comparison) and runs the tests. Any mutant the tests accept fails the gate. Every week CI mutates the whole workspace.

### Tests that need PostgreSQL

Decided by the lead on 2026-12-02, with slice E1, which brings the first such test; option 1 of the E0 driver check (`PLAN.md`, section 4).

- **One throwaway cluster per test run.** `scripts/test-postgres` is a nextest setup script (`.config/nextest.toml`). It runs `initdb` and `pg_ctl start` from the PostgreSQL binaries in `PG_BIN` (default `/usr/lib/postgresql/16/bin`), in a new directory under `/tmp`, listening only on a Unix socket in that directory. It writes the socket directory, the port and the superuser to `$NEXTEST_ENV`, which nextest passes to the tests as `GOTOES_TEST_PGHOST`, `GOTOES_TEST_PGPORT` and `GOTOES_TEST_PGUSER`. A watcher stops the cluster and deletes the directory once the nextest process has exited. A start that fails or passes its deadline stops the server it launched and deletes the directory before the script exits; the script's deadlines (10 s for initdb, 5 s each for the start and that stop) add up to less than the 30 s after which nextest kills it.
- **Only when needed.** The script runs only for a run that holds a test in a module named `database_tests` (the filter `test(/(^|::)database_tests::/)`). A run of a crate without such tests does not start PostgreSQL. A test that needs PostgreSQL and is placed outside such a module gets no address and fails.
- **Fails, never skips.** Without the binaries the script exits 1, nextest reports the setup failure, runs no test, and the gate fails. A test whose address variables are missing fails.
- **Tables.** Tests on the shared cluster use run-unique table names and drop only those (`PLAN.md`, section 6). A test that stops a server starts a cluster of its own.
- **As root.** `initdb` refuses to run as root, so as root the cluster is made and run by the `postgres` user through `su`. That user must reach the directory, which is why it is under `/tmp` and not under a directory only root can enter. CI runners are not root and run `initdb` directly.
- **CI.** Every job runs on `ubuntu-24.04`, not `ubuntu-latest`. The `ubuntu-24.04` image installs the apt package `postgresql-16` with its service disabled (`actions/runner-images`, `images/ubuntu/Ubuntu2404-Readme.md`, read 2026-12-02), and `.github/workflows/ci.yml` sets `PG_BIN` to its directory. `ubuntu-latest` moved to Ubuntu 26.04, which has no PostgreSQL 16: the first CI run of slice E1 failed there (runner log "Image: ubuntu-26.04"). The commit that first set `PG_BIN` said `ubuntu-latest` had PostgreSQL 16, which was no longer true. PostgreSQL 16 is pinned because the schema check compares catalogue text (`format_type`, `pg_get_indexdef`, `pg_get_constraintdef`, `pg_get_expr`), which can differ between major versions, so CI runs the major version the development machine runs. Moving to another version is a factory change with a run of the database tests on it.

Reasons: the E0 check measured the start at about 0.9 s once per run (on a 4-core container: `initdb --no-sync` 0.6 to 0.86 s, start 0.12 s, stop 0.11 s, fast or immediate; the setup script's deadlines are set from these), against 0.85 to 1.1 s for every test under a cluster per test process, which nextest's process per test would make the cost of each database test. Nothing in library code exists for tests: the library takes a connection, and the address comes from the environment of the test. A service container in CI would need a second way of starting PostgreSQL for local runs.

Lock timeouts: the E0 check set `lock_timeout` to 1 ms and saw a statement waiting on a held lock refused with SQLSTATE 55P03 after 1.97 ms, so a database test that needs a lock wait to fail sets a short `lock_timeout` and does not wait for a deadline of its own.

Caveat: setup scripts are experimental in cargo-nextest (0.9.152, `experimental = ["setup-scripts"]`). A nextest release can change or drop them; the gate then fails at once, because nextest refuses a configuration it does not understand, and this decision is taken again.

### Raising a limit

Lowering a limit needs no discussion. Raising one, or adding a licence, is recorded here with the date and the reason.

- 2026-11-29, the test adversary's pass rule. The rule was "fail when any wrong implementation passed". Over seven rounds on slices A2 to A4 the adversary showed that one family can never be closed: a variant that handles only the first N values of a list, or refuses more than N digits, passes any test that stops at N, and the same edit at N+1 passes the test that replaced it. Such a variant no longer fails the review, provided a test covers a range of sizes. Every other surviving wrong implementation still fails it, whatever its class. The adversary proposed this itself (`reviews/A4/adversary.md` at f5de904).
- 2026-11-29, the same rule, by the founder's decision. A slice passes the adversary review when no wrong implementation of class (a), a plausible careless mistake affecting inputs applications send, or class (b), one affecting only unrealistic inputs, passes. A class (c) variant, a deliberate and contrived edit, no longer fails a slice; the adversary lists each one in its report. Reason: over thirteen rounds on slices A2 to A4 and two on slice A6 the adversary reached a point where it found no (a) or (b) variant and could still always write another deliberate edit that accepts one more specific input, or that changes the one line wiring a random source, which no in-process test can refuse (`reviews/A4/adversary.md` at f599af3).

## Reviews

The agents are defined in `.claude/agents/`. Each writes a report under `reviews/<ID>/` whose first two lines are `Commit: <hash>` and `Verdict: pass` or `Verdict: fail`.

| Report | Agent | Question |
|---|---|---|
| `cold.md` | `cold-reviewer` | Does it behave as Go does, within the approved surface, with no failure hidden, and is each new or changed public item idiomatic Rust? |
| `fidelity.md` | `fidelity-reviewer` | Does every Go test for this behaviour have a Rust equivalent that asserts as much? |
| `adversary.md` | `test-adversary` | Can an incorrect implementation pass these tests? |

The cold reviewer checks each new or changed public row of `MAPPING.md`, and each new or changed public item, for Rust idiom (founder decisions 0 and 16, 2026-12-03; `PLAN.md` section 10): Go-style names or stutter; constructor functions where `Default`, `From` or a builder fits; sentinel values or a pair of a value and a `bool` where `Option`, `Result` or an enum fits; strings or integers where a newtype or an enum fits; standard traits left out (`Debug`, `Display`, `Error`, `Clone`, `PartialEq`, `Default`, `From`); a public type without `#[non_exhaustive]` where decision 19 asks for it (by default every error type, options or settings type, and kind or reason enum; a closed set or plain value type may be exhaustive only with the reason stated in its `MAPPING.md` row); and borrowing against owning in signatures. Go is the reference for behaviour, not for the shape of the API, so an item shaped as Go shapes it is a finding even when it matches Go's shape. A review of the whole public API for idiom is made once, apart from the slice reviews (decision 16).

The adversary has at most two rounds on a slice (founder decision, 2026-12-02): its first review and one confirm pass after the fixes. If a wrong implementation of class (a) or (b) still passes in the second round, its verdict is `capped`, not `fail`: each survivor becomes an entry in `TIDY.md` that names `reviews/<ID>/adversary.md`, its class and the test that would refuse it, and the slice may merge. Reason: on slices P4 and P5 each round closed one family of near inputs and the next round found another, at hours per round.

`scripts/review-check ID` is the review gate. It refuses unless all three reports pass (the adversary's may be `capped` from its second round, when `TIDY.md` names the report) and the commit each one names is the code being merged: nothing outside `reviews/` may differ between that commit and `HEAD`, except `TIDY.md` when the adversary's verdict is `capped`, so that its survivors can be entered after the review (founder decision 28). A fix made after a review therefore cannot be merged until the reviewer has looked again.

### Factoring review

At most five slices may merge between two factoring reviews; `scripts/review-check` counts them and refuses the sixth. The `factoring-reviewer` reads the whole workspace for duplication, modules doing two jobs, misleading names, dependencies pointing the wrong way, and thresholds that could be lowered. Findings that do not change public API are fixed at once as `refactor:` commits. The rest go to `TIDY.md` with a date, and public API changes go to the founder.

A factoring review is also run at once when a slice had to work around the existing structure. Tidying first and then making the change is the order; a prerequisite found in the middle of a slice becomes its own slice.

## What is not checked by a machine

- That a reviewer's `Verdict: pass` is deserved. The three reports are read by the lead, and the founder can read them in `reviews/`.
- That CI was green before `merge-slice` ran. The lead checks it; the script cannot.
- That `main` moves only through `merge-slice`. A direct push to `main` runs CI, which has no review gate. Branch protection with required checks is a repository setting the founder controls.
- What a merge commit changes beyond its two parents.
- Declarative code. `cargo mutants` makes no mutant for a `serde` attribute or a field's type, so for a slice that is mostly declarations the mutation gate passes having tested nothing. The test adversary is the check there: on slice A2 the mutation gate made no mutants and the adversary found ten wrong implementations the tests accepted.
- That no lint is relaxed except with `#[expect]`. The structure check refuses the text `allow(` on a line; it does not see `allow` and `(` on different lines, or `allow` passed to a macro as an identifier. A text search cannot be complete here. The cold reviewer reads for it.
- That a file named as a test file holds only tests, and that no test hides outside one behind a renamed attribute (`use core::prelude::v1::test as check;`).
- That the files under `golden/` are what the generator writes. The reviewers regenerate them and compare; the gate does not, because it has no Go checkout.
- That the ID given to `merge-slice` is the slice in the commits being merged.
- That a public item matches its approved row in `MAPPING.md`. The cold reviewer checks it by reading. Each crate has an integration test under `tests/` that uses only its public items, naming every field and every error variant, so an item it uses cannot stop being public or change shape unnoticed; the sixth adversary review of slices A2 to A4 showed that without it five such changes passed every test. A name made public at the crate root is a new line in the crate's `public-items.txt`, which the structure check forces and the cold reviewer reads against `MAPPING.md`. The check is a text search over `lib.rs` and is not complete. `public-surface.txt` records each line that declares something `pub`, so a field or method made public, or a changed type on such a line, changes that file. Known forms neither check sees: a trait implemented by a macro; a re-export written by a macro that is handed `pub` as a visibility, so that the text `pub use` is never written, when the item re-exported was already a recorded `pub` line (a new item's declaration is a new line of `public-surface.txt` and is seen, as is a public module declared beside a function of the same name); and a macro exported under an attribute spelled another way than `macro_export`. There may be others. A recorded snapshot of each crate's public API, compared in the gate, would catch both; it is the next addition to the factory.
- That a `refactor:` commit's change to a test file's imports leaves each test calling what it called before. A changed `use` line can bring in a different function or type of the same name, and the assertion then checks something else with no other line changed. The two counts of tests are text searches: a test module declared under another name from a source file (`#[path = "x_tests.rs"] mod checks;`), or a test made by an attribute the pattern does not recognise, is not counted.
- Test coverage as a number. The mutation gate is the stronger check on changed lines; a coverage threshold is not enforced.

## Defects found in the factory

The first cold review (2026-11-29, `reviews/A2/cold.md`) reviewed the factory with slice A2 and found eleven defects, eight of them reproduced: the test pre-build command always failed and the failure was ignored; `cfg_attr(..., allow(...))`, a crate without the workspace lints and several spellings of a test attribute passed the structure check; a `factory:` commit could change code; merge commits were not checked; the review gate read its two lines from anywhere in a report; any commit under `reviews/factoring` reset the slice count; the hooks checked the working tree and not what was committed. Each is fixed, and the bypasses the review used were run again and are now refused. The confirm pass (`reviews/A4/cold.md`) found five further gaps, of which four are closed: `allow(` after a block comment, a manifest whose `[lints]` table was inside a string, `docs:` and `refactor:` commits changing reference files or the gate's configuration, and a factoring report naming a commit that does not exist. The fifth, a test behind a renamed attribute, is listed above as not checked. A third pass found two more, now closed: `allow(` after a string literal holding `//`, and a `refactor:` commit lowering a lint in `[workspace.lints]` or adding a nested `clippy.toml`. The rule that a `factory:` commit changes nothing under `crates/` or `golden/` would refuse the first factory commit, `c5e3af9`, which created both; it was already pushed, so the rules apply to the commits after it.

The handover after the first parallel run (`HANDOVER.md`) recorded two faults in the mutation gate, now fixed. When `origin/main` was missing or did not yet hold the factory, the gate measured from `FACTORY_BASE` without saying so, and on the shared branch mutated over 350 functions in five minutes; `base_commit` now fails hard in that case, and CI no longer ignores a failed fetch of `main`. With `CARGO_TARGET_DIR` set, cargo-mutants' parallel copies built into one directory and one run reported a caught mutant as missed; the gate now unsets the variable.

The same handover recorded that `scripts/public-surface` did not record the methods of a `pub trait`, attributes other than a derive (`#[doc(hidden)]`, `#[non_exhaustive]`), enum variants, or a signature past its first line; the A7 adversary review found the first two. It now records each of them.

Landing slice A7 on top of A6 found two more. The rebase left two merge conflicts in `golden/gen/main.go`; nothing in the gate builds the Go generator, so the commit passed every check until the cold and fidelity reviews ran `scripts/gen-golden`. The structure check now refuses a conflict marker in any committed file outside `reviews/`. And `scripts/public-surface` ended a multi-line `pub use` at its `{`, so only its first line was recorded; a `use` now runs to its `;`.

## Records

- `PLAN.md`: scope, decisions, order of slices.
- `MAPPING.md`: each Go public item and its Rust form, with its approval.
- `LEDGER.md`: Go changes merged after a package was ported, and the slice that carries each into Rust.
- `DIVERGENCE.md`: where the Rust store design differs from Go's, and why.
- `TIDY.md`: factoring findings not yet fixed.
- `golden/`: files generated from the Go code. `scripts/gen-golden` regenerates the ones `golden/gen/main.go` writes and records the Go commit in `golden/SOURCE`. A table whose Go functions are private to their package cannot be written by that program; it is written by a Go test kept as `golden/gen/*_gen_test.go.txt`, run by hand with the commands in its header, and it names the Go commit it was generated from in `LEDGER.md`. `scripts/gen-golden` does not regenerate those tables and does not check them against `golden/SOURCE`.
- `reviews/`: the review reports.
