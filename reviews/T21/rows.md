Commit: 14613fc4342a901683f40f0731573a73c16814b8
Verdict: fail

Confirm pass of the slice T21 rows (founder decision 85, decision 24). The
first pass was at 64422d698c4d455634af4809a854e06888606d7d. This pass covers
`git diff 64422d6 14613fc -- MAPPING.md`: the five earlier findings, and the
new row `ForwardingStore::with_refusal` (`MAPPING.md:1258`) checked for
idiom. The rest of the commit (the `gotoes-postgres` renames and moves, and
the copy of the earlier report) holds no rows and is outside this review.
The gate was not run: no code is built yet.

## Earlier findings

1. **The forwarding store could not replace an answer, and `StandIn` was
   claimed (resolved).** `with_refusal` (row 1258) now replaces the next
   answer of a method with a given `S::Error`. The Go cell of row 1255 now
   names five of finding 147's six plus `Stuck`, and says why `StandIn`
   stays: its error type holds the memory store's error or another error
   type (`crates/gotoes-server/tests/errors/support.rs:46-49`,
   `Given::Memory` and `Given::Other(Arc<dyn StoreError ...>)`). A
   forwarding store answers with its store's error type. That reason is
   true. The row now does the "replace one method's answer" that decision
   85 approves, within the store's error type. The new row has a defect of
   its own: finding 6 below.
2. **`with_health` was not bounded (resolved).** Row 1259 now has `where S:
   HealthReporter`.
3. **When a call is recorded (resolved).** Rows 1255, 1260 and 1261 now say
   a call is recorded when its method is called, before its future is first
   polled, so a call whose future is never polled is recorded too. This can
   be built: `EventStore`'s methods return `impl Future + Send`
   (`crates/gotoes/src/store.rs:81-111`), so an implementation can record
   in the method's synchronous body before it returns the future.
4. **How `assert_all_stores` names a failure (resolved).** Row 1245 now
   says Go's seven are named by their Go tests and `assert_live_start`'s
   cases by names of their own. The reason given for the name ("the tests
   Go runs on all stores") stays. I accept it: the live-start cases also
   run on all stores, and decision 85 puts them there.
5. **`ForwardedStream` was not `#[must_use]` and did not forward
   `FusedStream` (resolved).** Row 1265 now has `#[must_use]`,
   `FusedStream` where `St` is, and `size_hint` and `is_terminated` passed
   through. The second type parameter `E` lets the stream hold a refusal.
   It always equals `St`'s error, but the bounds tie the two together
   (`Stream<Item = Result<StreamEvent, E>>`, `LiveStart<Error = E>`).
   Holding it on the struct, not as a projection of `St`, is an acceptable
   choice and not a finding. `E: Send` on the `LiveStart` impl is what its
   `Send` future needs.

## New finding

### 6. A query that `with_refusal` answers gives its error once and ends, but every store's refused stream gives it from every poll, which the row says it copies

`MAPPING.md:1258`: "For `QueryEvents` the stream given yields `error` as its
one item and reports it from `start_after`, as a stream the store refused
does; hence `Clone`, since the stream gives the error twice."
`MAPPING.md:1265`: "for a query `with_refusal` answers, its error as the one
item and as the start."

A stream a store refuses does not yield its error once and end. It yields
the error from every poll and never ends, as Go's `stream.ErrorStream`
returns its error from every `Next`:
- the memory store: `crates/gotoes-memorystore/src/stream.rs:47` ("A stream
  that yields `refusal` on every poll"), `:83`
  (`Inner::Refused(refusal) => Some(Err(refusal.clone()))`, the state
  kept);
- PostgreSQL: `crates/gotoes-postgres/src/store_stream.rs:42-43`
  ("Refused: the same error from every poll, as Go's `ErrorStream`") and
  `:143-145`, which put the state back;
- `MAPPING.md:872` ("a refused stream, whose every item is
  `Error::StoreNotStarted` ... returned by every `Next`
  (`stream.ErrorStream`)").

So the clause "as a stream the store refused does" is false, and the
behaviour the row gives the forwarding store differs from the stores it
stands in for. A route under test that polls again after an error, which
the trait allows ("As in Go, an error does not end the stream",
`crates/gotoes/src/store.rs:69-74`), would see the stream end on the
stand-in and the same error again on a real store. `StandIn`'s `Items`
(`tests/errors/support.rs`) yields once and ends, but `StandIn` is not being
replaced, and its shape is not the stores'.

Fix: make the refused forwarded stream yield `error` from every poll and
report it from every `start_after`, never ending and never terminated, as
the stores' refused streams do. Reword "the one item" in rows 1258 and 1265,
and give `Clone` the reason "since the stream gives the error on every poll
and from `start_after`". If the slice wants one item and an end on purpose,
the row must drop "as a stream the store refused does" and say why it
differs from the stores. Under decision 85 that is a different shape, for
the lead to judge.

## Idiom of `with_refusal`

Apart from finding 6, the row is sound: a by-value builder that sits beside
`with_hold` and `with_health`; `#[must_use]`; `S::Error: Clone` bounded on
the method, not on the type, so stores whose error is not `Clone` keep the
other methods (the memory store's `Error` derives `Clone`,
`crates/gotoes-memorystore/src/error.rs:50`); and it takes a typed error,
not a kind or a string. It runs after the hold, a second refusal of the same
method replaces the first, and later calls are forwarded. All three are
stated.
