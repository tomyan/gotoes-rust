Commit: 8474765eb9096f8918586d8fac8427702b09bc78
Verdict: fail

Test adversary, round 1, slice SQ4. Base c466c387. Each attempt was built
in a scratch worktree with its own target directory and run with
`cargo nextest run` on the crates named (`-p gotoes-protocol -p
gotoes-server -p gotoes-client -p gotoes-dev-server -p gotoes-sqlite`, and
`-p gotoes-postgres` for `format_rfc3339`). The unchanged commit passes
all 1221 tests of the first five crates.

## Survivors

### 1. A filter/map's window is neither checked nor clamped (class b)

`crates/gotoes-server/src/routes/window.rs:69` and `:85`: the window is
checked straight after the store gives it, not after the filter/map counts
it. The check at line 85 is removed:

```diff
     let window = events.window().await.map_err(refused)?;
+    let window = window.map(checked_window).transpose()?;
     ...
-    let window = window.map(checked_window).transpose()?;
     let data = StartData::default();
```

Wrong behaviour: with a read scope's filter/map, the window counted from
the held events (`window_of`) is written with no check. An end created
before 0000-01-01 is not written from year 0 (the start data then fails to
serialise and the read is refused `internal`), and an end whose sequence is
above `MAX_SEQUENCE` is not refused as above the protocol's highest. The
store's own window, which is not what is sent, is checked, so a store
window with a bad end is refused even when the filter/map's window is good.
Rule broken: `open_read`'s doc and `MAPPING.md` Area B (slice SQ4): the
routes refuse a sequence above `MAX_SEQUENCE` and clamp a time before year
0000 before they make the value; `checked_window` is the check of the
window the routes write. This is an easy mistake to make when the order of
steps changes. It changes results only for events created before year 0 or
sequences above 2^53 − 1, so it is class (b).
Caught by: nothing (366 of 366 `gotoes-server` tests pass).
Test needed: a `latest_n` read under a read scope with a filter/map, whose
passed event was created before year 0, writes that window end's `created`
as `0000-01-01T00:00:00Z`. Or: a passed event whose sequence is above
`MAX_SEQUENCE` is refused `internal` as above the protocol's highest, and
a store window with a bad end that the filter/map drops is not refused.

### 2. One window end checks its time before its sequence (class b)

`crates/gotoes-server/src/routes/window.rs:137`, in `checked_window`'s
`end`:

```diff
     let end = |end: WindowEnd| {
+        let created = from_year_zero(end.created)?;
         if !may_issue(end.seq) {
             return Err(sequence_too_large(end.seq));
         }
         Ok(WindowEnd {
             seq: end.seq,
-            created: from_year_zero(end.created)?,
+            created,
         })
     };
```

Wrong behaviour: an end whose sequence is above `MAX_SEQUENCE` and whose
time cannot be written in UTC is refused for its time, not for its
sequence. Rule broken: `open_read`'s doc, "each end of the window's
sequence before its time", which the cold review of ca69644 (finding 5)
asked for. The new test
`given_a_first_end_time_and_a_last_end_sequence_that_are_refused_then_the_time_is_named`
checks the order across the two ends only: the end it refuses for its time
has a good sequence, and the end it refuses for its sequence has a good
time. Class (b): an end needs both a sequence above 2^53 − 1 and a date
after 9999-12-31 in UTC.
Caught by: nothing.
Test needed: in `routes/window/tests.rs`, a window whose first end has both
a sequence above `MAX_SEQUENCE` and a time of `9999-12-31 23:30 -01:00` is
refused with "above the protocol's highest".

### 3. A reconnect's start frame data is not checked to be an object (class b)

`crates/gotoes-client/src/stream/live/start.rs:118`, `start_data`:

```diff
-        let asked = if self.start == FirstStart::Unread {
-            expected(self.resend.asked())
-        } else {
-            StartExpected::default()
-        };
+        if self.start != FirstStart::Unread {
+            return Ok((None, None));
+        }
+        let asked = expected(self.resend.asked());
```

