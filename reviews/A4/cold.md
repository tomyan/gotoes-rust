Commit: e7ad7e3a28f7edd39f064c71494706256e2d004f
Verdict: fail

Twelfth cold review, a confirm pass at e7ad7e3. I passed d5e3a29.

The new commit is tests only and every assertion in it agrees with Go or
with a recorded row. Checking it against Go showed one thing I had not seen
before: the `MAPPING.md` row on a repeated field describes Go inexactly
(R1). The text is not new and Rust's behaviour is not in question, but it is
a statement in `MAPPING.md` that is untrue of Go for two of the fields, and
the rule I have applied in every round is that such a statement fails. The
fix is one sentence.

## What changed since d5e3a29, outside `reviews/`

`git diff --stat d5e3a29 e7ad7e3 -- . ':!reviews'`: three files, 106 lines
added, 2 removed.

- `crates/gotoes/src/event.rs`: two lines, `#[cfg(test)] mod shape_tests;`.
- `crates/gotoes/src/event/shape_tests.rs`: new, 102 lines.
- `crates/gotoes/src/event/tests.rs`: `full_event` and `decode` made
  `pub(super)`.

No other library code changed. `public-surface.txt`, `public-items.txt`,
`scripts/`, `FACTORY.md`, `MAPPING.md` and `golden/` are unchanged
(`git diff --quiet` over them).

## What was checked, and how

- `scripts/check full` at e7ad7e3: exit 0, 104 tests. `scripts/commit-check`:
  exit 0.
- The table of `shape_tests.rs` (15 fields by 6 JSON types, 90 cases) and
  four of its repeated-field cases were given to Go's decoder
  (go1.24.7, `event.Event[json.RawMessage]`, checkout efa2219, tree equal to
  9bdd029).
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open finding

### R1. `MAPPING.md:21` says of a field written twice "Go takes the last"; for a field that is an object, Go merges (statement about Go)

Observed in Go, with `origin` written as
`{"actor":"user:42","agent":"cli/1.2"}` and then again as `{"actor":"u"}`:
the decoded origin is actor `u`, agent `cli/1.2`. Go decodes the second
object into the struct the first one filled, so a field the second omits
keeps the first's value. Taking the last would give an empty agent. For
`seq`, `actor` and `data` written twice Go does take the last (observed: 7,
`user:43`, `1`). The same merging was observed for the other two object
fields: `erasure` written with an expiry and then as `{}` keeps the expiry,
and `metadata` written as `{"seq":1,"id":"a"}` and then as `{"seq":2}`
decodes to seq 2 with id `a`.

Rust refuses a repeated field at every level (tested at
`shape_tests.rs:76-102`), so nothing about the port changes. The row records
a difference from Go for the founder to approve, and its description of Go
should be exact: for example "Go takes the last; when the field is an
object, it decodes the second into the first, so fields the second omits
keep the first's values."

I passed this row in earlier rounds without testing a repeated object
field; the new test's `origin` case is what led me to try it.

## The new tests against Go

### A JSON type a field does not take (`shape_tests.rs:32-64`)

Of the 90 cases, Go and the table agree on 87: every case where a field is
given a string, an integer, a fraction, a boolean or an array of a type it
does not take is refused by both; the types the table lists as taken
(an integer for `seq`, a string for the seven text fields, an object for
`erasure`) are accepted by both; a fraction (`7.0`) for `seq` is refused by
both; a string that is not a time is refused by both for `created` and
`expires_at`.

The three where they differ are an empty object `{}` for the event, for
`metadata` and for `origin`. Go accepts each, leaving every field at its
zero value; Rust refuses, because the fields are absent. That is the
recorded row "decoding JSON with a field absent or `null`" (`MAPPING.md:18`,
proposed). `erasure` takes `{}` in both, since `expires_at` may be absent.

The array cases are the row "decoding a JSON array where an object is
expected", where Go refuses too.

### A field written twice (`shape_tests.rs:66-102`)

Eight fields at four levels (`data`; `seq` and `id`; `actor` and `agent`;
`expires_at`; `erasure` and `origin`), each refused with "duplicate field"
and the field's name. Go accepts each. That is the recorded row
"decoding JSON with a field written twice: refused, naming the field"
(`MAPPING.md:21`, proposed), and the test holds the port to its words. What
the row says of Go is R1.

### The file's own statements

`shape_tests.rs:1-2`, `:9-10`, `:17`, `:29-31` and `:66-67` say what the code
does: the complete event has an erasure with an expiry so that every field
is present; six values, one of each JSON type other than `null`; the raw
payload is left out of the table because it takes any type.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding. The low note on the
docstring of `scripts/public-surface` from the last review stands.
