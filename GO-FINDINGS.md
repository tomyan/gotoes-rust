# Findings for the Go project

This file is for the maintainers of `gotoesdev/gotoes`. The Rust port of GoToES (`tomyan/gotoes-rust`) follows the Go code as the reference for behaviour. While porting it, we found places where the Go code leaves a behaviour open, where two Go stores disagree, or where the code and its comments or tests disagree. Each section below says what Go does, why it looks wrong or open, and what the Rust port does about it.

All paths are in `gotoesdev/gotoes` at commit `d9c89c7`, unless a section names another module. Line numbers are approximate where a function is named. Each section names the record in this repository it came from (`TIDY.md`, `MAPPING.md` or a decision in `PLAN.md`), where the full detail is.

We are not asking Go to change anything in particular. Where a section ends with a question, an answer from Go settles the Rust behaviour too: the port follows Go's answer.

## Events, filters and queries

### 1. The comment on `Filter.Owners` says the opposite of the code

- **Go:** `internal/store/store.go:83`. The comment says `empty = current owner`. `MatchesFilter` and the filter contract tests treat an empty `Owners` list as every owner.
- **Why it looks wrong:** a reader of the comment would expect an empty list to narrow the read; the code widens it to every owner. The comment looks out of date.
- **Rust:** follows the code: `Owners::Any` (Go's empty list) matches every owner. (`MAPPING.md`, area A, `Filter.Owners`.)

### 2. The comment on `Filter.Namespace` says it is required

- **Go:** `internal/store/store.go:84`. The comment says `Required if filter is provided`. Nothing refuses a filter with an empty namespace, and `MatchesFilter` reads it as every namespace.
- **Why it looks wrong:** the comment and the code disagree, as in section 1.
- **Rust:** follows the code: a namespace of `None` matches every namespace. (`MAPPING.md`, area A, `Filter.Namespace`.)

### 3. A `ToSequence` of 0 or below: the two stores disagree

- **Go:** the memory store returns no events for it (`memorystore/store.go`, the `ToSequence` check near line 204). The PostgreSQL historical stream reads with no upper limit (`postgresstore/historical_stream.go:69-75`, `postgresstore/ordered_reader.go:191-194,247-248`). `ValidateQueryOptions` accepts it.
- **Why it is open:** the same query gives no events from one store and every event from the other. Which is meant?
- **Rust:** a `ToSequence` has the type `Option<Seq>`, where `Seq` starts at 1, so 0 or below cannot be written. The server refuses a `to_sequence` of 0 or below on the wire with 400 `invalid_query_options`; that choice is still open with the port's founder. Go to say which store is right, and whether `ValidateQueryOptions` should refuse it. (`TIDY.md`, "2026-12-03, slice I1" item 2 and "Findings to report to Go" item 3.)

### 4. Decoding times in JSON accepts four forms RFC 3339 does not

- **Go:** `time.Time`'s JSON decoder, which every event time goes through. It accepts a comma before the fraction (`30,5Z`), a one-digit hour (`T1:15:30Z`), an offset of 60 minutes (`+01:60`), and an offset of 24 hours (`+24:00`, `-24:00`). A time with the last of these decodes and then fails to encode.
- **Why it is open:** these are the standard library's behaviour, not a choice made in gotoes. A stored event whose time Go cannot write back is a problem for any later read.
- **Rust:** refuses those four forms and accepts every other string Go accepts (checked with 825 strings against both decoders). Go to say whether gotoes should accept them. (`MAPPING.md`, area A, "times in JSON: decoding".)

### 5. `EqualJSON`: a repeated key, and strings that are not valid UTF-8

- **Go:** `internal/store/idempotency.go`, `EqualJSON`, which decides between "event already exists" and "idempotency conflict". (a) In an object with a key written twice, the last value counts, so `{"a":1,"a":2}` equals `{"a":2}`. (b) A byte that is not UTF-8, and a `\u` escape of an unpaired surrogate, both decode to U+FFFD, so two strings that differ only in such places are equal.
- **Why it is open:** (a) the event model's own decoding refuses a repeated field elsewhere, so the two rules differ. (b) Two payloads that differ are treated as the same payload, so a changed retry is reported as already stored, not as a conflict.
- **Rust:** does as Go does in both cases, because the comparison classifies payloads that Go stores have already accepted. (`MAPPING.md`, area A, the `EqualJSON` rows.)

### 6. A sequence reference that the payload's encoding leaves out

- **Go:** `internal/registry/seq_ref.go`. Go walks every exported field of a payload by reflection. An `EventSeqRef` in a field that the payload's JSON encoding leaves out (`json:"-"`, or a type whose `MarshalJSON` hides it) is still given a marker. The marker is then missing from the encoded data, and the append is refused.
- **Why it is open:** is refusing a hidden reference a rule, or a side effect of the walk?
- **Rust:** has no reflection. The references are those the payload's encoding writes, so a reference left out is not seen, and the append is accepted with the reference absent from the stored data. Recorded as a difference. (`PLAN.md` decision 34; `TIDY.md`, "2026-12-05, slice A2c" item 2.)

## Streams

### 7. `Position.Timestamp`: the two stores disagree

- **Go:** the PostgreSQL store sets `Position.Timestamp` to the event's `created` time (`postgresstore/live_stream.go:178-181`, `postgresstore/historical_stream.go:53-56`). The memory store leaves it at the zero time (`memorystore/live_stream.go:156`; `memorystore/store.go:97` through `internal/stream/slice_stream.go:74`).
- **Why it is open:** a consumer cannot rely on the field if one store fills it and the other does not. Should every store set it?
- **Rust:** `StreamPosition::timestamp` is an `Option`, so both forms can be written. The memory store and the HTTP client leave it empty. (`TIDY.md`, "2026-12-05, slice A8" item 1.)

### 8. `Position.Sequence` on the snapshot builder's stream

- **Go:** the PostgreSQL store hands the snapshot builder a `SliceStream` without positions, so `Position.Sequence` is 0 (`postgresstore/snapshot_append.go:71`). Its query streams, and the memory store's snapshot stream, set it.
- **Why it is open:** the same stream type carries positions in one place and not in another. Should the snapshot stream carry positions?
- **Rust:** `StreamPosition::seq` is an `Option`, so a stream can leave it out. The memory store's and the HTTP client's snapshot streams set it to each event's sequence. (`TIDY.md`, "2026-12-05, slice A8" item 2 and "2026-12-05, slice K2" item 16.)

### 9. The snapshot-append contract calls the store from inside the builder

- **Go:** `internal/testutil/snapshot_append_contract.go:31-35` calls `AddEvent` from inside the `SnapshotEventBuilder`. The documentation of `SnapshotEventBuilder` (`gotoes.go:83-84`) says a builder "must not call the store that invoked it".
- **Why it looks wrong:** the contract test breaks the rule it should hold every store to. What the test checks (that an ordinary append does not wait for a running builder) can be checked within the rule.
- **Rust:** the test kit ports the case as Go has it. The Rust trait keeps Go's rule. Our recommendation: the contract makes the append from another goroutine, which the builder waits on; the Rust kit will follow once Go changes. (`TIDY.md`, "2026-12-05, slice TK1" item 1; `PLAN.md` decision 59.)

## The memory store

### 10. Sequences can pass `math.MaxInt64`

- **Go:** `memorystore/append.go:71` gives the event at position `i` of a batch the sequence `s.nextSeq + int64(i)`, with no check.
- **Why it is open:** no store is expected to reach the limit, but the code does not say what happens there: past `math.MaxInt64` the sequences become negative.
- **Rust:** refuses the append with `Error::SequencesExhausted`. (`TIDY.md`, "2026-12-05, slice M1" item 9.)

### 11. Waiting for a sequence below 1: the two stores disagree

- **Go:** the memory store's `WaitForSequence` returns at once for any sequence it has passed, 0 and below included (`memorystore/store.go:151-161`). The PostgreSQL store's waits for a row with that sequence, which never comes, until its 5 s deadline, and then returns an error (`postgresstore/wait_for_sequence.go`).
- **Why it is open:** the same call succeeds at once on one store and fails after 5 s on the other.
- **Rust:** a sequence below 1 cannot be written as a `Seq`, so no store is asked. The server's wait route answers 400 `invalid_request`. (`PLAN.md` decision 54; `TIDY.md`, "2026-12-05, slice B4" item 2.)

## The PostgreSQL store

### 12. The append statement cache keeps the first 32 shapes for ever

- **Go:** `postgresstore/append_statement_cache.go`. The cache keeps the first 32 statement shapes a store prepares, for the life of the store, and runs every later shape unprepared.
- **Why it looks wrong:** a store whose first shapes are rare never prepares a shape that becomes common later.
- **Rust:** keeps the 32 most recently used shapes, and deallocates an evicted shape's statement on every connection that holds it. An approved difference. (`PLAN.md` decision 2; `TIDY.md`, "Findings to report to Go" item 1.)

### 13. Whether a cancelled append may be stored

- **Go:** lib/pq sends the cancel request from a second connection while the call returns (`watchCancel`), and the server cancels only a statement still running when the request arrives. So an append whose context ends while its statement runs normally stores nothing, but is stored when the statement finishes first. `context_error_test.go` checks the error a cancelled call returns, not what it leaves stored.
- **Why it is open:** the caller is told the append failed, and the event may be stored. Is that intended, and what should the caller be told?
- **Rust:** sends a cancel request when an append future is dropped, and has the same race. (`PLAN.md` decision 7; `TIDY.md`, "Findings to report to Go" item 2.)

### 14. lib/pq's `FormatTimestamp` writes two times wrongly

- **Go:** lib/pq v1.10.9, `FormatTimestamp`, which formats every `time.Time` argument. It writes 29 February of a year before 1 as 1 March (it formats the year after negating it, and that year is not a leap year), and it writes an offset of under a minute west of UTC with a `+` sign (the sign is taken from the whole minutes).
- **Why it is open:** the store sends only UTC times after year 1, so neither case is reached today. Go's to fix or leave.
- **Rust:** the port's copy of the formatting keeps both, so that it writes what Go writes; `golden/gen/pq_format_timestamp.go.txt` records them. (`TIDY.md`, "2026-12-02, slice E2a" item 2.)

### 15. `notifyCommitted`'s comment, and its context

- **Go:** `postgresstore/notification_channel.go:43`. The comment says the notification runs "on its own connection"; the code calls `ExecContext` on the write endpoint's pool, so with a pool of one it is the append's connection. It also uses the caller's context, so a context that ends after the commit fails the notification with a warning, and the append stands. No Go test covers that case.
- **Why it looks wrong:** the comment does not describe the code.
- **Rust:** the notification is a statement of its own after the commit, as the code does. A future dropped while it notifies is tested. (`TIDY.md`, "2026-12-02, slice E2a" item 3.)

### 16. `isUniqueConstraintViolation` falls back to the error text

- **Go:** `postgresstore/store.go:282`. It accepts a `*pq.Error` with SQLSTATE `23505`; for an error of any other type it matches the text `duplicate key` or `unique constraint`.
- **Why it looks wrong:** lib/pq returns every server error as `*pq.Error`, so the text is read only for an error that is not the server's (a context or connection error), where a match would be wrong.
- **Rust:** classifies by SQLSTATE alone. Go to remove the fallback or say why it is there. (`TIDY.md`, "2026-12-02, slice E2a" item 4.)

### 17. The identity sequence's name is read in two places

- **Go:** `Store.identitySequenceName` (`postgresstore/sequence_taken.go:86`, used by the append) and `endpoint.seqSequence` (`postgresstore/sequence_name.go:21`, used by `at_least_sequence.go`) run the same query, with separate caches and different error texts.
- **Why it is open:** two copies of one lookup. Which one is meant to stay?
- **Rust:** keeps one cache, the append's. When the connection cannot be had it writes Go's `seqSequence` text (`look up the sequence of <table>.seq on primary: ...`); when the catalogue read fails it writes the append's text (`read identity sequence of <table>: ...`). (`TIDY.md`, "2026-12-02, slice E2a" item 5 and "2026-12-05, slice E3" item 4.)

### 18. An identical retry of an event with sequence references is reported as a conflict

- **Go:** `readAppendResult` (`postgresstore/append_statement.go:143`) and `inBatchDuplicateError` (`:116`) compare a stored event with the prepared event's `Data`, which holds the random markers, not the sequences the stored row holds.
- **Why it looks wrong:** an identical retry of an event with sequence references is reported as `ErrIdempotencyConflict` (payload differs), not `ErrEventAlreadyExists`. The same holds for an earlier position's stored event in `inBatchDuplicateError`. Only the comparison of a repeat with its own earlier copy uses the data as written. Which is meant?
- **Rust:** does the same as Go. (`TIDY.md`, "2026-12-02, slice E2a" item 7.)

### 19. No test of the classification paths that need a broken catalogue

- **Go:** every append test runs through `Store`. No test reaches the classification paths for a table with no primary key, with an extra unique index, or with a primary key that does not name `seq`.
- **Why it is open:** those paths are untested in Go.
- **Rust:** tests them on altered tables (`failure_tests.rs`). (`TIDY.md`, "2026-12-02, slice E2a" item 8.)

### 20. Half of a condition in `recordWatermarkIfDue` never decides the outcome

- **Go:** `postgresstore/watermark_checkpoint.go:104`. After the reload it returns when `reloaded > current || proven <= reloaded+1`. The reload raises the cache, so `reloaded` is at least `current`. When it equals `current`, `proven <= current+1` has already made `checkpointDue` false earlier. So the second half never decides, unless another call raised the cache between the two reads, which also makes the first half true.
- **Why it is open:** the second half reads as if it guards a case that cannot reach it. Is it meant to guard something else?
- **Rust:** keeps Go's condition. No test can tell the second half from `false`. (`TIDY.md`, "2026-12-05, slice E4" item 6.)

## The SSE handler and the stream protocol

### 21. `NewHandler` does not refuse a configured `FromPrimary` or `AtLeastSequence`

- **Go:** `sse/config.go`, `Config.validateQueryOptions`, runs `store.ValidateQueryOptions` on the options as configured, before `streamOptions` sets `Stream`. So the two rules for live queries never fire there, though the comment on `Config.QueryOptions` says "NewHandler returns an error for options the store would refuse".
- **Why it looks wrong:** a handler configured with a historical read is accepted, and every connection is then answered 200 and closed with `stream_error`.
- **Rust:** refuses such a request when it is read, before the narrowing and authorisation checks, with status 500. (`PLAN.md` decision 37; `TIDY.md`, "2026-12-05, slice I3" item 5.)

### 22. A schema type that holds a line break breaks the frame

- **Go:** `sse/protocol.go:13-15`, `eventFrame`, writes the schema type as it is. A stored schema type holding a line feed or carriage return ends a line of the frame, and the client reads what follows as another field.
- **Why it looks wrong:** a stored value can change the frames a client reads.
- **Rust:** `PROTOCOL.md` section 7 says a server must not write such a schema type and sends `gotoes.error` with kind `internal`. The Rust route does that and ends the stream. Go's handler should do the same. (`TIDY.md`, "2026-12-05, slice B3" item 10; `PLAN.md` decision 59.)

### 23. A live stream never ends at `ToSequence`

- **Go:** neither store ends a live stream when it reaches `ToSequence`. The memory store leaves out the events above it and waits (`memorystore/store.go`, the `ToSequence` check near line 204); the PostgreSQL store bounds its reads by it and waits (`postgresstore/live_stream.go`, `upperBound`, near line 158). Neither sets `Done`.
- **Why it is open:** `PROTOCOL.md` section 7 sends `gotoes.stream_end` "when the store's stream ends because `to_sequence` was reached", which a Go store never does. A live stream with a `ToSequence` stays open after its last event for as long as the connection lasts.
- **Rust:** the server's stream route ends the stream itself, with `gotoes.stream_end`, once it has sent the event whose sequence is `to_sequence`, or right after the start frame when the stream starts at or after it. A stream whose `to_sequence` is held by an event its filters do not match, or by an event erased or not yet appended, still stays open, because the route cannot tell that the store has passed it. If Go's stores ended a live stream once their reads pass `ToSequence`, the route would not need its own check, and the Rust memory store would follow. (`TIDY.md`, "2026-12-05, slice B3" item 9.)

### 24. Resuming a stream cannot always give the same events

- **Go:** `sse`'s `resumeAfter` replaces the stream's start selector with `SinceSequence` set to the last event frame's `id`. `PROTOCOL.md` section 7 says a stream resumed this way yields the events the original would have yielded.
- **Why it looks wrong:** that holds only when the start selects every matching event after some sequence. It does not hold for `FromLatestSchemaType` with several filters whose boundaries differ (the memory store selects, per filter, from that filter's newest event of the schema type: `memorystore/latest_schema.go`), or for `FromTime` and `FromInterval` when the events' times are not in sequence order. No one sequence gives the same events.
- **Rust:** since slice B6 (founder decision 77) the stream route sends, in its start frame, where the store's live stream starts; for `FromTime`, `FromInterval` and `FromLatestSchemaType` both stores start before the first sequence, so the start frame is 0, and a stream resumed before its first event yields every matching event of the store. A resumed stream yields every event the original would have, and in those cases some it would not. (Slice B3 sent one below the first event selected.) The same point is open for `PROTOCOL.md`. (`TIDY.md`, "2026-12-05, slice B3" item 2, and "2026-12-12, slice B6" item 2.)

## Authorisation

### 25. `WriteIntent.SchemaType` is never set

- **Go:** `authorise/write_scope.go:19` gives `WriteIntent` a `SchemaType` field, but `Client.AddEvent` never sets it (`authorise/client.go:96-100`), so a write-scope resolver always reads `""`.
- **Why it is open:** a resolver written to decide by schema type cannot work. Should the client set it, or should the field go?
- **Rust:** does as Go does and leaves `schema_type` as `None`. The parameters' payload type knows its schema type, so the client could set it. (`TIDY.md`, "2026-12-05, slice C2" item 1.)

## Projections

### 26. A rollup schema among the source schema types

- **Go:** `projection/writer.go:15`. The comment on `WriterConfig` says the scope's source schema types must not include a rollup schema. Neither `NewWriter` nor `FastLoad` checks it, and a writer whose scope lists its own rollup schema folds its earlier rollups into the next one.
- **Why it is open:** is the comment a rule to enforce?
- **Rust:** follows Go and checks nothing. If Go enforces it, the port does too. (`TIDY.md`, "2026-12-05, slice D1" item 4; `PLAN.md` decision 59.)

### 27. A `limit` on a query, and resuming a cut-off historical query

- **Go:** `internal/store/store.go` `QueryOptions` has no limit on the number of events a query yields, and the client reports a cut-off historical response as an error (`PROTOCOL.md` section 6 v1).
- **Why it is open:** the Rust port departs: it adds a query option `limit` (the most events a query yields, historical or live) and a client that resumes a cut-off historical query after the last event received. Go at `d9c89c7` has neither. Does Go want them?
- **Rust:** has both (`PLAN.md` decisions 87 and 88; `PROTOCOL.md` section 12, Q1; `TIDY.md` "2026-12-17, slice Q1").

### 28. The long-polling client: `FromNow` ignored, and an event lost now and then

- **Go:** `internal/eventclient`'s live stream does not read `QueryOptions.FromNow`: it starts after `SinceSequence`, or 0, so a "from now" stream replays the whole store. In the benchmarks it lost an event now and then (a delivery not made within 5 s, memory store only; sequences 708, 819, 1020, 370 and 399 across several runs), not traced; the long-poll handler in `internal/eventserver` or the client's `resumeAfterSeq` cursor is the likelier place, since the memory store scans by sequence.
- **Why it is open:** `internal/eventclient` and `internal/eventserver` are prototypes the protocol replaces; does Go fix them or retire them?
- **Rust:** not ported (left out, `PLAN.md` section 1). (`TIDY.md`, "2026-12-10, slice H3" item 2.)

### 29. The batch append's generic plan on a new table

- **Go:** `postgresstore`'s batch append statement plans its `existing` lookup, in the prepared statement's generic plan, as a hash join over a sequential scan when the plan is made while the table is small, and PostgreSQL keeps that plan until something such as `ANALYZE` invalidates it. Until then each batch of 100 reads the whole table: a median of 22.5 ms over 2000 appends with autovacuum off, against 3.6 to 3.7 ms with the table analysed within a second; batches of 10 are hit too (`docs/measurements/2026-12-10-batch-append.md` in the Rust repository, sections 3 and 4).
- **Why it is open:** which remedy does Go want: `ANALYZE` when the schema is applied and once the table holds rows; an `existing` lookup only an index can serve (a `LATERAL` lookup per input row); or a custom plan for the batch statement?
- **Rust:** behaves as Go and follows Go's choice. (`TIDY.md`, "2026-12-10, slice T19" item 3.)

### 30. The two stores report different starts for `LatestN`

- **Go:** `postgresstore` starts a `LatestN` stream one below the first of the at most n latest matching events, and reports no start when none match (`postgresstore/ordered_reader.go:167-178`); `memorystore` gives 0 when n or fewer match, and otherwise the sequence of the stored event just before the first of the n (`memorystore/store.go:238-253`). Both deliver the same events; the start differs, and since the live stream reports its start (decision 77 of the port, `PROTOCOL.md` section 7) the same request gives a different start frame on each store.
- **Why it is open:** which is meant?
- **Rust:** each store as its Go counterpart, pending the founder's decision (`TIDY.md`, "2026-12-12, slice B6" item 1). Founder decision 94 (`PLAN.md`, 2026-12-23) settles it: one rule for both stores, one below the first event of the window when events match and the highest sequence when the query started when none match, never empty; a departure from `memorystore` and from `postgresstore`'s empty start.

### 31. The start window, and resuming a cut-off `latest_n` query to a fixed end

- **Go:** has no start record on a historical query, and a live stream's resolved start is not exposed (finding 3 of `PROTOCOL.md` section 12). `LatestN` selects its set when the query starts, but nothing reports it.
- **Why it is open:** the Rust port departs: a historical response opens with a start line, and with `latest_n` the start line and the live start frame carry the window (count, and first and last sequence and time). A cut-off historical `latest_n` query resumes to the window's last sequence. Does Go want them?
- **Rust:** has both (`PLAN.md` decisions 90 and 91; `PROTOCOL.md` section 12, Q2). The PostgreSQL store's historical `LatestN` read also departs from Go's `postgresstore`: it selects the latest n at or below the contiguous watermark, after advancing the watermark up to `to_sequence` over what is visible, and ends at the last of them, where Go reads on into events appended during the read.

### 32. `from_latest_schema_type` resolves one boundary per filter

- **Go:** both stores resolve a `FromLatestSchemaType` start per filter (`resolveLatestSchemaBoundaries`): each filter has its own boundary, the latest event of the type that the filter accepts with its schema types left out; the boundary event is selected even when the filter's schema types refuse it; and a filter with no boundary selects from the first event. A query with several filters therefore has several starts, and no one sequence resumes it.
- **Why it is open:** was one boundary for the whole stream meant?
- **Rust:** founder decision 103 (`PLAN.md`, in decision 92, 2026-12-26): one boundary for the whole stream, the latest event of the type at or below `to_seq` that any filter matches, each filter's schema types left out of that match; the boundary event is delivered, then every later event the filter list accepts; with no boundary, from the beginning. Founder decision 106 changes the delivery of the boundary event (section 34). Built in slice LB1, for both Rust stores, historical and live: the stores report one below the boundary as the start of every such query, and a query of the same filters after it reproduces the stream. Before slice LB1 the Rust stores resolved per filter, as Go at `d9c89c7` does, and reported a start only for a query of at most one filter whose schema types were empty or held the type (`TIDY.md` "2026-12-23, slice R1" item 1). Go made the same change in `dba19de`, merged to `main` as `8fb72a1` ("FromLatestSchemaType resolves one boundary for the filter list").

### 33. A live `latest_n` stream cut off before its first event resolves its window again

- **Go:** the `sse` handler writes no start frame, so a client cut off before its first event holds no last event ID and repeats the request; the store then selects the latest n again, at the time of the reconnect. Events appended in between move the window, so events the first stream would have delivered first are skipped.
- **Why it is open:** does Go want the reconnect to reproduce the stream?
- **Rust:** founder decisions 92 and 94, kept on 2026-12-26 (`PLAN.md`, in decision 94): the start frame carries the start (one below the window's first event, or the highest sequence when the window is empty), the client resumes from it, and a live stream reads on from it, so the reconnect delivers the events the first stream would have (`TIDY.md` "2026-12-23, slice R1" item 13).

### 34. The `from_latest_schema_type` boundary event is delivered whatever the filter's schema types

- **Go:** `memorystore/latest_schema.go` `eventMatchesQuery` selects an event whose sequence equals its filter's boundary, whatever the filter's `SchemaTypes`; `postgresstore`'s query selects `seq = boundary` in the same way (`buildQueryAndArgsWithBoundaries`, `postgresstore/query_builder.go`). A query from the latest `quote_requested_v1` with a filter of `schema_types` `["quote_accepted_v1"]` therefore delivers the requested quote, which its filter refuses.
- **Why it looks wrong:** the boundary only says where the stream starts. Delivering an event the filters refuse means a resume with `since_sequence` one below the boundary and the same filters does not select it again, so no one sequence reproduces the stream. The founder called the behaviour "completely the wrong behavior".
- **Rust:** founder decision 106 (`PLAN.md`, 2026-12-26): from the boundary on, every event, the boundary event included, is delivered if and only if the filter list accepts it with its schema types. Built in slice LB1. Go made the same change in `dba19de`, merged to `main` as `8fb72a1`.

### 35. Erasure of expired events runs every minute

- **Go:** both stores erase expired events on a fixed cadence of `store.ExpiredErasureInterval`, one minute (`internal/store/erase_expired.go`; `memorystore/erase_expired.go`, `postgresstore/shared_reader_erasure.go`), whether or not any event is due.
- **Why it is open:** a store that sleeps when idle, such as a Cloudflare Durable Object, pays for each wake; a fixed cadence wakes it every minute for nothing.
- **Rust:** founder decision 99 (`PLAN.md`, 2026-12-26): in a Durable Object, erasure runs on a Durable Object alarm set to the earliest expiry among its events plus the erasure margin; when it fires the object erases what is due and sets the next alarm, and an object with nothing due is not woken. The native Rust stores keep Go's one-minute loop. Built in slice DO2 (`gotoes-durableobject`): the application's `alarm()` handler calls `DurableObjectStore::run_alarm`, which erases what is due and sets the alarm to the first whole millisecond after the earliest remaining expiry plus the margin; an append whose events carry an erasure time sets the alarm before it commits. The store only moves the alarm earlier and never deletes it, since the application may use the object's one alarm too. A failed erasure sets the alarm one interval (a minute) on, so it is tried again as Go's loop tries again at its next tick. Whether a fixed cadence suits Go's own stores is Go's call; the question for Go is only whether an event-driven schedule like this one would be welcome where a store pays for idle wakes.
