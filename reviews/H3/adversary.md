Commit: 2edec457e0a188a066e17474cc86470d8022f036
Verdict: capped

# Slice H3: adversary review, round 2, confirmed at 2edec45

Round 2 was at ef772ce. The section "Confirm pass at 2edec45" holds the
re-check on the final commit; the round-2 text above it is unchanged.

Base 6f5d8b6. Round 1 was at e8428c4 (verdict fail, 17 variants passed).
The work was done in a scratch worktree at ef772ce with its own target
directory and `CARGO_BUILD_JOBS=4`. Every variant was applied to a clean
tree and run with `cargo nextest run -p gotoes-bench --no-fail-fast`
under a 500 s timeout; the PostgreSQL setup script ran each time, so the
database tests ran too. Each diff below is against
`crates/gotoes-bench/src/`.

## The unchanged commit fails now and then

At ef772ce, with no edit, 5 of 65 runs of the suite failed (2 of 15,
1 of 20, 2 of 30). The failing tests, with their messages:

- `live::tests::given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails`,
  case `(2, 0)`: `2 streams, 0 events: Ok(Deliveries { each: [], last: [] })`;
- `live::tests::given_a_stream_that_yields_an_error_then_the_measurement_fails`,
  case `count = 0`: `0 events: Ok(Deliveries { each: [], last: [] })`.

The cause: with warm-up 0 and count 0, the only event appended is the
uncounted last one. Once both streams have delivered it, `measure_live`
returns. The second copy or the error comes after a stream's first event,
so it is seen only when one stream's second item reaches the channel
before the other stream's first. The uncounted last event is there to
catch a fault after the last counted event; with no counted event there
is nothing for it to catch. These two cases assert a failure that
`measure_live` does not promise. They should be removed, or should
assert `Ok` with no samples. Until then, a failure of either test alone
does not show that a variant was refused. I re-ran every variant that
these tests alone refused; each refusal below held on every run.

## Round-1 variants against ef772ce

| Variant | Round 1 | Now | Refused by |
|---|---|---|---|
| m01 `max_ns` from `p99` | passed (a) | refused | `run::tests::given_a_summary_then_its_line_names_the_case_and_holds_each_figure_in_its_field` |
| m02 `median_ns` from `p90` | passed (a) | refused | the same |
| m03 `p99_ns` from `max` | passed (a) | refused | the same |
| m04 "http" measured on the store | passed (a) | refused | `run::tests::given_a_round_then_each_case_has_a_new_store_and_makes_its_own_calls_through_its_transport` |
| m05 size 1 in `measure` | passed (a) | refused | the same |
| m06 warm-up 0 in `measure` | passed (a) | refused | the same |
| m07 append warm-up counted (`call < count`) | passed (a) | refused | `append::tests::given_slow_warmup_calls_then_no_sample_is_one_of_them` |
| m08 live warm-up counted (`n < count`) | passed (a) | refused | `live::tests::given_warmup_appends_that_return_late_then_no_sample_is_one_of_them` |
| m09 every size by `add_event_batch` | passed (a) | refused | `append::tests::given_single_appends_...` and the run's calls test |
| m10 batch built inside the timed span | passed (a) | **passes** | none |
| m11 pause ignored | passed (a) | **passes** | none |
| m12 sequence check dropped | refused | refused (3 of 3 runs) | `live::tests::given_a_stream_that_delivers_each_event_twice_...` |
| m13 one store for every case | passed (a) | refused | the run's calls test, the round tests and the binary test |
| m14 "last" in channel order | passed (b) | **passes** | none |
| m15 arrival timed in the main loop | refused | refused | `..._returns_late_then_the_delivery_is_timed_from_its_return` |
| m16 timed from the append's call | refused | refused | `..._returns_late_...`, `..._starts_late_...` |
| m17 rank rounded down | refused | refused | the two `stats::tests` rank tests |
| m18 live append by `add_event_batch` | passed (a) | refused | `live::tests::given_the_streams_open_then_the_quotes_and_one_more_are_appended_one_at_a_time` and the run's calls test |
| m19 streams from the beginning | passed (b) | refused | `live::tests::given_events_stored_before_the_streams_open_then_they_are_not_delivered` |
| m20 stream errors skipped | passed (a) | refused | `live::tests::given_a_stream_that_yields_an_error_...` (it runs to its 10 s limit) |
| m21 `live-10` from `last` | refused | refused | the round tests and the binary test |
| m23 minus sign dropped | refused | refused | `stats::tests::given_two_instants_...`, `..._returns_late_...` |
| m24 failed append skipped | passed (a) | refused | `append::tests::given_an_append_that_fails_then_the_measurement_fails` |

