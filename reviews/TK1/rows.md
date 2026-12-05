Commit: 3743e24b09d9219db49211b04dfcebdce38e000e
Verdict: fail

Rows-first review of slice TK1 (founder decision 24): the new section
"Area T: the test kit (`gotoes-testkit` crate)", `MAPPING.md:871-909` at
3743e24 (base 760c806). Go reference `d9c89c7` at `/home/user/gotoes`.
Only the rows were reviewed; no code. Line numbers below are of
`MAPPING.md` at 3743e24 unless another file is named.

## Findings

1. The start-position row's count of left-out cases is wrong
   (`MAPPING.md:895`). The row says "the eleven ... start selectors are
   rejected" cases. Go has fifteen. `runStartSelectorRejectionContract`
   (`internal/testutil/start_position_contract.go:316-362`) has five
   selectors: ten pairs (`:337-355`) and five "LatestN and X" cases
   (`:357-361`). The statement is false.

2. The "Deadlines" paragraph (`MAPPING.md:880`) gives one deadline for
   every read that must deliver: 5 s, Go's `deliveryDeadline`. Go's
   suites use other deadlines, and the paragraph leaves them out:
   - 3 s in the start-position and latest-schema-type suites
     (`start_position_contract.go:72,111,232,276`, `nextContractIDs`
     `:378`; `from_latest_schema_type_contract.go:163`);
   - Go's `closeWakeBound`, 1 s (`stream_lifecycle_contract.go:34`), for
     "a live stream blocked in Next, when the store is closed, then Next
     returns ErrStreamClosed within the wake bound"
     (`store_lifecycle_cases.go:60-70`).

   If the code follows the row, the 3 s reads become 5 s, which loosens
   those cases, and the store-lifecycle row (`MAPPING.md:901`) ports
   "within the wake bound" with no bound. The paragraph should list each
   of Go's deadlines with the cases that use it.

3. `StoreFactory::caught_up` has no deadline (`MAPPING.md:891`). Go's
   `AwaitReaderCaughtUp` fails after 5 s
   (`internal/testutil/reader_position.go:28-29`). The row moves the wait
   into each factory and says nothing about a bound, and the suite that
   calls it does not bound it either. CLAUDE.md: "Every wait has a
   deadline". The row should say that the suite bounds the call at 5 s.

4. The `Option<RangeInclusive<Seq>>` of `StoreFactory::buffered`
   (`MAPPING.md:892`) cannot tell a store with no buffer from a buffered
   store whose buffer is empty. In Go, whether a store has a buffer is
   fixed per backend: the `Buffered` func is `nil` or it is not
   (`behind_consumer_contract.go:22-29`). When it is not `nil`,
   `requireBufferedTo` polls until the buffer reaches the last append
   (`:134-142`). With the proposed type, a buffered store that has
   buffered nothing yet returns `None`. The suite then takes it for a
   store with no buffer: it skips the wait, the eviction check
   (`requireFallenBehind`, `:144-155`) and the boundary check
   (`boundarySequence`, `:157-167`). That is a silent pass where Go
   waits or fails. Whether a store has a buffer is a property of its
   type, not of each call, so it belongs to the factory type, for
   example as an associated item. `buffered` should report the range
   only for a store that has a buffer, and it should be able to report
   an empty buffer.

