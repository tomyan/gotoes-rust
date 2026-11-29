Commit: cef9c8172849ca3bfb6c92627f1172c59ac2101f
Verdict: pass

Sixth cold review: a confirm pass at cef9c81. I passed 441bd13
(the report at af429c5). No finding is open.

## What was checked, and how

- `git diff --stat 441bd13 cef9c81 -- . ':!reviews'`: three files, 47 lines
  added, none removed, all test files:
  `crates/gotoes/src/filter/tests.rs` (+10),
  `crates/gotoes/src/query_options/resolve_tests.rs` (+16),
  `crates/gotoes/src/rfc3339/tests.rs` (+21). No library code, script,
  reference file, `MAPPING.md` or `FACTORY.md` changed, so the review of
  441bd13 stands for everything else.
- `scripts/check full` at cef9c81: exit 0, 77 tests. `scripts/commit-check`:
  exit 0.
- Each new test was read against the Go source and `MAPPING.md`.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## The new tests

- `filter/tests.rs:471-479`: `*` as a namespace, schema type, aggregate type
  or aggregate ID does not match the quote event. True of Go:
  `OwnerWildcard` is consulted only in `matchesOwners`
  (`internal/store/filter_match.go:38-40`); the other four fields are compared
  by equality or `matchesAny` (`:32-35`), where `*` is an ordinary value. The
  event's values are `delivery`, `quote_received_v1`, `quote` and
  `quote-123`, so each case is false in Go too.
- `resolve_tests.rs:133-141`: an interval of 45 minutes from
  2026-07-19 12:00:00.123456789 +02:00 resolves to
  2026-07-19T09:15:00.123456789Z. That is Go's
  `queryStartedAt.UTC().Add(-interval)` (`internal/store/query_options.go:56`):
  10:00:00.123456789Z less 45 minutes.
- `resolve_tests.rs:143-147`: a `from_time` of 2026-07-19 05:30:00.987654321
  -07:00 resolves to 2026-07-19T12:30:00.987654321Z. That is Go's
  `FromTime.UTC()` (`:62`).
- `rfc3339/tests.rs:152-171`: for each case of `golden/times.json`, decoding
  the string as `created` and as `erasure.expires_at` succeeds exactly when
  `parse` accepts it. This asserts that both fields use the one parser; it
  says nothing of Go beyond what the existing tests over the same file
  already hold `parse` to, and it agrees with the `MAPPING.md` row "times in
  JSON: decoding".

None asserts anything untrue of Go or of `MAPPING.md`.

## Standing, unchanged from the review of 441bd13

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
