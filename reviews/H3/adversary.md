Commit: e8428c4e8a216883a4d6b5726ca58b00a736935f
Verdict: fail

# Slice H3: adversary review, round 1

Base 6f5d8b6. The work was done in a scratch worktree with its own target
directory. Every variant was run with
`cargo nextest run -p gotoes-bench --no-fail-fast` under a 600 s timeout.
The PostgreSQL setup script ran each time, so the database round test ran
too. The unchanged commit passes 39 of 39.

The lead asked whether the harness could report a wrong number while its
tests pass. It can. The tests pin the summary arithmetic, the signed time,
the payloads and the span that live delivery times. They do not pin:

- which field of the summary each output figure takes;
- what the run passes to the measuring functions (size, warm-up, the
  client for "http");
- whether warm-up samples are left out;
- which append method is used;
- the pause;
- one store per case;
- failures in the middle of a case.

The round tests check only the labels, the counts, that the figures are
in order, and that each figure is under a second.

## Variants refused by a test

- **m12.** In `deliver`, the sequence check is dropped
  (`if got != seq || delivered[stream]` becomes `if delivered[stream]`).
  Caught by
  `live::tests::given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails`.
- **m15.** The live arrival is timed when the main loop receives it, not
  in the reader
  (`let (stream, at) = (arrival.stream, Instant::now());`). Caught by
  `live::tests::given_an_append_that_returns_late_then_the_delivery_is_timed_from_its_return`.
- **m16.** Live delivery is timed from the append's call, not its return
  (`let returned = Instant::now();` moved above `store.add_event`). Caught
  by `..._returns_late_...` and
  `given_an_append_that_starts_late_then_the_wait_before_it_is_not_timed`.
- **m17.** The rank is rounded down
  (`(percent * sorted.len()) / 100`). Caught by
  `stats::tests::given_a_count_that_is_not_a_multiple_of_a_hundred_then_the_rank_is_rounded_up`
  and `given_samples_below_zero_...`.
- **m21.** `live-10` is summarised from `deliveries.last`, not `.each`.
  Caught by the run test, the database round test and the binary test,
  through the count.
- **m23.** `signed_nanos` drops the minus sign. Caught by
  `stats::tests::given_two_instants_...` and `live::tests::..._returns_late_...`.

## Variants that passed every test

Each diff is against `crates/gotoes-bench/src/`.

### m01, m02, m03: an output figure from the wrong field (class a)

```diff
--- run.rs (m01)
-            "max_ns": summary.max,
+            "max_ns": summary.p99,
--- run.rs (m02)
-            "median_ns": summary.median,
+            "median_ns": summary.p90,
--- run.rs (m03)
-            "p99_ns": summary.p99,
+            "p99_ns": summary.max,
```

All three passed. Every round test summarises 100 samples or fewer. For
n <= 100, ceil(0.99 n) = n, so p99 equals max, and `assert_line` only
checks that the figures are in order. With the default plan of 2000
appends a case, max and p99 differ, so each of these is a copy-paste
mistake that mislabels a figure in every real report.

Test needed: a unit test of `write_lines` with a `Summary` whose five
figures all differ (for example count 5, median 10, p90 20, p99 30,
max 40). It asserts each field of the line it writes, and also the
`store` and `transport` fields.

### m04: "http" lines measured on the embedded store (class a)

```diff
--- run.rs, fn on
-            let (client, serving) = served(store).await?;
-            let measured = measure(Arc::new(client), case, plan).await;
+            let (_client, serving) = served(Arc::clone(&store)).await?;
+            let measured = measure(store, case, plan).await;
```

This passed. The server is started, but the calls go to the store
directly, so every "http" line holds embedded figures. The round tests
see only the labels.

Test needed: a test of `on(store, Transport::Http, case, plan)` that
shows the calls went through the server. Two ways would do it: a store
whose `HealthReporter` or append records that a request came through the
router, or, more simply, a store whose append waits only when it is
reached through the server. A cheaper check: the run test asserts that
the memory "http" append-1 median is above the embedded one. That check
depends on timing and is weaker.

### m05: the append size ignored in the run (class a)

