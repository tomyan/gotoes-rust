Commit: 773b43b54d8e39e7b3b4e2a67542767d472f4876
Verdict: pass

Third confirm pass of slice E2c's rows review (founder decision 24). It checks finding N4 of the second confirm pass, made at 48f8c169bcac8508ff0ab6425c25096252b5e34d, against 773b43b. `git diff 48f8c16 773b43b` changes one row of `MAPPING.md`, the append's sequences (`:647`), and nothing else. The slice has no committed code, so the gate was not run; no uncommitted code was reviewed.

## Finding of the second confirm pass, checked against 773b43b

- **N4. Resolved.** The row now says, in order:
  - a sequence below 1 in the result, or below 0 in a stored duplicate, is refused with an `AppendError` whose text is this port's, `append result holds sequence <n>, below 1`, where Go returns it;
  - a stored duplicate at 0 reads as `None`, as a key repeated within the batch does.
  This agrees with TIDY "2026-12-05, slice E2c" item 5.

Every finding of the earlier rounds (1 to 9, and N1 to N4) is now resolved. The rows have no open finding that changes behaviour, the public API or the truth of a statement. Several differences from Go remain open for the founder in TIDY "2026-12-05, slice E2c", items 1 to 5. They are recorded as differences and do not count as findings against the rows:
- the batch prepared once;
- the cancel request sent without TLS;
- the discard of a dropped append's connection;
- the warning handler's panic and the warning lost when the future is dropped;
- a sequence below 1.

---

## Second confirm pass (at 48f8c169bcac8508ff0ab6425c25096252b5e34d, verdict fail)


Second confirm pass of slice E2c's rows review (founder decision 24). It checks findings N1 to N3 of the first confirm pass, made at f1e7d8bca88a602f75ee0a2154e8b7c10af8b564, against 48f8c16, and reads every row that `git diff f1e7d8b 48f8c16 -- MAPPING.md TIDY.md` changes. Only the cancel row (`:643`), the sequences row (`:647`), the `ConnectionSource` row (`:649`) and TIDY "2026-12-05, slice E2c" item 5 changed. The slice has no committed code, so the gate was not run; the uncommitted code in the working tree was not reviewed. Line numbers are those of `MAPPING.md` at 48f8c16.

## New finding (round 3)

N4. **The sequences row now misplaces the `AppendError` clause, so it states something untrue (item 7). `MAPPING.md:647`.**
   The new text reads: "... is refused; a stored duplicate at 0 reads as `None`, as a key repeated within the batch does, since the crate-private append writes 0 for both, with an `AppendError` whose text is this port's, `append result holds sequence <n>, below 1`; Go returns it."
   The clause "with an `AppendError` ..." and "Go returns it" now follow the `None` case. Read literally, a stored duplicate at 0 comes with an `AppendError`, and that is not what is meant: TIDY item 5 (`TIDY.md:484`) says that a sequence below 1 in the result, or below 0 in a stored duplicate, is refused with that error, and that a stored duplicate at 0 reads as `None`.
   A fix: move the clause back to "refused". For example: "A sequence below 1 in the result, or below 0 in a stored duplicate, which an identity column that starts at 1 never gives, is refused with an `AppendError` whose text is this port's, `append result holds sequence <n>, below 1`; Go returns it. A stored duplicate at 0 reads as `None`, as a key repeated within the batch does, since the crate-private append writes 0 for both."

## Findings of the first confirm pass, checked against 48f8c16

- **N1. Resolved.** `:643` now says that lib/pq's 10 s bounds only the dial (`conn_go18.go:123,152`), that the TLS step, the send and the read to the end have no bound (`:162-181`), and that the bound on the whole request is this port's, taken from Go's number. This matches lib/pq v1.10.9 (`conn.go:400-433`).
- **N2. Resolved in substance.** The row and TIDY item 5 now agree: a duplicate below 0 is refused, and a duplicate at 0 reads as `None`. The row's wording is N4.
- **N3. Resolved.** `:643` and `:649` now state that the driver closes a discarded connection only once it owes no response (`tokio-postgres` 0.7.18, `src/connection.rs:211-225`). That is at once after a cancel that took effect, and when the running statement ends after a cancel that failed or was never sent, outside the source and for as long as a lock is held. Go's backend runs on the same way. Checked against the tokio-postgres source.

