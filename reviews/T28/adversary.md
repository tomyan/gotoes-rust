Commit: 9648c14de2e227bb53e7556511b925a3957f0253
Verdict: pass

# T28 test adversary, round 2 (the last)

I worked in a scratch worktree at 9648c14d with its own `CARGO_TARGET_DIR`,
and ran each variant against the full `cargo nextest run --workspace
--all-targets --no-fail-fast`. Baseline: 3618 tests, all pass. Since round
1's 5f9835c, 9648c14d changes only tests: a `-00:30` case in
`erasure_overdue::tests::given_times_then_they_are_written_in_go_s_rfc3339_layout`,
and two cases in gotoes-sqlite's
`health::tests::given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`.
The first measures at `now + MARGIN - 1 s` and expects zero. The second
measures at `now + MARGIN + 500 ms` and expects 500 ms.

## Round 1's survivors, re-run

| # | Variant | Round 2 |
|---|---|---|
| M11 (class b) | `format_rfc3339` takes the sign from `whole_hours() < 0` | refused by `erasure_overdue::tests::given_times_then_they_are_written_in_go_s_rfc3339_layout` (in gotoes-postgres and gotoes-sqlite) |
| M1 | `overdue` bounded by `now` in place of `erasable_before(now)` | refused by `health::tests::given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero` |
| M3 | the bound compares seconds only | refused by the same test |
| M16 | 0 passed for the bound's nanoseconds | refused by the same test |
| M2 | nanoseconds dropped from the order | survives. Equivalent: SQLite answers from the `(expires_seconds, expires_nanos)` index |
| M4 | `<=` in the bound | survives. Equivalent: an expiry equal to the bound has age 0, the same as none due |
| M13 | `into_local` wraps `SequencesExhausted` in `Store` | survives. Equivalent: `from_local` gives it back unchanged |
| M19 | the non-`Erase` arm of `details::erasure_overdue` changed | survives. Nothing reaches the arm |

Round 1 gives the reasoning for each equivalent variant (below).

## New attempts on the changed code

| # | Variant | Refused by |
|---|---|---|
| N2 | `go_ages`: `NotDue` treated as not measured (`matches!(report.overdue, By(_))`), so the rule falls back to how long the runs have failed | gotoes-postgres `reader_failure_log::tests::given_a_failed_erasure_run_then_it_logs_at_error_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue`, and 2 table tests |
| N9 | gotoes-sqlite `ErasureHealth::failed`: detail written with this run's `at` in place of the problem's `since` | `health::tests::given_runs_that_cannot_measure_then_erasure_overdue_is_set_once_they_have_failed_over_an_hour` |
| N10 | `failed`: `problem.last` not updated, so `previous` stays zero | 7 gotoes-sqlite `health::tests` tests, e.g. `given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept` |

No class (a) or (b) variant survives. No class (c) variant survives either.

## Outside the variants

In this round I found one more difference between the committed code and
Go. An offset of under a minute west of UTC, e.g. -00:00:30, is written
`-00:00` by `format_rfc3339`. Go's `Z07:00` writes `+00:00`: it takes the
sign from `offset / 60`, which truncates to 0. Only a clock set to such an
offset reaches it, so it is outside realistic use. Round 1's note on
negative years is in the same place. Neither is a variant, and neither
affects the verdict. I record them for the founder.

# Round 1, at 5f9835c67246fdedf0eb787ecbcf1e45edf14b45: fail


# T28 test adversary, round 1

Base 736ad5a2a4c62262bc67e60e9e6331f9d556bfda. I worked in a scratch worktree
at the commit, with its own `CARGO_TARGET_DIR`. Each variant was run against
the full `cargo nextest run --workspace --all-targets --no-fail-fast`.
Baseline: 3618 tests, all pass.

Summary: 19 variants. 11 were refused. One survivor is class (b), so the
verdict is fail: M11, the sign of a UTC offset under one hour in
`format_rfc3339`. The other survivors give the same results through every
public path (equivalent), or change a branch that no caller can reach. They
are listed so that the founder can see what the tests leave open.