```diff
--- run.rs, fn measure
-            let samples = measure_appends(&*store, size, plan.warmup, plan.appends).await?;
+            let samples = measure_appends(&*store, 1, plan.warmup, plan.appends).await?;
```

This passed. The append-10 and append-100 lines then measure single
appends. `measure_appends` is tested with a size, but `measure` is not.

Test needed: call `measure(Arc::clone(&store), Case::Append(10), plan)`
on a `Delayed` store and assert, through `deliveries(&store)`, that
(warmup + appends) * 10 events were appended. Do the same for
`Case::Live(n)`: warmup + deliveries events.

### m06: warm-up not passed by the run (class a)

```diff
--- run.rs, fn measure
-            let samples = measure_appends(&*store, size, plan.warmup, plan.appends).await?;
+            let samples = measure_appends(&*store, size, 0, plan.appends).await?;
-                measure_live(store, streams, plan.warmup, plan.deliveries, LIVE_PAUSE).await?;
+                measure_live(store, streams, 0, plan.deliveries, LIVE_PAUSE).await?;
```

This passed. No warm-up is made, so the first, cold calls are counted.

Test needed: the same `measure` test as for m05, with warmup > 0,
asserting the number of events stored.

### m07, m08: warm-up samples counted, measured ones left out (class a)

```diff
--- append.rs, fn measure_appends (m07)
-        if call >= warmup {
+        if call < count {
--- live.rs, fn measure_live (m08)
-            if n >= warmup {
+            if n < count {
```

Both passed. The count stays right, but the samples kept are the first
`count`, so the warm-up calls are among them and the last `warmup`
measured calls are not. The tests check only the number of samples, and
the timing tests use warmup 0.

Test needed: a store whose first `warmup` appends wait (for example
50 ms) and whose later appends do not. Assert that every append sample is
under 40 ms. For live, the waits must come after the store call, so that
they shift the samples to about -50 ms; assert that every live sample is
above -40 ms.

### m09, m18: the wrong append method (class a)

```diff
--- append.rs, fn timed_append (m09: every size by add_event_batch)
-    if size == 1 {
+    if size == 0 {
--- live.rs, fn deliver (m18)
-    let appended = store.add_event(quote(n)).await;
+    let appended = store.add_event_batch(std::iter::once(quote(n)).collect()).await.map(|s| s[0]);
```

Both passed. The documented contract is that a size of 1 uses
`add_event`, and the Go harness does the same. Here append-1 and the live
cases time `add_event_batch`, which on PostgreSQL and through the server
is a different path. `Delayed` wraps both methods alike, so no test can
tell them apart.

Test needed: a test store that counts calls to `add_event` and
`add_event_batch`. Assert that `measure_appends(_, 1, ..)` and
`measure_live` make only `add_event` calls, and that size 10 makes only
batch calls.

### m10: building the batch inside the timed span (class a)

```diff
--- append.rs, fn timed_append
-        let events = batch(first, size);
-        let started = Instant::now();
-        let sequences = store.add_event_batch(events).await;
+        let started = Instant::now();
+        let sequences = store.add_event_batch(batch(first, size)).await;
```

This passed. Every append-10 and append-100 sample then includes making
10 or 100 quotes (string formatting), which the module says is excluded.
The 15 ms/25 ms `Delayed` test only shows that the store's own time is
included.

Test needed: a test store that records the `Instant` its `add_event_batch`
is entered and the `Instant` it returns. Assert that each sample is no
more than a small margin above the store's own span. A margin of 1 ms is
wide against scheduling but narrow against making 100 quotes in a debug
build. If that is too tight to hold, make the quote builder injectable
only through the existing function arguments; a test knob is not allowed.

### m11: the pause ignored (class a)

```diff
--- live.rs, fn measure_live
-            tokio::time::sleep(pause).await;
+            let _ = pause;
```

This passed. Without the pause, the next append can be made before every
reader is waiting again. `LIVE_PAUSE` exists to stop exactly that, so the
live figures would change.

Test needed: run `measure_live` with a pause of 20 ms and warmup + count
= 5. Assert that it takes at least 100 ms, or that the events' stored
times are at least 20 ms apart.

### m13: one memory store shared by every case (class a)

