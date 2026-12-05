Commit: 720b7d5306ea41dd461d0cd325a3d9ff6d3a86d6
Verdict: pass

Rows-first review (founder decision 24) of slice I7's proposed rows: the five
rows of `MAPPING.md` that `git diff b3bce55~1 b3bce55 -- MAPPING.md` changes.
Go reference: `/home/user/gotoes` at `d9c89c7`. No code is written yet; the
gate was not run.

## Confirm pass, at 720b7d5

The first pass was at `b3bce55` (verdict fail, one finding, F1). Between
`b3bce55` and `720b7d5`, `MAPPING.md` changes in one row only:
`gotoes_server::Error`. The other four rows are as they were at the first
pass, so what this report says about them still holds.

- F1: **answered.** The row now says `Display` writes "the held error's text
  with the formatter passed on (for example `invalid Last-Event-ID`, Go's
  texts for a configured historical read on a live query, or `duration must
  be greater than zero`)". That is true for all four `StreamRequestError`
  variants (`request_error.rs:13,17,73-79`) and for `ZeroDurationError`
  (`non_zero_duration.rs:80-84`). Nothing else in the row changed.

No finding is open. The notes below are unchanged and do not block.

## Earlier findings

### F1 (first pass, at b3bce55; answered at 720b7d5). `gotoes_server::Error`: the row names two texts; the held errors have four

`MAPPING.md`, row `gotoes_server::Error` (the row "none (decision 4)"),
says: "`Display` writes the variant's text (`invalid Last-Event-ID`,
`duration must be greater than zero`)". Read with its two variants, that says
a `StreamRequest` error writes `invalid Last-Event-ID`. It does not always:
`StreamRequestError` has four variants and three texts
(`crates/gotoes-server/src/request_error.rs:73-79`). `FromPrimaryOnLiveQuery`
writes `FROM_PRIMARY_ON_LIVE_QUERY` (`:13`, "QueryOptions.FromPrimary applies
to historical queries only; ...") and `AtLeastSequenceOnLiveQuery` writes
`AT_LEAST_SEQUENCE_ON_LIVE_QUERY` (`:17`). Under decision 43, `Error`'s
`Display` passes those through, so the row's statement of what `Display`
writes is not true for two of the four refusals. Fix: say "the held error's
text" and give the two as examples ("for example"), or list all of them.

The `source()` statement in the same row is true:
`StreamRequestError::source` is the `ParseSeqError` for `InvalidLastEventId`
and `None` for the others (`request_error.rs:84-90`), and
`ZeroDurationError` has no source (`non_zero_duration.rs:80-84`, and its row).

## Rows checked with no finding

### `gotoes::ErasureConfig`

- `#[non_exhaustive]` now, as decision 19 asks for a configuration type, and
  as `TIDY.md` "2026-12-05, slice I6" item 4 planned for this slice (with
  `ErasureConfig::at` and `Default`). The row matches that plan.
- Decision 40 (both forms of "no erasure" stay): the row keeps both,
  `None` and `Some(ErasureConfig::default())`. `Default` giving
  `expires_at: None` is Go's zero `ErasureConfig{}` (`internal/event/event.go:22-24`,
  `ExpiresAt *time.Time` with `omitempty`), which encodes as `"erasure":{}`,
  the golden case "erasure without expiry".
- `at(expires_at: OffsetDateTime) -> Self`, `const fn`, `#[must_use]`: takes
  the time by value (it is `Copy`); a named constructor reads better here
  than `From<OffsetDateTime>`, which would not say whether the time is when
  the event was made or when it may be erased. No `bool` or sentinel; the
  optional time stays `Option`.
- The places outside `gotoes` that build it with a literal (all in
  `gotoes-protocol`: `src/append.rs:117,136`, `src/time_text.rs:66`) can be
  written with `at` and `default()` (for `append.rs`'s `Option`,
  `map_or_else(ErasureConfig::default, ErasureConfig::at)`), so the row's
  "built with `at` or `default()`" is enough for every present user. The
  doc example at `crates/gotoes/src/event.rs:76` uses a literal and runs as
  an outside crate, so it must change too; the doc text at `event.rs:204`
  names a literal and should be reworded. Both are code, for the build.
