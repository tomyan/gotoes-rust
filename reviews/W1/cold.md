Commit: 7103c526ed1169c4d174c8825164d581fead9720
Verdict: pass

Third confirm cold review of slice W1 (`gotoes-protocol`).
- The fix: 7103c52 on 677519f. It changes only documentation.
- The earlier cold review judged the whole slice at 677519f. This review repeats that only where 7103c52 touches it.
- References: `PLAN.md` section 7 phase B; `PROTOCOL.md` at gotoes-meta 095fe02.

`scripts/check full` at 7103c52 exits 0 ("full gate passed"), with 769 tests run and 769 passed. That is the same count as at 677519f.

## Scope of the change

`git diff 677519f..7103c52 -- . ':!reviews'` touches only two files:
- `MAPPING.md`: 2 lines.
- `TIDY.md`: 7 lines.

Nothing changes in the source, the tests, the golden files, `public-items.txt`, `public-surface.txt`, `clippy.toml` or `scripts/`. The only commit between the two is a5dad3e, and it touches only `reviews/`.

## Earlier findings

### A, B, C

These were fixed at 677519f. 7103c52 does not touch the code or the text they concern.

### D. TIDY.md said that `gotoes::Event` accepts `metadata.seq` written twice

Fixed.
- `TIDY.md:77` now lists two points and withdraws the third.
- The withdrawal says the claim came from the fidelity review at `8c0e026`. That is true: it is N8 of `reviews/W1/fidelity.md` as added in 78b0af5, whose first line is `Commit: 8c0e0262...`.
- It also says the cold review at `677519f` found the claim false, as area A says. That is also true: see finding D of that review, and the §8 row, "refuses a field written twice".
- The two items that remain are unchanged in substance. The 677519f review checked both and found them true.
- The commit message says that the message of 677519f repeated the claim and lost the backslashes of its escapes. Both statements are accurate.

## Statements 7103c52 adds, checked

- **`MAPPING.md:372`, §8 row: "slice B1 for the event lines of a historical query (section 6)".** True.
  - `PLAN.md` phase B.1 is "server append and historical query; client for both".
  - `PROTOCOL.md` (095fe02) section 6 is the historical query. Its response lines `{"event":...}` are "an event object (section 8)".
  - B4 (`GetEventBySeq` among others) and B3 (the stream route) are as phase B gives them.
- **`MAPPING.md:398`, open point 14: "slices B1, B4 and B3 do".** Consistent with the §8 row, to which it refers.
- **`MAPPING.md:398`: "A server answers `internal` rather than issue a sequence above 2^53 - 1 (section 2) from slice B1, the first server append, in every route that returns a sequence, the batch append of B4 among them".** True.
  - `PROTOCOL.md` section 2, "Sequences", gives the rule for success responses generally, not for one route.
  - B1 holds the first server append, and B4 holds the batch.
- **Public surface.** No public item changes. Both rows keep their status as `proposed`.

## Note, not a finding

`MAPPING.md:398` opens with "The event object of `GET /v1/events/{seq}` and of a stream". It then names B1, which decodes event objects for neither, and points to the §8 row for which slice does what.
- The historical query's response is itself a stream of lines: section 6 says "a client's `QueryEvents` ... returns a stream over this response".
- The §8 row it points to is exact.

So the sentence is loose but not false. Adding "of a historical query" to its subject would make it complete.