## Refused

| # | Variant | Refused by |
|---|---|---|
| M5 | `read.rs` `earliest_expiry`: prefix "the earliest expiry is not a time: " only when `before` is `None` (the pre-slice behaviour of the health read) | gotoes-sqlite `health::tests::given_a_due_expiry_that_is_not_a_time_when_the_age_is_measured_then_it_is_a_storage_error_naming_it` |
| M6 | `reader_failure.rs` `go_ages`: previous := `go_age(Some(report.overdue))` | gotoes-postgres `reader_failure_log::tests::given_a_failed_erasure_run_then_the_previous_age_is_written_as_go_writes_its_field`, `health::tests::erasure_tests::given_two_runs_of_different_ages_then_the_detail_names_each_in_its_place` and 8 others |
| M7 | `go_ages`: overdue := `Some(go_age(Some(report.overdue)))`, so Unknown counts as measured zero | `reader_failure_log::tests::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both`, `health::tests::erasure_tests::given_an_unknown_age_then_the_detail_names_since_when_runs_have_failed` and 6 others |
| M8 | `alarm.rs` `retry_at`: `div_euclid + 1`, with no rounding check | `alarm::tests::given_a_failed_run_then_the_retry_is_one_interval_later_rounded_up`, `..._before_1970_then_the_retry_is_rounded_up_too` |
| M9 | `alarm_at`: rounded up (the `retry_at` rule) in place of the next millisecond | `alarm::tests::given_an_expiry_on_a_millisecond_then_the_alarm_is_the_next_millisecond_after_the_margin` and 2 others |
| M10 | `after`: `from_unix_timestamp_nanos` range check dropped | `alarm::tests::given_an_expiry_whose_due_time_is_past_the_latest_time_then_there_is_no_alarm`, `given_a_retry_past_the_latest_time_then_there_is_none` |
| M12 | `error/local.rs` `from_local`: `StreamClosed => StoreClosed` | 10 gotoes-sqlite tests, e.g. `live::reported_start_tests::given_a_closed_store_then_the_stream_gives_stream_closed` |
| M14 | `go_seconds`: truncated, not rounded | `erasure_overdue::tests::given_durations_then_they_are_written_as_go_writes_them_rounded_to_the_second` (in both crates) |
| M17 | `EARLIEST_EXPIRY_BEFORE`: `ORDER BY ... DESC` (the latest due, not the oldest) | gotoes-sqlite `health::tests::given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero` |

I also checked `alerting` at its bounds (`>=` for `>` in either branch,
`previous` in place of `lasted`) and `go_seconds` at 500 ms by reading the
tests: `erasure_overdue::tests` has a case for each bound.

## Surviving, class (b)

### M11: the sign of an offset under one hour

```diff
--- a/crates/gotoes-postgres/src/erasure_overdue.rs
+++ b/crates/gotoes-postgres/src/erasure_overdue.rs
-        let sign = if offset.is_negative() { '-' } else { '+' };
+        let sign = if offset.whole_hours() < 0 { '-' } else { '+' };
```

No test refused it. An offset from -00:01 to -00:59 is then written with
`+`, so `2027-01-01T09:30:15-00:30` comes out as `...+00:30`. Go's `Z07:00`
takes the sign from the whole offset in minutes and writes `-00:30`. An
author could make this mistake without meaning to, since the sign seems to
belong with the hours. No zone in use today has a negative offset under one
hour (the historic ones were Dublin, -00:25, and Monrovia, -00:44:30). So the
change shows only for inputs outside realistic use: class (b). The function
now feeds both the PostgreSQL store's and the `SQLite` store's
`erasure_overdue` detail.

The test needed: add a case for an offset under one hour, e.g.
`(datetime!(2027-01-01 09:30:15 -00:30), "2027-01-01T09:30:15-00:30")`, to
`erasure_overdue::tests::given_times_then_they_are_written_in_go_s_rfc3339_layout`.

## Surviving, equivalent through every public path

