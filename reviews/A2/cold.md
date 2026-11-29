Commit: 826cc1b33b1c68309e2836b57e24a5a3af261099
Verdict: fail

Cold review of slice A2 (event model with the JSON form Go encodes) and of the
factory commit c5e3af9, which is in the same diff
(`git diff b9690d5 826cc1b`).

## What was checked, and how

- `scripts/check full` at 826cc1b: exit code 0 (9 tests, 1.4 s warm). See F1:
  one command inside the tests stage fails on every run and the stage still
  passes.
- Go reference: `/home/user/gotoes` is at efa2219; `git diff 9bdd029 HEAD` there
  is empty, so the tree is the one `golden/SOURCE` names.
- Reference files: `golden/gen/main.go` was run in a scratch clone of the Go
  checkout (not with `scripts/gen-golden`). Its `events.json` and
  `filter_contract.json` are byte-identical to the ones committed.
- Decoder and encoder differences were found by giving the same 35 inputs to
  the Rust types (a scratch clone of this repository) and to Go's
  `event.Event[json.RawMessage]` (go1.24.7). Every "Rust:" and "Go:" result
  below was observed, not inferred.
- Factory findings marked "observed" were reproduced in the scratch clone. The
  others are from reading and say so.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

Public surface: `Event`, `EventMetadata`, `Origin`, `ErasureConfig`, their
fields and types match the proposed rows of `MAPPING.md`. No `#[expect]` is
used. The Go test names in the test comments exist
(`event_test.go:158`, `erasure_test.go:10` and `:43`).

## Slice A2: findings

### A1. Decoding accepts times that Go refuses, and changes one of them (behaviour; fails the slice)

`crates/gotoes/src/event.rs:43` and `:77` use `time::serde::rfc3339`. Go's
`time.Time.UnmarshalJSON` (the decoder for `Created`, `event.go:46`, and
`ExpiresAt`, `event.go:23`) is stricter.

| `created` | Go | Rust |
|---|---|---|
| `2026-11-29t10:15:30z` | refused: cannot parse "t10:15:30z" as "T" | accepted |
| `2026-11-29 10:15:30Z` | refused | accepted |
| `2026-12-31T23:59:60Z` | refused: second out of range | accepted, and stored as `23:59:59.999999999Z` |
| `2026-11-29T10:15:30,5Z` | accepted (`.5`) | refused |

The third row is input accepted and then approximated: the event that is
encoded again has a different time from the one received. No row of
`MAPPING.md` covers any of the four, and no test covers them (the only
refusal test, `tests.rs:146`, uses `29/11/2026 10:15`).

### A2. Decoding refuses input Go accepts, beyond the approved row (decided by the slice)

The `MAPPING.md` row "decoding JSON with a field absent" covers an absent
field only. The slice also differs from Go in these, none of which has a row
or a test:

| Input | Go | Rust |
|---|---|---|
| `null` for `seq`, `owner`, `created`, `origin`, `metadata`, or the whole event | accepted, zero value | refused ("invalid type: null") |
| a key twice (`"seq":1,"seq":2`) | accepted, last wins | refused ("duplicate field `seq`") |
| a key in another case (`"Seq":1`) | accepted (Go matches keys without regard to case) | refused ("missing field `seq`") |
| a lone surrogate escape in a string (`"\ud800"`) | accepted, U+FFFD | refused |

Each may be the right choice for Rust, but it is the founder's to approve, and
the row should list them.

### A3. An absent `data` is accepted when the payload type is an `Option` (contradicts the approved row)

`event.rs:27`: `Event<Option<T>>` decodes JSON with no `data` key to
`data: None` (observed with `Event<Option<serde_json::Value>>`), because
serde's derive defaults an absent `Option` field. `Event` (raw) and
`Event<()>` refuse it. The row says a field absent is refused, and names only
`erasure` and `origin.agent` as exceptions.

### A4. Encoding differs from Go in ways `MAPPING.md` and the doc comment do not state

