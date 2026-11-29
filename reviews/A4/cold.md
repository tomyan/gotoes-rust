Commit: 42dfd39ef1ca60bd3d82f6de40050c55a8879148
Verdict: pass

Cold review, confirm pass on the commit that lands slices A2 to A4. I passed
f599af3. No finding is open.

## What changed since f599af3, outside `reviews/`

`git diff --stat f599af3 42dfd39 -- . ':!reviews'`: two files, 16 lines
added, 6 removed.

- `.claude/agents/test-adversary.md`: the pass rule.
- `FACTORY.md:70`: one new entry under "Raising a limit".

Nothing under `crates/`, `golden/` or `scripts/` changed, and `MAPPING.md` is
unchanged, so the review of f599af3 stands for the code, the reference files
and the gate.

## What was checked, and how

- `scripts/check full` in the landing work tree at 42dfd39, with its own
  target directory: exit 0, 105 tests. `scripts/commit-check` there: exit 0.
- The two changed texts were read against each other, against the rest of
  `FACTORY.md`, and against the adversary reports they cite.
- No file was changed except this one.

## The two changed texts

They agree with each other.

- Pass rule. The agent file: "Pass when no wrong implementation of class (a)
  or (b) passed. Fail when one did". `FACTORY.md:70`: "A slice passes the
  adversary review when no wrong implementation of class (a) ... or class
  (b) ... passes." The same.
- Class (c). The agent file: a class (c) variant "does not fail the slice",
  and every one is listed in the report under its own heading. `FACTORY.md`:
  "no longer fails a slice; the adversary lists each one in its report."
  The same. The agent file also says when a variant may be classed (c)
  (only when writing it takes intent; an unintended mistake is (a) or (b)
  "however unlikely its inputs"), which narrows the exception and
  contradicts nothing in `FACTORY.md`.
- The classes. (a), (b) and (c) are defined in the agent file as before;
  the entry's short descriptions of them match.
- The bounds exception of the earlier entry (`FACTORY.md:69`) is kept in the
  agent file ("The same holds for a variant whose only fault is a bound ...
  provided a test covers a range of sizes").

They say nothing untrue of this commit that I can check:

- "over thirteen rounds on slices A2 to A4": the adversary report on
  f599af3 (at 70acd17) is headed "thirteenth round".
- "and two on slice A6": the repository holds two adversary reports on A6
  (commits 6727a25 and 7c15d6a, on the A6 branch; `reviews/A6` is not in
  this commit's tree).
- "it found no (a) or (b) variant and could still always write another
  deliberate edit that accepts one more specific input": the thirteenth-round
  A4 report says so (no (a) or (b) passed; f1 and f2 are examples of "one
  more accepted input", and another always exists). "or that changes the one
  line wiring a random source, which no in-process test can refuse": the
  second-round A6 report says so (N3, N4b, N2).
- The change is recorded under "Raising a limit" with its date and reason,
  as that section requires.

"By the founder's decision of 2026-11-29" is stated in both texts. I cannot
check that from the repository; I have it only from the coordinator's
message, and I record it as such.

## Low notes, not findings

- The entry's citation, "`reviews/A4/adversary.md` at f599af3", supports the
  half of the reason about one more accepted input. The half about the
  random source comes from the A6 report at 55919d5, which the entry does
  not cite.
- The earlier entry (`FACTORY.md:69`) ends "Every other surviving wrong
  implementation still fails it, whatever its class." The new entry
  supersedes that sentence. The section is a dated record and the two
  entries read in order say what happened; a reader who stops at the first
  would be misled.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
