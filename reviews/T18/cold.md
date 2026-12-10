Commit: f166d3de24e7e8d691307e9dcea16f209063526e
Verdict: pass

Cold review of slice T18, confirm pass. Base 47f3c5b, commit f166d3d (27 commits), Go `d9c89c7`. The first review was at e4e9551, with the verdict fail and three findings. This pass checks those findings against `git diff e4e9551 f166d3d`, and reviews everything that changed since e4e9551.

Gate: `scripts/check full` at f166d3d exited 0 (format, structure, lints, tests, doc tests, docs, dependencies). `scripts/commit-check` exited 0.

## Earlier findings

1. **`MAPPING.md:913`, the listener's row. Fixed (73e849d).**
   - The row no longer names `tokio::time::timeout`.
   - It says that the 20 s attempt bound and the reconnect and back-off waits are on the store's clock since slice T18, where Go's are on the system clock.
   - It says that `connect_timeout` and `TCP_USER_TIMEOUT` stay on real time.
   - It names the two differences from Go that `TIDY.md` "2026-12-10, slice T18" item 1 records. First, `close` stops the listener's task at once. Second, dropping a start that is stalled in the attempt closes the attempt's connection at once.
   - Both statements match the code. `lifecycle.rs:126-131` and `:190` abort the kept tasks. The attempt runs inside the start's future, and the new test `given_a_stalled_listen_when_the_start_is_dropped_then_the_attempts_connection_closes_at_once` shows the drop.
2. **`MAPPING.md:941`, the row for Go's listener tests. Fixed (73e849d).** The row now says that `listener_deadline_live_test.go` is ported by slice T18 on a `ManualClock`, in `live_tests/listener_deadline_tests.rs`.
3. **`sync.rs:5-10`, the comment on `locked`. Fixed (5612f84).**
   - The comment now names the handler's callback lock (`handler.rs:68`) as the one lock held while application code runs, and says that this lock is used as it stands after a panic.
   - I read every other `locked(` call in the crate's library code: `shared_reader.rs`, `statement_cache.rs`, `endpoint.rs`, `health/tracker.rs`, `store/lifecycle.rs` and `persisted_watermark.rs`. Under each of these locks only the store's own code runs: `install`'s `spawn`, `drop_erased` and `publish`. No application code runs and nothing is awaited, so the comment is true.
   - The new test `handler::tests::given_a_handler_that_panicked_then_it_is_called_again` exercises the exception.

## Changes since e4e9551

- **`listener_deadline_tests.rs` (3fe8dcb, d16b4f5).**
  - The idle case now asserts that a notification crosses the proxy after the append (`forwarded`). This is Go's `repliesForwardedCount` check in `TestSharedReader_GivenAnIdleListenerPastTheDeadline_*`, Go `listener_deadline_live_test.go:335-339`.
  - The comment's reason is true: the reader's 100 ms poll is on Tokio's timer (the `livePollInterval` row), so without the check the event would arrive anyway.
  - Go's stalled-handshake test (`:294-321`) now has a case here. It is ported as a stall at the `LISTEN`, and dropping the start closes that backend. Its comment and `TIDY.md` item 1 both say that this is a stall at `LISTEN` and not in the handshake, and that E8's `reconnect_tests.rs` has the start's half.
  - The fixture items made `pub(super)` are test-private.
- **`proxy_tests.rs`.**
  - The new `forwarded` counter is Go's `repliesForwarded` (`freezing_proxy_test.go:150-170`).
  - A frozen proxy still reads and discards, as before.
  - Go counts a read before it writes it, and the port counts after a write that succeeded. No test can observe the difference.
- **`database_tests.rs`, `insert_gap_marker`.** The helper now reads back the row at the sequence and requires it to be a `gap_marker_v1`. Its doc comment and `TIDY.md` item 4 say so.
- **`listener_reconnect_tests.rs` (new).** These four tests have no Go counterpart, and each says so.
  - I followed the sleeps each test counts against `listener/keep.rs`. In the doubling test these are: the reconnect wait of 10 s, the attempt's deadline of 20 s, the back-off of 10 s, then 20 s, then 20 s again, then 40 s, then 1 min. The comment's "the third 20 s sleep is the back-off" is right.
  - Every loop that waits is bounded (`asked`, `accepted`, `listening_again`, `polled`).
- **`listener_tests.rs`.**
  - `target_on` takes a configuration and a clock, and `target()` keeps the system clock.
  - The reconnect wake test bounds its polling loop with `WAIT`. It moves the `ManualClock` by 10 s and waits for one wake.
- **The kit's faults (`faulty_tests.rs`, `faulty_store_tests.rs`, `faulty_stream_tests.rs`, `fault_tests.rs`).**
  - `ErrorAfterFirst` yields one error after the first delivered event.
  - `SlowDelivery` holds each event 50 ms on Tokio's timer, and its constant's comment gives where the number came from.
  - `AppendHangs` never returns. The kit's 2 s join bounds it, and the test's comment says that the case takes the 2 s reading and then the 2 s join.
  - `refuses` keeps the refusal logic it replaced, unchanged.
  - Each test says that it is not in Go.
- **`TIDY.md` (73e849d, f166d3d).**
  - Items 1 and 4 match the tests as they now are.
  - Item 7 lists the adversary's round-2 survivors as `reviews/T18/adversary.md` (verdict `capped` at d16b4f5) gives them under "Entries for TIDY.md". There are four of class (a) and eleven of class (b), each with its class and the test that would refuse it.
  - M4 and M6 are left out because they are in code the slice did not change, as the report says.
  - This is what `FACTORY.md` line 107 asks for a capped verdict.
- **Commit kinds.**
  - The `test:` commits 3fe8dcb and d16b4f5 touch only test files.
  - The `tidy:` commit 5612f84 changes only the comment in `sync.rs`.
  - The `docs:` commits touch only `MAPPING.md`, `TIDY.md` and `reviews/`.
  - `scripts/commit-check` exits 0.
- **Public items.** None changed since e4e9551. No file outside the tests, `sync.rs`'s comment and the documents changed.

## Findings

None.