Of round 1's 17 survivors, 14 are now refused. m10, m11 and m14 still
pass.

### m10: building the batch inside the timed span (class a), still passes

```diff
--- append.rs, fn timed_append
-        let events = batch(first, size);
         let (sequences, took) = within("an append", async {
             let started = Instant::now();
-            let sequences = store.add_event_batch(events).await;
+            let sequences = store.add_event_batch(batch(first, size)).await;
```

Every append-10 and append-100 sample then includes making the quotes.
The only span test, `given_an_append_that_waits_before_and_after_the_store_then_the_sample_holds_both_waits`,
checks a lower bound (at least 40 ms) and an upper bound of one second.

Test needed: the test store records the `Instant` at which each append
call is entered and returns. Assert that each sample is at most a small
margin (for example 1 ms) above the store's own span, for sizes 1 and 100.

### m11: the pause ignored (class a), still passes

```diff
--- live.rs, fn measure_live
-            tokio::time::sleep(PAUSE).await;
+            let _ = PAUSE;
```

`given_a_number_of_events_then_each_append_waits_the_pause_first`
asserts that 10 appends take at least `PAUSE * 10` (20 ms). Without the
pause, on this machine in a debug build, they took 20.9 ms, 22.4 ms and
22.7 ms: the memory store's own deliveries take about 2 ms each, so the
bound is met without any pause. It passed on 10 of 10 runs.

Test needed: the test store records the `Instant` of each append call
and of each event its streams yield. Assert that each append call after
the first starts at least `PAUSE` after the previous event's last
delivery. This does not depend on how long a delivery takes.

### m14: "last" taken in channel order (class b), still passes

```diff
--- live.rs, fn measure_live
-                    .push(samples.iter().copied().max().unwrap_or(i64::MIN));
+                    .push(samples.last().copied().unwrap_or(i64::MIN));
```

As in round 1: the channel order differs from the time order only when
two readers interleave between `Instant::now()` and `send`.

Test needed: move the reduction for one event into a function of its
samples, and test it with samples out of order (`[5, 9, 3]` gives 9).

## New variants against the changed code

### Refused

- **n01.** The last uncounted event not appended
  (`for n in 0..=warmup + count` becomes `0..warmup + count`). Refused by
  six tests, among them
  `live::tests::given_the_streams_open_then_the_quotes_and_one_more_are_appended_one_at_a_time`
  and the run's calls test.
- **n06.** `queried` returns once any stream has opened (`all` becomes
  `any`). Refused by 14 tests.
- **n07.** The PostgreSQL block measured on memory stores
  (`run_store("postgres", || std::future::ready(memory_store()), ...)`).
  Refused by `binary::given_a_cluster_that_is_not_there_then_the_binary_says_so_and_exits_with_status_1`.
- **n11.** "Last" as the smallest sample (`.max()` becomes `.min()`).
  Refused by `live::tests::given_several_streams_..._the_last_of_each_event_is_its_largest`.
- **n15.** A stale earlier sequence skipped (`if got < seq { continue; }`
  before the check). Refused on 3 of 3 runs by
  `live::tests::given_a_stream_that_delivers_each_event_twice_...`.
- **n18.** A failed live append returns no samples instead of failing.
  Refused by `live::tests::given_an_append_that_fails_then_the_measurement_fails`.
- **n19.** `check_sequences` compares with `<`, not `<=`. Refused by
  `append::tests::given_a_sequence_not_above_the_one_before_then_the_append_fails`.
- **n20.** A failure on the uncounted last event ignored
  (`Err(_) if n == warmup + count => break`). Refused by three live
  tests.
- **n21.** `CALL_DEADLINE` as 30 ms, not 30 s. Refused by five append
  and live timing tests.

