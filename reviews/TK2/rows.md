Commit: 80b581c49e69c459bedf6610ee062279560cd0ab
Verdict: fail

Rows-first review of slice TK2 (founder decision 73): the rows added or changed in `MAPPING.md` by 80b581c against b761659. These are the new subsection "The all-stores suite and the next item within a deadline (slice TK2)" (lines 1202-1210), the changed Area T row at line 1196, and the changed Area B (slice B5) row at line 1124. The Go reference is d9c89c7. Nothing is built at this commit, so `scripts/check` has nothing to judge and was not run.

## Findings

### 1. `assert_all_stores`: the port of `TestStreaming` never has a reader waiting when an event arrives (behaviour differs from Go)

Go, `internal/testutil/eventstore_test.go:232-289`: the test opens a live stream, then starts a goroutine (`:250`) that sleeps 50 ms (`:252`) and appends three events 10 ms apart (`:268`). Meanwhile the test goroutine is already blocked in `stream.Next(streamCtx)`. So what Go checks is that a reader waiting on a live stream is woken by an append made while it waits.

The row at `MAPPING.md:1208` ports the case "without change" from `gotoes-client/tests/contracts/all_stores.rs:252-274` (`streamed`). That code makes all three appends in the test's own task before it polls the stream once. The row says so itself: "no case runs a writer beside its reader". The stream opens from the beginning, so a store can deliver all three events from what it already holds when the stream is first polled, and no waiting reader is ever woken. The row's stronger count ("the port all three") does not make up for the missing check.

This matters more now than in B5. The suite becomes what every store is checked with, `gotoes-postgres` included from phase E step 9 (row 1208's last sentence), and the PostgreSQL store is where waking a waiting reader goes through the notifier and the poll. The B5 fidelity review (`reviews/B5/fidelity.md:24`) checked the count, not this.

The row has two ways to settle it:
- Port Go's writer: a task spawned after the reader has started waiting, which appends after a delay. A spawned task interleaves on a current-thread runtime too, so the "either flavour" claim can stay.
- Keep the case as it is, and record the loss for the founder.

Either way, the reason given ("Needs no runtime of more than one thread, since no case runs a writer beside its reader") depends on this choice.

### 2. `next_within`: a failure does not say which call failed (public API shape)

`MAPPING.md:1209` makes `next_within` an `async fn` that "panics, naming `within`". The location of a panic inside an `async fn` is in the kit, not in the caller's test. `#[track_caller]` cannot fix that on stable Rust. On rustc 1.97.0, `#[track_caller] pub async fn f() { panic!("x") }` warns `ungated_async_fn_track_caller`: "this function will not propagate the caller location" (rust-lang/rust#110011). I checked this on a scratch crate.

The copies this helper replaces (finding 128 lists them, for example `gotoes-client/tests/contracts/all_stores.rs:89-91` and `gotoes-testkit/src/contract/support.rs` `next_item`) panic at the line in the test file that called them, or inside a named case. A test that calls `next_within` several times would fail with "no item within 2s" at a line in `gotoes-testkit`, and the reader could not tell which read timed out.

The row should settle this shape. One idiomatic way is a plain `#[track_caller] fn next_within<S>(…) -> NextWithin<'_, S>`, which returns a named future that records `Location::caller()` when it is made and names that location in its panic. The type needs a row of its own: `#[must_use]`, `Debug`, `Future<Output = Option<S::Item>>`. The other way is to return a `Result` and leave the failure to the caller. Whichever is chosen, the row should state how a failure names its call site.

### 3. `assert_all_stores`: the row does not mention the deadline on the first wait (statement)

`MAPPING.md:1208` gives two deadlines: Go's 100 ms on the wait for a sequence 1000 later, and "Each read of a stream must give its item within 2 s". But the code the row moves "without change" also bounds the wait for the appended sequence with the 2 s deadline (`all_stores.rs:235`, `tokio::time::timeout(ITEM_DEADLINE, store.wait_for_sequence(seq))`). That wait does not read a stream.

Go puts no deadline on that wait: `eventstore_test.go:219` calls it with `context.Background()`. The row should state this deadline and where the number comes from (CLAUDE.md, "Every wait has a deadline, and the code says where the number came from"). The B5 cold review (`reviews/B5/cold.md:47`) already noted that the constant's name does not fit this use.

### 4. `assert_all_stores`: a failure does not name its Go test, and the reason given is not accurate (statement; differs from the accepted proposal)

`MAPPING.md:1208` names each case "by a sentence of what it checks, since Go's tests have no subtest name of their own". Go's tests do have names: `TestAddEvent`, `TestIdempotency`, `TestQueryEvents`, `TestQueryWithFilters`, `TestWaitForSequence`, `TestStreaming`, `TestExample_NewStyle`. `RunWithAllStores` (`harness.go:117-127`) only adds the store's name as the subtest.

The proposal the founder accepted in decision 73 (`reviews/factoring/2026-12-07-043d866.md:116`) asks for "the seven tests, each naming its Go test". As the row is written, a failure message gives a sentence that a reader cannot trace to Go. Name each case by its Go test name, or put the Go test name in the sentence, and drop the reason given.

### 5. `next_within`: "the copies … in the tests of six crates … call it" is not true of `gotoes` (statement)

`MAPPING.md:1209`. Finding 128 counts `gotoes`'s two copies, but neither can call this helper:
- `crates/gotoes/src/store/tests.rs:234` (`read_all`) is a unit test. A crate's unit tests cannot use the kit (row 1197, `seq`).
- `crates/gotoes/tests/public_api_store.rs:195` (`next`) has no deadline.

So `gotoes`'s tests do not call `next_within`, and "six crates" holds only if the kit itself is counted. Say which crates' copies are replaced, and that `gotoes`'s unit tests keep theirs for the same reason they keep `seq`.

## Checked and found sound

- `assert_all_stores<F: StoreFactory>(factory: &F)`, an `async fn`: the same shape as every TK1 suite (rows 1180-1194). It borrows the factory, and asks for `StoreFactory`, not `LifecycleFactory`, because no case starts or closes a store, which is correct for Go's seven tests.
- What the other cases check matches Go:
  - `TestAddEvent`, `eventstore_test.go:23-56`.
  - `TestIdempotency`, `:59-90`: either form is accepted, as in Go's `:83-89`.
  - `TestQueryEvents`, `:93-136`: the IDs in order and the namespace.
  - `TestQueryWithFilters`, `:139-198`.
  - The 100 ms wait, `:221-226`, where a refusal or the deadline both pass.
  - `TestExample_NewStyle`, `example_migration_test.go:46-68`.
- The 2 s stream deadline is Go's `streamCtx`, `eventstore_test.go:274`.
- `next_within(stream: &mut S, within: Duration) -> Option<S::Item>` with `S: Stream + Unpin + ?Sized`: it borrows rather than owns, matches `StreamExt::next`, gives the end of the stream as `None`, and takes a `Duration`. The Go helpers the row names exist (`requireNextWithin`, `stream_ordering_contract.go:117-126`; `nextContractIDs`, `start_position_contract.go:380-392`).
- Neither item is a type, so decision 19's `#[non_exhaustive]` does not apply.
- The "new dependencies: none" row holds: `crates/gotoes-testkit/Cargo.toml` at 80b581c already has `futures-core` and `tokio` with `time`.
- The changed rows 1124 and 1196 are consistent with the new rows. `gotoes-memorystore/tests/contracts.rs` and `gotoes-client/tests/contracts/suites.rs` exist at 80b581c.