```diff
--- run.rs, fn run_all
+    let shared = Arc::new(memory_store()?);
     for transport in [Transport::Embedded, Transport::Http] {
         for case in CASES {
-            let store = Arc::new(memory_store()?);
+            let store = Arc::clone(&shared);
```

This passed. Each case after the first then runs on a store that already
holds every earlier case's events, against the module's "each case has a
store of its own". This is a plausible refactor, and it changes the
figures for the later cases.

Test needed: in `database_tests`, after `run_all`, list the tables named
`bench_rust_<pid>_%`. Assert there are 10 and that each holds the events
of one case. This refuses the PostgreSQL form of the mistake. The memory
form needs the store factory passed into `run_all` as an argument, or a
`measure`-level test cannot reach it. I record that as a gap for the lead
to decide.

### m14: "last" taken in channel order, not as the largest (class b)

```diff
--- live.rs, fn measure_live
-                    .push(samples.iter().copied().max().unwrap_or(i64::MIN));
+                    .push(samples.last().copied().unwrap_or(i64::MIN));
```

This passed. Each reader takes its time and then sends, so the channel
order differs from the time order only when two readers interleave
between `Instant::now()` and `send`. The figure then differs by
nanoseconds to microseconds.
`given_several_streams_..._the_last_of_each_event_is_its_largest` catches
it only on a run where that interleaving happens.

Test needed: move the reduction for one event into a function of the
samples, and test it with samples out of order (for example [5, 9, 3]
gives 9).

### m19: streams started from the beginning, not from now (class b)

```diff
--- live.rs, fn read
-        .with_start(Start::Now)
+        .with_start(Start::Beginning)
```

This passed. Each case's store is new and empty, so the stream sees the
same events. The figure changes only where a store's live path after an
empty historical phase differs from its path from now, or together with
m13.

Test needed: append one quote before `measure_live` opens its streams.
With `Start::Now` the measurement succeeds; with `Start::Beginning`,
`queried` refuses the early delivery.

### m20: stream errors skipped (class a)

```diff
--- live.rs, fn read
-            Some(Err(error)) => break format!("stream {stream} failed: {error}"),
+            Some(Err(_)) => continue,
```

This passed. No test gives the harness a stream that yields an error.
With this variant, a failing stream ends the run as "stream N ended" or
as a 5 s delivery timeout, and the error itself is lost. If a stream
yields an error and then goes on, the run carries on as if nothing
happened.

Test needed: a test store whose stream yields one `Err` after the first
event. Assert that `measure_live` fails with "stream 0 failed:" and the
error.

### m24: a failed append skipped (class a)

```diff
--- append.rs, fn measure_appends
-        let (sequences, took) = timed_append(store, call * size, size).await?;
+        let Ok((sequences, took)) = timed_append(store, call * size, size).await else { continue };
```

This passed. No test has an append fail. A case with failures reports
fewer samples, and the line still has the right label. In a live case,
the same kind of edit cannot produce a sample, because the sequence is
needed.

Test needed: a test store whose third append fails. Assert that
`measure_appends` returns an error containing "an append failed" for
size 1 and for size 10.

## Class (c) variants that passed

None. Every variant above could be written without meaning to.

## Go harness (bench/go), not in the gate

I did not run Go variants. `harness_test.go` tests only `summarise`,
`signedNanos` and the quote payloads. Nothing tests `measureAppends`,
`measureLive`, `runCase` or `write`. So the Go forms of m01 to m03,
m04 to m08, m09, m10, m11, m20 and m24 would all pass `go test ./...`.
The Go side's output mapping (`main.go`, `write`) and its transport
choice are as unchecked as the Rust side's.

## Summary

Of 23 variants, 6 were refused and 17 passed every test. Of the 17,
15 are class (a) (m01, m02, m03, m04, m05, m06, m07, m08, m09, m10, m11,
m13, m18, m20, m24) and 2 are class (b) (m14, m19). The verdict is fail.
The tests most needed are:

1. a `write_lines` test with distinct figures (m01 to m03);
2. a `measure`/`on` test that checks what was appended and through which
   transport (m04, m05, m06);
3. a warm-up test with a store whose first calls differ (m07, m08);
4. a test store that counts calls by method (m09, m18).
