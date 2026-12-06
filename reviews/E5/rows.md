Commit: d323ccfacc6ee7e42d2f42a64304a1cc55bdbbee
Verdict: pass

Rows review (founder decision 24) of slice E5's proposed rows: `git diff c92c29f 796606a`, `MAPPING.md` only, the new section "The live half: connections, start, the shared reader and live streams (slice E5)" and the Area E rows repointed to it. Go reference: `gotoesdev/gotoes` at `d9c89c7`. No code is built, so `scripts/check` was not run. Line numbers below are of `MAPPING.md` at 796606a.

## Confirm pass at d323ccf

I checked each round-1 finding below against d323ccf (`git diff 796606a d323ccf`: `MAPPING.md`, `TIDY.md` "2026-12-06, slice E5", and this report). I also checked the Go texts the revised rows now quote:

- `schema_check.go:25,35` and `schema_check.go:238-240`: the schema refusals and the `endpointError` prefix.
- `persisted_watermark.go:113`: `load the persisted watermark: ...`.
- `endpoint_reachability.go:149`: `no reply within 10s`.
- `notification_channel.go:21-23`: the channel is the table name.

Every finding is resolved, either in the rows or by recording it in `TIDY.md` for the founder or the lead. The revisions bring no new idiom or behaviour finding.

- `StartStep` is `#[non_exhaustive]` with `Copy` and `Eq`.
- `StartError` is `#[non_exhaustive]`.
- `close` is now `async`. That fits the test kit's `LifecycleFactory::close` (`crates/gotoes-testkit`), which is already `async`.

Still open, as recorded and not for this review to settle:

- `TIDY.md` "2026-12-06, slice E5", item 1 (founder): `from_source` and decision 57.
- Item 2 (founder, with "2026-12-05, slice E3" item 2): a reader statement that commits after `close`.
- Item 3 (lead): the listener's 10 s connect plus a 20 s whole attempt, where Go has two 10 s windows.
- Item 4 (lead): reader failures are reported nowhere until slice E6.

The built code is checked again for idiom and behaviour in the cold review.

## Round-1 findings (at 796606a), with their state at d323ccf

1. **`PostgresStoreBuilder` row (line 873): the default pool size it states is wrong.** It says `max_connections` defaults to "deadpool's, four times the processors". The pinned deadpool (`deadpool 0.13.1`, under `deadpool-postgres =0.14.2`) defaults `PoolConfig::max_size` to `get_default_pool_max_size()`, which `src/util.rs:14-16` defines as `*CPU_COUNT * 2`, where `CPU_COUNT` is `available_parallelism()`, the logical cores. The row should say twice the logical processors, or name deadpool's default without a number.

    **At d323ccf:** Resolved: line 873 now says twice the logical processors and cites `util.rs:14-16`.

2. **`StartError` row (line 879): the Display of `Check` differs from Go.** Go wraps each failed schema check in `endpointError` (`postgresstore/endpoint_checks.go:83-85`). Its `Error()` (`schema_check.go:238-240`) writes `postgresstore: on endpoint primary: <the check's text without "postgresstore: ">`, and a single-endpoint store's endpoint is named `primary` (`endpoints.go:187`). The row says the text is "the check's text as slice E1's `CheckTableError` writes it", which leaves out `on endpoint primary:`. Either use Go's text or record the difference.

    **At d323ccf:** Resolved: `Check`'s text now carries `postgresstore: on endpoint primary: `, as Go's `endpointError` writes it.

3. **`StartError` row (line 879): `Check(ReadError)` is the wrong type, and the shape it names hides what a caller needs.** A schema refusal (`CheckTableError::Refused(SchemaCheckError)`, line 627) is not a failed read. `ReadError`'s own documentation (`src/error/read.rs:16-19`) lists what a read failure is, and a refused schema is not on that list, so its crate-private `Failure` would need a variant that makes that documentation false. Because `ReadError` is opaque, a caller cannot tell "the table does not match the schema" (fix the table) from "the catalogue query failed" (the server or the connection). That is the distinction the row's own reason ("a caller matches ... the step that failed, as `ApplySchemaError` gives its steps") says it gives. Idiom (item 4): hold a type that says which it was, for example a public `SchemaCheckError` or a check-error enum, rather than `ReadError`.

    **At d323ccf:** Resolved: `TableMissing` and `TableDiffers` are now separate from `Check { table_name, source: ReadError }`, and a failed catalogue query and a missing connection are the only reads left in `ReadError`. The texts match `schema_check.go:25,35`.