### Passed

#### n02: the last uncounted event counted, the first counted one left out (class a)

```diff
--- live.rs, fn measure_live
-            if (warmup..warmup + count).contains(&n) {
+            if (warmup + 1..=warmup + count).contains(&n) {
```

An off-by-one on the range's bounds. The count stays right, so every
count check passes; the warm-up test passes because its slow appends are
the warm-up ones. One sample in every live case is then the uncounted
event's, and the first counted event's is lost.

Test needed: a test store whose last append (index warmup + count)
returns 60 ms after storing its event, as `slow_first` does for the
first calls (for example a `slow_from(index)`). Assert that no sample is
below -30 ms. The symmetric test, with the first counted append slow
and `warmup` 0, asserts that one sample is below -30 ms.

#### n03: a case's store not shut (class a)

```diff
--- run.rs, fn run_store
             let lines = on(Arc::clone(&store), transport, case, plan).await;
-            store.shut().await?;
             write_lines(out, name, transport, &lines?)?;
```

The tests show that `Shut::shut` closes a memory store and a PostgreSQL
store, but none shows that `run_store` calls it. With this variant each
store is closed only by being dropped, which on PostgreSQL closes the
live half without waiting for its tasks to end, while the next case's
store starts. The report says each case closes its store at its end. I
did not measure a change in any figure.

Test needed: the test store counts calls to `shut`. In
`calls_of_a_round`, assert that each of the 10 stores was shut once.

#### n04: a failed case skipped, and the run succeeds (class a)

```diff
--- run.rs, fn run_store
             store.shut().await?;
-            write_lines(out, name, transport, &lines?)?;
+            if let Ok(lines) = lines {
+                write_lines(out, name, transport, &lines)?;
+            }
```

A case that fails then writes no line, and the run ends with status 0.
The Go harness writes a failed long-poll case as a line naming its error,
so a reader comparing the two reports would not see that the Rust case
failed. No test gives `run_store` a store that fails.

Test needed: `run_store` with a factory that makes
`TestStore::new().faulty(Fault::AppendsFailFrom(0))`; assert that it
returns an error starting "an append failed" and that nothing was
written for that case.

#### n05b: sequences checked within a call but not across calls (class b)

```diff
--- append.rs, fn measure_appends
-    let mut last = None;
+    let last = None;
     ...
-        last = check_sequences(last, &sequences, size)?;
+        check_sequences(last, &sequences, size)?;
```

This also passes `cargo clippy -- -D warnings`. A store that returns a
sequence not above the previous call's is not refused. Only a broken
store or client returns that.

Test needed: a test store fault that makes `add_event` return the same
sequence twice (or one lower); assert that `measure_appends` fails with
"an append returned sequence".

#### n08: one PostgreSQL table for every case (class a)

```diff
--- targets.rs, fn postgres_store
-        TABLES.fetch_add(1, Ordering::Relaxed)
+        TABLES.load(Ordering::Relaxed)
```

The same happens with `format!("bench_rust_{}", std::process::id())`.
The schema applies again without error, so every PostgreSQL case after
the first runs on a table that already holds the earlier cases' events.
This is round 1's m13 on PostgreSQL. The run's calls test refuses it on
memory stores; on PostgreSQL the database test checks only labels and
counts.

Test needed: in `database_tests`, call `postgres_store` twice and assert
that the second store's historical read is empty after an append to the
first; or, after `run_all`, list the tables named `bench_rust_<pid>_%` and
assert there are 10.

#### n09: the pause in microseconds (class a)

```diff
--- live.rs
-pub(crate) const PAUSE: Duration = Duration::from_millis(2);
+pub(crate) const PAUSE: Duration = Duration::from_micros(2);
```

A slip of units, the same in effect as m11. The same test would refuse it.

#### n10: the single quote built inside the timed span (class a)

```diff
--- append.rs, fn timed_append
-        let params = quote(first);
         let (seq, took) = within("an append", async {
             let started = Instant::now();
-            let seq = store.add_event(params).await;
+            let seq = store.add_event(quote(first)).await;
```

The size-1 form of m10. On the memory store, append-1 samples are a few
microseconds, so making a quote is a large part of each one. The test
needed for m10 refuses both.

