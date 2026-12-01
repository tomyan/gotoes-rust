Commit: 61aabeae4a02198a6af5a7191ea389be0c77939a
Verdict: pass

# Cold review of slice P4, confirm pass

Reviewed: `git diff 2ceec5e 61aabea` (the fix for the cold review of
32c2352), read against Go `gotoesdev/gotoes` at
9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

## What I ran

- `scripts/check full` at 61aabea, clean working tree: exit 0 ("full gate
  passed").
- The generator `golden/gen/postgres_records_gen_test.go.txt` at 61aabea, by
  the commands in its header, in a fresh copy of the Go worktree at 9bdd029
  (the worktree itself not edited), `DATABASE_URL` unset. The output equals
  the committed `golden/postgres_records.json` in every section
  (`go_version`, `constants`, `checkpoint_insert`, `quote_literal`,
  `go_quote`, `json_string`, `checkpoints`, `checkpoint_loads` (142),
  `internal_rows` (2,520)) except the 38 gap marker cases of kind "direct
  row" and "direct message"; there the only differences are the clock
  (`now`, and the times and ULIDs in the row and message), as the header
  says.

## Earlier findings

### 1. The checkpoint error's id is not quoted as Go quotes it, and the mapping said it was: resolved

The code is unchanged (`checkpoint.rs:11` still uses the P1
`go_quote::quote`), and the statement now says so. `MAPPING.md:348` now says
the text is Go's word for word up to the cause except that the id is quoted
by `go_quote::quote` (P1), which differs for an id holding a character
assigned after Unicode 15. `MAPPING.md:313` names the two callers
(`checkpoint::malformed_checkpoint`, `checkpoint::mismatched_checkpoint`)
and leaves the choice of `%q` to the founder. Both rows are `proposed`. This
was the fix I asked for: state the exception, and leave the choice to the
founder. The three new load cases (an id holding a quote and a backslash,
one holding `\x00\x7f `, one holding a tab and a line break) hold Go's
error text, and the gate compares Rust's text with it
(`checkpoint/tests.rs` `check_load`).

### 2. `PLAN.md` has no entry for slice P4: still open, does not block

This is unchanged: `PLAN.md` does not name P4. As before, P1 and P5 are
also missing, and the `MAPPING.md` rows say what remains for E3 and E4.

## The new commit

- The new generator inputs (`zzLoads`: dotless i and capital I with a dot
  in field names, ids Go quotes against payloads that do not decode,
  offsets -00:30, +00:30 and -00:00; `zzInternalRows`: namespace "System",
  aggregate types "Watermark" and "SYSTEM") are Go's output, as the
  regeneration above shows. The changed counts in the tests (52/21/65 loads,
  142 and 2,520 in `golden_tests.rs`, 75 internal rows, 52 and 65 decoder
  cases) follow from those inputs. No assertion is loosened: each is an
  exact count, and each went up.
- The new direct tests `a_dotless_i_or_a_capital_i_with_a_dot_does_not_match_an_i`
  (`checkpoint_decode/tests.rs:88`) and
  `a_negative_offset_under_an_hour_keeps_its_sign` (`go_time/tests.rs:132`)
  agree with the golden cases at sequences 136-138 and 142, which Go wrote.
- No source file outside the tests changed, and no public or crate-private
  signature changed.
- The commit message is true: the four families it lists are in the
  generator and the golden file, the two direct tests exist as it says, and
  `MAPPING.md` states the quoting as it says. It records the Go commit
  9bdd029.

## Findings

None that changes behaviour, public API or the truth of a statement.