- Note, not a finding: `#[non_exhaustive]` still lets a caller assign the
  public field on a value it has (`let mut e = ErasureConfig::default();
  e.expires_at = ...`); the row's "read through its public field" does not
  say otherwise. The name keeps Go's `Config` suffix for what is a value of
  each event rather than configuration; the earlier idiom pass (A-4) left
  the name, and the row does not change it.

### `gotoes_authorise::FilterSource` and `gotoes_authorise::Selector`

- Go's words checked: `authorise/filters.go:28` (`"read grant"`), `:51`
  (`"client"`), `:63-65` (`"owners"`, `"schema types"`, `"aggregate IDs"`).
- `pad` closes `TIDY.md` "2026-12-05, factoring review cbd0def" entry 7 for
  these two (`ReaderStep` is in `gotoes-postgres`, which this slice does not
  change, so it stays open for that crate).
- The change does not alter `ReadFilterError`'s text under a width: its
  `Display` writes `from` and `selector` through `write!` with `{from}` and
  `{selector}` (`crates/gotoes-authorise/src/read_filters/refusal.rs:107,126-128`),
  which give each a formatter of its own with no width, so that row's
  "writes the whole text whatever width or precision" stays true.
- `#[non_exhaustive]` per decision 19, as kind enums; derives complete.

### `gotoes_authorise::Error`

- Matches decision 43 and the three crates it names: `gotoes::Error`
  (`crates/gotoes/src/error.rs:206-239`), `gotoes_protocol::Error`
  (`crates/gotoes-protocol/src/error.rs:44-66`) and `gotoes_postgres::Error`
  (`crates/gotoes-postgres/src/error.rs:50-75`) each write the held error's
  `Display` with the formatter passed on, and take its kind;
  `gotoes` and `gotoes-postgres` return the held error's `source()`.
- `source()` "`None` for every `ReadFilterError`": true, since
  `ReadFilterError` has no source. Advice for the build, not a finding on the
  row: an override written as `self.held().0.source()` cannot pass the deep
  gate, because cargo-mutants' mutant that returns `None` gives the same
  result and no test can tell them apart. That is what `TIDY.md`
  "2026-12-05, factoring review cbd0def" entry 3 records for
  `gotoes_protocol::Error`, which therefore keeps the default `source()`
  (`impl std::error::Error for Error {}`). Doing the same here satisfies the
  row.
- Only `Debug` derived, with the reason stated; `#[non_exhaustive]` per
  decision 19. The row records that it replaces slice I4's shape
  (`reviews/I4/rows.md`, F1 and F3). The doc comment and example at
  `crates/gotoes-authorise/src/error.rs:16-31` state the old shape and must
  change with the code.

### `gotoes_server::Error` and decision 43 (asked)

Consistent with the decision. Decision 43's rule is general: "Each crate's
`Error` passes through the held error's `Display` and `source`". Its second
sentence names `gotoes-authorise` only to schedule that crate's change.
`gotoes_server::Error` did not exist when finding 59 was written: it was
added by slice I3 (`5100690`), which is not an ancestor of the reviewed
commit `cbd0def`. So the finding could not name it, and the rule covers it.
Leaving it as it is would leave one crate's `Error` against the rule. The
row's shape (variant texts, `source()` of the held error, kind `Other` for
both) is the rule applied. Apart from F1, no finding. The slice's brief
names decision 43 for `gotoes-authorise` only, so the lead should confirm
the wider scope and record it in the slice's commit message. The doc
comment and example at `crates/gotoes-server/src/error.rs:16-33` state the
old shape and must change.

Note, not a finding, and unchanged by this slice: the row derives `Clone,
PartialEq, Eq`. The `gotoes_authorise::Error` row derives only `Debug`,
because later variants will wrap errors without those traits, and a derive
cannot be taken away later without breaking callers. If the server slice
that maps store errors to error bodies wraps such an error in
`gotoes_server::Error`, the same reason applies. `gotoes::Error` derives the
same traits, so the row follows a precedent. Founder or lead, if it matters.