No test refused any of these. I have not classed them (a), (b) or (c),
because none changes a result that an application can see. The reasons
follow. Each one does break the internal contract of the function it
changes, and for M1 a cheap test would refuse it.

### M1: the bound taken from `now`, not from `erasable_before(now)`

```diff
--- a/crates/gotoes-sqlite/src/health.rs
+++ b/crates/gotoes-sqlite/src/health.rs
-    let oldest = sql::earliest_expiry(connection, Some(before))?;
+    let oldest = sql::earliest_expiry(connection, Some(now))?;
```

This is the most plausible slip in the slice, because the call moved from
`row::time(before)` to a new parameter. `overdue` then returns a non-zero
age of up to `MARGIN` (5 minutes) when the only events found expired in
`[now - MARGIN, now)`, where it should return zero. When an erasable event
exists, it is the minimum either way. The age is read only by `alerting`,
which needs both ages over one hour, and by the detail, which is written
only when `alerting` holds. An age under 5 minutes changes neither.

The test `given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero`
does not catch it. Its "before" case measures at exactly `now + MARGIN`,
where the expiry equals the bound and the variant's age is also 0. A case at
`clock.now() + MARGIN - Duration::from_secs(1)`, expecting `Duration::ZERO`,
would refuse it (the variant gives 1 s).

### M3 and M16: seconds compared and nanoseconds ignored in the bound

```diff
-    " WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2)
+    " WHERE expires_seconds IS NOT NULL AND expires_seconds < ?1 AND ?2 = ?2
```
```diff
-            let parameters = [Value::Integer(seconds), Value::Integer(nanos)];
+            let parameters = [Value::Integer(seconds), Value::Integer(0)]; let _ = nanos;
```

Both leave out only the due events in the last part-second before the
bound. Those are the latest events due, never the oldest, so the minimum
changes only when they are the only events due. The age is then 0 in place
of under 1 s, and neither changes `alerting` or the detail.

### M4: `<=` in the bound

```diff
-    ... (expires_seconds, expires_nanos) < (?1, ?2)
+    ... (expires_seconds, expires_nanos) <= (?1, ?2)
```

An expiry equal to the bound has age 0, the same as "none due".

### M2: nanoseconds dropped from the order

```diff
-     ORDER BY expires_seconds, expires_nanos LIMIT 1"
+     ORDER BY expires_seconds LIMIT 1"
```

SQLite answers this query from the partial index
`(expires_seconds, expires_nanos) WHERE expires_seconds IS NOT NULL`. The
first row in that order is still the one with the smallest nanoseconds, so
the answer is the same, and no test on a real database could tell the two
apart. (The Durable Object's `EARLIEST_EXPIRY` has its text pinned by
`store::tests::given_the_query_then_it_selects_the_earliest_expiry_of_the_stores_events`.
`EARLIEST_EXPIRY_BEFORE` has no such check.)

### M13 and M19: paths that give the same result, or that nothing reaches

```diff
--- a/crates/gotoes-sqlite/src/error/local.rs
-            Self::SequencesExhausted => Local::SequencesExhausted,
+            Self::SequencesExhausted => Local::Store(Self::SequencesExhausted),
```

`from_local(Local::Store(e))` gives `e` back, so the error reaches the
caller unchanged.

```diff
--- a/crates/gotoes-postgres/src/health/details.rs
-        _ => (Some(Duration::ZERO), Duration::ZERO),
+        _ => (None, Duration::ZERO),
```

`erasure_overdue` is called only when `erasure_overdue_alerting` holds,
which is false for every step other than `Erase`, so this arm is never
reached.

## Surviving, class (c)

None.

## Outside the variants

Go and Rust write negative years differently. `format_rfc3339` writes the
year with `{:04}`, which gives `-001` for year -1. Go's `appendInt(b, year,
4)` gives `-0001`. This is a fact about the committed code, not a variant.
Only a clock before year 0 reaches it, so it is outside realistic use. It
was there before the slice (in `go_time.rs`). I record it for the founder;
it does not affect the verdict.
