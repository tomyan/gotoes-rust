Commit: b1514af2bfa83e904dc1a94979008db59549ef8d
Verdict: capped

# Test-adversary review, slice R1, round 11 (confirm pass; the cap applies)

Reviewed `git diff --stat 7313cc7 b1514af`. Outside `reviews/`, it
changes documents only: `PLAN.md` (decision 92's text on decision 103's
open case), `TIDY.md` (item 1's "Still open" case restated, with a second
example of two filters) and `spec/README.md` (finding 1 restates the same
case). `git diff --stat 7313cc7 b1514af -- crates golden Cargo.toml
Cargo.lock scripts clippy.toml` is empty: no library code, test, golden
file, build file or check script changed. Round 8's results therefore
stand unchanged, and no mutation runs were made in this round.

TIDY.md at b1514af still names `reviews/R1/adversary.md` for every
survivor, with the same text as at 7313cc7 (the diff touches item 1
only): item 14 (round 5, E, class (b)), item 15 (round 7, V5, class (a)),
item 16 (round 7, V6, class (b)) and item 17 (round 8, A3 to A11, B2, C1,
C2 class (a); B1 class (b)). The entries in "Entries for TIDY.md" below
are unchanged.

Class (a) and (b) variants still pass, and this is round eleven, so the
cap applies and the verdict is `capped`.


# Test-adversary review, slice R1, round 10 (confirm pass; the cap applies)

