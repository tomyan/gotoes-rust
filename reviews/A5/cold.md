Commit: 474246006a5f66272b5f7dc1ef66859e8fc4e04e
Verdict: fail

Cold review of slice A5 (idempotency classification and JSON equality).
Base e7ad7e3a28f7edd39f064c71494706256e2d004f, Go reference gotoesdev/gotoes
9bdd029 (`internal/store/idempotency.go`), Go 1.24.7.

The verdict is fail because of two statements that are not true of this
commit (findings 1 and 2). No difference in behaviour from Go was found, and
no difference in public surface from `MAPPING.md`.

## Findings

1. `crates/gotoes/src/idempotency.rs:68-71`, rustdoc of the public
   `equal_json`. It says: "A number whose exponent Go's `math/big` refuses (a
   power of ten beyond a million either way, or an exponent that does not fit
   64 bits) is equal only to a number written with the same characters."
   That is not true of a number whose mantissa is zero: `0e1000001` has a
   power of ten beyond a million and equals `0`, `0.0` and `0E5`
   (`number.rs:97-103` returns zero before the limit is checked, as
   `big.Rat.SetString` does; `tests.rs:176` asserts it). The limit also
   applies to the exponent less the count of digits after the point, not to
   the exponent as written (`1.0e1000001` is not refused). The row in
   `MAPPING.md` and the comments in `number.rs` state both points
   correctly; the public documentation does not.

2. `MAPPING.md:54` (row "`LatestN` comment "max 100""), a row from before
   this slice that this commit leaves standing: "whether a store caps or
   refuses a larger value is settled with the stores (slice A5)". Slice A5
   is this commit, it holds no store, and it does not settle that question.
   The slice named is wrong as of this commit.

## What was checked and held

- `scripts/check full`, run by me with the target directory given: exit 0
  (129 tests).
- Golden files: `golden/gen/main.go` copied into a fresh clone of the Go
  repository at 9bdd029 and run into an empty directory. All seven files it
  wrote are byte-for-byte the committed ones (`events`, `filter_contract`,
  `idempotency`, `json_equality`, `json_equality_deep`, `query_options`,
  `times`).
- Differential run, Go `store.EqualJSON` against `gotoes::equal_json`
  (release build of a scratch copy of this commit). For each pair (a, b)
  four answers were compared: (a, b), (b, a), (a, a), (b, b).
  **20 166 755 pairs, 0 differences.** Go found 542 896 of them
  equal, so the equal branch was exercised as well as the refusals.
  - Random part, four seeds, 4 780 936 pairs: random values rendered twice
    in different notations (key order, repeated keys with dropped values,
    white space of all four kinds, numbers with the point moved, zeros
    added, `e`/`E`, signs and zero-padded exponents, digit strings up to 60
    long, strings with every short escape, `\u` in both cases, surrogate
    pairs, raw invalid bytes and lone surrogates for U+FFFD); unrelated
    values; single-byte replacements, deletions and insertions, once and
    twice; every truncation of a document, from both ends; independent
    draws of small numbers; numbers around the limits of
    `big.Rat.SetString` (powers 999996 to 1000004 with 0 to 4 fraction
    digits, exponents around 2^63, 2^64 and longer, zero mantissas);
    strings built from 41 fragments of valid, truncated, overlong and
    surrogate UTF-8 and of paired and unpaired surrogate escapes, also as
    object keys that collide after replacement; short random byte strings.
  - Depth, in each seed: 9998, 9999, 10000, 10001, 10002 and 20000 levels
    of arrays, of objects and of the two alternating, with seven leaves,
    complete, truncated, with trailing data and unclosed.
  - Exhaustive part, 15 385 819 pairs: every text of up to 5 bytes over
    ``[]{},:"\ 01-.eE+`` and line feed; every text of up to 7 bytes over
    `01-+.eE`, each also against eight numbers; every string body of up to
    6 bytes over ``\ud8c0"``, 0xFF and `a`, each also against six strings;
    every text of up to 5 bytes over the letters of `true false null` and
    space; every object body of up to 6 bytes over `"a:1,{}`; every string
    body of up to 4 bytes over eleven UTF-8 lead and continuation bytes,
    each against seven strings.
- Panics and the stack: none in any of the runs above. On a thread with a
  64 KiB stack: 20 MB of `[`, 20 MB of `{"a":`, 10000 levels of arrays and
  of objects, read, compared and dropped without overflow. The document is
  a flat list of nodes, so dropping it does not recurse either.
- Time, release build, each text compared with itself or an equal one:
  4 million `[[]]` in an array 1.7 s; 4 million numbers 1.2 s; 1 million
  distinct keys 0.9 s; 2 million repeats of one key 1.1 s; a 20 MB digit
  string 0.08 s; a 20 MB exponent 0.03 s; 20 MB of invalid bytes in a
  string 0.28 s; 40 MB of white space 0.04 s. All linear, or n log n for
  object keys. Go is the slower side on long numbers and on exponents near
  a million.
- Reading the code against Go: trailing data and a second value are
  refused as Go's second `Decode` refuses them; the depth limit is at the
  same count as `maxNestingDepth`; `exact` follows `SetString`'s order
  (exponent that does not fit an `int64`, then zero, then the limit on the
  exponent less the fraction digits), and the wrap-around Go has for an
  exponent near the smallest `int64` lands on a refusal on both sides; a
  number Go parses never equals one it refuses, on both sides; object
  equality by equal key sets is Go's equal length and every left key
  present.
- Public surface: `equal_json`, `idempotency_conflict_reason` and
  `IdempotencyConflictReason` with `Debug`, `Clone`, `PartialEq`, `Eq` and
  `Display`, as the rows of `MAPPING.md` say; `public-items.txt` and
  `public-surface.txt` agree (the gate's structure stage compares them).
  Every rule of `equal_json` that is not plain from Go's signature has a
  "proposed" row. No `#[expect]` or `#[allow]` in the diff.
- Counts stated: 629 and 26 texts, 1615 and 25 equal pairs, 14 cases: as
  the golden files hold.

## Not verifiable from the repository

- "Reported as a Go finding" in three of the new rows: the repository
  holds no record of where Go findings are reported, as with the same
  words in earlier rows.
