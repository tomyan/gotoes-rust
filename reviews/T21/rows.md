Commit: 64422d698c4d455634af4809a854e06888606d7d
Verdict: fail

Rows-first review of slice T21 (founder decision 85, decision 24). Reviewed:
`git diff 7311281 64422d6 -- MAPPING.md`, which holds the new section "The
forwarding test store and the live start suite (slice T21)" and the changed
row of `assert_all_stores` (Area T, slice TK2). Go (d9c89c7) has no form of
either item, so items 1 and 2 of the brief apply only where a row says what
an item does. The gate was not run: no code is built yet.

Read for this review: `PLAN.md` decision 85 (line 280) and decisions 77 to
79; `TIDY.md` "2026-12-16, factoring review 12" entries 7 and 8;
`reviews/factoring/2026-12-16-12ddf80.md` findings 147 and 148;
`crates/gotoes-testkit/src/{lib.rs,factory.rs,contract/all_stores.rs}`;
`crates/gotoes/src/{store.rs,live_start.rs,health.rs}`; `MAPPING.md` rows
206, 258, 979 and 1144 (`LiveStart` and the three `QueryStream`s); the test
stores finding 147 names (`Spy`, `Unopened`, `StandIn`, `Wrapped`,
`Recorder`, `Gated`, and `gotoes-dev-server`'s `Stuck`); and the three
per-store `reported_start` test files finding 148 names.

## Findings

### 1. The forwarding store cannot replace an answer, so it does not take the place of `StandIn`, one of the six finding 147 names (decision 85 not met as written)

`MAPPING.md:1255` (Go cell: "a store in a test that forwards to another and
changes one answer (finding 147: six in `gotoes-server`'s tests and
`gotoes-dev-server`'s `Stuck`)"), and rows 1257 to 1258.

Decision 85 approves the forwarding store "as the review recommends", and
finding 147's recommendation is a stand-in that "forwards every method and
the stream's `LiveStart`, and lets a test replace one method's answer and
record the calls". The rows give recording (`calls`, `called_within`,
`streams_dropped`), a delay before forwarding (`holding`), and a replaced
health (`with_health`). None of them lets a test replace what an
`EventStore` method or its stream answers. `type Error = S::Error` also
rules out the way the one store that needs it does it.

Of finding 147's six, five plus `Stuck` fit the rows: `Spy` and `Recorder`
(recorded queries, dropped streams), `Unopened`, `Gated` and `Stuck` (a hold
with `pending` or a gate, plus `called_within`), and `Wrapped` (a hold plus
`with_health`). The sixth does not fit.
`crates/gotoes-server/tests/errors/support.rs:80-170` `StandIn` answers its
next query with a given error, `Given`, an error type of its own that wraps
the memory store's error so that a test can choose any kind. Its stream
type, `Items`, gives that error from `start_after` and as its first item. A
`ForwardingStore<MemoryStore>` cannot do this: its error type is the memory
store's, and nothing replaces an answer.

So the Go cell's claim that the rows cover "six in `gotoes-server`'s tests"
is not true, and the rows do not do the "replace one method's answer" that
decision 85 approves. Either add the missing shape (for example a builder
that makes a method's next call answer a given `S::Error`, or a stream
refusal), with the error-type question it raises put to the founder, or
state in the row that `StandIn` stays where it is and why, and let the lead
decide whether that is still "as the review recommends". Under decision 85
the lead brings any other shape to the founder.

### 2. `with_health` is accepted on a store whose wrapper reports no health

`MAPPING.md:1258` with row 1255. `HealthReporter` is implemented only
"where `S: HealthReporter`", but `with_health(self, health: Health) -> Self`
carries no such bound. On `ForwardingStore<S>` where `S` is not a
`HealthReporter`, the call compiles and then has no effect, because nothing
ever reads the health. That is input accepted without being recognised
(item 5 of the brief). Put the bound on the method (`where S:
HealthReporter`), as the trait impl has it, so the compiler refuses the
call.

### 3. "Recorded when it is made" does not say when an `async` call is recorded

`MAPPING.md:1255` ("Records each call before it forwards it"), 1257 ("Each
later call of `method` is recorded, then waits ..."), 1259 ("each recorded
when it is made, before it is held or forwarded"). `EventStore`'s methods
return futures (`crates/gotoes/src/store.rs:81-111`). A call can be
recorded when the method is called, before the future is returned. It can
also be recorded when the future is first polled, which is what an `async
fn` body does and what `Spy` and `Recorder` do today
(`routes/stream/support_tests.rs`, `tests/stream/support.rs`). The two
differ for a future that is made and never polled, and for how `calls()`
and `called_within` order against a spawned request. The rows describe a
behaviour that tests rely on (`called_within` "for a test that must wait
until a call reaches the store"), so they must say which of the two it is.

### 4. `assert_all_stores`'s row says every failure names a Go test, and it now runs cases that have none

`MAPPING.md:1245`. The changed row says the function "Runs Go's seven tests
in turn, and then `assert_live_start` ..., each on a new store from
`factory` ...; a failure names the case by its Go test's name
(`TestAddEvent`, ...)". The `assert_live_start` cases have no Go test
(`MAPPING.md:1265`: "none in Go"), so for them that statement is false. The
row also keeps the name's reason, "the tests Go runs on all stores", which
no longer describes all of what the function runs. Say how a failure in the
live-start part is named (for example "`assert_live_start`" and the case),
and qualify the reason for the name. The change of bound from
`StoreFactory` to `LifecycleFactory` is justified as written. I checked
that every caller's factory implements `LifecycleFactory`:
`gotoes-memorystore/tests/contracts.rs`,
`gotoes-testkit/tests/memory_store.rs`, `gotoes-testkit`'s `Faulty`
(`contract/faulty_tests.rs:274`), `gotoes-postgres`'s `Postgres` and
`Served`, and `gotoes-client`'s `Remote`.

### 5. `ForwardedStream` is not `#[must_use]`, unlike every store stream it wraps

`MAPPING.md:1264`. The memory store's, PostgreSQL's and the client's
`QueryStream` rows (`MAPPING.md:258`, `979`, `1144`) each carry `#[must_use]`
("a stream does nothing unless it is polled"). The forwarding stream gives
the same thing and leaves it out. Those three also implement
`futures_core::FusedStream`. The rows say the forwarding stream forwards
"every method of the stream it gives", yet `FusedStream` is not among its
traits. Either add `FusedStream` where `St: FusedStream`, or narrow the
claim to the methods of `Stream` and `LiveStart` (`size_hint` included, as
`Stream`'s method).

## Checked and found sound

- `S::EventStream: Unpin` (row 1255). It holds for all three store streams
  (`MAPPING.md:258`, `979`, `1144`; `LiveStart`'s row 206 rests on it too).
  The reason given is true: `start_after` takes `&mut self`, so a stream
  pinned in a box and already polled can only be reached through
  `Pin::get_mut`, which needs `Unpin`. `Spy` does this today with
  `as_mut().get_mut()`.
- `Call` derives `PartialEq, Eq`. This is possible: `Filter` and
  `QueryOptions` derive both (`gotoes/src/filter.rs:34`,
  `query_options.rs:134`), and `Health` is `Clone` for `with_health`
  (`health.rs:38`). `Call` and `Method` are `#[non_exhaustive]` with a
  reason that holds (decision 19). `ForwardingStore` and `ForwardedStream`
  have private fields.
- Leaving out `ConsistentSnapshotStore` and `EraserStore` is right: none of
  the replaced stores implements them.
- `assert_live_start` (row 1265) and decision 77, 78 and 79. Each case is
  in `LiveStart`'s doc (`gotoes/src/live_start.rs:36-55`) or its row
  (`MAPPING.md:206`, which fixes the operation "the start of a stream that
  is not live" and so the text "... is not supported"), and each is tested
  the same way today in all three stores'
  own files. Those files are `gotoes-memorystore/src/live/reported_start_tests.rs:70-185`,
  `gotoes-postgres/src/database_tests/live_tests/reported_start_tests.rs:63-231`
  and `gotoes-client/tests/client/live_start.rs`. `LatestN` is left out,
  as finding 148 and "2026-12-12, slice B6" item 1 require. The suite is
  run through `assert_all_stores`, as decision 85 says. The 5 s deadline
  says where it comes from.
- Not findings: the name `holding` sits beside `with_health`, although the
  row calls it "a builder method, as `ManualClock::with_start_instant`
  is". `Call::AddEventBatch` records no batch, and the reason the row
  gives (`add_event` is generic) does not cover it. The true reason is that
  `EventBatch` is neither `Clone` nor `PartialEq` (`gotoes/src/batch.rs:65`).
  The row could say so.