Reviewed `git diff --stat e896927 7313cc7`. Outside `reviews/`, it
changes documents only: `PLAN.md` (decision 92's text on decision 103),
`TIDY.md` (item 1 gains a "Still open" case for the founder before slice
LB1; item 13 records the founder's decision of 2026-12-26) and
`spec/README.md` (finding 1 names the same open case). `git diff --stat
e896927 7313cc7 -- crates golden Cargo.toml Cargo.lock scripts
clippy.toml` is empty: no library code, test, golden file, build file or
check script changed. Round 8's results therefore stand unchanged, and no
mutation runs were made in this round.

TIDY.md at 7313cc7 still names `reviews/R1/adversary.md` for every
survivor, with the same text as at e896927: item 14 (round 5, E, class
(b)), item 15 (round 7, V5, class (a)), item 16 (round 7, V6, class (b))
and item 17 (round 8, A3 to A11, B2, C1, C2 class (a); B1 class (b)). The
entries in "Entries for TIDY.md" below are unchanged.

Class (a) and (b) variants still pass, and this is round ten, so the cap
applies and the verdict is `capped`.


# Test-adversary review, slice R1, round 9 (confirm pass; the cap applies)

Reviewed `git diff --stat a54d943 e896927`. Outside `reviews/`, it
changes documents only: `GO-FINDINGS.md`, `MAPPING.md`, `PLAN.md`,
`TIDY.md` and `spec/README.md`, recording the founder's answers of
2026-12-26. `git diff --stat a54d943 e896927 -- crates golden Cargo.toml
Cargo.lock scripts clippy.toml` is empty: no library code, test, golden
file, build file or check script changed. Round 8's results therefore
stand unchanged, and no mutation runs were made in this round.

TIDY.md at e896927 still names `reviews/R1/adversary.md` for every
survivor: item 14 (round 5, E, class (b)), item 15 (round 7, V5, class
(a)), item 16 (round 7, V6, class (b)) and item 17 (round 8, A3 to A11,
B2, C1, C2 class (a); B1 class (b)). The entries in "Entries for
TIDY.md" below are unchanged.

Class (a) and (b) variants still pass, and this is round nine, so the cap
applies and the verdict is `capped`.

# Test-adversary review, slice R1, round 8 (confirm pass; the cap applies)

Reviewed `git diff 3d2a5a2 a54d943 -- crates`. It changes testkit code
only: two fault tests in `contract/fault_tests/resolved_start_tests.rs`,
`resolved_start_runs_its_cases` (`Fault::LatestNStartNone`, on
`resolved_start::resolved_start`) and `reopened_runs_each_case`
(`Fault::StartTimeAlwaysNone`, on `resolved_start::reopened::each_case`,
now `pub(in crate::contract)`); and in the kit's `start_time` case the
earlier time is the literal `2026-12-03 8:30 UTC` and the interval's time
is bounded above by `earliest + made.elapsed()`. No library code changed,
so E (round 5) stands, and V5 and V6 (round 7) stand: no test was added
for either.

Worked in a detached worktree of a54d943 under the scratch directory,
with its own target directory, `CARGO_BUILD_JOBS=2`, every command under
`timeout`. Baseline: `cargo nextest run -p gotoes-testkit --no-fail-fast`,
291 passed. Each attempt was applied alone, run with that command, and
reverted. The survivors only take checks away or widen a bound, so none
can fail a workspace test that passes at baseline; to confirm this, two
workspace runs were made (`cargo nextest run --workspace --no-fail-fast`):
one with A5, A6, A8, B2 and C1 applied together, and one with A9 alone.
Both had 3035 passed. The worktree and its target directory are removed.

Result: the new tests refuse what they target, a runner that runs nothing
(A1, A2), and `reopened_runs_each_case` refuses an `each_case` without
its interval case (A7). They do not refuse a runner that leaves out
some cases. Each runner test checks only that the runner fails under
one fault, and it fails as soon as any one case it still runs refuses
that fault. The kit's other suites have a "runs each case" test that
checks the failure names the case (`query_start_runs_each_case`,
`all_stores_runs_each_case`, `window_tests::the_suite_runs_each_delivery`);
these runners do not. Further, `assert_query_start` can drop its call to
`resolved_start` (A9) and every test still passes, so neither the memory
store nor PostgreSQL would run any resolved-start case. In the `start_time` case, the
earlier time set to the case's clock (B2) or the upper bound widened (C1,
C2) passes; each lets through a store with a plausible fault. With E,
V5 and V6 still open, the cap applies and the verdict is `capped`. The
survivors are added to "Entries for TIDY.md" at the end.

`resolved_start.rs` is `crates/gotoes-testkit/src/contract/resolved_start.rs`,
`reopened.rs` is `crates/gotoes-testkit/src/contract/resolved_start/reopened.rs`,
`query_start.rs` is `crates/gotoes-testkit/src/contract/query_start.rs`.
The tests named are in `gotoes-testkit`'s `contract::fault_tests`.

### Wrong implementations that were caught

| | Wrong version | Refused by |
|---|---|---|
| A1 | `resolved_start` body replaced by `let _ = factory;` | `resolved_start_tests::resolved_start_runs_its_cases` |
| A2 | `each_case` body replaced by `let _ = factory;` | `resolved_start_tests::reopened_runs_each_case` |
| A7 | `each_case` without `reopened_from_an_interval` | `resolved_start_tests::reopened_runs_each_case` |
| C3 | `earliest` lowered by a further ten minutes (`now - ten_minutes - ten_minutes`) | five tests, among them `resolved_start_tests::resolved_start_keeps_the_memory_store` and `memory_store::the_memory_store_keeps_the_query_start_contract` (the upper bound, `earliest + elapsed`, falls below the memory store's time) |

### Wrong implementations that passed

291 passed in `gotoes-testkit` for each one; no test caught any.

#### A3, A4, A6, A11. `resolved_start` leaves out cases (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (A6; A11 is the same with latest_n_with_matches)
     for delivery in [Delivery::default(), Delivery::Live] {
         latest_n_with_matches(factory, delivery).await;
         latest_n_without_matches(factory, delivery).await;
-        start_time(factory, delivery).await;
         latest_of_schema_type(factory, delivery).await;
     }
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (A4)
-    reopened::each_case(factory).await;
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (A3)
-    for delivery in [Delivery::default(), Delivery::Live] {
-        latest_n_with_matches(factory, delivery).await;
-        latest_n_without_matches(factory, delivery).await;
-        start_time(factory, delivery).await;
-        latest_of_schema_type(factory, delivery).await;
-    }
     reopened::each_case(factory).await;
```

`resolved_start_runs_its_cases` uses `Fault::LatestNStartNone`, which
`latest_n_with_matches`, `latest_n_without_matches` and
`reopened_from_the_latest_n` all refuse, so it passes while any one of
them is still run. Under A6 a store that reports a wrong start time, or
none, passes the kit's `assert_query_start` on every delivery (the
reopened interval case would catch `StartTimeAlwaysNone`, but not a
store that reports a wrong time that still delivers the same events).
Leaving a new case out of its runner is a mistake an author makes
without intent, and it lets a broken store pass the kit, so I class
these (a). A3, the whole loop deleted, is a larger edit, but it needs no
intent either and the same test refuses it.

Test needed: `resolved_start_runs_each_case`, built like
`query_start_runs_each_case`: under each fault, the failure of
`resolved_start::resolved_start` starts with
`contract case failed: <case>: `. A probe at a54d943 shows faults that
exist give three of the cases first: `LatestNStartNone`,
`ResolvedStart/Historical/LatestNWithMatches`; `StartTimeAlwaysNone`,
`ResolvedStart/Historical/StartTime`; `StartAtOne(LatestOfSchemaType)`,
`ResolvedStart/Historical/LatestOfSchemaType`. `LatestNWithoutMatches`
and the reopened cases need a fault that only they refuse (none exists:
every fault probed fails an earlier case first).

#### A5. `resolved_start` runs the historical delivery only (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs
-    for delivery in [Delivery::default(), Delivery::Live] {
+    for delivery in [Delivery::default()] {
```

No test runs the suite on a fault that only a live case refuses. A store
whose live streams report a wrong start passes the four live cases'
checks (the reopened cases are live, but test only a reopen, not the
start of a `LatestN` stream with matches, say). Class (a). Test
needed: as `window_tests::the_suite_runs_each_delivery` does, a fault
that breaks the start of live streams only, under which
`resolved_start::resolved_start` fails with
`ResolvedStart/Live/LatestNWithMatches`.

#### A8, A10. `each_case` leaves out a reopened case (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start/reopened.rs   (A8; A10 is the same with reopened_from_a_schema_type)
     reopened_from_an_interval(factory).await;
     reopened_from_a_schema_type(factory).await;
-    reopened_from_the_latest_n(factory).await;
```

`reopened_runs_each_case` uses `StartTimeAlwaysNone`, which only the
first case refuses, so it refuses A7 (in the table above) and nothing after. Class (a)
as for A6. Test needed, all with faults that exist (probe at a54d943): the
failure of `reopened::each_case` names `ResolvedStart/Live/ReopenedFromAnInterval`
under `StartTimeAlwaysNone`, `ResolvedStart/Live/ReopenedFromASchemaType`
under `StartAlwaysNone`, and `ResolvedStart/Live/ReopenedFromTheLatestN`
under `LatestNStartNone`.

#### A9. `assert_query_start` does not run `resolved_start` (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/query_start.rs
     historical(factory).await;
-    super::resolved_start::resolved_start(factory).await;
 }
```

Added in this slice (14c8890). Without it, no store runs any case of
the resolved-start suite: the memory store's and PostgreSQL's
`keeps_the_query_start_contract` tests still pass, and so do all 3035
tests in the workspace. `query_start_runs_each_case` lists the five
earlier cases only. Forgetting to wire a new suite into its parent is an
easy mistake, and it removes slice R1's contract from every store's
tests. Class (a). Test needed: in `query_start_runs_each_case`, the entry
`(Fault::StartTimeAlwaysNone, "ResolvedStart/Historical/StartTime")`
(probed at a54d943: under that fault `assert_query_start` fails first in
that case).

#### B2. The earlier time is the case's clock (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs
-        let hour_before = time::macros::datetime!(2026-12-03 8:30 UTC);
+        let hour_before = time::macros::datetime!(2026-12-03 9:30 UTC);
```

The faults the start time test uses (`StartTimeAlwaysNone`,
`StartTimeNeverNone`) do not depend on the value. Under B2, a store whose
`Time` stream reports its clock's time and not the time asked for passes
the case, because the case's `ManualClock` stays at 09:30: the case asks
for 09:30 and the store's clock reads 09:30. At 08:30 that store is refused. A
slip in a literal is careless, and a store that confuses a `Time` start
with the time the query was made is a plausible fault, so I class it (a).
Test needed: a fault under which a `Time` stream reports the store's
clock, and `start_time_refuses_a_wrong_time` run under it.

#### C1, C2. The interval's upper bound widened (class a)

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (C1)
-        let latest = earliest + made.elapsed();
+        let latest = gotoes::Clock::now(&clock) + made.elapsed();
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (C2)
-                && time <= latest + Duration::from_micros(1),
+                && time <= latest + Duration::from_hours(1),
```

C1 is the pre-a54d943 expression without its `- ten_minutes`. Under
either, a store whose `Interval` stream reports the clock's time, not
the clock less the interval, passes the case; the reopened interval case
does not refuse it either (reopening from a later time on a case whose
next event comes after it delivers the same events). No fault gives that
time, so only the kept memory store, which reports the exact time, tests
the bound, and a wide bound still holds it. Class (a). Test needed: a
fault under which an `Interval` stream reports the store's clock, and
`start_time_refuses_a_wrong_time` run under it.

#### B1. The earlier time is an hour after the case's clock (class b)

```diff
-        let hour_before = time::macros::datetime!(2026-12-03 8:30 UTC);
+        let hour_before = time::macros::datetime!(2026-12-03 10:30 UTC);
```

The comment becomes untrue, but the case still requires the time asked for
back, and a store that reports its clock is still refused (09:30 is not
10:30). What gets through is a store that reports the later of a past
`Time` start and something such as its clock or its first event, for
`Time` starts only (the interval case refuses it for intervals). That is
not a realistic store, so I class it (b). Test needed: a fault under
which a `Time` stream reports the later of its start and the store's
clock, refused by `start_time_refuses_a_wrong_time`.

### The same code in effect

- C4, `let latest = earliest + made.elapsed() + made.elapsed();`, passed.
  The allowance is real time since the store was made, a fraction of a
  second; the memory store on a `ManualClock` reports the exact time, and
  a store whose clock runs on (PostgreSQL's suite) is right anywhere in
  that allowance. No store a test could build, without a store clock
  that does not run on, is refused by one bound and kept by the other.
  Not counted.

### Class (c) variants that passed

None in this round.


## Round 7, at 3d2a5a2 (kept as written then)

Reviewed `git diff 6a83504 6051a12`. Outside `reviews/` it is one `test:`
commit, all in `crates/gotoes-testkit`: the `resolved_start` fault tests
now check that each failure names its case and that a refused start fails
with the refusal (`a_refused_start_fails_with_the_refusal`), and a new
test, `forwarding::start_time_tests::given_a_stream_from_a_time_then_it_passes_on_the_start_time`,
checks that `ForwardedStream::start_time` passes on the store's start
time. No library code changed, so round 5's survivor E (below; `TIDY.md`,
"2026-12-23, slice R1", item 14) still passes every test.
The review was made at 6051a12, which was then rewritten as 3d2a5a2 with
the same tree and parent (`git diff 6051a12 3d2a5a2` is empty, both trees
f5de0ef): the push refused it as a `test:` commit because it also adds
`mod start_time_tests;` in `crates/gotoes-testkit/src/forwarding.rs`, a
file that is not a test file, so only its subject and message changed, to
a `slice(R1):` commit.

Worked in a detached worktree of 6051a12 under the scratch directory, with
its own target directory, `CARGO_BUILD_JOBS=2`, every command under
`timeout`. Baseline: `cargo nextest run -p gotoes-testkit --no-fail-fast`,
289 passed. Each attempt was applied alone, run with that command, and
reverted; the two that passed were then run across the workspace
(`cargo nextest run --workspace --no-fail-fast`, 3033 passed each). The
worktree and its target directory are removed.

Result: the new tests refuse the four wrong versions they target (V1, V3,
V4, and V2 for the name) and two more (V7, V8). Two further wrong versions
passed: V5, class (a), and V6, class (b). With E, three survivors of class
(a) or (b) stand. The cap applies, so the verdict is `capped`; V5 and V6
are added to "Entries for TIDY.md" at the end.

### Wrong implementations that were caught

`resolved_start.rs` is `crates/gotoes-testkit/src/contract/resolved_start.rs`;
`stream.rs` is `crates/gotoes-testkit/src/forwarding/stream.rs`. The
`resolved_start_tests` named are in `contract::fault_tests`.

| | Wrong version | Refused by |
|---|---|---|
| V1 | `case` returns `String::new()` | `resolved_start_tests::{latest_n_with_matches,latest_n_without_matches,start_time,latest_of_schema_type}_refuses_a_wrong_start` (4 failed) |
| V2 | `case` swaps `"Live"` and `"Historical"` | the same four tests |
| V7 | `case` leaves out the name: `format!("ResolvedStart/{delivery}")` | the same four tests |
| V3 | the refused arm of `reported` deleted, so a refusal panics with "no start reported within 5s" | `resolved_start_tests::a_refused_start_fails_with_the_refusal` |
| V4 | `ForwardedStream::start_time`, forwarding arm, returns `Ok(None)` | `forwarding::start_time_tests::given_a_stream_from_a_time_then_it_passes_on_the_start_time` |
| V8 | forwarding arm calls `start_after` and returns `Ok(None)` after it | the same test |

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (V1)
-    format!("ResolvedStart/{delivery}/{name}")
+    String::new()
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs   (V3)
         (Ok(Ok(after)), Ok(Ok(time))) => (after, time, stream),
-        (Ok(Err(error)), _) | (_, Ok(Err(error))) => panic!("the start refused: {error}"),
         _ => panic!("no start reported within {DEADLINE:?}"),
--- a/crates/gotoes-testkit/src/forwarding/stream.rs   (V4)
-            Inner::Forwarding(stream) => stream.start_time().await,
+            Inner::Forwarding(_) => Ok(None),
```

### Wrong implementations that passed

#### V5. A refused query's stream answers `start_time` with no time (class a)

289 passed in `gotoes-testkit`, 3033 across the workspace. No test caught it.

```diff
--- a/crates/gotoes-testkit/src/forwarding/stream.rs
+++ b/crates/gotoes-testkit/src/forwarding/stream.rs
@@ -109,7 +109,7 @@ where
     async fn start_time(&mut self) -> Result<Option<time::OffsetDateTime>, E> {
         match &mut self.inner {
             Inner::Forwarding(stream) => stream.start_time().await,
-            Inner::Refused(error) => Err(error()),
+            Inner::Refused(_) => Ok(None),
         }
     }
 }
```

`ForwardedStream::start_time` is new in this slice. Its refused arm is not
reached by any test: `forwarding::tests::given_a_refused_query_then_its_stream_gives_the_error_every_time_and_never_ends`
checks `start_after` and the polls of a refused stream, not `start_time`.
The test's own comment, and the type's promise, is that a refused query's
stream "gives the error from every poll and every start". Under V5 a kit
user that refuses `QueryEvents` and asks the stream for its start time
gets `Ok(None)`, "no start time", in place of the refusal. The server's
`open_read` (`crates/gotoes-server/src/routes/window.rs`) asks
`start_after` first and stops at its error, so the server's tests do not
reach it either. Treating a refused stream as one with no time is a
mistake an author can make without intent, so I class it (a).

Test needed: in that forwarding test, after the first `start_after`,
`assert_eq!(refused.start_time().await, Err(Error::StoreClosed));`.

#### V6. `reported` reports a refusal of `start_after` only (class b)

289 passed in `gotoes-testkit`, 3033 across the workspace. No test caught it.

```diff
--- a/crates/gotoes-testkit/src/contract/resolved_start.rs
+++ b/crates/gotoes-testkit/src/contract/resolved_start.rs
@@ -65,7 +65,7 @@ async fn reported<S: EventStore>(
     let time = tokio::time::timeout(DEADLINE, stream.start_time()).await;
     match (after, time) {
         (Ok(Ok(after)), Ok(Ok(time))) => (after, time, stream),
-        (Ok(Err(error)), _) | (_, Ok(Err(error))) => panic!("the start refused: {error}"),
+        (Ok(Err(error)), _) => panic!("the start refused: {error}"),
         _ => panic!("no start reported within {DEADLINE:?}"),
     }
 }
```

`a_refused_start_fails_with_the_refusal` uses `Fault::StartAlwaysRefused`,
which refuses `start_after` only (`faulty_stream_tests.rs`); no fault
refuses `start_time` alone. Under V6 a store whose `start_time` refuses
while `start_after` answers still fails every `ResolvedStart` case, but
with "no start reported within 5s" in place of the refusal, so the person
reading the failure looks for a hang that is not there. Only the text of
a failure changes, and only for a store with that fault, so I class it (b).

Test needed: a fault that refuses `start_time` only (for example
`Fault::StartTimeAlwaysRefused` in `faulty_tests.rs`, handled in
`FaultyStream::start_time`), and a test like
`a_refused_start_fails_with_the_refusal` under it that checks the failure
contains "the start refused".

### Class (c) variants that passed

None in this round.


## Round 6, at 6a83504 (kept as written then)

Reviewed `git diff 396bf29 bc53d1b`. Outside `reviews/` and `TIDY.md` it
changes one line, a doc comment in `crates/gotoes-memorystore/src/live.rs`
(the field `start` of `LiveRead`: "is not the position" becomes "is not
always the position"). No code and no test changed, so round 5's results
stand and no mutation run was made again; no worktree was needed.
The review was made at bc53d1b, which was then rewritten as 6a83504 with
the same tree (`git diff bc53d1b 6a83504` is empty, both trees 2da3b57):
the push refused it as a `slice:` commit that adds no test lines, so only
its subject and message changed, to a `tidy:` commit.

`TIDY.md`, "2026-12-23, slice R1", item 14 records round 5's one survivor,
E (class (b)), and names `reviews/R1/adversary.md`, with the test that
would refuse it. E still passes every test, since nothing it depends on
changed. The verdict is `capped`. The "Entries for TIDY.md" section at the
end is unchanged.


## Round 5, at 396bf29 (kept as written then)

Reviewed `git diff d96da7b 396bf29`: the PostgreSQL test
`database_tests::live_tests::reported_start_tests::given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start`,
meant to refuse round 4's P1, and changes to comments in
`crates/gotoes-memorystore/src/live.rs` and
`crates/gotoes-postgres/src/ordered_reader/live.rs`. Then further wrong
versions of `start_live` and `latest_n_live` in
`crates/gotoes-postgres/src/ordered_reader/live.rs`.

Worked in a detached worktree of 396bf29 with its own target directory
(`CARGO_BUILD_JOBS=2`), every command under `timeout`, PostgreSQL through
the nextest setup script. Baseline: `cargo nextest run --no-fail-fast -p
gotoes-postgres`, 998 passed. Each attempt was applied alone, run with
the same command, then reverted. The worktree is removed.

Result: P1 is refused. Of twelve further wrong implementations, eleven
were caught or are the same code in effect. One passed: E, an empty
window lowered to `to_seq`. I class it (b). The verdict is `capped`.

### P1, run again

P1 (round 4, below; `git show dc5b3bb:crates/gotoes-postgres/src/ordered_reader/live.rs`
over the file): 997 passed, 1 failed. Refused by
`reported_start_tests::given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start`
(`left: "expiring", right: "later"`).

### Wrong implementations that passed

#### E. An empty live `LatestN` window starts at the bound lowered to `to_seq` (class b)

998 passed. No test caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/live.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
@@ async fn latest_n_live
         Ok(match (bound, self.window) {
-            (Some(bound), Some(gotoes::StartWindow::Empty)) => bound.get(),
+            (Some(bound), Some(gotoes::StartWindow::Empty)) => {
+                self.selection.to_seq.map_or(bound, |t| t.min(bound)).get()
+            }
             _ => start,
         })
```

The window itself is selected at or below the bound lowered by `to_seq`
(`start_below`, `lowered`; MAPPING.md row 209: "lowered further by
`to_seq`"), so carrying the same lowering into the empty case is an easy
slip. Decision 94 and MAPPING.md row 257 say an empty window starts at
"the highest sequence when the query started, as a `Start::Now` stream
of the same delivery on the same store reports it", on PostgreSQL live
"the bound fixed when the stream opened". `Now` ignores `to_seq`, and the
memory store's `starts` reports `state.highest` whatever the `to_seq`.

I confirmed it with a probe test, not committed, in
`reported_start_tests`:

```rust
let table = LiveTable::started().await;
for id in ["first", "second", "third", "fourth"] {
    table.append(id).await;
}
table.reader_at(4).await;
let filters = vec![gotoes::Filter::default().with_aggregate_ids(["delivery-9"])];
let options = live(latest(1)).with_to_seq(seq(2));
let mut stream = table.store.query_events(filters, options).await;
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(4)));
```

It passes at 396bf29. Under E it fails with `left: Some(Seq(2)), right:
Some(Seq(4))`.

What goes wrong: only the reported start (and the position, which equals
it) changes, from the bound to `to_seq`. The stream selects no event
above `to_seq`, so it delivers nothing either way, and a reopen after
either number delivers nothing. The two stores then report different
starts for the same query, which decision 94 set out to end. Why the
tests miss it: `given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`
covers `to_seq` only with windows that hold events, and the empty-window
tests (`given_an_append_held_above_the_bound_…`,
`given_the_store_clock_behind_the_database_…`) and the kit's
`LatestN` cases use no `to_seq` below the bound.

Why class (b), not (a): the inputs are a live stream whose `to_seq` is
already below the store's watermark when it opens, so it can deliver no
event appended later, and whose query matches nothing at or below
`to_seq`. Applications do not send such a stream in normal use, and no
event delivered changes. Not (c): it is one plausible line, with no
input singled out.

Test needed: the probe above in `reported_start_tests.rs`, or better a
kit case (`assert_query_start` or the `LatestN` start cases) so that both
stores are held to it: a live `LatestN` stream with a `to_seq` below the
highest sequence and no matching event at or below `to_seq` reports the
highest sequence when it opened.

### Wrong implementations that were caught or are the same code

All in `crates/gotoes-postgres/src/ordered_reader/live.rs`. "Refused by"
names the tests outside the two kit runs (`kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`,
`served_kit_tests::…served_store_keeps_them`), which also failed where
noted.

| Variant | Diff | Refused by |
|---|---|---|
| A | read from Go's position (`latest_n_below`), report the bound for an empty window: P1 written as a split of `started_after` from `position` | `given_the_store_clock_behind_the_database_…` (1 failed) |
| B | read from the bound, report 0 for an empty window | `given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`, `given_the_store_clock_behind_the_database_…`, both kit runs |
| C | P2 again: `self.window` read before `latest_n_below` sets it | the same four |
| D | `(Start::LatestN(_), Some(_))` only, so a bound of `None` falls to `resolve_start` | `stream_tests::given_a_reader_that_covers_no_sequence_when_latest_streams_open_then_they_deliver_every_later_event`, `not_ready_tests::given_the_endpoint_down_when_the_stream_opens_and_another_process_appends_and_checkpoints_then_the_stream_starts_at_the_beginning`, `reported_start_tests::given_a_reader_not_ready_then_now_and_after_seq_report_at_once_and_latest_n_waits` |
| F | empty window at `bound - 1` | `given_an_append_held_above_the_bound_…`, `given_the_store_clock_behind_the_database_…`, both kit runs |
| G | any window, not only an empty one, at the bound | 15 failed, among them `limit_tests::given_a_live_stream_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count` and `kit_tests::given_the_start_position_contract_then_the_store_keeps_it` |
| H | P3 again: empty window at `highest_assigned()` at the first poll | `given_an_append_held_above_the_bound_…`, `kit_tests` |
| J | `Now` at `highest_assigned()` in place of the bound | 25 failed, among them `kit_tests::given_the_start_position_contract_then_the_store_keeps_it` |
| Q | position 0 (Go's memory-store cursor) for a window of `n` or fewer events, reported start unchanged | 11 failed, among them `limit_tests::given_a_live_stream_of_latest_n_with_a_larger_limit_…` and `reported_start_tests::given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window` |
| R | Q for fewer than `n` only | `reported_start_tests::given_a_stream_ended_at_its_limit_then_it_still_reports_its_start_and_window`, both kit runs |
| I | `Some(Empty) \| None` treated as empty | passed (998), but not a wrong implementation: after `latest_n_below` returns `Ok`, `self.window` is always `Some` (`latest_n_below` sets `Empty` for no bound; `resolve_start` sets it for `LatestN`), so the code behaves the same |

### Class (c) variants that passed

None in this round. The round-2 point still stands, as TIDY.md item 12
records: the kit's one-filter namespace case uses a namespace every event
of the case has.

## Round 4, at d96da7b (kept as written then)

Reviewed `git diff dc5b3bb d96da7b`: both stores' live `LatestN` streams
now read on from the start they report (`crates/gotoes-memorystore/src/start.rs`;
`crates/gotoes-postgres/src/ordered_reader/live.rs`, `latest_n_live`),
and the memory store's new test
`live::start_tests::given_the_clock_set_back_then_a_live_latest_n_stream_delivers_nothing_at_or_below_its_start`.

Worked in a detached worktree of d96da7b with its own target directory
(`CARGO_BUILD_JOBS=2`), every command under `timeout`. Baseline: `cargo
nextest run --no-fail-fast -p gotoes-memorystore -p gotoes-server -p
gotoes-client -p gotoes-postgres -p gotoes-testkit`, 2110 passed
(PostgreSQL through the nextest setup script). Each memory-store attempt
was applied alone and run with `-p gotoes-memorystore -p gotoes-testkit
-p gotoes-client -p gotoes-server` (1113 tests); each PostgreSQL attempt
with `-p gotoes-postgres` (998 tests with my probe below), and P1 also
with `-p gotoes-server`. Each was then reverted. The worktree is removed.

Result: round 3's survivors are all refused. Under the new rule the
intended code is M1's, and both Go's position (dc5b3bb's `starts`) and
its `>=` variant (M2) are refused by the new memory-store test. Of four
wrong implementations of the PostgreSQL change, one passed: P1, Go's
position for an empty window (dc5b3bb's `start_live`). I class it (a),
because the case needs no clock set back (see below). The verdict is
`capped`.

### Round 3's survivors, run again

The diffs are against `crates/gotoes-memorystore/src/start.rs`.

| Variant | What it does now | Refused by |
|---|---|---|
| MG: Go's cursor (dc5b3bb's `start.rs` in full) | position `None` for a window of `n` or fewer and for an empty window | `live::start_tests::given_the_clock_set_back_then_a_live_latest_n_stream_delivers_nothing_at_or_below_its_start` (1 failed) |
| M2 on Go's cursor (dc5b3bb's `start.rs`, `selected.len() >= n`) | position `None` for fewer than `n` and for an empty window | the same test (1 failed) |
| M1b, the other way round now: empty window reads from `state.highest`, a window that holds events keeps Go's `below.filter(\|_\| more)` | position `None` for fewer than or exactly `n` | the same test (1 failed) |
| M1c, the other way round now: `None => unread(state.highest)`, a window that holds events reads from `below` | empty window reads from the first event | the same test (1 failed) |

M1 itself is the code at d96da7b, so it is not a wrong implementation
under the new rule.

### Other wrong implementations of the memory store's `starts` (all caught)

| Variant | Diff | Refused by (first two) |
|---|---|---|
| MH | `LatestN` position always `state.highest` | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count`, `live::start_tests::given_fewer_events_than_the_latest_window_when_read_live_then_each_comes_and_then_a_later_one`; 15 failed |
| MN | `Start::Now => unread(state.highest)` (position `None`) | `limit_tests::given_a_live_read_from_now_with_a_limit_then_it_counts_appended_events_only`, `live::reported_start_tests::given_a_stream_from_now_then_it_reports_the_highest_sequence_before_and_after_delivering`; 14 failed |

The new test covers none, fewer than `n` and exactly `n` selected, so
each way of letting the position fall below the reported start for one of
those windows is refused.

### Wrong implementations of PostgreSQL's `start_live` that passed

#### P1. An empty live `LatestN` window reads from 0, Go's position, and reports the bound (class a)

998 passed without my probe. No test in the commit caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/live.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
-            (Start::LatestN(_), _) => self.latest_n_live(bound).await?,
+            (Start::LatestN(_), _) => self.latest_n_below(bound).await?,
...
-        self.started_after = match self.selection.start {
-            Start::LatestOfSchemaType(_) => self.boundary_start(),
+        self.started_after = match (&self.selection.start, bound, self.window) {
+            (Start::LatestN(_), Some(bound), Some(gotoes::StartWindow::Empty)) => bound.get(),
+            (Start::LatestOfSchemaType(_), _, _) => self.boundary_start(),
             _ => position,
         };
```

This is `start_live` as it was at dc5b3bb (applied by `git show
dc5b3bb:crates/gotoes-postgres/src/ordered_reader/live.rs`). TIDY.md item
13 records that the PostgreSQL side has no test. It says a test "needs a
clock that can be set back in that suite". That is not so. The two halves
of PostgreSQL's live read judge expiry on different clocks: the window and
the table pages use the database's `NOW()` (`query_sql.rs`, `NOT_EXPIRED`).
The buffer read in `live_stream.rs` (`next`, `matches_query(metadata,
selection, now)`) uses the store's clock. A store clock that is behind
the database's is enough. I confirmed this with a probe test, not
committed, in `database_tests::live_tests::reported_start_tests`. It uses
a store clock fixed at the real time when the test begins:

```rust
let table = LiveTable::new().await;
let opened = time::OffsetDateTime::now_utc();
let clock = ProbeClock(Arc::new(Mutex::new(opened)));   // now() fixed; instant and sleep the system's
let store = table.store.with_clock(clock.clone());
super::start(&store).await.expect("started");
let params = super::quote("expiring")
    .with_erasure(gotoes::ErasureConfig::at(opened + Duration::from_millis(1000)));
store.add_event(params).await.expect("append");
let mut all = store.query_events(Vec::new(), live(Start::Beginning)).await;
assert_eq!(id_of(&mut all).await, "expiring");          // the reader has buffered sequence 1
tokio::time::sleep(Duration::from_millis(1500)).await;  // expired by the database's NOW()
let mut stream = store.query_events(Vec::new(), live(latest(1))).await;
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
store.add_event(super::quote("later")).await.expect("append");
assert_eq!(id_of(&mut stream).await, "later");
```

It passes at d96da7b. Under P1 it fails with `left: "expiring", right:
"later"`. The stream reports 1, then delivers the event at sequence 1 from
the buffer, against `QueryStart`'s "every event the stream delivers is
above it".

Why class (a), not (b) as the memory store's M1 was in round 3: the
memory store needs its one clock set back. Here the inputs are ordinary
(a live `LatestN` stream, events with an erasure expiry), and the
condition is a store host whose clock runs behind the database server's.
That is ordinary in deployment, and the clock does not have to move back.
Delivery changes only when a matching event's expiry falls between the
two clocks' readings at the open, a window as wide as the skew. That is
rare, but it is realistic. Not (c): P1 is the previous commit's code as
an author wrote it.

Test needed: the probe above (or one like it on the suite's own
helpers), in `live_tests/reported_start_tests.rs`. An uncommitted test of
this shape,
`given_the_store_clock_behind_the_database_then_an_empty_latest_n_stream_delivers_nothing_at_or_below_its_start`,
appeared in the original working tree while I worked (not mine; it also
touches `ordered_reader/live.rs`). I did not review it, and it is not
part of d96da7b.

### Wrong implementations of PostgreSQL's `start_live` that were caught

| Variant | Diff | Refused by |
|---|---|---|
| P2 | `latest_n_live` reads `self.window == Some(Empty)` before calling `latest_n_below`, which sets it, so an empty window starts and reports 0 | `reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`, `kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`, `served_kit_tests::…served_store_keeps_them` (and my probe) |
| P3 | N1 on the new code: an empty window starts at `highest_assigned()` at the first poll, not the bound | `reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`, `kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them` |
| P4 | emptiness judged as `start == 0` in place of the window, so a window whose first event is sequence 1 starts at the bound | `reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`, `start_rule_tests::given_a_held_sequence_below_the_latest_row_when_a_latest_n_stream_opens_then_it_delivers_the_held_event`, `not_ready_tests::…delivers_from_its_bound`, both kit runs |

Not run: reporting Go's start (0) while reading from the bound. Its
reported start is `None` for an empty window, and
`given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`
asserts `Some(seq(1))`.

### Class (c) variants that passed

None in this round. The round-2 point still stands, as TIDY.md item 12
records: the kit's one-filter namespace case uses a namespace every event
of the case has.

## Round 3, at dc5b3bb (kept as written then)

Reviewed `git diff 4121d0a dc5b3bb`: the new PostgreSQL test
`database_tests::live_tests::reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`,
and the memory store's `start::starts`, which now gives both the reported
start and the live position (`crates/gotoes-memorystore/src/start.rs`,
`live.rs`, `query.rs`).

Worked in a detached worktree of dc5b3bb with its own target directory
(`CARGO_BUILD_JOBS=2`), every command under `timeout`. Baseline: `cargo
nextest run -p gotoes-memorystore -p gotoes-server -p gotoes-client -p
gotoes-postgres -p gotoes-testkit`, 2109 passed (PostgreSQL through the
nextest setup script). Each memory-store attempt was applied alone and run
with `cargo nextest run --no-fail-fast -p gotoes-memorystore -p
gotoes-testkit -p gotoes-client -p gotoes-server` (1112 tests), then
reverted.

Result: N1 is refused. Of twelve wrong implementations of `starts`, four
passed: M1, M1b, M1c and M2. All four give a `LatestN` live stream the
position one below its reported start (or `state.highest`) where Go's
cursor gives none. M1 is the code as it was at 4121d0a. They change no
event delivered while the store's clock only moves forward. They change
what is delivered when the clock moves back past an event's expiry, and
they change the stream's `Debug` output (`live_after`) for ordinary
inputs. Class (b). The verdict is `capped`.

### Which position is right is open

I judged M1 and M2 against dc5b3bb, which takes Go's cursor as the
position. The cold review of the same commit (`reviews/R1/cold.md`, third
round, finding 1, not yet committed when I wrote this) uses the same
clock-goes-back case to show that Go's position breaks
`QueryStart::start_after` ("every event the stream delivers is above it").
It says Go leaves this open, and it asks the founder to choose between the
reported start as the position on both stores and Go's position with the
exception documented. If the founder chooses the reported start, M1 is the
intended code and dc5b3bb's behaviour is what a test must refuse. Either
way, at dc5b3bb no test fixes the position in this case, so a change in
either direction passes. The test needed below is the same case, with its
expected events following the founder's choice. While I worked,
uncommitted changes appeared in the original working tree (not mine)
that add such a test to `live/start_tests.rs` for the reported-start
rule. I did not review them.

### N1, run again

N1 (round 2, below) applied to `crates/gotoes-postgres/src/ordered_reader/live.rs`
at dc5b3bb, `cargo nextest run -p gotoes-postgres --no-fail-fast`: 996
passed, 1 failed. Refused by
`database_tests::live_tests::reported_start_tests::given_an_append_held_above_the_bound_then_an_empty_latest_n_stream_reports_the_bound`
(`left: Some(Seq(2)), right: Some(Seq(1))`). `highest_assigned` reads the
identity sequence, which counts the held append, so the test does not
need the later append my round-2 probe made.

### Wrong implementations of `starts` that passed

The diffs are against `crates/gotoes-memorystore/src/start.rs` at dc5b3bb.

#### M1. The live `LatestN` position is the reported start (class b)

1112 passed. No test caught it.

```diff
-                return reported(state.highest);
+                return Starts { reported: state.highest, position: state.highest };
...
-                position: below.filter(|_| more),
+                position: below,
```

This is the behaviour at 4121d0a, which the cold confirm pass found
(`reviews/R1/cold.md` finding 1) and which dc5b3bb set out to undo. No
test was added with the fix, so putting the old code back passes.

M1b (only the empty window: `position: state.highest`) and M1c (only the
window of `n` or fewer: `position: below`) are each half of M1. Each
passed, 1112 tests.

#### M2. "More than `n`" counted as "`n` or more" (class b)

1112 passed. No test caught it.

```diff
-            let more = usize::try_from(n.get()).is_ok_and(|n| selected.len() > n);
+            let more = usize::try_from(n.get()).is_ok_and(|n| selected.len() >= n);
```

When exactly `n` events are selected, the position is one below the first
of them, where Go's `cursorBeforeLatestN` (`len(matching) <= n`) gives
none.

#### What goes wrong, and why the tests miss it

A live stream reads from its position the events its selection accepts
at each poll (`live.rs`, `poll_event`). While the clock only moves forward,
no event at or below the M1/M2 position can be accepted later: it was not
selected at the open, and expiry only hides events. So delivery is the same
and every test passes. Two things differ:

1. A store whose clock moves back past an event's expiry. An event expired
   at the open becomes visible again. Go's cursor (0) delivers it; M1 and
   M2 skip it. I confirmed this with probe tests, not committed, in
   `live/start_tests.rs`. They use a `Clock` whose `now` can be set back,
   because `ManualClock` only moves forward:

   ```rust
   // t0 = ManualClock::DEFAULT_START; BackClock: Arc<Mutex<OffsetDateTime>>
   append_expiring(&store, "early", quote_received("acme", "1"), t0 + Duration::from_secs(1));
   *clock.0.lock().expect("lock") = t0 + Duration::from_secs(2);
   append(&store, "kept");                       // omitted for the empty window
   let mut stream = live_from(&store, Vec::new(), Start::LatestN(NonZeroU32::new(5).expect("n")));
   *clock.0.lock().expect("lock") = t0;
   assert_eq!(next_ids(&mut stream, 1).await, ["early"]);
   ```

   At dc5b3bb all three cases pass: n = 5 with one selected, n = 5 with
   none selected, and n = 1 with one selected. Under M1 the first gives
   `["kept"]` and the second times out at `next_within`'s deadline. Under
   M2 the third gives `["kept"]`.
2. `Debug`. `QueryStream`'s `Debug` writes the live position (MAPPING.md:
   "a live position"). Before the first event, a `LatestN` stream that
   selected `n` or fewer writes `QueryStream { live_after: None }` at
   dc5b3bb. Under M1 it writes `QueryStream { live_after: Some(Seq(1)) }`
   in the probes above, and under M2 it does so for exactly `n`. The only
   `Debug` test (`traits::tests::given_a_live_read_then_it_is_never_terminated_and_its_debug_names_its_position`)
   uses `Start::Beginning`.

Class (b), not (a): the only change to the events delivered needs the
store's clock to move back past an event's expiry while the stream is
open. The `Debug` text changes for ordinary inputs, but it is diagnostic
output, not a result an application reads. Not (c): M1 is the earlier code
as an author wrote it, and M2 is a one-character boundary slip.

Test needed: in `live/start_tests.rs`, live `LatestN` streams that select
none, fewer than `n` and exactly `n` events, on a clock set back past the
expiry of an event below the window. Under dc5b3bb's rule (Go's cursor)
each delivers that event first (the probes above). Under the reported-start
rule none delivers it. Or, more cheaply, though it pins only the position: the
`Debug` of such streams before their first event is
`QueryStream { live_after: None }`, and with more than `n` selected it is
`Some` of one below the first of the window.

### Wrong implementations of `starts` that were caught

| Variant | Diff | Refused by (first two) |
|---|---|---|
| M3 | `LatestN` position always `None` | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_then_appended_events_make_up_the_count`, `live::start_tests::given_events_the_query_leaves_out_among_the_latest_when_read_live_latest_two_then_the_two_it_selects_come`, and ten more |
| M4 | `Now` position `None` | `limit_tests::given_a_live_read_from_now_with_a_limit_then_it_counts_appended_events_only`, `live::reported_start_tests::given_a_stream_from_now_then_it_reports_the_highest_sequence_before_and_after_delivering` |
| M5 | `below.filter(\|_\| !more)` | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_…`, `contract::fault_tests::query_start_tests::query_start_keeps_the_memory_store` |
| M6 | reported start also filtered by `more` (N6 again) | `the_memory_store_keeps_the_query_start_contract`, `routes::stream::start_tests::given_latest_n_then_the_stream_starts_where_the_store_says`; 9 failed |
| M7 | empty window reports `None` | `live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`, `resolved_start_keeps_the_memory_store`; 9 failed |
| M8 | position the first of the window, not one below | `limit_tests::given_a_live_read_of_latest_n_with_a_larger_limit_…`, `live::start_tests::given_events_the_query_leaves_out_among_the_latest_…` |
| M9 | reported start the first of the window, not one below | `the_memory_store_keeps_the_query_start_contract`, `resolved_start_keeps_the_memory_store` |
| M10 | `selected.len() > n + 1` | `query_start_keeps_the_memory_store`, `the_memory_store_keeps_the_query_start_contract` |

### Class (c) variants that passed

None in this round. The round-2 point still stands, as TIDY.md item 12
records: the kit's one-filter namespace case uses a namespace every event
of the case has.

## Round 2, at 4121d0a (kept as written then)

Base d7b0ab9. Worked in a worktree of 4121d0a with its own target
directory (`CARGO_BUILD_JOBS=2`). Baseline: `cargo nextest run -p
gotoes-memorystore -p gotoes-server -p gotoes-client -p gotoes-postgres -p
gotoes-testkit`, 2108 passed (PostgreSQL through the nextest setup
script). Each attempt below was applied alone, run with `cargo nextest run
--no-fail-fast` on the crates named, then reverted.

All nine round-1 survivors are now refused. Of fifteen new wrong
implementations, one passed: N1, class (a).

### Round-1 survivors, run again

| Variant | Crates run | Refused by |
|---|---|---|
| S1 (server: one filter with empty schema types not resumable) | server, client | `routes::query_start_tests::given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves`; client `suites::given_the_tests_of_every_store_then_the_client_keeps_them` |
| P1 (PostgreSQL: the same in `boundary_start`) | postgres, server | `database_tests::kit_tests::given_the_tests_of_every_store_then_the_store_keeps_them`, `served_kit_tests::…served_store_keeps_them` |
| M1 (memory: one filter holding the type and another not resumable) | memorystore, testkit | `resolved_start_keeps_the_memory_store`, `the_memory_store_keeps_the_query_start_contract` and four more |
| M1 in the server and PostgreSQL together | postgres, server | `kit_tests` and `served_kit_tests` as for P1 |
| M1 in the server only | server, client | client `suites::given_the_tests_of_every_store_then_the_client_keeps_them` |
| S2 (server: resumability judged on the request's filters), query route only | server, client | `query_start_tests::given_a_read_scope_that_narrows_the_filters_then_the_start_is_judged_on_what_it_leaves` |
| S2, stream route only | server, client | the same test |
| C1 (client: `from_time` optional on the first start) | client | `resolved_start::given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_then_it_is_a_malformed_response`, `resolved_start::given_a_live_stream_from_a_time_whose_first_start_frame_has_no_from_time_then_it_is_a_malformed_response` |
| C2 (client: historical `after: 0` resent as asked) | client | `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence` |
| P2 (PostgreSQL: empty historical `LatestN` reports the watermark) | postgres, server | `read_tests::historical_start_tests::given_latest_n_selecting_nothing_then_a_historical_read_reports_the_highest_sequence_assigned` |
| S3 (server: year-0 clamp removed) | server, client | `start_time_tests::given_the_longest_interval_or_a_time_in_1900_then_each_route_writes_its_start_time`, `start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0` |
| S4 (server: clamp at 1970) | server, client | the same two tests |

### Wrong implementations that passed

#### N1. PostgreSQL: an empty live `LatestN` reports the highest sequence assigned at the first poll, not the open's bound (class a)

Crate run: gotoes-postgres. 996 passed. No test caught it.

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/live.rs
+++ b/crates/gotoes-postgres/src/ordered_reader/live.rs
@@ -66,7 +66,9 @@ impl<S: ConnectionSource, C: Clock> OrderedReader<S, C> {
         self.started_after = match (&self.selection.start, bound, self.window) {
-            (Start::LatestN(_), Some(bound), Some(gotoes::StartWindow::Empty)) => bound.get(),
+            (Start::LatestN(_), Some(_), Some(gotoes::StartWindow::Empty)) => {
+                self.store.highest_assigned().await?.map_or(0, Seq::get)
+            }
             (Start::LatestOfSchemaType(_), _, _) => self.boundary_start(),
             _ => position,
         };
```

This is an easy mistake to make: the historical read's `reported` in
`ordered_reader/start.rs` reports `highest_assigned()` for an empty window,
and the TIDY item and MAPPING row both say "the highest sequence, as `Now`
reports it". Copying the historical rule into the live path gives this
edit.

What goes wrong: the highest sequence assigned at the first poll can be
above the open's bound. It is above the bound when an append is held open
in a transaction, or when an event was appended between the open and the
first poll. The live stream still delivers a matching event in that gap,
but a client that reopens after the reported start before the first event
(the decision 94 reopen) skips it. I confirmed this with a probe test (not
committed) in `database_tests::live_tests::reported_start_tests`:

```rust
let table = LiveTable::started().await;
table.append("before").await;
table.reader_at(1).await;
let held = hold(&table.table, "held", "delivery-9").await;
table.append("newest").await;
let filters = vec![Filter::default().with_aggregate_ids(["delivery-9"])];
let mut stream = table.stream(filters, latest(1)).await;
assert_eq!(start_of(&mut stream).await.expect("a start"), Some(seq(1)));
held.commit().await;
assert_eq!(id_of(&mut stream).await, "held");
```

It passes at 4121d0a. With N1 it fails: `left: Some(Seq(3)), right:
Some(Seq(1))`. The stream reports 3 and then delivers `held` at sequence 2.
A reopen after 3 would never deliver it. Why the tests miss it: the kit's
`reopened_from_the_latest_n` asks for the start before `between` appends,
so the highest sequence and the bound are equal there. The PostgreSQL live
tests of `LatestN` all have a window with events in it.

Test needed: the probe above, added to `reported_start_tests.rs`: an empty
live `LatestN` stream opened with an append held above the reader's
watermark reports the watermark at the open (the bound), and then delivers
the held event. A kit case would also do: a live `LatestN` stream that
matches nothing, with a matching event appended after the open and before
the first call to `start_after`, expects the highest sequence before that
append.

### Wrong implementations that were caught

- **N7.** Client: a historical query records only the window, not the
  start (`set_started` replaced by the old `set_window` in
  `historical.rs`). Refused by
  `resolved_start::given_a_historical_query_from_an_interval_cut_off_before_its_first_event_then_it_resumes_from_the_reported_time`
  and `…from_a_schema_type_cut_off…`.
- **N8.** Client: a live stream never records its first start for the
  resend (the `set_started` call removed from `live/start.rs`). Refused by
  `resolved_start::given_a_live_stream_from_an_interval_closed_before_its_first_event_…`
  and `…from_a_time_closed_before_its_first_event_…`.
- **N9.** Client: `Asked::at_time` true for `Time` only, not `Interval`.
  Refused by five tests, among them
  `resolved_start::given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_…`
  and the client's contract suite.
- **N10.** Client: the resend uses `from_time` for an `Interval` start
  only. Refused by
  `resolved_start::given_a_live_stream_from_a_time_closed_before_its_first_event_then_it_is_opened_again_from_the_reported_time`.
- **N20.** Client: `at_sequence` false for a start line with `after: 0`
  (`after.is_some_and(|after| after > 0)`). Refused by
  `resolved_start::given_a_historical_query_from_a_schema_type_cut_off_…`.
- **N6.** Memory store: a `LatestN` stream reports `None` when it selects
  `n` or fewer, the start Go's `cursorBeforeLatestN` gives. Refused by
  `live::reported_start_tests::given_a_stream_of_the_latest_n_then_it_reports_one_below_the_first_of_them`,
  `resolved_start_keeps_the_memory_store` and five more.
- **N37.** Memory store (refactored `window.rs`): the live window ignores
  the limit (`latest` in place of `delivered` in `live_window`). Refused by
  `the_memory_store_keeps_the_tests_of_every_store_on_one_thread`,
  `all_stores_keeps_the_memory_store` and two more.
- **N31.** PostgreSQL (refactored `ordered_reader/live.rs`): a live
  `LatestOfSchemaType` stream resolves its boundaries without lowering
  `to_seq` to the bound (`resolve_boundaries` and `resolve_start` in place
  of `start_below`). Refused by
  `start_rule_tests::given_a_held_sequence_below_the_latest_row_of_a_type_…`,
  `kit_tests::given_the_start_position_contract_then_the_store_keeps_it`
  and four more.
- **N32.** PostgreSQL (refactored `start_below`): `to_seq` is not restored
  after the start below the bound. Refused by thirteen tests, among them
  `stream_tests::given_a_live_latest_n_stream_when_an_event_comes_after_the_open_then_it_delivers_the_last_n_and_the_new_one`.
- **N51.** Server: `time_json` without the conversion to UTC, so a
  `from_time` sent with an offset is written back with it. Refused by
  `start_time_tests::given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0`
  and `window::tests::given_a_window_of_events_then_its_ends_are_written_in_utc_in_the_protocols_order`.

### Class (c) variants that passed

None were attempted. One point for the founder, not run: in the kit case
`latest_of_schema_type`, the one-filter-with-a-namespace case uses the
namespace `domain`, which every event in the case has. A store that
reported one below the latest event of the type in the whole table, and not
one below the filter's own boundary, would pass that case. Writing it would
take a second boundary query next to the one the selection already makes,
which is a deliberate edit. A case whose namespace (or aggregate) filter
leaves out the latest event of the type would refuse it.

### Entries for TIDY.md at round 2 (N1, refused in round 3)

- `reviews/R1/adversary.md` N1, class (a): PostgreSQL's live `LatestN`
  stream that matches nothing could report the highest sequence assigned
  at its first poll in place of the open's bound, and no test refuses it.
  Test needed: in `database_tests::live_tests::reported_start_tests`, an
  empty live `LatestN` stream opened with an append held above the
  reader's watermark reports the watermark at the open, then delivers the
  held event (the probe in N1). Alternatively, a kit case in which a
  matching event is appended after the open and before `start_after`.

### Entries for TIDY.md at round 3 (M1, M1b, M1c and M2, refused in round 4)

- `reviews/R1/adversary.md` M1 (with its halves M1b and M1c), class (b):
  the memory store's live `LatestN` position could be one below the
  reported start (or `state.highest` for an empty window), as at 4121d0a,
  where Go's `cursorBeforeLatestN` gives none, and no test refuses it.
  Delivery differs only when the store's clock moves back past an event's
  expiry; `Debug` (`live_after`) differs for ordinary inputs. Test needed:
  in `crates/gotoes-memorystore/src/live/start_tests.rs`, live `LatestN`
  streams that select none and fewer than `n` events, on a clock set back
  past the expiry of an event below the window, deliver that event first
  under Go's cursor (dc5b3bb), or do not deliver it under the
  reported-start rule (whichever the founder chooses, `reviews/R1/cold.md`
  third round, finding 1); or a `Debug` check of such streams before their
  first event.
- `reviews/R1/adversary.md` M2, class (b): `starts` could count "more
  than `n` selected" as `selected.len() >= n`, giving a window of exactly
  `n` a position where Go gives none, and no test refuses it. Test needed:
  the case above with exactly `n` selected (n = 1, one event), by delivery
  on a clock set back or by `Debug`.

### Entries for TIDY.md at round 4 (P1, refused in round 5)

- `reviews/R1/adversary.md` P1, class (a): PostgreSQL's live `LatestN`
  stream with an empty window could read from 0 (Go's position, the code at
  dc5b3bb) while it reports the open's bound, and no test in d96da7b
  refuses it. It then delivers an event at or below the start it reported
  when the store's clock is behind the database's past that event's
  expiry: the window is judged on the database's `NOW()`, the buffer read
  on the store's clock. No clock set back is needed, so TIDY.md item 13's
  "needs a clock that can be set back" is not so. Test needed: in
  `database_tests::live_tests::reported_start_tests`, a store on a clock
  fixed behind the database's, an event buffered by the reader that expires
  between the two clocks' times, then a live `LatestN(1)` stream opened
  after it expired in the database: it reports the bound and delivers the
  next append, not the expired event (the probe in round 4, P1).

## Entries for TIDY.md

- `reviews/R1/adversary.md` E, class (b): PostgreSQL's live `LatestN`
  stream with an empty window could start, and report its start, at the
  open's bound lowered to the stream's `to_seq` in place of the bound,
  and no test in 396bf29 refuses it. Delivery does not change; the
  reported start then differs from `Now`'s and from the memory store's
  (decision 94, MAPPING.md row 257). Test needed: a kit case (or one in
  `database_tests::live_tests::reported_start_tests`): with four events
  stored and the reader at 4, a live `LatestN(1)` stream whose filter
  matches nothing and whose `to_seq` is 2 reports 4 (the probe in round
  5, E).

- `reviews/R1/adversary.md` V5, class (a): `ForwardedStream::start_time`
  on a refused query's stream could return `Ok(None)` in place of the
  refusal, and no test in 6051a12 refuses it. Test needed: in
  `forwarding::tests::given_a_refused_query_then_its_stream_gives_the_error_every_time_and_never_ends`,
  `assert_eq!(refused.start_time().await, Err(Error::StoreClosed));`
  (the probe in round 7, V5).
- `reviews/R1/adversary.md` V6, class (b): the kit's `reported` in
  `contract/resolved_start.rs` could report a refusal of `start_after`
  only, so a store whose `start_time` alone refuses fails with "no start
  reported within 5s" in place of the refusal, and no test in 6051a12
  refuses it. Test needed: a fault that refuses `start_time` only, and a
  fault test under it that checks the failure contains "the start
  refused" (the probe in round 7, V6).

- `reviews/R1/adversary.md` round 8, A3, A4, A6, A11, class (a): the
  kit's `resolved_start` runner (`contract/resolved_start.rs`) could
  leave out any of its cases (one case, the delivery loop, or
  `reopened::each_case`), and no test in a54d943 refuses it:
  `resolved_start_runs_its_cases` checks only that the runner fails under
  `Fault::LatestNStartNone`. Test needed: `resolved_start_runs_each_case`,
  as `query_start_runs_each_case`, checking the failure names
  `ResolvedStart/Historical/LatestNWithMatches` under `LatestNStartNone`,
  `ResolvedStart/Historical/StartTime` under `StartTimeAlwaysNone` and
  `ResolvedStart/Historical/LatestOfSchemaType` under
  `StartAtOne(LatestOfSchemaType)`, with new faults for
  `LatestNWithoutMatches` and the reopened cases.
- `reviews/R1/adversary.md` round 8, A5, class (a): `resolved_start`
  could run the historical delivery only, and no test in a54d943 refuses
  it. Test needed: a fault that breaks the start of live streams only,
  under which the runner fails with `ResolvedStart/Live/LatestNWithMatches`
  (as `window_tests::the_suite_runs_each_delivery`).
- `reviews/R1/adversary.md` round 8, A8, A10, class (a): `reopened::each_case`
  could leave out its schema type or `LatestN` case, and no test in
  a54d943 refuses it (`reopened_runs_each_case` refuses only a missing
  interval case). Test needed: the failure of `each_case` names
  `ReopenedFromAnInterval` under `StartTimeAlwaysNone`,
  `ReopenedFromASchemaType` under `StartAlwaysNone` and
  `ReopenedFromTheLatestN` under `LatestNStartNone`.
- `reviews/R1/adversary.md` round 8, A9, class (a): `assert_query_start`
  (`contract/query_start.rs`) could drop its call to `resolved_start`, so
  no store runs any resolved-start case, and all 3035 workspace tests
  still pass. Test needed: in `query_start_runs_each_case`, the entry
  `(Fault::StartTimeAlwaysNone, "ResolvedStart/Historical/StartTime")`.
- `reviews/R1/adversary.md` round 8, B2, class (a): the kit's `start_time`
  case with its earlier time set to the case's clock, 09:30, passes, and
  then a store whose `Time` stream reports its clock's time passes the
  case. Test needed: a fault under which a `Time` stream reports the
  store's clock, refused by `start_time_refuses_a_wrong_time`.
- `reviews/R1/adversary.md` round 8, C1, C2, class (a): the `start_time`
  case's upper bound for an interval widened (the clock's time plus the
  elapsed time, or a tolerance of an hour) passes, and then a store whose
  `Interval` stream reports the clock's time, not the clock less the
  interval, passes the case. Test needed: a fault under which an
  `Interval` stream reports the store's clock, refused by
  `start_time_refuses_a_wrong_time`.
- `reviews/R1/adversary.md` round 8, B1, class (b): the earlier time set
  an hour after the case's clock passes; a store that reports the later
  of a `Time` start and its clock, for `Time` starts only, then passes.
  Test needed: a fault giving that time, refused by
  `start_time_refuses_a_wrong_time`.
