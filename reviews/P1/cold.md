Commit: 0271e8f16c5e91f638d1963c1b68b14dd2598355
Verdict: fail

# Cold review, slice P1 (table names and the schema's SQL text), first pass at 0271e8f

Base 53cf194 (P2's reviewed head). Go reference gotoesdev/gotoes at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (golden/SOURCE): postgresstore
`table_name.go`, `schema.go`, `notification_channel.go`, and the tests
`table_name_test.go` and `table_name_internal_test.go`.

## What I ran

- `scripts/check full` at 0271e8f, CARGO_TARGET_DIR unset: exit 0
  ("full gate passed"; 431 tests run, 431 passed).
  `cargo test -p gotoes-postgres --test names_and_schema`: 42 passed.
- The hand-run generator, with the commands in the header of
  `golden/gen/postgres_names_gen_test.go.txt`, in a scratch worktree of the
  Go repository at 9bdd029 (go1.24.7). The output is byte-identical to the
  committed `golden/postgres_names.json`.
- Go's `strconv.QuoteRune` against the slice's `go_quote` code for every
  Unicode scalar value (1,112,064). They differ on exactly 10,615. In each
  of these Go writes an escape and Rust prints the character. All 10,615
  are characters that Unicode 15.0 does not assign: 9,988 are unassigned in
  Python's Unicode 15.1 tables and the other 627 are the ones that 15.1
  added. This confirms the figure in the `%q` row of `MAPPING.md`.
- The diff 0271e8f^..0271e8f against the original slice commit f0297ef
  (branch ccr-db1906cb-kak5qg). They differ only in hunk offsets and
  context lines in `LEDGER.md`, `MAPPING.md` and `public-surface.txt`, so
  nothing from another slice came across. The 14 files are P1's own.

## Findings

1. `crates/gotoes-postgres/tests/names_and_schema/go_quote_tests.rs:1-4`
   says: "the expected texts here were written by Go, in
   `golden/postgres_names.json`, and are repeated". For many of the
   assertions this is not true:
   - `golden/postgres_names.json` has no `QuoteRune` text for any character
     outside ASCII. Its only character forms are `byte_descriptions`, for
     the bytes 0x00 to 0x7F. Yet the file asserts `quote_char` for
     characters outside ASCII at `:71`, `:86` and `:96`.
   - The golden file holds no `\u0080` and no `￿` anywhere (`:55`,
     `:65`).
   - It does not hold the strings `"my events ~"` (`:12`) or
     `"evénements 日本語 😀 €"` (`:14-15`).

   I checked by searching the golden's `quoted`, `error` and
   `byte_descriptions` fields. The expected values themselves are correct:
   my run of Go's `strconv.QuoteRune` gives the same text for each
   character in these tests. Only the statement of where they came from is
   false. Either give the tests' actual source (the texts follow Go's
   rules, and the cases in the golden are a subset of them), or limit the
   file to texts that are in the golden.

## Checked and found right

- `validate_table_name`, `check_characters`, `is_identifier_byte` and
  `check_derived_name_length` (`table_name.rs:83-136`) follow Go's
  `table_name.go:25-79`: the same order, the same 1-based byte position,
  the same choice of message for position 1, and lengths in bytes. The
  three `Display` texts (`table_name.rs:39-74`) match Go's
  `table_name.go:27,46-49,77-78` word for word, as the golden test confirms
  for all 417 names.
- `describe_byte` matches Go's `%q` of a byte below 0x80 and `%#x` above
  it, for all 256 values.
- `longest_derived_identifier` (`table_name.rs:154-160`): walking in
  reverse with `max_by_key` returns the first of the greatest length, as
  Go's strict `>` does (`table_name.go:95-103`). With the present schema
  there is no tie (handover finding 10).
- `create_table_sql` (`schema.rs:136-153`) builds the same text as Go's
  `schema.go:82-99`. The join form differs from Go's per-line separators
  but gives the same text whenever there is at least one constraint, which
  the constant array guarantees. The golden test confirms byte equality for
  163 names.
- The schema constants and their field order match `schema.go:42-74`.
  Rust leaves out the `"d"` (BY DEFAULT) value that Go mentions only in a
  comment. Neither language uses it.
- Item 4 (hidden failures): `unwrap_or_default` at `table_name.rs:159`
  cannot fire, because `EVENT_INDEXES` is a non-empty constant. Go would
  return `""` in the same case. The slice has no waits. A name that is not
  UTF-8 cannot be a `&str`. This is recorded as "left out".
- Item 3 (rows against `MAPPING.md`): every item in the section's rows
  exists with the stated name, signature and visibility. All are
  `pub(crate)`. The crate root re-exports nothing, `public-items.txt` is
  unchanged (still one empty line, from P3), and the three new lines of
  `public-surface.txt` are the derive and the two impls of the
  crate-private `TableNameError`. The private helpers `text`, `column` and
  `index` in `schema.rs` are private and need no row.
- The ported Go tests (`table_name_tests.rs`) cover every case of
  `TestTableName_*` except "not UTF-8", which is recorded, and both tests
  in `table_name_internal_test.go`. Each names its Go test.
- `LEDGER.md` records 9bdd029 for the hand-run table, as `FACTORY.md:121`
  requires.

## Item 5: the `#[expect(dead_code)]` form in `lib.rs:29-34`

This is not a defect. The reason, "used by the store, which later slices
add", is true: nothing in the crate reaches these modules. The expectation
is met in every build. No test inside the crate uses the modules, so the
lint fires in both the library build and the crate's unit-test build, and
the gate passes. It also removes itself: when the store uses a module, the
expectation is no longer met and the build fails until the attribute is
removed.

What this form costs is the test layout. The tests sit in
`tests/names_and_schema/`, and `main.rs:11-16` compiles the three source
files a second time by `#[path]`, as a separate crate. `main.rs:1-9`
states this accurately. Mutants in the source files are still seen,
because the test target compiles the same files.

P2 and P3 use `cfg_attr(not(test), expect(...))` instead, and keep their
tests beside the code. Having two forms in one `lib.rs` is a factoring
inconsistency (factoring review 2026-12-01, question (3) and finding 22).
It is not a correctness defect. Choosing one is for the founder (handover
finding 1).

## Observations (not defects, recorded in proposed rows)

1. `%q` follows each toolchain's Unicode version. For a refused name that
   contains one of the 10,615 characters above, the error text differs
   from Go's. This differs from Go's behaviour, and the `%q` row
   (proposed) and handover finding 6 state it accurately. Approving it is
   for the founder.
2. `TableNameError` is a typed enum where Go returns untyped errors. Its
   `Display` text is Go's. The row is proposed.
3. The commit message says the red stage had "41 tests". The target now
   has 42. The message describes the red stage, so I cannot show it is
   wrong.