#### n12: the server's own stop ignored (class b)

```diff
--- run.rs, fn on
-            stop(serving).await?;
+            let _ = stop(serving).await;
```

A server task that ended by itself during a case is not reported. Only a
failed server does that, and the calls through it would usually fail
too. `targets::tests` tests `stop`, but nothing tests that `on` uses its
result.

Test needed: hard to reach without a server that stops on cue. Recorded
as a gap.

#### n13: a failure to shut a store ignored (class b)

```diff
--- run.rs, fn run_store
-            store.shut().await?;
+            let _ = store.shut().await;
```

Only a close that fails or misses its deadline reaches this.

Test needed: the test store's `shut` returns an error when told to;
assert that `run_store` fails with it.

#### n14: an event before any append accepted (class b)

```diff
--- live.rs, fn queried
-            Yielded::Event(seq) => {
-                return Err(BenchError::new(format!(
-                    "stream {stream} delivered sequence {seq} before any append"
-                )));
-            }
+            Yielded::Event(_) => {}
```

With `Start::Now` and a correct store, nothing arrives here; only a
store that yields an event from before "now" reaches it. With m19 as
well, `given_events_stored_before_the_streams_open_...` still refuses
the pair through `deliver`'s sequence check.

Test needed: a test store fault whose stream yields one stored event as
soon as it opens; assert that `measure_live` fails with "before any
append".

#### n16: a lost delivery tolerated once one stream has delivered (class a)

```diff
--- live.rs, fn deliver
         let Some(arrival) = next_arrival(arrivals, deadline).await? else {
+            if !samples.is_empty() { break; }
             return Err(BenchError::new(format!(
```

After 5 s, an event that some streams delivered and others did not is
counted with fewer samples, and the run goes on. Lost deliveries are a
real input: the report records Go's long-polling client losing events.
The round test would see a wrong count only if a loss happened during
it. No test has a stream lose an event.

Test needed: a test store fault whose stream 1 (or any one stream) skips
one event; assert that `measure_live` with two streams fails with "was
not delivered to every stream". It waits `DELIVERY_DEADLINE` (5 s),
within the 10 s per-test limit.

#### n17: the end of a stream not reported as such (class b)

```diff
--- live.rs, fn read
-            None => break format!("stream {stream} ended"),
+            None => return,
```

The run still fails: at once with "every live stream's reader stopped"
when every stream ends, or after 5 s with "was not delivered" when one
does. Only the reason given is lost, for a store or server that ends a
live stream.

Test needed: a test store fault whose stream ends after its first
event; assert that `measure_live` fails with "stream 0 ended".

## Class (c) variants that passed

- **n05.** The sequence check removed from `measure_appends`, with
  `check_sequences` kept alive by an `expect(dead_code)` written for the
  purpose. The plain deletion fails the lint gate, so passing it takes
  the contrived edit. n05b is the plausible form and is listed above as
  class (b). The test needed for n05b would refuse this too.

## Go harness (bench/go), not in the gate

`go test ./...` passes at ef772ce once the `replace` directory
`../../../gotoes` exists. `TestMeasureAppendsCountsOnlyTheCountedCalls`
and `TestMeasureLiveCountsEachDeliveryAndTheLastOfEachEvent` are new; they
check counts and that "last" is the largest. Each of these passed
`go test -count=1 ./...`:

- g01: `"max_ns": summary.P99` in `write` (round-1 m01);
- g02: live warm-up counted (`if n < count`);
- g03: append warm-up counted (`if call < count`);
- g04: `time.Sleep(livePause)` removed;
- g05: every size by the batch method (`if size == 0`);
- g06: `quoteParams` called after `started := time.Now()`;
- g07: the uncounted last event counted
  (`if n > warmup && n <= warmup+count`), as n02;
- g08: HTTP batches of 10 attempted (`c.size > 10`), which fails the run
  at run time because `eventclient` has no batch append;
- g09: a stream error skipped (`continue`);
- g10: the sequence check dropped (the lint-clean form
  `_, _ = last, sequences`).

The Go side's output fields, warm-up boundaries, pause, append method and
error handling are not checked by `go test`.

