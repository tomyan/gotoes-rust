Commit: 2734ab90459db18a57699029524c6b65bb0a8c0f
Verdict: fail

Rows-first review of slice TK2 (founder decision 73), confirm pass. The first round was on 80b581c49e69c459bedf6610ee062279560cd0ab. This pass covers the rows as 2734ab9 changes them (`git diff 80b581c 2734ab9 -- MAPPING.md`): the two rows of the subsection "The all-stores suite and the next item within a deadline (slice TK2)" (`MAPPING.md:1208`, `:1209`) and the dependency row (`:1210`). The Go reference is d9c89c7. Nothing of this slice is built at 2734ab9, so `scripts/check` has nothing to judge and was not run.

## Earlier findings

### 1. `assert_all_stores`: the port of `TestStreaming` never has a reader waiting when an event arrives. Resolved.

`MAPPING.md:1208` now ports Go's writer. The stream is opened and read at once. A spawned task appends three events, the first 50 ms after the open and then 10 ms apart, which is what `eventstore_test.go:250-270` does. The row states that the case checks that a reader already waiting is woken by an append. The "either flavour" claim now rests on the spawned writer, and that holds. The kit already spawns a writer from a suite (`contract/start_race.rs:32`), so `StoreFactory::Store` and the store's futures allow it. Finding 6 below covers how the new case's deadlines and failures are stated.

### 2. `next_within`: a failure does not say which call failed. Resolved.

`next_within` is now a `#[track_caller]` plain function that returns the named future `NextWithin<'_, S>`. That future has private fields, is `#[must_use]`, implements `Future<Output = Option<S::Item>>`, `Unpin` and `Debug`, and its panic names the caller's file, line and column. The row gives the reason for not using an `async fn`. It also states when `within` starts counting (the first poll). The shape is the one the first round suggested, and it is idiomatic: the name follows `futures::stream::Next` and `tokio::time::Timeout`. `Debug` does not ask for `S: Debug`. `Unpin` can be had, since `&mut S` is `Unpin` and the timer can be boxed.

### 3. `assert_all_stores`: the row does not mention the deadline on the first wait. Resolved.

The row now gives the 2 s deadline on the wait for the appended sequence. It notes that Go's wait has none (`eventstore_test.go:219`, `context.Background()`), and says where the number comes from.

### 4. `assert_all_stores`: a failure does not name its Go test. Resolved.

A failure now names the case by its Go test's name. The wrong reason ("Go's tests have no subtest name") is gone.

### 5. `next_within`: "six crates … call it" is not true of `gotoes`. Resolved.

The row now names the crates. It says that `gotoes`'s two readers had no deadline and gain one. It also explains why `gotoes`'s unit tests can call the helper although they cannot use `seq`: `next_within` names no `gotoes` type, only `futures_core::Stream`, which both builds share. That holds. `crates/gotoes/Cargo.toml` at 2734ab9 already has `gotoes-testkit` and `tokio` with `time` as development dependencies. The callers fit the helper's meaning:
- `read_all` (`src/store/tests.rs:234`) reads until the end.
- `next` (`tests/public_api_store.rs:195`) is used at `:242` on a snapshot that may be empty, which gives `None` at its end, and elsewhere where an item or the end is expected.

## New finding

### 6. `assert_all_stores`, `TestStreaming`: the deadline is per read where Go's covers the whole read, and two of the case's waits are not stated (behaviour differs from Go; statement; a wait with no deadline)

Go, `internal/testutil/eventstore_test.go:273-290`:
- One context, `streamCtx` with 2 s, is made once before the read loop (`:274`), and every `stream.Next(streamCtx)` shares it.
- When it expires, the loop breaks (`:279-282`). It does not fail.
- The test then drains `appendErrs` (`:286-288`), so a refused append fails the test with its cause.
- Only after that does it check the count.

The comment at `:246-248` says this order is deliberate: a rejected append is to fail with its cause, not show up as an empty stream.

`MAPPING.md:1208` says "each read of a stream … must end within 2 s, Go's `TestStreaming` read deadline". This differs from Go in three ways:

- **Per read, not for the whole read.** Go's 2 s covers the whole read of all three events. The row's covers each read, so the case can take up to 6 s to read three events and still pass where Go's would have stopped at 2 s. The first round listed "the 2 s stream deadline is Go's `streamCtx`" as sound. That was right for the B5 code, whose reads came after the appends had all returned. With Go's writer now ported, the difference shows.
- **The order of failures is not stated.** The row says "the writer's refusal fails the case with its cause after the read, as Go reports it". That holds only if reaching the read deadline ends the read without failing it. If the case reads with `next_within`, or with any read that panics at its deadline, then a writer refused on its first append leaves the reader to panic with "no item within 2 s", and the cause is never reported. That is the outcome Go's comment guards against. The row should say that the deadline ends the read, that the writer is joined and its refusal reported next, and that only then is the count of three checked.
- **The wait for the writer has no deadline.** The row lists the case's deadlines: each read, and the wait for the appended sequence. Joining the writer task, which Go does by ranging over `appendErrs` until it closes, is a wait too. If a store's `add_event` never returns (the remote store over HTTP, or PostgreSQL from E9), the case would hang rather than fail. CLAUDE.md says "Every wait has a deadline, and the code says where the number came from". The row should give that wait a deadline and say where its number comes from. Go has none there.

How I know: I read `eventstore_test.go:232-295` at d9c89c7 and compared it with the row's text at `MAPPING.md:1208` at 2734ab9.

## Checked and found sound at 2734ab9

- `assert_all_stores<F: StoreFactory>(factory: &F)` keeps the TK1 suite shape (borrowed factory, `StoreFactory`, an `async fn`). It is not a type, so decision 19 does not apply.
- `NextWithin` has private fields, so whether it is `#[non_exhaustive]` does not arise.
- The other six cases are as in the first round, and match Go (`eventstore_test.go:23-226`, `example_migration_test.go:46-68`).
- The dependency row (`MAPPING.md:1210`) holds. `crates/gotoes-testkit/Cargo.toml` at 2734ab9 has `futures-core`, and `tokio` with `rt` (which `tokio::spawn` needs) and `time`.
