Commit: f599af3dae74907e4470c46695df016bf6da28a6
Verdict: pass

Thirteenth cold review, a confirm pass at f599af3 on finding R1 of the
review of e7ad7e3.

R1 is fixed. I have no finding that changes behaviour, public API or the
truth of a statement.

## What changed since e7ad7e3, outside `reviews/`

`git diff --stat e7ad7e3 f599af3 -- . ':!reviews'`: five files, 68 lines
added, 4 removed.

- `MAPPING.md:21`: the note of the row on a field written twice.
- `crates/gotoes/src/event/shape_tests.rs`: a second string in the type
  table, and a new test of field names in other spellings.
- `crates/gotoes/src/rfc3339/tests.rs`: the pinned number of cases, 46 to 48.
- `golden/gen/main.go` and `golden/times.json`: two inputs, `1795947330` and
  `0`.

No library code, script, `FACTORY.md`, `public-surface.txt` or
`public-items.txt` changed (`git diff --quiet` over them).

## What was checked, and how

- `scripts/check full` at f599af3: exit 0, 105 tests. `scripts/commit-check`:
  exit 0.
- `golden/gen/main.go` run in a scratch clone of the Go checkout (efa2219,
  tree equal to 9bdd029, the commit in `golden/SOURCE`): all four reference
  files, `times.json` among them, are byte-identical to the committed ones.
- Ten inputs of the new tests were given to Go's decoder (go1.24.7,
  `event.Event[json.RawMessage]`).
- Nothing in `/home/user/gotoes-rust` was changed except this file. The
  other work trees were not touched.

## Confirm pass on R1

`MAPPING.md:21` now reads: "Go takes the last; when the field is an object,
it decodes the second into the first, so fields the second omits keep the
first's values." That is what Go was observed to do at e7ad7e3: `seq`,
`actor` and `data` written twice take the last value, and `origin`,
`erasure` and `metadata` written twice keep from the first whatever the
second omits. Go's code is unchanged since then. Fixed.

## The new tests against Go

- `shape_tests.rs:17-29`, a string of digits (`"1795947330"`) in the type
  table, counted as a string. For the seven text fields it is accepted, as
  any string is, in both. For `seq` it is refused: Go refuses a string for
  an `int64` (observed). For `created` and `expires_at` it is refused: Go's
  time decoder refuses it (observed, and `golden/times.json` now records
  `1795947330` and `0` as not accepted). For `metadata`, `origin`, `erasure`
  and the event it is refused, as Go refuses a string for a struct
  (observed for `origin`).
- `shape_tests.rs:106-156`, each required field under its capitalised
  spelling and, where the name has an underscore, its camel-case spelling:
  refused with "missing field" and the field's own name. Go differs in both,
  and both differences are recorded rows:
  - capitalised (`"Seq"`, `"Schema_type"`, `"Metadata"`): Go matches the
    field and decodes it (observed). Row "decoding JSON whose field names
    differ in case" (`MAPPING.md:22`): not matched here, so the field is
    absent and refused.
  - camel case (`"schemaType"`, `"aggregateId"`): Go does not match it
    either, and leaves the field at its zero value (observed: the schema
    type and the aggregate ID come out empty). Row "decoding JSON with a
    field absent or `null`" (`MAPPING.md:18`): refused here, and the absent
    field is named, which is what the test asserts.
- `rfc3339/tests.rs:36`: 48 is the number of cases in `golden/times.json`.
  The existing tests over that file hold `parse` to Go's answer for the two
  new strings: refused.
- The comments in the changed test code say what it does.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding. The low note on the
docstring of `scripts/public-surface` from the review of d5e3a29 stands.