Wrong behaviour: the data of a start frame after the first one (a
reconnect's) is not read at all, so `data: 7` or `data: nope` on a
reconnect is accepted instead of refused with `a start frame whose data is
not a JSON object`. Rule broken: `MAPPING.md` Area B, slice SQ4 ("of a
reconnect's start frame only that its data is an object"), and the
`StartExpected` row ("what the client passes for a reconnect's start frame,
whose data is checked to be an object only"). An early return like this is
easy to write by accident; the code before the slice had this shape, with
the object check placed before the return. Class (b): only a server that
sends a valid first start frame and a non-object one on a reconnect is
affected.
Caught by: nothing (276 of 276 `gotoes-client` tests pass).
`given_start_frame_data_that_is_not_a_json_object_then_it_is_a_malformed_response`
covers the first start frame only.
Test needed: in `tests/client/live_window.rs`, a stream whose first
connection sends a good start frame and an event, then closes. The
reconnect's start frame has `data: 7`. The stream must yield the malformed
response `a start frame whose data is not a JSON object`.

## Variants of class (c) that passed

None.

## Attempts caught

Each entry gives the change and the tests that refused it.

- A. `query_start.rs` `Started::of`: `at_sequence: start.after.after().is_some()` (the beginning read as no sequence). Refused by `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence`.
- B. `live/start.rs`: every start frame read with the request's `expected`, a reconnect's too. Refused by `live_window::given_a_reconnects_start_frame_with_a_window_then_it_is_not_read` and 3 others.
- C. `stream/window.rs` `smaller_of`: `max` in place of `min`. Refused by `stream::window::tests::given_a_limit_and_latest_n_then_the_window_is_at_most_the_smaller` and 5 client tests.
- C2. `Started::of`: `time: None`. Refused by `resolved_start::given_a_historical_query_from_an_interval_cut_off_before_its_first_event_then_it_resumes_from_the_reported_time` and the contracts suite.
- D. `read/window.rs` `check_ends`: a window of 1 compares the sequences only. Refused by `given_window_ends_that_cannot_hold_the_count_then_they_are_refused`.
- E. `read_window`: count 0 refuses a `first` only, and lets a `last` through. Refused by `given_a_window_without_good_ends_then_each_problem_is_named`.
- F. `read.rs` `sequence`: no upper bound at `MAX_SEQUENCE`. Refused by `given_a_start_line_without_a_good_after_then_it_is_refused` and 3 others.
- G. `read_after`: 0 read as `NoSequence`. Refused by 4 tests.
- H. `StartAt::wire`: `Beginning` written as `null`. Refused by 7 tests (protocol and server routes).
- P20. `read_window`: `first` read with `fields.get`, so `null` is not treated as absent. Refused by `given_a_window_without_good_ends_then_each_problem_is_named`.
- S1. `from_year_zero` without the clamp. Refused by `start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0` and 2 others.
- S3. `from_year_zero` without its write check, so the failure is found later, at `written`. Refused by `given_a_first_end_time_and_a_last_end_sequence_that_are_refused_then_the_time_is_named`.
- S6. `open_read` writes the data only when there is a window. Refused by 4 server tests.
- F5. `format_rfc3339` `go_zone`: `offset.is_utc()` in place of `seconds == 0`. This is equivalent, because an offset under a minute is not UTC and its minutes are still 0, so it is not a wrong implementation. All 997 `gotoes-postgres` tests pass.

I also read the following without finding a wrong implementation that the
tests accept:
- `format_rfc3339`: the year's sign and width, and the offset's sign and truncation. The cases -30, -59, 30, -90 s and years -1, 0 and -9999 pin them.
- The dev server's `backend`: empty, whitespace and non-UTF-8 values.
- The dev server's exit statuses, its message prefix, its order before binding, and `close_serving`. The lifecycle test and `tests/sqlite_file.rs` cover them.
