Commit: e96afa7e37d114544b00186e2a001fa040526e94
Verdict: pass

Confirm pass of the cold review of slice P3 (the SQL text of the PostgreSQL
append statement), base 70acd17f9dfe228262cb94f9247f354d32679c90, Go reference
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The earlier report was at
e1ee89e342cd5f37364247098921372e3cf1f245, verdict pass. Since then the slice
changed one file, `crates/gotoes-postgres/src/append_statement_sql/tests.rs`.
No finding fails the review.

## What was run

- `scripts/check full` with HEAD at e96afa7 and a clean working tree: exit
  code 0 ("full gate passed").
- `git diff --quiet e1ee89e e96afa7` over
  `crates/gotoes-postgres/src/append_statement_sql.rs`,
  `golden/postgres_append.json`, `golden/gen/postgres_append_gen_test.go.txt`
  and `crates/gotoes-postgres/Cargo.toml`: exit 0, so the library code, the
  golden file and its generator are those of the earlier review. `PLAN.md` is
  also unchanged. `FACTORY.md`, `MAPPING.md`, `LEDGER.md` and `lib.rs` changed
  between the two commits only in parts of other slices (P1, S1); the P3
  section of `MAPPING.md` (lines 82-95) is unchanged.
- The golden file was regenerated as the generator's header says, in the Go
  checkout at 9bdd029 with `/usr/local/go/bin/go`, written to a temporary
  path: `go test` exit 0, `cmp` against `golden/postgres_append.json` exit 0
  (byte-identical, 58 cases). The copied test file was removed; `git status`
  of the Go checkout is empty afterwards.
- Not run: `scripts/check deep` and the mutation gate.

## The library code, read again against Go

Read again in full although it has not changed, with the same result as
before:

- `statement_sql` (`append_statement_sql.rs:177-208`) against the format
  string of `buildAppendStatement` (`postgresstore/append_statement_sql.go:62-91`):
  same lines, same tabs, leading newline, no trailing newline, the table at
  Go's two places and the sequence name at its one. Held byte for byte by the
  golden test over 58 cases Go wrote.
- `input_row` (`.rs:130-147`) against `inputRow` (`.go:95-102`): the position,
  ten new parameters in the order of Go's `s.arg` calls, `$1::timestamptz` in
  the fourth place, `::text` on the data and `::timestamptz` on the erasure
  expiry.
- `patch_expression` (`.rs:153-162`) against `patchExpression`
  (`.go:106-113`); a `WHEN` only for an event with markers (`.go:54`,
  `.rs:107`); `data_expression` (`.rs:168-173`) against `.go:58-61`; rows
  joined with `",\n"` (`.go:91`, `.rs:114`).
- The two names are arguments of `format!`, as they are arguments of
  `Sprintf` in Go; neither language quotes, checks or rewrites them here.
- No failure can occur in either language's builder; there is no wait, no
  `allow`, no `unwrap`, `expect` call or panic in the library file, and no
  option that exists for tests. `lib.rs:5-11`: the reason on the `dead_code`
  expectation holds (the gate passes in both builds, and nothing but the
  tests calls the module).
- Public surface: `public-items.txt` is one empty line; every item of the
  module is `pub(crate)` or private, and matches its row in `MAPPING.md:88-92`.
  All rows are `proposed`; the rule on public items does not apply to
  internal items.

## The change since e1ee89e: `tests.rs`

Each new statement in the file was checked against the code and against Go.

- `tests.rs:335-345`, `text_with_names_substituted`: does what its comment
  says. It asserts that the plain text holds `TABLE` twice and `SEQUENCE`
  once, so the replacement cannot touch other text; no sequence name used in
  the tests holds `TABLE`, so replacing the sequence first and the table
  second gives the intended text.
- `tests.rs:347-351`: the string holds U+0000 to U+007F in order and then
  eight characters outside ASCII, as the comment says.
- `tests.rs:353-377`: the comment ("Go checks the table name when the store
  is built (validateTableName); its builder, like this one, writes both names
  as given") is true of Go: `.go:91` passes both names to `%s`.
- `tests.rs:379-407`, empty names: Go's `Sprintf` writes nothing for an empty
  string, and so does `format!`; the three asserted fragments are what
  `.go:68`, `.go:72` and `.go:79` give with empty names.
- `tests.rs:409-433`: "Go refuses these before it builds" is true. The shape
  is event 1 with positions 2, 3, 9 and 1; `internal/store/prepare_batch_event.go:27`
  refuses every `batchIndex >= position`, so all four. The numbers were
  worked out by hand: 1 + 10 + 10 puts event 1's markers at `$22` to `$25`,
  labels 20 to 25 are `origin_agent:1`, four markers and `id:2`, and the
  total is 1 + 30 + 4 = 35.
- `tests.rs:435-445`: asserts what its name says.
- The commit message says the adversary found "ten more wrong
  implementations", "four of class (b)" and "six contrived", and names v26 to
  v34 and v37. `reviews/P3/adversary.md` at e1ee89e says 10 survive, 4 of
  class (b) and 6 of class (c), and those are the ten variants it lists. The
  message's "no library code changed" is true (see above). Whether the new
  tests refuse those variants is the adversary's question, not checked here.

## The earlier findings

1. Fixed at e1ee89e, still so: `FACTORY.md:114` names
   `golden/postgres_append.json` as written by a generator run by hand.
2. Fixed at e1ee89e, still so: `PLAN.md:150` holds slice P3 and says what
   remains of E.2; `MAPPING.md:95` records the Go tests the remainder owes.
3. to 5. Did not fail; unchanged.

## Notes that do not fail the review

A. Carried over, and now wider. `FACTORY.md:114` says "`scripts/gen-golden`
   regenerates them" and names two exceptions. `golden/postgres_query.json`
   (slice P2; its generator's header says "scripts/gen-golden does not run
   it") is not named in `FACTORY.md` (`grep -c 'postgres_query\|postgres_names' FACTORY.md`
   is 0). `golden/postgres_names.json` (slice P1) is not named either; I did
   not check how it is generated. Neither is this slice's file.

B. Carried over. `golden/gen/postgres_append_gen_test.go.txt:248-250` says
   `validateTableName` refuses "both of the second pair"; Go never gives
   `validateTableName` a sequence name. The conclusion (these names are never
   run in Go) holds because both table names are refused.

C. Carried over. `GoldenCase` (`tests.rs:13-22`) does not read the
   generator's `origin_agent` field; the generator itself stops if the text or
   the argument count changes with the optional values.

D. Carried over, for the lead. Go `main` has moved two commits past 9bdd029
   (d9c89c7, the merge `PLAN.md:137` makes the prerequisite of phase E).
   `PLAN.md:3` still says `main` is at 9bdd029 and `LEDGER.md` has no entry
   for the two commits. The earlier report found that they do not touch the
   files this slice is ported from; that was not checked again on this pass,
   because the Go checkout is at 9bdd029 and shallow.

E. The names with every ASCII character, the empty names and the positions in
   `tests.rs:353-433` are compared with what the Rust function writes for
   plain names, or with text written by hand, not with text Go wrote: the
   golden file holds two pairs of names and was not extended. I read
   `.go:62-91` and `.go:109-110` and Go writes the same (`%s` and `%d` of the
   values given), so nothing the tests assert is untrue of Go.