5. `BehindConsumerBoundBytes` is not exported (`MAPPING.md:902`). Go
   exports it (`behind_consumer_contract.go:39`) because a buffered
   store's factory must build its store with that bound. The suite's
   sizes are derived from it (`behindBufferedEvents`, `:42`; the "six
   rounds of 16 and 64" in the row). The row instead has the PostgreSQL
   factory copy 64 KiB out of the documentation into another crate. If
   either number changes, nothing fails to compile and the eviction
   cases stop testing eviction. A number that two crates must agree on
   should be a `pub const` with its own row, not prose.

6. The snapshot-append row ports a case that breaks a rule the Rust
   trait keeps (`MAPPING.md:900`). Go's only case appends to the store
   from inside the builder (`snapshot_append_contract.go:31-35`, through
   `callWithin`). Go's `SnapshotEventBuilder` says the builder "must not
   call the store that invoked it" (`gotoes.go:83-84`). Slice A8 kept
   that rule as documentation of
   `ConsistentSnapshotStore::append_event_from_snapshot`
   (`crates/gotoes/src/store.rs:125-126`; `MAPPING.md:157`). Go
   contradicts itself here. Under CLAUDE.md that is to be reported, not
   settled by porting one side, and the row neither notes the conflict
   nor says which side holds.

7. The row does not say which runtime the suites need (`MAPPING.md:879`,
   `:909`). The row says a store crate calls each suite from one
   `#[tokio::test]`. That runs on the current-thread runtime, and the
   dependency row lists only `rt` and `macros`. Go's case "Given
   concurrent appends around query setup ..."
   (`start_position_contract.go:91-127`) races a writer goroutine against
   `QueryEvents`. On a current-thread runtime the spawned writer runs
   only when the test's task yields, so the race Go tests may never
   occur, and the case passes without proving anything. The row should
   either require a multi-thread runtime (with `rt-multi-thread` where
   the suite is called) or state what the case still proves without one.
   Choosing silently is deciding what Go leaves to its scheduler.

8. The `requested_sleeps` row justifies the method with a user that
   cannot reach it (`MAPPING.md:888`). It says "`gotoes`'s back-off
   tests read it". Those tests are unit tests
   (`crates/gotoes/src/backoff/tests.rs`), and they read `gotoes`'s
   private test clock (`crates/gotoes/src/manual_clock_tests.rs`). By the
   reason the `seq` row gives (`MAPPING.md:906`), a crate's unit tests
   cannot use the kit. The caller that does exist is in
   `gotoes-memorystore` (`src/lifecycle/tests.rs`, through
   `src/manual_clock_tests.rs:76`). The statement is false. This item
   has no Go form, so its justification needs to be right.

9. The `assert_value_type` row is looser than two of the copies it
   replaces (`MAPPING.md:907`). The row's bound is
   `Clone + Debug + PartialEq + Eq + Send + Sync`. The copies in
   `crates/gotoes-authorise/tests/public_api.rs:244` and
   `crates/gotoes-server/tests/public_api.rs:213` also require
   `'static`; only `gotoes`'s (`tests/support/assert_value_type.rs:6`)
   does not. Moving those crates to the kit as proposed drops a check
   their tests make now (CLAUDE.md: do not loosen a test). The row should
   keep `'static`, or say why it is dropped.

10. `FromNowStart` and `StoreFactory::from_now_start` (`MAPPING.md:893`)
    are shaped as Go shapes them (item 4):
    - The name is Go's option, `FromNow`. The Rust selector it describes
      is `Start::Now` (`crates/gotoes/src/query_options.rs:56`), so a
      Rust name would follow `Now`, for example `NowStart`.
    - What a store's `Start::Now` stream starts after is fixed by the
      store's type; it is not computed per factory instance. It fits an
      associated const of the trait
      (`const NOW_START: NowStart = NowStart::AfterNewest;`) better than
      a provided method with no inputs. The same holds for whether a
      store has a buffer (finding 4).

11. The suites are named as nouns: `start_position_contract`,
    `latest_schema_type_contract`, `snapshot_append_contract` and the
    rest (`MAPPING.md:895-903`). Each is an `async fn` that runs checks
    and returns `()`. A call such as
    `snapshot_append_contract(&factory).await` reads as if it returned a
    contract. In Rust a function that acts is named for the action, for
    example `check_snapshot_append` or `run_snapshot_append_contract`.
    Dropping Go's `Run` left a noun.

12. The `advance` row does not say that Go's `Advance` moves the clock
    back (`MAPPING.md:885`). Go's `Advance` takes a signed duration, and a
    negative one moves the clock back (`timeprovider/provider.go:178-181`).
    `ManualClock::advance(&self, duration: Duration)` cannot. That fits
    the `Clock` trait, whose `instant` must not go back, but the row should
    say that Go's backward `Advance` has no form here and why. As written,
    only the `set` row says the clock never goes back.

13. The seq-ref row drops a property of Go's random case
    (`MAPPING.md:899`). Go draws the markers from the same seeded
    generator as the payloads "so the logged seed reproduces a refusal
    whichever side caused it" (`seq_ref_encoding_contract.go:277-281`,
    `seq_ref_random.go:37-44`). The row discloses that markers come from
    the store, so a refusal caused by a marker cannot be reproduced from
    the seed. That is the port deciding to drop what Go's test
    guarantees, because the factory trait cannot inject a marker source.
    It needs the founder's decision, the same as the "marker's digits"
    case the row sends back to `gotoes-memorystore`.

## Notes (no change asked of the rows)

- Decision 49 (`PLAN.md` section 12) lists "a stand-in store for tests of
  code generic over the traits" as part of the crate. The row at
  `MAPPING.md:908` defers it, with reasons that hold as far as I checked:
  `QuoteStore` is in `gotoes`'s unit tests, and `CarrierStore` is that
  crate's proof that a store can be written in another crate. The
  deferral narrows the founder's scope, so the founder should confirm
  it.
- The rows I checked against Go and found correct:
  - `ManualClock`, `pending_sleeps` (a sleep of zero never pends:
    `provider.go:139-142`), `set` (no move when the time is at or
    before: `provider.go:217-224`) and `ManualSleep`;
  - the sizes of the behind-consumer suite (300 appends, batches of 50,
    1 KiB, six rounds of 16 and 64);
  - the three stream-ordering cases that need no `SequenceControl`, with
    1 s per filtered step, 250 and 150 skipped events, and 250
    historical events;
  - the time-erasure, reserved-key and latest-schema-type cases (four
    rejected cases);
  - the store-lifecycle exclusions.

  `close` returning nothing matches `MemoryStore::close`.
- The crate-wide `#[expect]` for `clippy::panic` and `expect_used`
  (`Cargo.toml:45-46` set them to warn) gives a true reason for a
  test-support crate, and nothing in the rows needs `#[macro_export]` or
  a non-`pub use` line in `lib.rs`.