4. **`StartError` row (line 879): `Reader(ReadError)` cannot write the Display it states, and its `source` skips a level.**
   - (a) The stated Display is `postgresstore: start the shared reader on <table>: <cause>`, but the variant holds no table name. `ReadError` carries none either (`src/error/read.rs:36-66`). The row has to say where `<table>` comes from: a field, or text inside the `ReadError`, in which case Display is a pass-through.
   - (b) "`source` the held error's source for `Check` and `Reader`": for `Reader`, Display adds a prefix, so the held `ReadError` is the next error in the chain. Go's `%w` (`lifecycle.go:76`) unwraps to the inner error (`prove contiguity of <table>: ...` or `prefill the buffer of <table>: ...`, `shared_reader.go:137,144`). Returning the `ReadError`'s own source drops that step from the chain. Decision 43's pass-through applies only where Display passes through.
   - (c) The row lists three reader steps in its Go column: the watermark load, the proof and the prefill. A caller cannot tell which of them failed, which weakens the row's claim that "a caller matches ... the step that failed".

    **At d323ccf:** Resolved: `Reader { table_name, step: StartStep, source }`. `source` is the `ReadError` itself, and Display keeps Go's step texts, including `load the persisted watermark: ` (`persisted_watermark.go:113`).

5. **`Store.Start` row (line 877): the schema check runs with no deadline, and the row says something the code cannot do.** Go runs the check under `startCheckDeadline`, 10 s (`endpoint_checks.go:34`; `endpoint_reachability.go:31`). The row keeps E8's "marked down" for later but does not carry the 10 s deadline. It says "An endpoint that does not answer fails `start` with the failure of the step that met it". With no deadline, an endpoint that does not answer produces no failure, and `start` waits until the caller drops it. CLAUDE.md requires every wait to have a deadline. The row should put Go's 10 s deadline on the check (failing `start`, until E8) or state the open wait and send it to the founder.

    **At d323ccf:** Resolved: the check now has a 10 s deadline (Go's `startCheckDeadline`). When it passes, `start` fails with `Check` until slice E8, and the row states that.

6. **`Store.Close` row (line 878): Rust chooses not to wait, and this changes Go's guarantee (item 2).** Go's `stop` cancels the reader's context and waits for every worker (`shared_reader.go:419-429`). Cancelling the context makes lib/pq cancel a statement in progress, including a gap fill that waits on an open transaction. So when Go's `Close` returns, no reader statement is running or will commit. The row aborts the task and does not wait: a fill or checkpoint the reader had sent can commit on the server after `close` has returned, and the pool's connection stays busy behind it. The row rests on `TIDY.md` "2026-12-05, slice E3" item 2, which is still open with the founder ("Founder ... Options: accept it for reads; or hold each read's connection with ... `CancelOnDrop`"). Making `close` sync and non-waiting is the port's own choice. It needs a founder decision, or an `async fn close` that waits, as Go's does.

    **At d323ccf:** Resolved by recording it: `close` is now `async` and waits for the reader task to end. A statement the task had sent can still commit after `close` returns, and the row says so. That goes to the founder in `TIDY.md` "2026-12-06, slice E5" item 2, with E3 item 2.

7. **Shared reader row (line 889) and `Start` row (line 877): failures are swallowed until slice E6, and retried with no back-off (item 5; differs from Go).**
   - Until E6, "a failed advance is tried again at the next wake-up or poll, and a stream waits meanwhile". Nothing reports the failure: no warning, no `OnReaderError`, no stream error. An unrecoverable failure (a dropped table, a malformed checkpoint) is retried every 100 ms for ever while every live stream waits silently. Go hands each failure to `OnReaderError`, whose default logs it; it backs off at 1 s doubling to a minute (`reader_error.go:116-122`); and an unrecoverable failure ends the reader, so every stream's `Next` returns the failure (`shared_reader.go:32-37`).
   - The same applies to the checkpoint: "a failure of it is tried again at the next due call". Go backs off with `checkpointRetryAt` and reports (`shared_reader_failure.go:68-90`).
   - What reaches `main` between E5 and E6 is a store whose live streams can wait for ever on an error no one is told about. At least hand the failure to the warning handler, or end the streams on it, until E6. Otherwise the founder should accept the gap explicitly.

    **At d323ccf:** Resolved: the reader now sorts failures with `classify_reader_error` and backs off with `reader_retry_delay`. An unrecoverable failure ends the reader and every live stream, and fails `start`; a recoverable one does not fail `start`, as in Go. The one gap left is that failures are reported nowhere until slice E6; the row states it and `TIDY.md` item 4 records it.

8. **`ListenFailure` row (line 886): the `AtStart` record carries Go's other warnings' attributes, not its own.** Go's warning at Start logs `"table", ..., "endpoint", ep.name, "error", err` (`shared_reader.go:151-152`): an endpoint, no channel. Go's two listener warnings log `table`, `channel`, `error` (`notification_listener.go:186-187, 203-204`). The row gives every stage `channel` and says Display writes "Go's message for the stage, then the attributes". For `AtStart` that is not Go's attributes. Also, Go's start error is wrapped `failed to listen on channel %q: ...` (`shared_reader.go:316`), so the channel is inside Go's error text, not an attribute. The row should state what `AtStart` writes, and either keep `endpoint` (here always `primary`) or record the difference.

    **At d323ccf:** Resolved: `ListenFailure` no longer has a `channel` field. Display writes `endpoint primary` for `AtStart` and the channel (the table name, `notification_channel.go:22`) for the other two stages, as Go's attributes are.

9. **Listener row (line 887): three 10 s windows, where Go has two.** The row puts `tokio::time::timeout` "around each" of the connect, the handshake and the reply to `LISTEN`, so an attempt can take up to 30 s. Go bounds two windows (`listener_deadline_conn.go:11-22`): the TCP connect (the dialer's `Timeout`), then one window from the connect that covers the handshake and the `LISTEN` reply together (`deadlineConn.arm` at dial, disarmed once connected with no request outstanding; `listener_dialer.go:27-34`). Also, `tokio_postgres::Config::connect` runs the TCP connect and the handshake as one future, so "around each" cannot be built with it as the row describes. Match Go's two windows (connect; then handshake plus `LISTEN`), or record the difference. Go's error text, `no reply within 10s` (`listener_deadline_conn.go:91-96`), is not mentioned either.

    **At d323ccf:** Resolved by recording it: the row now states Go's two windows and the port's 10 s connect plus 20 s whole attempt, and why. `TIDY.md` item 3 records it.

10. **`from_source` row (line 874): it reopens the split decision 57 closes, without saying so.** Decision 57 is "takes the connection settings and the TLS choice once ... so the TLS choice applies to every connection". `from_source` takes a source that the application built with its own TLS, plus a second `config` and `tls` for `LISTEN` and cancel requests. That is the shape of the `new(pool, config)` that decision 57 "replaces", including a possible TLS mismatch between the pool and the `LISTEN` connection. Keeping decision 1's `ConnectionSource` may be right, but the row should say that decision 57's "every connection" does not hold for this constructor, and the founder should approve that explicitly. The row says only "which must reach the same database".

    **At d323ccf:** Resolved by recording it: the row says decision 57's "every connection" does not hold for `from_source`, and `TIDY.md` item 1 puts it to the founder.

11. **`Store.Start` row (line 877): states that Go handles and the row leaves open (item 2).**
    - A `close` while `start` is awaiting its proof or prefill. Go's `installSharedReader` (`lifecycle.go:93-106`) then fails `Start` with `postgresstore: store closed; a closed store cannot be started` and abandons the reader, closing its `LISTEN` connection.
    - Two `start` calls that both pass the first check. Go's install refuses the second with `store already started` (`lifecycle.go:96-98`). `start(&self)` is `async`, so both cases happen in Rust; the row says only "a second `start`, or `start` after `close`, is refused naming the state".
    - Where `NoRuntime` is checked among the steps. It must come before any connection is used, because the pool and `tokio-postgres` need Tokio.

    **At d323ccf:** Resolved: `NoRuntime` is checked after the lifecycle refusal and before any query. Installing the reader takes the lifecycle's lock, as Go's `installSharedReader` does, so a racing `start` or a `close` during the steps is refused and the reader is dropped.

12. **`Error` row (line 881): `held_store_error` leaves out three variants with no reason given.** It returns the held error for the five Go types and for `Prepare`, `Append`, `Read` and `Start`, but not for `TableName`, `ApplySchema` and `EmptyOwner`. All three implement `StoreError` (`src/error.rs:174-176` calls their `kind()`), and Display and `source` already pass through for them (decision 43). `gotoes::Error::held_store_error` returns every held error (`crates/gotoes/src/error.rs:108-111`). Either include them or state why not.

    **At d323ccf:** Resolved: `held_store_error` returns the held error of every variant that holds one.

13. **Live stream rows (lines 883-884): what follows a row that does not read as an event is not stated.** The `query_events` row says such a row "ends the stream on that error, as Go's decode error does". Go returns that same failure from every later `Next` (`live_stream.go:43-45, 102-107, 148-154`), and a later `Close` makes it `ErrStreamClosed` (the gate is checked first, `stream_gate.go:276-288`). The `QueryStream` row says `is_terminated` is never true. Say whether the stream yields the error on every later poll, as Go does, or `None`, and that `close` replaces it with `StreamClosed`.

    **At d323ccf:** Resolved: the row now says a buffered row that does not read yields the same `Error::Read` on every later poll until `close`, then `StreamClosed`, and never `None`. A failed table read is yielded once and the next poll reads again.

14. **Stale and contradictory rows left in the diff (items 3 and 7).**
    - Slice E2b's row of `New(db, connStr, reg)` (line 716, status `proposed`) still approves `new(source, listen_config, table_name)`, while line 872 approves a different `new`. One public item now has two approved rows with different signatures.
    - The repointed rows of `matchesQuery` (line 494) and `sharedReader.publish ...` (line 560) are still `not yet mapped`, although line 890 "replaces slice P2's row" and line 889 maps the methods as `proposed`.
    - Slice E2c's row of `withContextError` (line 743) keeps its `NoTls` sentence, which line 875 says it changes.

    Mark the replaced rows as replaced, or edit them, so that each item has one approved row.

    **At d323ccf:** Resolved: E2b's `New` row is now `replaced`, the rows of `matchesQuery` and `sharedReader.publish` are `proposed`, and `withContextError`'s `NoTls` sentence has been rewritten.
