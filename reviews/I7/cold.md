Commit: 0273e81ae0397df4fa4bb0b561546f6c3454a9e0
Verdict: pass

Cold review of slice I7 (base `795ec5c`, Go reference `d9c89c7`).

## Confirm pass, at 0273e81

Changes since `1164bd3` (`git diff 1164bd3 0273e81 -- . ':!reviews'`):

- `fe954e9` (`test:`), `crates/gotoes-protocol/src/append/tests.rs`: an
  erasure time sent with the offset `+01:30` decodes with that offset; a time
  past year 9999 in UTC decodes and is refused only on encoding (survivor
  m12). Go's `time.Time` decoding also keeps the offset sent, so the comment
  "as `gotoes` and Go do" holds. Test code only; no library change.
- `0273e81` (`docs:`), `MAPPING.md`: the `EventParams` row now writes the
  no-time value as `Some(ErasureConfig::default())` (round 1, note 1, done);
  the section 5 request row now says `7.0`, `1e0` and `-0` in `marker` and
  `batch_index` are refused (decision 33), a recorded difference from Go.
  Both are true of the code: `batch/tests.rs`,
  `given_a_marker_or_batch_index_written_7_0_1e0_or_minus_0_then_it_is_refused`,
  pins the second.

`CARGO_BUILD_JOBS=4 scripts/check full` at `0273e81`: exit 0 ("full gate
passed").

Round 1 had no finding; none is added. Note, not a finding: the second new
assertion (`append/tests.rs`, in
`given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails`) compares
with `==`, and `time::OffsetDateTime`'s `PartialEq` compares instants, not
offsets, so it does not itself check the "with its offset" of its comment.
The comment is true of the code, and the first new assertion checks the
offset for a time within range.

## Round 1, at 1164bd3 (verdict pass)

### Gate

`CARGO_BUILD_JOBS=4 scripts/check full` at `1164bd3`: exit 0 ("full gate
passed").

### What was checked

- Decision 43, `gotoes_authorise::Error`
  (`crates/gotoes-authorise/src/error.rs:39-56`): `Display` passes the
  formatter to the held `ReadFilterError`; kind is the refusal's; `source()`
  is the default `None`, which equals the held refusal's source because no
  `ReadFilterError` has one. The doc comment (lines 16-31) and the
  `MAPPING.md` row (line 143) say exactly this. The default `source()` in
  place of an explicit pass-through is the mutation-gate reason recorded in
  `TIDY.md` "2026-12-05, factoring review cbd0def" entry 3 and advised in
  `reviews/I7/rows.md`.
- Decision 43, `gotoes_server::Error` (`crates/gotoes-server/src/error.rs:44-70`):
  one private `held()` gives `Display`, `source()` and kind. Checked against
  `StreamRequestError` (`request_error.rs:73-100`) and `ZeroDurationError`
  (`non_zero_duration.rs:80-86`): texts and sources match the row (line 218)
  and the doc example (`"-7"` gives `invalid Last-Event-ID`, source
  `sequence -7 is below 1`). The new `impl Error {` line in
  `public-surface.txt` holds only a private function. Extending decision 43
  to this crate fits the decision's wording ("each crate's `Error`") and is
  recorded for the lead in `TIDY.md` "2026-12-05, slice I7" item 1.
- Finding 63: `FilterSource` and `Selector` use `formatter.pad`
  (`read_filters/refusal.rs:161-196`); `ReadFilterError`'s text is still
  written whole whatever the width, as its row says, and the crate error test
  checks that against the refusal.
- `ErasureConfig` (`crates/gotoes/src/event.rs:202-242`): `#[non_exhaustive]`,
  `const fn at` with `#[must_use]`, `Default` derived; matches the row
  (line 17). `gotoes-protocol` (`append.rs:117-139`, `time_text.rs:66`) maps
  `Some`/`None` to `at`/`default()` with the same encoding and decoding as
  before; the golden and append tests pass.
- Survivors and decision 33: m22 (`resume/tests.rs`, tabs refused as
  `InvalidLastEventId` with the parser's source; Go's `strconv.ParseInt` at
  `sse/query_options.go:31` also refuses a tab), ek4
  (`error_body/tests.rs`), and `7.0`/`1e0`/`-0` for `marker`, `batch_index`
  and `position` (`batch/tests.rs`, `error_body/decode_tests.rs`). The tests
  test what their comments say.
- `MAPPING.md` at `1164bd3` is the same as at `720b7d5`, the commit
  `reviews/I7/rows.md` passed. No `#[allow]` or `#[expect]` added. No stale
  `read filters refused`, `stream request refused` or `duration refused` text
  is left in code or documentation.

### Findings

None that changes behaviour, public API or the truth of a statement.

### Notes, not findings

- `MAPPING.md:154` (the `EventParams` row, not changed by this slice) still
  writes the no-time value as `Some(ErasureConfig { expires_at: None })`, a
  literal a caller outside `gotoes` can no longer write. As a description of
  the value it is still true; `Some(ErasureConfig::default())` would match
  the `ErasureConfig` row.
- `gotoes_authorise::Error` keeps the default `source()`. When a variant whose
  error has a source is added in area C, it needs the explicit pass-through
  (with a test that tells it from `None`), as `TIDY.md` already says for
  `gotoes_protocol::Error`.
- `gotoes_server::Error` derives `Clone, PartialEq, Eq` (unchanged); this is
  left to the founder in `TIDY.md` "2026-12-05, slice I7" item 2.