## Summary

Of round 1's 17 survivors, 14 are refused now; m10, m11 (both class a)
and m14 (class b) still pass. Of 21 new variants, 9 were refused. 12
passed: n02, n03, n04, n08, n09, n10 and n16 are class (a); n05b, n12,
n13, n14 and n17 are class (b). n05 is class (c). The unchanged commit
fails about one run in thirteen on two tests whose count-0 cases assert
what `measure_live` does not promise. This is round 2, so the verdict
is capped.

## Confirm pass at 2edec45

Commit 2edec457e0a188a066e17474cc86470d8022f036. Not a new round: this
re-checks the round-2 result on the final commit. Work was done in a
scratch worktree at 2edec45 with its own target directory and
`CARGO_BUILD_JOBS=4`; each run was `cargo nextest run -p gotoes-bench
--no-fail-fast` under a timeout, with the PostgreSQL setup script, so the
database tests ran too.

What changed since ef772ce outside `reviews/`: comments in
`crates/gotoes-bench/src/append.rs` (the doc comment of
`measure_appends`, no code); `TIDY.md`;
`docs/measurements/2026-12-10-latency.md`; and the `test:` commit
7164e60, which removed case `(2, 0)` from
`live::tests::given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails`
and case `count = 0` from
`live::tests::given_a_stream_that_yields_an_error_then_the_measurement_fails`,
with a comment on each. No other code or test changed.

### (1) The unchanged commit no longer fails now and then

- The whole suite, 41 runs at 2edec45 with no edit: 41 passed, 0
  failed (50 tests each).
- The two edited tests alone, 200 runs: 200 passed, 0 failed.

At ef772ce the same suite failed 5 of 65 runs, every failure in the two
removed cases. Entry 14 is done by 7164e60.

### (2) The two edited tests still refuse what they refused in round 2

Each variant applied to a clean tree at 2edec45 and run 3 times.

| Variant | Diff (in `live.rs`) | Result, 3 of 3 runs |
|---|---|---|
| m12 (sequence check dropped) | `if got != seq \|\| delivered[stream] {` becomes `if false && (got != seq \|\| delivered[stream]) {` | refused by `..._delivers_each_event_twice_...` |
| m12, the `delivered` half kept | the same line becomes `if delivered[stream] {` | refused by `..._delivers_each_event_twice_...` |
| n15 (stale earlier sequence skipped) | `if got < seq { continue; }` after `let got = event_seq(arrival)?;` | refused by `..._delivers_each_event_twice_...` |
| m20 (stream errors skipped) | `Some(Err(error)) => break format!(...)` in `read` becomes `Some(Err(_)) => continue,` | refused by `..._yields_an_error_...` (also a timeout of the PostgreSQL round test on 2 of 3 runs) |
| n20 (failure on the uncounted last event ignored) | `deliver(...).await?` becomes a `match` with `Err(_) if n == warmup + count => break` | refused by `..._delivers_each_event_twice_...` and `live::tests::given_an_append_that_fails_then_the_measurement_fails` |

Round 2 listed n20 as refused by three live tests; it is now refused by
two. The third was the error test's count-0 case, which 7164e60 removed;
with counted events the error arrives during a counted delivery, before
the break can apply. The cases kept (counts 1 and 3) still refuse every
duplicate and stream-error variant round 2 tried.

One split of m12 passed, 3 of 3 runs:

```diff
--- live.rs, fn deliver
-        if got != seq || delivered[stream] {
+        if got != seq {
```

This is c01 below. It was tried only to see which half of the check
the duplicate test depends on; it is listed so that the founder can read
it, not as a new hunt.

### (3) Round-2 survivors still pass

Each run 3 times at 2edec45; each passed 3 of 3: m10, m11, m14, n02,
n03 (the diffs above, unchanged). The code they edit is unchanged since
ef772ce, so the other survivors (n04, n05b, n08, n09, n10, n12, n13,
n14, n16, n17) stand as in round 2.

### c01: a second delivery to one stream not checked within one event (class b)

