Commit: 5fc4c44a9f003ea22b951d279c2b45c7dd7233ce
Verdict: capped

Test adversary, round 2 (the last round; the cap is two), slice SQ4. Base
c466c387. Each attempt was built in a scratch worktree with its own target
directory and run with `cargo nextest run` on `gotoes-protocol`,
`gotoes-client` and `gotoes-server` (847 tests). The unchanged commit
passes all 1224 tests of those three crates together with
`gotoes-dev-server` and `gotoes-sqlite`. No library code changed between
8474765e (round 1) and this commit: c40104d9 and 5fc4c44a change tests,
comments, `MAPPING.md` and `TIDY.md` only.

## Round 1 survivors

Each round 1 variant was applied again to this commit.

1. A filter/map's window is checked before the filter/map counts it
   (`routes/window.rs`, `checked_window` moved to straight after
   `events.window()`). Now refused by
   `routes::window::tests::given_a_filter_map_then_the_window_it_counts_is_checked_as_the_stores_is`.
2. One window end checks its time before its sequence (`checked_window`'s
   `end`). Now refused by
   `routes::window::tests::given_one_end_whose_sequence_and_time_are_refused_then_the_sequence_is_named`.
3. A reconnect's start frame data is not checked to be an object
   (`live/start.rs` `start_data` returns early for a reconnect). Now refused
   by
   `live_window::given_a_reconnects_start_frame_whose_data_is_not_an_object_then_it_is_a_malformed_response`.

## New survivors

### 1. A start time or window end is clamped by its year as written, not as an instant (class b)

`crates/gotoes-server/src/routes/window.rs:163`, `from_year_zero`:

```diff
-    let time = time.max(year_zero);
+    let time = if time.year() < 0 { year_zero } else { time };
```

Wrong behaviour: the clamp reads the year in the time's own offset, not the
instant. `0000-01-01T00:30+01:00` (in UTC `-0001-12-31T23:30Z`) is in year
0 by its own offset, so it is not clamped. Its start data then cannot be
written, and the read is refused `internal` when it should start from
`0000-01-01T00:00:00Z`. `-0001-12-31T23:30-01:00` (in UTC
`0000-01-01T00:30Z`) is in year -1 by its own offset, so it is clamped to
`0000-01-01T00:00:00Z` when it should be written as `0000-01-01T00:30:00Z`.
The same applies to a window end's `created`.

Rule broken: `from_year_zero`'s doc and `MAPPING.md` Area B (slice SQ4):
"a time before 0000-01-01T00:00:00Z", an instant, is written as that time,
and any later time is written as it is, in UTC. The code before the slice
(`time_json`) compared instants too.

Comparing the year instead of the instant is a mistake an author can make
without meaning to. It changes results only for times within a day of
year 0, so it is class (b).

Caught by: nothing (847 of 847 pass).
`start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0`
and `routes::window::tests::given_an_end_created_before_year_0_then_it_is_written_from_year_0`
use UTC times only (`at(...)`, `datetime!(... UTC)`).

Test needed: add two cases with offsets to the start time test in
`routes/start_time_tests.rs`: `0000-01-01 00:30 +01:00` is written as
`0000-01-01T00:00:00Z`, and `-0001-12-31 23:30 -01:00` is written as
`0000-01-01T00:30:00Z`. The same two as a window end's `created` in
`routes/window/tests.rs` would cover `checked_window` too.

## Variants of class (c) that passed

None from the slice's new behaviour. Outside it:

- `routes/window.rs:81`, `open_read`'s filtered branch (pre-slice code from
  slice Q2, unchanged here except for the check after it). When the
  filter/map passes no events, the store's window is kept:
  `Some(window_of(events.held())).filter(|w| w.count() > 0).or(Some(window))`.
  No test caught it. It takes a branch added on purpose, and the line is
  not the slice's, so it is recorded here only. A test that would refuse
  it: a `latest_n` read under a filter/map that passes none of the window's
  events writes `{"count":0}`.

## Equivalent edits (not wrong implementations)

- `client/src/stream/window.rs` `expected`: `} else if asked.at_time {`
  (from_time not asked for when there is `latest_n`). `Asked::of` takes
  `latest_n` from `Start::LatestN` and `at_time` from `Start::Time` or
  `Start::Interval`, which are variants of one enum, so both are never set.
  The tests pass.