- Raw payload. Go compacts a `json.RawMessage` and escapes it when encoding:
  data received as ` { "a" :  1 , "b": "<&>" } ` is encoded by Go as
  `{"a":1,"b":"<&>"}`; Rust (`event.rs:23`, `Box<RawValue>`)
  writes the bytes as received, spaces included. The row "JSON string
  escaping" says byte equality holds for strings without five characters; it
  says nothing about white space in the payload, and its claim does not hold
  for a payload that contains them either. `event.rs:21` ("The JSON form is the
  one Go's `event.Event` encodes to") and the `EventMetadata` row ("byte for
  byte what Go encodes") are true only for payloads already in Go's compact
  form.
- An offset with seconds (`+01:00:30`): Go encodes `+01:00`; Rust returns an
  error ("offset_second component cannot be formatted"). An `OffsetDateTime`
  with such an offset is a value the public type admits.
- Same in both, checked: years outside 0..=9999 are an encoding error; `\b`,
  `\f`, U+0001 and U+007F are written the same; `+00:00` and `-00:00` decode
  and encode as `Z`; more than nine fraction digits are cut to nine; unknown
  keys are ignored; `1.0`, `1e2` and `"1"` are refused for `seq`.

### A5. The reference files use a payload type Go's public `Event` does not have (statement; for the founder)

`golden/gen/main.go:78` encodes `event.Event[json.RawMessage]`. The mapping
row maps `gotoes.Event`, which is `event.Event[any]`, to the Rust default.
Go's `Event[any]` does not keep the stored bytes: decoding and encoding
`[1,2.50,12345678901234567890,{"b":1,"a":2}]` gives
`[1,2.5,12345678901234567000,{"a":2,"b":1}]` (observed). The cases "data is
an array" (`2.50`) and "data is a number" therefore show behaviour of a Go
type that the row does not name. Keeping the bytes is probably what is
wanted; the row should say that this is a decision and not Go's behaviour.

### A6. The mutation gate makes no mutant for this slice (statement in FACTORY.md does not hold here)

Observed: `cargo mutants --workspace --no-shuffle --in-diff <the slice diff>`
prints "No mutants to filter" and exits 0; so does `--list` over the whole
workspace. `event.rs` has no function body, only derives and serde
attributes, which cargo-mutants does not change. `FACTORY.md:17` says "The
proof that the tests could fail is the mutation gate". For A2 it proves
nothing: removing `skip_serializing_if`, `default` or `with` is caught only if
a test happens to cover it. The gate should at least say that it made zero
mutants; whether zero should pass is a decision.

### A7. Statements ahead of the code (low)

- `crates/gotoes/src/lib.rs:1` and `crates/gotoes/Cargo.toml:4` say the crate
  holds "the event model, filters, query options and the store traits". It
  holds the event model.
- `lib.rs:3` says `MAPPING.md` "lists each Go item and its form here";
  `MAPPING.md:104` says "Every public item of the Go module". It lists the
  event model only.
- `Cargo.toml:14` enables the `time` feature `macros` for the library. Only
  `tests.rs` uses it (`datetime!`).

## Factory (c5e3af9): findings

### F1. The tests stage runs a command that always fails, and ignores it (observed)

`scripts/check:30`: `cargo nextest run --workspace --all-targets --no-run --quiet`
exits 2 with a usage error on cargo-nextest 0.9.152 (`--quiet` is not an
option there). `run_tests` is called from `if ! "$@"` in `stage`, where
`set -e` has no effect, so the function goes on to line 31 and the stage
reports ok. The usage text is in every run's output. Consequences:
- the tests are never built before the timed run, so "The test run has 30 s
  once the tests are built" (`check:27`) and "The whole run has 30 s after the
  build" (`FACTORY.md:47`) are false: a cold build counts against the 30 s;
- any failure of the first command in a stage function is hidden in the same
  way. `| tail -n 5` would hide it as well if the function ended there.

### F2. `#[allow]` passes the whole gate when written through `cfg_attr` (observed)

`scripts/structure-check:25` greps for `#!?\[allow\(`. This passes
`scripts/check full` with exit 0 after `cargo fmt`:

    #[cfg_attr(all(), allow(clippy::unwrap_used, clippy::allow_attributes,
                            clippy::allow_attributes_without_reason))]
    pub fn probe(x: Option<u8>) -> u8 { x.unwrap() }

The attribute silences `allow_attributes` on itself, so the clippy lint
(`Cargo.toml:41`) does not catch it either. "`#[allow]` is refused"
(`FACTORY.md:36`, `Cargo.toml:18`) is not enforced.

### F3. A crate without `[lints] workspace = true` is not linted (observed)

A new `crates/other` whose `Cargo.toml` has no `[lints]` table, with an
undocumented public function that prints and unwraps, passes structure and
clippy (exit 0). Nothing checks that each member inherits the workspace
lints, so every rule in `FACTORY.md:37-46` can be left behind by a new crate.

### F4. Tests outside test files are found only in two spellings (observed)

`scripts/structure-check:21` matches `#[test` and `#[tokio::test` at the start
of a line. `#[ test ]`, `#[core::prelude::v1::test]` and
`#[cfg_attr(test, test)]` in `lib.rs` passed the structure check and ran as
tests (12 instead of 9). By reading: `#[rstest]`, `#[test_case]`, `proptest!`
and similar are not matched either. A `refactor:` commit could then change a
test and pass the commit rules.

### F5. A `factory:` commit may change code and tests; a merge commit is not checked at all (observed)

- `scripts/commit-check:38-42` has no rule for `factory`. A commit with subject
  `factory: ...` that changed `crates/gotoes/src/event.rs` and
  `event/tests.rs` passed. The rules "slice must change a test" and "refactor
  must change no test" are avoided by choosing that subject. `FACTORY.md:57`
  shows the empty cell but does not say that it means "anything".