No other row changed.

---

## First confirm pass (at f1e7d8bca88a602f75ee0a2154e8b7c10af8b564, verdict fail)


Confirm pass of slice E2c's rows review (founder decision 24). It checks the nine findings of round 1, made at 7a67c2763abe5b2709736548c93ff9e8090df48d, against f1e7d8b, and reads every row that `git diff 7a67c27 f1e7d8b -- MAPPING.md TIDY.md` changes. Go reference: `/home/user/gotoes` at `d9c89c7`, lib/pq v1.10.9, and tokio-postgres 0.7.18 from the cargo registry. The slice has no committed code, so the gate was not run; the uncommitted code in the working tree was not reviewed. Line numbers are those of `MAPPING.md` and `TIDY.md` at f1e7d8b.

## New findings (round 2)

N1. **The 10 s are said to bound more of Go's cancel request than they do (item 7). `MAPPING.md:643`.**
   The row says lib/pq's `watchCancelDialContextTimeout` "bounds Go's dial and send of the same request". The context with that timeout (`conn_go18.go:123`) is passed only to `dial` (`:152`). `dial` uses it only for `DialContext` (`conn.go:430-431`), or for the TCP connect and handshake deadline when `connect_timeout` is set (`:404-428`). Three later steps are not bounded by it:
   - the SSL negotiation (`conn_go18.go:162`);
   - sending the request (`:172`);
   - reading to EOF (`:178-181`).
   Bounding the whole `cancel_query` by 10 s is a reasonable deadline for this port, but the row should say that Go bounds only the dial, and that the bound on the rest is this port's.

N2. **Two texts disagree on a stored duplicate at sequence 0 (item 7). `MAPPING.md:647` against `TIDY.md:484`.**
   - The row says a sequence below 1 "in the result, or in a stored duplicate" is refused with an `AppendError` (`append result holds sequence <n>, below 1`).
   - TIDY item 5 says "A stored duplicate at sequence 0 reads as `None`, as a key repeated within the batch does".
   One of the two is untrue. The crate-private `append::Duplicate` carries an `i64` and writes 0 for a key repeated within the batch, so the store cannot tell a stored 0 from that case. TIDY therefore looks right for 0, with only a stored sequence below 0 refused. Make the row say so, or state otherwise in both places.

N3. **"Discards ... so that it is closed" does not say when the connection closes (item 7). `MAPPING.md:643`, `:649`.**
   Dropping a `tokio_postgres::Client` does not close the socket while a response is still owed. The connection task sends `Terminate` only when its request channel has ended and `self.responses.is_empty()`. Otherwise it keeps reading (`tokio-postgres` 0.7.18, `src/connection.rs:211-225`).
   So after `discard`, a statement whose cancel failed, or was never sent (no runtime, or a server that admits only TLS), keeps its backend and socket until the statement ends. Only then does the connection close. That is what Go does too: lib/pq's query call blocks until the server answers, and `finish` closes after it.
   The row's "may still finish" covers what is stored; it does not cover when the connection closes. "Closed" reads as at once. State that the connection is closed once the server has answered the statement it was running. Then it is clear that a statement blocked on a lock holds a server connection, outside the pool, for as long as the lock holds.

## Round-1 findings, checked against f1e7d8b