With only `got != seq` checked, a stream that delivers the event awaited
twice fills two of the event's samples. If every other stream then
delivers that event, one of them arrives during the next event's
`deliver` and fails the sequence check, so the run still fails. The
results change only when one stream delivers an event twice and another
stream never delivers it: the event is counted with two samples from one
stream, and the run goes on. That needs a duplicate and a loss of the
same event at once on different streams, outside realistic use; a
careless author could drop the check thinking the sequence check
covers it, so it is (b), not (c).

Test needed: a test store fault in which stream 0 delivers one event
twice and stream 1 does not deliver it; `measure_live` with two streams
fails with "stream 0 delivered sequence".

### Result

No class (a) or (b) survivor of round 2 was refused by the changes since
ef772ce; entries 1 to 13 stand, entry 14 is done, and c01 is added as
entry 15. The verdict stays capped.

## Entries for TIDY.md

1. `reviews/H3/adversary.md`, m10 and n10, class (a): building the
   quotes inside the timed span passes. Test needed: the test store
   records the entry and return of each append call; each sample is at
   most a small margin above that span, for sizes 1 and 100.
2. `reviews/H3/adversary.md`, m11 and n09, class (a): the live pause
   removed, or written in microseconds, passes; the 20 ms bound is met
   by the memory store's own delivery time. Test needed: each append
   call after the first starts at least `PAUSE` after the previous
   event's last delivery, using times recorded by the test store.
3. `reviews/H3/adversary.md`, m14, class (b): "last" taken in channel
   order passes. Test needed: the per-event reduction as a function,
   tested with samples out of order.
4. `reviews/H3/adversary.md`, n02, class (a): a live case that counts
   the uncounted last event and leaves out the first counted one passes.
   Test needed: a test store whose last append returns late; no sample
   is below -30 ms.
5. `reviews/H3/adversary.md`, n03, class (a): `run_store` not shutting a
   case's store passes. Test needed: the test store counts `shut` calls;
   each of a round's 10 stores is shut once.
6. `reviews/H3/adversary.md`, n04, class (a): a failed case skipped
   without a line, with the run succeeding, passes. Test needed:
   `run_store` with a store whose appends fail returns that error.
7. `reviews/H3/adversary.md`, n05b, class (b): sequences not checked
   across calls passes. Test needed: a store that returns a repeated
   sequence makes `measure_appends` fail.
8. `reviews/H3/adversary.md`, n08, class (a): one PostgreSQL table for
   every case passes. Test needed: two `postgres_store` calls give
   separate tables (or a round leaves 10 `bench_rust_<pid>_%` tables).
9. `reviews/H3/adversary.md`, n12, class (b): a server stop result
   ignored in `on` passes. Test needed: none practical without a server
   that stops on cue; recorded as a gap.
10. `reviews/H3/adversary.md`, n13, class (b): a failed `shut` ignored
    passes. Test needed: a test store whose `shut` fails makes
    `run_store` fail.
11. `reviews/H3/adversary.md`, n14, class (b): an event before any
    append accepted by `queried` passes. Test needed: a stream that
    yields a stored event on opening makes `measure_live` fail with
    "before any append".
12. `reviews/H3/adversary.md`, n16, class (a): a delivery lost on one
    stream tolerated after the deadline passes. Test needed: a stream
    that skips one event makes `measure_live` fail with "was not
    delivered to every stream".
13. `reviews/H3/adversary.md`, n17, class (b): a stream's end not
    reported as such passes. Test needed: a stream that ends after one
    event makes `measure_live` fail with "stream 0 ended".
14. **Done** by 7164e60 (0 failures in 41 runs of the suite and 200 of
    the two tests at 2edec45). The entry was:
    `reviews/H3/adversary.md`, the gate itself: the count-0 cases of
    `live::tests::given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails`
    and `live::tests::given_a_stream_that_yields_an_error_then_the_measurement_fails`
    fail about one run in thirteen at the unchanged commit. Remove them
    or make them assert `Ok` with no samples.
15. `reviews/H3/adversary.md`, c01 (confirm pass at 2edec45), class
    (b): `deliver` checking only `got != seq`, without the second
    delivery to one stream, passes. Test needed: a stream that delivers
    one event twice while another stream does not deliver it makes
    `measure_live` with two streams fail with "stream 0 delivered
    sequence".