- `commit-check:28` uses `--no-merges`. A merge commit whose subject broke the
  pattern and which changed `event.rs` in the merge passed. `merge-slice:13`
  tells the author to merge main in, so merge commits are expected.
- By reading: a `slice` commit is satisfied by deleting a test file, or by
  changing only `golden/SOURCE` (`lib.sh:10` counts `golden/*` as tests). A
  `refactor:` or `tidy:` commit may change `.config/nextest.toml`,
  `.cargo/mutants.toml`, `clippy.toml`, `Cargo.toml` lints and `scripts/`,
  each of which can loosen a test or a check, and doc tests in source files.

### F6. `review-check` does not require the two lines to be the first two (observed)

`scripts/review-check:20-21` take the first line anywhere in the file that
matches. A report whose lines 1 to 3 were `Notes first.`, `Commit: 0000`,
`verdict: fail`, and whose body later held `Commit: <HEAD>` and
`Verdict: pass`, passed the gate. `FACTORY.md:70` and the header of the
script say "first two lines" / "begins".

### F7. Any commit under `reviews/factoring` resets the count of slices (observed)

`scripts/review-check:30` takes the last commit that touched
`reviews/factoring`. With seven slices since the base the gate refused
("8 slices"); after committing `reviews/factoring/x.md` containing
`Verdict: fail` it passed. The file's content, verdict and commit are not
read. (The factoring agent's report has no verdict line at all:
`.claude/agents/factoring-reviewer.md` asks only for `Commit:`.) Slices whose
commits carry another subject are not counted.

### F8. Nothing in the repository makes `main` move only through `merge-slice` (by reading)

`scripts/review-check` is run only by `merge-slice:15`; not by the pre-push
hook and not by CI. `git push origin HEAD:main` runs the deep gate (if the
hooks are installed) and no review gate. After such a push CI on `main` checks
nothing deep: `base_commit` (`lib.sh:19`) is then HEAD, so `commit-check`
has no commits and `mutation-gate:19` reports "no Rust source changed".
`FACTORY.md:86-91` ("What is not checked by a machine") does not list this,
nor that `golden/` matches what the generator writes (the gate cannot run
Go), nor that the ID given to `merge-slice` is the slice in the commits.

### F9. The hooks check the working tree, not what is committed or pushed (by reading)

`scripts/hooks/pre-commit` runs `scripts/check fast` on the working tree; a
fix left unstaged makes the gate pass for a commit that lacks it.
`scripts/hooks/pre-push` runs the deep gate on the checked-out HEAD and
working tree, whatever ref is pushed. `merge-slice:10` requires a clean
tree, so the last check before main is sound; "A red commit is never pushed:
the hooks refuse it" (`FACTORY.md:17`) is not.

### F10. `gen-golden` records the repository name without checking it, and can leave half a result (by reading, low)

`scripts/gen-golden:21` writes `repository: gotoesdev/gotoes` whatever the
checkout is, and line 13 records any commit, merged to `main` or not
(`CLAUDE.md`: "Port from merged `main` only"). If the generator fails after
writing `events.json` (line 19), the new file stays beside the old
`filter_contract.json` and the old `SOURCE`. The checkout used here is at
efa2219 while `SOURCE` says 9bdd029; the trees are equal, so the files are
right, but the script would have recorded efa2219.

### F11. Smaller points (by reading, low)

- `scripts/check:31` passes `--no-tests=pass`: a workspace with no test passes
  the tests stage.
- `.config/nextest.toml:9` defines a profile `ci` that nothing uses;
  `scripts/check` and CI run the default profile.
- `lib.sh:10`: any file under a directory named `tests/`, or named
  `*_tests.rs`, is a test file to the tooling whatever it contains: it gets
  the 500-line limit and satisfies the `slice` rule.
- `scripts/check:41-42`: `cargo doc` and `cargo deny` have no timeout; the
  other stages that can hang have one.

## Checked and found correct

- `stage` stops at the first failure and returns 1; unknown level exits 64;
  `fast` and `full` stop where the header says.
- Clippy does fail on `unwrap` in library code (observed, exit 101); the
  limits in `clippy.toml` are the ones in `FACTORY.md`'s table.
- `commit-check` with a message file checks the subject and exits non-zero on
  a bad one; the subject pattern matches the documented forms.
- `review-check` fails closed on a missing report, a missing or short hash, a
  verdict with trailing text, a commit not in the repository, and any
  difference outside `reviews/` between the reviewed commit and HEAD.
- `mutation-gate` passes cargo-mutants' exit code through; missed and
  timed-out mutants are non-zero there.
- `merge-slice` pushes without force, so `main` can only be fast-forwarded.
- `deny.toml` denies yanked crates, unknown registries and git sources;
  licences are an allow list.