1. **Resolved.** `MAPPING.md:635` makes `DefaultOwner` a validated newtype: `TryFrom<String>`, `TryFrom<&str>`, `FromStr`, `as_str`, `AsRef<str>`, `Display`, and `Default` as Go's `default`, with an infallible `with_default_owner(self, DefaultOwner) -> Self`. A refusal no longer drops the store. Being exhaustive with a private field is stated.
2. **Resolved.** `:643` and `:649` add the required method `ConnectionSource::discard` (deadpool: `Object::take` and a drop). The connection of a dropped append is discarded whatever the cancel's outcome, as lib/pq marks it bad and closes it. The trait change is in `:649` and goes to the founder as TIDY "2026-12-05, slice E2c" item 3. The context-error test row (`:663`) now checks the discard, and an append on a new connection, not the reuse. On when the connection closes, see N3.
3. **Resolved, apart from N3.** Each case now has a stated outcome: the request failed or timed out, or no runtime. In each the connection is discarded and the statement may finish.
4. **Partly resolved; see N1.** The 10 s now bound only the cancel request, not the wait for the statement. The row still credits Go with bounding the send.
5. **Resolved.** The `NoTls` cancel and how it fails against a server that admits only TLS are stated in `:643` and sent to the founder (TIDY E2c item 2, with E2b item 1).
6. **Resolved.** `:643` answers TIDY E2b item 2 for a drop inside a runtime: the orphan statement goes with the discarded connection. TIDY E2c item 3 records it.
7. **Resolved.** `:642` records preparing once as a difference from Go, for the founder (TIDY E2c item 1). It no longer calls it the lead's choice.
8. **Resolved.**
   - Row `:601` no longer claims the snapshot and `TestPostgresGetEventBySeq_*` tests.
   - Row `:602` is "with the snapshot append, slice E3", `not yet mapped`.
   - The E2c rows `:641`, `:644` and `:648` now say the store makes the public items from the crate-private `append::NotifyFailure` and `append::Duplicate`, which stay. That agrees with the E2a rows `:572` and `:583`.
9. **Resolved.** `:638` states that a panicking handler unwinds through a committed append, and that no warning is given when the future is dropped during the notification. TIDY E2c item 4 sends both to the founder.

Of the changed rows, `DefaultOwner` and `ConnectionSource::discard` were checked for idiom: an associated function with no `self`, as `client` is, and no default body. Neither has a further idiom finding.

---

## Round 1 (at 7a67c2763abe5b2709736548c93ff9e8090df48d, verdict fail)


Rows review of slice E2c (founder decision 24). Scope: the rows that `git diff e162f16 7a67c27 -- MAPPING.md` adds or changes. These are section "The store's append (slice E2c)" (`MAPPING.md:631-667` at 7a67c27) and the E2a and Area E rows that now point at it (`:362`, `:364`, `:572`, `:583`, `:601-605`). Go reference: `/home/user/gotoes` at `d9c89c728aa0e96ab0afc5de45ec6f3e6a159cf9`, and lib/pq v1.10.9 from the module cache. The slice has no committed code, so the gate was not run. The working tree has uncommitted E2c code; it was not reviewed. Line numbers below are those of `MAPPING.md` at 7a67c27.

## Findings

1. **`with_default_owner` drops the store when it refuses an owner (idiom, item 4). `MAPPING.md:635`.**
   `PostgresStore::with_default_owner(self, owner: impl Into<String>) -> Result<Self, EmptyOwner>` takes the store by value. On `Err` the store is lost, together with its pool, its clock and its handler. The caller has to build it again.
   The precedent the row cites, `BackoffOptions::with_initial_backoff`, is on a `Copy` value. There, losing `self` costs nothing. `PostgresStore` is not `Clone` (E2b row, `:616`), so the precedent does not apply.
   Idiomatic shapes:
   - Validate the owner in its own type, for example a `DefaultOwner` newtype made with `TryFrom<String>` / `FromStr` that refuses `""` with `EmptyOwner`, as `TableName` is made (decision 21). The setter then takes that type and returns `Self`.
   - Or return the store inside the error.
   The newtype also replaces a bare string where a validated type fits.