- `protocol/src/start/read.rs` `integer`: the digits-only check removed.
  A `RawValue` holds valid JSON only, and `u64::from_str` refuses `-`, `.`
  and `e`; the `+` it would accept is not valid JSON. The tests pass.

## Attempts caught

Each entry gives the change and the tests that refused it.

- m2. `decode_frame` reads the window before `from_time`. Refused by `start::read::tests::given_both_asked_for_then_the_line_checks_the_window_first_and_the_frame_the_time`.
- m3. `sequence`: `< MAX_SEQUENCE`. Refused by `start::read::tests::given_a_good_after_then_it_is_read_and_a_field_twice_is_its_last_value` and `query_start_line::given_blank_lines_and_fields_not_defined_then_the_start_line_is_read_leniently`.
- m4. `StartLine::decode` takes `start` through `field`, so `"start":null` is not a start line. Refused by `start::read::tests::given_a_line_that_is_not_a_start_line_then_it_is_refused`.
- m5. `count as u32` (truncating) in place of `u32::try_from`. Refused by `start::read::tests::given_a_window_without_a_good_count_then_each_problem_is_named` and 1 client test.
- m6. `check_ends`: room counted one too many. Refused by `given_window_ends_that_cannot_hold_the_count_then_they_are_refused` and 1 client test.
- m7. `count > at_most + 1`. Refused by 4 tests.
- m8. `StartData` writes `from_time` before `window`. Refused by `start::tests::given_a_window_and_a_time_then_the_line_writes_after_window_and_from_time_in_order`.
- m9. A start line without `after` read as no sequence. Refused by `given_a_start_line_without_a_good_after_then_it_is_refused` and 1 client test.
- m10. The start line's `window` read with `fields.get`, so `null` counts as present. Refused by 2 tests.
- n1, n2. `checked_window` leaves the last (or the first) end unchecked. Each refused by 3 tests in `routes::window::tests`.
- n3. `Opened::start_at` writes the beginning as no sequence. Refused by 12 or more server tests.
- n4. `YEAR_ZERO` one second late. Refused by 4 tests.
- n5. Start data written when it holds nothing (`data: {}`). Refused by 12 or more server tests.
- n6. Start data written only when there is a window. Refused by 6 tests, including the client contracts suite.
- n7. A window of 0 with only one of `first` and `last` accepted. Refused by 2 tests.
- n9. `"after":null` refused. Refused by 12 or more tests.
- n11. `from_year_zero` converts to UTC. Refused by `given_a_first_end_time_and_a_last_end_sequence_that_are_refused_then_the_time_is_named`.
- n12. The window writes `first` as both ends. Refused by 9 tests.
- p1. `Started::of`: the beginning read as not at a sequence. Refused by `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence`.
- p7. `StartFrame::frame` writes the beginning as an empty `id:`. Refused by 12 or more server tests.
- p8. The start line leaves `after` out for no sequence. Refused by 9 tests.
- p12. `from_year_zero` refuses by the year in the time's own offset (`time.year() > 9999`), not by writing it in UTC. Refused by `given_a_first_end_time_and_a_last_end_sequence_that_are_refused_then_the_time_is_named`.

Not attempted again, because no library code changed since round 1 and
round 1 found no survivor there: `format_rfc3339`, the dev server's
`backend` and exit statuses, and `Served`. The served SQLite tests add no
library code (`gotoes-sqlite/src` changes only in `health/tests`).

## Entries for TIDY.md

- `reviews/SQ4/adversary.md`, new survivor 1, class (b):
  `gotoes-server` `routes/window.rs` `from_year_zero` clamps by the
  instant, and no test uses an offset near year 0, so a clamp by the year
  in the time's own offset passes. Test that would refuse it: in
  `routes/start_time_tests.rs`, a start time of `0000-01-01 00:30 +01:00`
  is written as `0000-01-01T00:00:00Z` and one of
  `-0001-12-31 23:30 -01:00` as `0000-01-01T00:30:00Z`. The same two as a
  window end's `created` in `routes/window/tests.rs`.