2. **The connection goes back to the source after a cancel; Go closes it. The port settles this itself (items 1 and 2). `MAPPING.md:643`, `:649`.**
   lib/pq's `watchCancel` marks the connection bad (`cn.err.set(ctx.Err())`, `conn_go18.go:116-117`), and `finish` closes it (`:133-134`). `database/sql` therefore never reuses a connection whose statement was cancelled.
   The row returns the connection to the source after an empty query. It records this as a difference with the reason "`ConnectionSource` has no way to discard a connection". That reason is a property of the trait, and this slice already changes the trait (`:649`, adding `'static`). deadpool can discard a connection (`deadpool::managed::Object::take`), so a discard method on `ConnectionSource` is possible.
   Decision 7 settles the cancel request, not the reuse of the connection. A difference from Go that no decision covers goes to the founder (`CLAUDE.md`). It should not be recorded as the slice's own choice.
   The Go-based test row (`:663`) checks "the connection, back in a pool of one, appends again". That checks the Rust difference, not Go's behaviour: in Go the pool opens a new connection.

3. **The rows do not say what happens when the cancel fails, times out, or cannot be sent (item 5). `MAPPING.md:643`.**
   - **Cancel fails.** lib/pq ignores a failed cancel (`_ = cn.cancel(ctxCancel)`, `conn_go18.go:126`), but it still closes the connection. The row does not say what the Rust task does when `cancel_query` fails.
   - **The 10 s pass.** The row does not say what happens if the empty query has no answer within 10 s, for example a statement still waiting on a lock because the cancel did not arrive. "drops the connection" in the row means "returns it to the source": a dropped `deadpool_postgres::Object` goes back to the pool. deadpool's default recycling (`RecyclingMethod::Fast`) checks only `is_closed`. The next append on that connection would therefore queue behind a statement that is still running, and that wait has no deadline.
   - **No runtime.** When the future is dropped outside a Tokio runtime, no cancel is sent. The connection still goes back to the source, also busy, and the row says nothing about that.
   Each case needs a stated outcome; finding 2's discard would cover all three. As written, these are failures that are swallowed and a wait without a deadline.

4. **The 10 s deadline is credited to a lib/pq constant that bounds a different wait (items 1 and 7). `MAPPING.md:643`.**
   `watchCancelDialContextTimeout` (`conn_go18.go:14`, used at `:123`) is the context of the cancel connection's `dial` only. The SSL step and the read-to-EOF after it (`:162-181`) do not use it, and lib/pq never waits for the cancelled statement to end.
   The row applies 10 s to the whole task: the cancel request plus the empty query that waits for the statement to end. The number's stated source does not match the wait it bounds. Either bound only the cancel request by it, or state that the 10 s for the statement's end is chosen here.

5. **The cancel request is sent without TLS, unlike lib/pq; this extends an open founder item (item 2). `MAPPING.md:643`.**
   lib/pq's `cancel` runs `can.ssl(o)` (`conn_go18.go:162`), so the cancel request uses TLS as the connection string's `sslmode` asks. The row sends it with `NoTls`, "as the store's `LISTEN` connection is for now". That is `TIDY.md`, "2026-12-05, slice E2b", item 1, which is the founder's and still open. It concerns the listener, not the append connections, which the application's pool may open with TLS.
   With `NoTls`, `CancelToken::cancel_query` cannot reach a server that accepts only TLS (`hostssl`), or a client whose `sslmode` is `require`. The cancel then fails, which leads to finding 3. Either take this to the founder with item 1, or take the TLS connector the source uses.

6. **`TIDY.md` "2026-12-05, slice E2b", item 2 is left unanswered (items 2 and 5). `MAPPING.md:643`.**
   That founder item, a named prepared statement left on the connection when an append future is dropped while its Parse is answered, says "Decide with decision 7's cancel request (slice E2c)". The cancel row does not mention it.
   Under the row as written, such a connection still goes back to the pool with an orphan statement. If the connection were discarded (finding 2), the leak would end with it. The rows should state which way it goes, or carry the item forward.

7. **Preparing the batch once departs from Go; the lead decided it, not the founder (item 2). `MAPPING.md:642`.**
   Go prepares the batch again on each attempt (`append.go:46-47` calling `appendBatchStatement`, which calls `prepareBatch` at `append_statement.go:38`). So an event without an id gets a new ULID on each attempt, and new markers. The row prepares once and calls this "the lead's choice" (`TIDY.md`, "2026-12-05, slice E2b", item 5).
   The difference can be seen in the stored row. Here an id's ULID time is the time read before the connection is taken, while `created` is read again on each attempt. After a wait for a connection, or a retry, the two differ. In Go both come from the attempt that succeeded.
   Go does not leave this open, so under `CLAUDE.md` a departure goes to the founder. It should be listed as a difference for decision, not settled in the row.

8. **The pointer rows say the tests are mapped in E2c, but the E2c section defers them (item 7). `MAPPING.md:601`, `:602`, against `:657` and `:662`.**
   - Row `:601` moves the following to "section The store's append (slice E2c)", status `proposed`: `TestAppendEventFromSnapshot_*Notified`, `TestAppendEventFromSnapshot_GivenPgNotifyFails_*` and "the two `TestPostgresGetEventBySeq_*` tests". That section maps the first two to "slice E3, not yet mapped" (`:657`) and the last to "slice E3, not yet mapped" (`:662`).
   - Row `:602` moves `TestSnapshotAppend_GivenAGapFillerTook...` (`snapshot_retry_test.go`) to the E2c section as `proposed`, but `:657` sends `snapshot_retry_test.go` to slice E3.
   - The E2a rows `:572` and `:583` still list `append::Appended { notify_failure: Option<NotifyFailure> }`, `append::NotifyFailure {...}` and `Duplicate(Duplicate)` as their Rust items. The E2c rows `:641`, `:644` and `:648` say those items are replaced.
   One of each pair is untrue. Point the deferred tests at slice E3 with status `not yet mapped`, and update the E2a rows' Rust column to what remains.

9. **The warning handler's failure cases are not stated (items 2 and 5). `MAPPING.md:638`.**
   - **The handler panics.** The handler is called after the append has committed and before it returns. A panic in it unwinds through `add_event`: the caller loses the sequences of an append that is stored. The row does not say whether the store catches it or documents it. Go's `slog.Warn` cannot do this.
   - **The future is dropped during the notification.** The row's cancel sends a cancel request then. In Go a context that ends during `notifyCommitted`'s `ExecContext` makes the notification fail, and `slog.Warn` still runs (`notification_channel.go:48-50`). Here no warning is delivered. This difference is not recorded.

## Rows checked with no finding

- **`PostgresStore<S, C>` and `with_clock`.** Default parameters, bounds on the `impl` blocks, and `Debug`; decision 6.
- **`EmptyOwner`.** Unit struct, `#[non_exhaustive]`, Go's text, kind `Other`, and the `From` into `Error`; it matches `ZeroBackoff`.
- **`Warning` and `NotifyFailure`.**
  - Both are `#[non_exhaustive]`.
  - `NotifyFailure` holds the error in an `Arc`, as decision 23 (c) does.
  - Its `seq` is the highest sequence: Go's `slices.Max`.
  - Its `batch_size` is Go's `len(seqs)`.
- **`add_event` and `add_event_batch`.** Shaped as slice A8's trait. An empty batch takes no connection. The refusal and repeated-key order is Go's `prepareBatch` loop.
- **`Error::EventAlreadyExists`, `IdempotencyConflict` and `Prepare`.** They match `gotoes_memorystore::Error`. `None` for Go's 0 follows decision 25.
- **The opaque `AppendError`.** A private field, so `#[non_exhaustive]` is not needed. Its kind `InvalidSeqRef` follows Go's `%w` of the reference error.
- **`ConnectionSource::Connection: 'static`.** Checked, beyond finding 2.
- **The `tokio` features.**
- **The refusal of a sequence below 1.** This follows decisions 18 and 25.
