# Rust port of GoToES: plan

Status: plan, rewritten 2026-11-29 after the founder's decisions of that day (section 1); the founder's decisions of 2026-12-03 are in section 10. Slices are built and merged as `LEDGER.md` and `reviews/` record. The Go code referred to is `gotoesdev/gotoes`, `main` at `9bdd029`, moved to `d9c89c7` on 2026-12-02 when `claude/live-start-rule` merged (`golden/SOURCE`; the changes are in `LEDGER.md`); unless a path says otherwise, file and package paths are in that repository.

## 1. Decisions taken (founder, 2026-11-29)

1. **Full port.** The port covers everything the Go README marks as current, not only the server and client.
2. **Go continues in parallel.** Go feature work (the store topology work, workflow engine M2) goes on while the port runs.
3. **One implementation per deployment.** A deployment runs Go or Rust, never both on one database. The table format is not a compatibility contract. The Rust store follows the Go design and diverges only for a stated reason.
4. **The wire protocol is common.** Both servers implement one specified protocol, and a client written for one works with the other.
5. **The server is the event store boundary.** Coordination, workflows and projection are libraries in the application's process. Workflow nodes are supported over an embedded store and over the client to a remote server.
6. **Go is the reference for behaviour.** Behaviour is decided once, in Go. The Rust server is built first, against an agreed protocol specification; the Go server follows.
7. **Scope edges.** Prototypes, experimental packages and inert surface are left out (section 2).
8. **Idiomatic Rust API with Go's names**, a mapping table of every Go public item, and Tokio required.
9. **Authentication.** The protocol specifies an `Authorization` header it does not interpret, 401 when the caller cannot be identified and 403 when the grant does not cover the request. The server is a library that takes the four resolvers. The repository ships a development binary with no authorisation that binds to loopback only. A configured mechanism waits for the provenance and tenancy conversation and is designed once for both servers.
10. **Process.** The founder approves the public surface per area before it is built. Reviewed slices with green CI merge to `main` on standing permission. No tags and nothing published until the founder decides a version.
11. **Home and names.** The repository moves to `gotoesdev`; the copyright holder is GoToES Limited; crates are `gotoes` and `gotoes-*`.
12. **Separate repository.** The Rust code lives here, not in `gotoesdev/gotoes`.

## 2. Scope

Ported, with approximate Go line counts without tests:

| Go package | Lines | Rust crate |
|---|---|---|
| `gotoes`, `internal/event`, `store`, `stream`, `registry`, `timeprovider` | 1,800 | `gotoes` |
| `memorystore` | 600 | `gotoes-memorystore` |
| `postgresstore` | 6,000 | `gotoes-postgres` |
| `authorise` | 400 | `gotoes-authorise` |
| `sse` | 300 | part of `gotoes-server` |
| `projection` | 300 | `gotoes-projection` |
| `coordination` | 1,200 | `gotoes-coordination` |
| `workflows` | 3,100 | `gotoes-workflows` |
| new, from the protocol specification | | `gotoes-protocol`, `gotoes-server`, `gotoes-client` |
| `internal/testutil` contract suites | 3,300 | `gotoes-testkit` |

The Go tests for these packages are about 50,000 lines: 18,000 for `postgresstore` and 19,000 for `workflows`. Porting them is the larger part of the work and is part of each slice (section 6).

Left out, each a recorded decision:

| Go item | Reason |
|---|---|
| `internal/commands` | Prototype; nothing in the module uses it. A command processor would be designed in Go first. |
| `periodic` | Experimental; distributed failover is not implemented. Ported if Go makes it current. |
| `internal/eventserver`, `internal/eventclient` | Prototypes replaced by the common protocol. Redesigned, not ported. |
| `StreamState.BufferedEvents`, `TakeEvent`, `TakeEvents`, `PeekEvents` | Filled by neither store; due for removal in Go. |
| `QueryOptions.DisableNotifications` | Accepted and changes nothing. |
| `AddEventWithGapDetection`, `DetectAndFillGaps` | Older entry points. To be confirmed against their callers when `gotoes-postgres` is mapped; listed here so the check is not forgotten. |
| `postgresstore` origin and timestamp migrations | They upgrade tables made by older Go versions. A Rust store creates the current schema and its start-up check refuses any other. |
| `EventStream.GetChannel`, calls to `Next` from several goroutines | Replaced by an adapter to the async stream trait; `next` takes exclusive access. |

## 3. Rules that follow from "Go is the reference"

- **Port from merged `main` only**, never from a Go branch. Each Rust slice records the Go commit it was ported from.
- **Ledger.** `LEDGER.md` in this repository lists every Go change merged to a package after that package was ported, with whether Rust needs the same change and the slice that carries it. A package is in step when it has no open entries.
- **Rust decides no behaviour.** Where the Go code and tests leave a behaviour open, or the Go behaviour looks wrong, the port stops on that point and it goes to the founder as a Go finding. It is not settled in Rust.
- **The one exception is order of building.** The protocol and the authorised batch write are designed once, as documents, with the founder. Rust implements the server first. This is building an agreed specification first, not deciding behaviour first.
- **Divergence from the Go store design** (table format, gap markers, checkpoints, notifications) needs a reason, recorded in `DIVERGENCE.md` with the Go commit it diverges from.

## 4. Shape of the Rust code

One Cargo workspace. Crates are split so that an application compiles only what it uses: a client-only application does not compile the PostgreSQL driver, and an embedded one does not compile the HTTP server.

`MAPPING.md` lists every Go public item with its Rust form, or the reason it has none. The founder approves its rows per area before that area is built, and the cold review of each slice checks the code against them.

How Go constructs map:

- **Payload typing.** A trait on the payload type carries its schema name and uses `serde` for encoding, so appending a type with no schema name does not compile. The stores hold the schema type and the stored JSON bytes and decode nothing. A registry exists for decoding streams of mixed types. The server needs no equivalent of `FlexibleStore`.
- **Errors.** One error enum per crate, with a variant for each Go sentinel and error struct, under Go's names. A shared trait in `gotoes` sits over them (section 10, decision 4).
- **Cancellation.** Dropping a future cancels the call. Deadlines are explicit where the Go API has them. A Rust future can be dropped at any `await`, which a Go call cannot, so every operation that relies on a statement being sent whole (the one-statement append, the simple-query gap fill, the checkpoint) needs a test of what a drop at each await leaves behind.
- **Streams.** `next` returns the event with its `StreamState`, the end of the stream, or an error.
- **Callbacks.** `OnReaderError` and `OnHealthChange` become channels or a watch value, with the ordering and close rules of `postgresstore/config.go` restated and tested.
- **Workflow definitions.** Go uses generics so that a step wired to the wrong input type does not compile, with `workflows/testdata` holding packages that must fail to compile. Rust would give the same guarantees with a different builder. A sketch goes to the founder before any of `gotoes-workflows` is built, and the must-not-compile cases become compile-fail tests.
- **Clock.** `timeprovider` becomes a clock trait in `gotoes`. No test-only timing options are added to production code.
- **Libraries.** Tokio; `tokio-postgres` with a pool, because the store needs simple-query messages, a dedicated `LISTEN` connection with read deadlines and SQLSTATE values; `axum` for the server; `reqwest` for the client. The three driver behaviours were checked in slice E0 (2026-12-02) against PostgreSQL 16, with tokio 1.54.1, tokio-postgres 0.7.18 and deadpool-postgres 0.14.2, which `cargo deny` accepts:
  - *Simple-query messages.* `simple_query` sends Go's gap-fill text as one message, run as one implicit transaction; the lock timeout comes back as SQLSTATE 55P03 after about 2 ms and leaves the session usable. The extended protocol (`execute`) refuses the two-statement text (42601), so the fill must be sent by the simple-query protocol (`simple_query`, or `batch_execute`, which sends the same message).
  - *`LISTEN` with read deadlines.* The listening connection must be polled through `Connection::poll_message`: a spawned, awaited `Connection` throws notifications away. tokio-postgres has no read deadline of its own; it is `tokio::time::timeout` around the next message, after which the connection is still usable. After the connection's first error the stream may go on yielding errors rather than ending, so the first error is its end. Whether 57P01 arrives when the backend ends depends on how the server stops (an immediate shutdown sends it only as a notice, and a terminated backend can show as a reset), so the listener does not rely on it.
  - *SQLSTATE values.* `Error::code()` and `as_db_error()` give the code (checked: 23505, with the constraint name, 55P03, 57014, 42P01, 57P01). A refused or reset connection has no code; walking `source()` reaches the `std::io::Error` and its kind. `Display` of a server error is only "db error", so the message comes from `as_db_error()`.
  - *Dropped futures.* `simple_query` hands the whole message to the connection on its first poll, so a future dropped after one poll still runs to its end on the server; a waiting insert keeps waiting there and can commit later, and only a cancel request or a server-side timeout stops it. `execute` with text prepares first, so a drop after one poll runs nothing. A dropped `Transaction` sends ROLLBACK. So an append can be committed although its caller got no answer, and the idempotent retry has to find it (slice E2).
  - *Tests that need PostgreSQL*, settled by the lead on 2026-12-02 as the check proposed and recorded in `FACTORY.md` ("Tests that need PostgreSQL"): one throwaway cluster per test run, started by a nextest setup script from the PostgreSQL binaries on a Unix socket (about 0.9 s), and tests that stop a server start their own (about 0.75 s each). Without PostgreSQL the run fails, not skips. In CI the binaries come from the `ubuntu-24.04` image, pinned because `ubuntu-latest` (Ubuntu 26.04) has no PostgreSQL 16. nextest's setup scripts are experimental; `FACTORY.md` records the caveat.

## 5. The protocol

The specification is a document in `gotoesdev/gotoes-meta`, since it belongs to neither code repository. It is agreed with the founder before the server slices start. In outline:

| Route | Store operation |
|---|---|
| `POST /v1/events` | `AddEvent` |
| `POST /v1/events/batch` | `AddEventBatch` |
| `POST /v1/events/query` | historical `QueryEvents`; filters and options in a JSON body |
| `GET /v1/events/stream` | live `QueryEvents` over Server-Sent Events; `Last-Event-ID` resumes |
| `GET /v1/events/{seq}` | `GetEventBySeq` |
| `GET /v1/events/wait/{seq}` | `WaitForSequence` |
| `GET /v1/health` | `Health` |

The client is a complete `EventStore`, because `workflows` calls `AddEventBatch` and `GetEventBySeq`, `coordination` calls `GetEventBySeq`, and `projection` needs `AppendEventFromSnapshot`. The snapshot append takes no lock in the store (a read up to the watermark, then an ordinary append), so the client does it as two requests and it has no route.

To settle in the specification:

- **Sequence references on the wire.** A JSON client has no type to mark as an `EventSeqRef`. The wire form must be an explicit object that cannot be mistaken for payload data.
- **Historical reads**: one response streamed as newline-delimited JSON with the stream state in a final line, or pages with a cursor.
- **Error bodies**: a machine-readable kind for each public error type, which each client turns back into the typed error. An identical retry is answered with success and the original sequence.
- **Owner and origin** are set by the server from the write grant and the origin resolver, never read from the request.
- **Erasure.** `EraseAggregateEvents` is deliberately not on `EventStore` and has no route in v1.

**Authorised batch write.** `authorise.Client.AddEventBatch` refuses today because the authoritative batch write path was never designed. Workflow nodes over an authorised remote server need it. It is a behaviour design, so it is made in Go terms with the founder, as a document, before phase F's remote slices. Embedded workflows do not wait for it.

## 6. Process

Each slice follows the Go process: tests first; mutation proofs (break the guarded code, watch the test fail, restore it, say so in the commit); a cold reviewer given only the requirements, the approved mapping rows, the diff and the test output, writing its report to a file; a confirm pass on the fixes; green CI; merge.

- **Approval.** Mapping rows for an area are approved by the founder before the area is built. A slice inside approved rows merges without asking. Anything outside them stops.
- **Tests are ported with the code.** A slice is done when the Go tests for its behaviour have Rust equivalents, or `MAPPING.md` records why one does not apply. With no shared database and no Go server yet, the ported tests are the only check that Rust behaves as Go does, so the cold reviewer checks coverage against the named Go test files.
- **Every test run has a timeout.** PostgreSQL tests create run-unique table names and drop only those.
- **No tags, no crates.io publish**, until the founder decides a version. Whether the name `gotoes` is free on crates.io has not been checked; reserving it is a publish and waits for the founder.

## 7. Order of work

The order puts first what Go has finished changing, and last what Go is still changing. Each phase lists what must be true before it starts.

**A. Foundations.** No prerequisite.
1. Workspace, licence notice, CI: build, format check, lints, tests with a timeout.
2. `gotoes`: event model, `EventParams`, `Filter`, `QueryOptions` and its validation, errors, the store and stream traits, the clock. Event JSON equals what Go encodes, checked against files generated from Go.
3. `gotoes-memorystore`: append and historical query, with the Go filter cases.
4. Idempotency, including JSON equality as `EqualJSON` decides it.
5. Start selectors and `ToSequence`; live streams.
6. Batch append with sequence references; reserved keys.
7. `GetEventBySeq`, `WaitForSequence`, time-based erasure, `AppendEventFromSnapshot`.
8. `gotoes-testkit`: the contract suites from `internal/testutil`, generic over the store trait, passing on the memory store.

**B. Server and client.** Needs the protocol specification agreed.
1. `gotoes-protocol` wire types; server append and historical query; client for both; the loopback development binary.
2. Typed errors across the wire; idempotent retry.
3. The stream route over Server-Sent Events; client streaming with resume after a dropped connection.
4. Batch, `GetEventBySeq`, `WaitForSequence`, health; the client's snapshot append.
5. The contract suites pass on the client talking to a server over the memory store. A protocol test suite that takes a base URL is kept separate, so that it can be pointed at the Go server when that exists.

**C. The authorised boundary.** `gotoes-authorise`: read grant intersection, filter/map, write scope, origin. The server library takes the four resolvers. The `sse` hardening tests are ported (write timeout, maximum connection duration, close reasons). The development binary refuses a non-loopback address.

**D. Projection and coordination.** `gotoes-projection` needs only phase A. `gotoes-coordination` starts after `codex/workflow-11c-recovery` merges in Go, because that branch adds `SkipIfHeld` and `ErrLeaseHeld` to it.

**E. PostgreSQL store, one primary.** Starts after `claude/live-start-rule` merges in Go, because it changes start positions.
0. Driver check: a throwaway test shows the simple-query fill, `LISTEN` with a read deadline and SQLSTATE access work as section 4 assumes. If one does not, the plan stops and the finding goes to the founder.
1. Schema apply and the start-up schema check.
2. One-statement append; duplicate and conflict classification; the retry after a sequence is taken by a gap marker.
3. Contiguity and gap fill, waiting and no-wait; the historical ordered reader.
4. Persisted watermark: load, cache, checkpoint when due, erased sequences below it.
5. Notification listener, shared reader and buffer; live streams; table mode below the buffer's floor.
6. Reader failure and back-off, the reader error channel, `Health`.
7. Automatic erasure and `EraseAggregateEvents`, with buffer removal.
8. Rust equivalents of the Go failure fixtures (unreachable start, recovery, the freezing proxy) and the tests that use them.
9. The contract suites pass on the PostgreSQL store, embedded and through the server.

Slices cut out of phase E ahead of its order, on the lead's instruction of 2026-11-29. Each is a pure function with no database and no driver, so it does not wait for E.0 or E.1; its ID is the one the lead's brief gave it:
- `P3`: the SQL text of the append statement and the order of its bind parameters, a part of E.2. What remains of E.2 is preparing the batch, reading the identity sequence's name, binding the values, running the statement, the statement cache, duplicate and conflict classification and the retry. `MAPPING.md`, Area E, calls that remainder "slice E2".
- `P2`: the SQL conditions of a filter list and the classes of database errors (`query_builder.go`, `reader_error_class.go`, the SQLSTATE checks of `endpoint_reachability.go`), parts of E.3 (the filter conditions), E.6 (the reader error classes) and E.1 and E.8 (the SQLSTATE checks that decide whether an endpoint is unreachable or not accepting connections) that need no database. What remains of them is named in `MAPPING.md`, Area E.
- `P8`: the SQL text and arguments of time-based erasure and of erasing one aggregate, the rules about their arguments, and the text of the notification an append sends and of `LISTEN`; a part of E.7 and E.5. What remains is running the statements: the erasure loop, the transaction, removal from the buffer, the listener connection, and, in E.2, sending the notification after each committed append with its Warn log on failure.
- `P9`: what the store reports when its reader fails, as values and pure functions, a part of E.6: `ReaderError`, `ReaderStep`, the record the default handler logs (level, message, attributes), the retry delay, and the record of a problem (when it began, its attempt count, the count its delay is set from). What remains of E.6 is the reader's use of them (the wait, the report to the handler, stopping on an unrecoverable failure), the reader error channel and `Health`. Their tests were in `crates/gotoes-postgres/tests/internals/`, which compiled the two source files as its own modules; slice I5a moved them beside the code, under the crate's `cfg_attr(not(test), expect(dead_code))`.
- `P7`: the store's buffer of recent events as a data structure, a part of E.5 and E.7: the entries, the byte bound, eviction, the floor, the watermark, reads, the fill at start given its rows, and the removal of erased sequences. What remains is the shared reader that holds it under a lock and reads rows into it, the prefill's query and limits, live streams, table mode, `Store.BufferStats`, and the store's call that removes erased sequences. `MAPPING.md`, Area E, calls those remainders "slice E5" and "slice E7".

**F. Workflows.** Needs the builder sketch approved, phase D, and the Go M2 state at that time as the reference. Embedded first, over the memory store and then PostgreSQL. Remote slices need the authorised batch design. The slice breakdown is written when the phase starts, from `M2_PLAN.md` and the Go slices as merged, because M2 will have moved by then.

**G. Replicas and topology.** After T3, T4 and T5 have merged in Go: declared read-only stores, endpoints, `ReadFrom`, `FromPrimary`, `AtLeastSequence`, the replica sampler and replica health conditions.

**H. Running it.** Shutdown that closes streams and the store in order; a container image for the development binary; measurements against Go on one machine, reported with any shortfall: append and live-delivery latency, and the workflow node figures of `M2_PLAN.md`, embedded and remote. The remote figures show what an HTTP round trip on each lease claim and renewal costs.

Phases C and D can run beside B, and E beside C and D, once their prerequisites hold.

## 8. Risks

- **Go moves faster than the port follows.** The ledger shows it. If a ported package's open entries keep growing, the port of that package pauses until the Go work on it settles.
- **Nothing but ported tests checks behaviour** until a Go server exists to run the protocol suite against. A Go test that is ported wrongly, or left out, leaves a behaviour unchecked. The mapping and the cold review of coverage are the guard, and both are done by reading.
- **Cancellation by drop.** The Go tests never had to look for a call abandoned between two statements. The tests for it are new and have no Go reference.
- **Behaviour that exists only as a `lib/pq` workaround** (`listener_dialer.go`, `listener_deadline_conn.go`, `context_error.go`). Each guarantee needs restating as a requirement before it is ported, or it is lost.
- **Sequence references.** The Go mechanism depends on Go's encoder. The Rust route from wire JSON is different and must store the same number in the same place.
- **Remote workflows.** The lease timings were measured embedded. They may not hold over HTTP without changes, and a change to them is a Go behaviour decision.

## 9. Owed

- Founder: transfer the repository to `gotoesdev`.
- Lead: the protocol specification, for agreement; mapping rows for `gotoes` and `gotoes-memorystore`, for approval; then phase A.

## 10. Founder decisions, 2026-12-03

The founder took these on 2026-12-03, one at a time, in answer to the founder items open in `TIDY.md`: slice E2a's items 1 and 10, slice W1's two points, slice E1's two differences, entry 9 of 2026-12-03 (finding 47), and in part 2026-11-29 item 1. `TIDY.md` marks each item answered and names what later slices change because of these decisions. Decision 15 is a rule of the factory and is stated in `FACTORY.md` ("Commit rules"). Decisions 17 to 22 answer the review of the public API for idiom that decision 16 asked for (`reviews/idiom/2026-12-03-b4b35f6.md`, of `main` at `b4b35f6`); the finding each answers is named in it, and `TIDY.md` ("2026-12-03, idiom review b4b35f6") plans every finding into a slice.

0. **Rust idiom for the API.** Go stays the reference for behaviour, but the shape of the public API follows Rust idiom, not Go's. This refines decision 8 of section 1. A review of the API for idiom is added (decision 16).
1. **Connections.** The lead's choice, as the founder asked: idiomatic, flexible, with a fast default. The store takes connections from an async trait, `ConnectionSource`, whose method returns a guard that dereferences to a `tokio_postgres::Client`. The store is `PostgresStore<S: ConnectionSource = deadpool_postgres::Pool>`, and the trait is implemented for deadpool's `Pool` behind a cargo feature that is on by default. The store is made with `PostgresStore::new(pool, listen_config)`; the `LISTEN` connection is made from a `tokio_postgres::Config`.
2. **Statement cache.** A cache of 32 statement shapes that evicts the least recently used. Evicting a shape deallocates its statement on every connection that holds it. Go keeps the first 32 shapes for the life of the store and runs every later shape unprepared; this is an approved difference from Go, and is reported to Go as a finding.
3. **Logging.** No logging facade. The store takes an optional callback that receives a typed warning record (table, channel, sequence, batch size, error); with no callback the warning is dropped. The reader-error records of slice P9 are delivered the same way.
4. **Errors.** Each crate keeps its own error enum. `gotoes` adds a shared trait with an `is_*` method for each Go sentinel and a `kind()` method that returns a `#[non_exhaustive]` enum. The store trait's associated error type implements the trait.
5. **Payloads.** Slice A2c is finished before slices E2b and E2c.
6. **ULIDs.** Event ids are made with the `ulid` crate, with the time read from the store's clock trait.
7. **Cancellation.** A dropped append is cancelled, as a Go call is when its context ends: slice E2c sends a cancel request, through the `tokio-postgres` cancel token, when an append future is dropped. Reported to Go as a finding.
8. **Sequences written as `7.0`, `1e0` or `-0`.** `gotoes-protocol` refuses all three. `PROTOCOL.md` is to say so. Refusing `-0`, which Go's decoder reads as 0, is recorded as a difference from Go.
9. **A field whose last value is `null`.** `gotoes-protocol` keeps refusing `{"seq":7,"seq":null}`: under W18 the last value counts, and a last `null` is absent. Recorded as a difference from Go, whose decoder leaves the 7.
10. **`apply_schema` on a table it does not migrate.** Kept: `apply_schema` leaves the table as it is and returns success, and the start-up check refuses the table. Recorded as a difference from Go, whose `ApplySchema` migrates such a table or returns an error.
11. **A catalogue value that is not UTF-8.** Kept: `check_table`'s read fails with `CheckTableError::CatalogueQuery`. Recorded as a difference from Go in the error text; Go prints the bytes in its refusal.
12. **Finding 47, part 1.** `gotoes-protocol` drops its copies `MARKER_MIN`, `MARKER_MAX`, `REASON_SCHEMA_TYPE_DIFFERS` and `REASON_PAYLOAD_DIFFERS`. Callers use `gotoes::MIN_SEQ_REF_MARKER` and `gotoes::MAX_SEQ_REF_MARKER`, and `ErrorKind::IdempotencyConflict` carries a `gotoes::IdempotencyConflictReason`, not a string.
13. **Finding 47, part 2.** `gotoes-server` owns the server's default limits. `MAX_LIVE_CONNECTION` and `FRAME_WRITE_TIMEOUT` are removed from `gotoes-protocol`, and the server's settings type implements `Default`.
14. **Finding 47, part 3.** `gotoes-protocol::SeqRefError` is renamed `BatchSeqRefError`.
16. **Review for idiom.** One review of the whole public API for Rust idiom now; it is `reviews/idiom/2026-12-03-b4b35f6.md`. After it, each slice's new and changed public rows and items are checked for idiom by the cold reviewer (`FACTORY.md`, "Reviews"); decision 24 sets when.
17. **Query start and delivery (idiom finding A-1).** `QueryOptions` holds its start as `enum Start { Beginning, AfterSeq(Seq), Time, Interval(Duration), Now, LatestOfSchemaType(String), LatestN(u32) }` and its delivery as `enum Delivery { Historical { from_primary, at_least }, Live }`, so conflicting selectors cannot be written. The wire form converts to it with `TryFrom`, keeping Go's error texts.
18. **Sequences (W-3).** A newtype `gotoes::Seq`, with `TryFrom<i64>`, `FromStr`, `Display`, `Ord`, `Hash`, serde and `.get()`. Every public signature that takes or returns a sequence uses `Seq`.
19. **`#[non_exhaustive]` (W-2).** By default on each public type that will grow: error types, options and settings types, and kind and reason enums. A closed set or a plain value type is exhaustive, with the reason stated in its `MAPPING.md` row. The cold reviewer checks it.
20. **Read grants (C-1).** `ReadGrant` and `ClientFilters` are validated types made with `TryFrom<Vec<Filter>>`, and `ReadGrant::narrow(&ClientFilters)` intersects them. The rules and error texts are Go's.
21. **Table names (E-1).** A public `TableName` in `gotoes-postgres`, made with `TryFrom<&str>` or `FromStr`, which applies Go's rules in one place. `apply_schema`, `PostgresStore::new`, `ReaderError` and the SQL builders take it.
22. **The other 28 findings of the review.** Each is adopted as the review recommends and planned into slices. The lead asks the founder only where a finding departs from Go's behaviour, adds a dependency, or the lead disagrees with it.
23. **The points decision 22 sent back.** (a) Idiom findings B-5 and S-2: `gotoes-protocol` and `gotoes-server` take the `http` crate, and their public signatures use its typed `Method`, `StatusCode` and `HeaderMap`. (b) S-1: `StreamSettings` refuses a zero limit; `StreamSettings::default()` holds Go's defaults; the limit fields have types that cannot be zero; "zero means the default" is kept only where settings are read from outside the program. (c) E-4: the choice recorded in slice P9's row is reversed; `ReaderErrorCause` holds the driver's error in an `Arc`, so `source()` returns it and the cause can still be cloned, and its SQLSTATE is a typed `SqlState`; tests compare causes by text and code. (d) S-4: frames and bodies are `bytes::Bytes`.
24. **When idiom is checked.** When a slice adds public rows to `MAPPING.md`, the cold reviewer reviews just those rows for idiom before building starts, and checks again on the built code (`FACTORY.md`, "The loop").

## 11. Founder decisions, 2026-12-04

On the points slices I1 and I5a raised (`TIDY.md`, "2026-12-03, slice I1" and "2026-12-03, slice I5a"). Numbered on from section 10.

25. **Sequences start at 1 (slice I1, point 3).** `Seq` runs from 1 to `i64::MAX`, and decoding refuses a `seq` of 0 or below, which Go accepts. Recorded as a difference from Go. Where Go uses 0 for "no sequence", Rust uses `Option<Seq>`.
26. **The stream route refuses a historical read (slice I1, point 5).** A stream request whose options ask for a historical read (`from_primary` or `at_least_sequence`) is refused before streaming, as Go's stores refuse it; it is not turned into a live stream. Slice I3 makes the change.
27. **`EventMetadata` (slice I1, point 4).** `#[non_exhaustive]`, with a builder taking the required fields up front and setters for the optional ones. Slice I6 makes the change.
28. **A capped adversary's `TIDY.md` entry (slice I1, point 6; the lead's decision).** When the adversary's verdict is `capped`, a change to `TIDY.md` alone after the reviewed commit does not make the reviews stale. `scripts/review-check` is to allow it.
29. **The reader failure report's clock (slice I5a, item 1).** It keeps wall-clock `since` and `at` for display, and measures the problem's age and the back-off on a monotonic `Instant` held beside them, as Go measures on the monotonic clock. Slice I5b makes the change.
30. **`ReaderError`'s name (slice I5a, item 2).** Renamed `ReaderFailure`: it is a report handed to a callback, not an error type. Its `MAPPING.md` row records Go's name. Slice I5b makes the change.
31. **The limits of `PROTOCOL.md` section 11 (slice I2, `TIDY.md` "2026-12-04, slice I2" item 3).** The request body, batch, wait-cap and heartbeat limits become `gotoes-server` settings, with today's values as defaults, and leave `gotoes-protocol`. The filter limits are defined once, in `gotoes-authorise` (`ReadGrant::MAX_BRANCHES`, `MAX_SELECTOR_VALUES`), and `gotoes-protocol`'s copies go. `DEFAULT_WAIT_TIMEOUT` stays in `gotoes-protocol`, as a rule of section 9. Slice I3 makes the change.
32. **The sequences of an error body (slice I2, `TIDY.md` "2026-12-04, slice I2" item 1).** `ErrorKind`'s `sequence`, `wanted`, `highest` and `reached` stay `i64`, an exception to decision 18 recorded in their rows: `PROTOCOL.md` does not bound them (an `event_already_exists` in a batch can carry 0; `wanted` echoes what the client asked for), and the client accepts every body the protocol allows. `PROTOCOL.md` does not change.

## 12. Founder decisions, 2026-12-05

The founder accepted the recommendation on each point slices I2, I5b, A2c, I3, I6, the branch tidy-T5 and the fifth factoring review raised (`TIDY.md`, the sections of 2026-12-04 and 2026-12-05). Where no option was recommended, the founder kept what the slice built. Numbered on from section 11.

33. **Decision 8 covers every integer of the protocol (slice I2, item 4).** `7.0`, `1e0` and `-0` are refused wherever the protocol carries an integer, `marker` and `batch_index` included, where a Go server reads `-0` as 0. Recorded as a difference from Go. `PROTOCOL.md` section 2 is to say so; the change is in gotoesdev/gotoes-meta. The Rust code already does this.
34. **A reference the encoding leaves out (slice A2c, item 2).** Accepted as a difference from Go: the references are those the payload's `Serialize` writes. Reported to Go as a question: is refusing a hidden reference a rule, or a side effect of the walk?
35. **A payload whose JSON is `null` (slice A2c, item 3).** Stored as `null`. Go's refusal of a nil payload has no Rust form; recorded as a difference.
36. **Stored checkpoints and erasure bounds below 1 (slice I5b, items 1 and 2).** A stored checkpoint whose sequence is 0 is read as no watermark (`None`); one below 0 is refused as a malformed checkpoint, which stops the reader, as any malformed checkpoint does. The checkpoint, gap marker and erasure functions take `Seq` or `Option<Seq>` in slice E4, and the golden cases below 1 go then, as slice I1 removed the buffer's. Recorded as a difference from Go, which accepts any `int64`.
37. **A configured historical read on a live stream (slice I3, items 1 and 2).** As built: refused when the request is read, before the narrowing and authorisation checks, with status 500. Go's `NewHandler` not refusing it is reported to Go (slice I3, item 5).
38. **A wait cap below the default wait (slice I3, item 3).** Accepted: the wait, the default included, is lowered to the cap.
39. **`event_frame` (slice I3, item 4).** Keeps `event_frame(seq, schema_type, data)`: the data is the handler's encoding, not the event's payload.
40. **Two forms of "no erasure" (slice I6, item 1).** Both stay, because Go writes and reads `{"erasure":{}}`.
41. **The owner wildcard (slice I6, item 2).** `"*"` stays a value inside `Owners::Only`, so that `gotoes-authorise` keeps Go's two texts.
42. **A namespace `Some("")` (slice I6, item 3).** Kept as a value, as `aggregate_type`'s is.
43. **The crate errors' rule (fifth factoring review, finding 59).** Each crate's `Error` passes through the held error's `Display` and `source`, as `gotoes`, `gotoes-protocol` and `gotoes-postgres` do. `gotoes-authorise::Error` changes to match in the next slice that changes that crate.
44. **`ReaderErrorCause` (finding 57).** Renamed `ReaderFailureCause`, beside `ReaderFailure`, in the next slice that changes `gotoes-postgres`.
45. **An encoded payload (slice A2c, item 1, and finding 62).** A second constructor in `gotoes` takes the encoded payload, its schema type and the located references, and shares `prepare`'s checks and their order; it is designed with the protocol slice that first hands a batch to a store, and holds the one statement of the "earlier position" rule.
46. **`PreparedEvent::prepare`'s arguments (finding 68).** The store's batch context (default owner, time, marker source) is grouped into one type, in slice E2b.
47. **A `test:` commit kind (branch tidy-T5, item 1).** A commit that changes only test files is a `test:` commit; the lead adds the kind and its rule to `scripts/commit-check` and `FACTORY.md`. Finding 64 (the twelve kind names written twice) is decided with the server slice that maps store errors to error bodies.
48. **The store and stream traits (slice A8).** The founder accepted the shape slice A8 proposed (`MAPPING.md`, Area A, "Store and stream traits, and the clock (slice A8)"): `EventStore: Send + Sync` with an associated `Error` and an associated `EventStream` type (generic, not used as `dyn`; `HealthReporter: Send + Sync` stays dyn-compatible); methods returning `Send` futures; a query's stream a `futures_core::Stream` of `Result<StreamEvent, Error>`, ended by `None` and closed by drop, with Go's channel back-off as the `ErrorBackoff` adapter; `EventBatch` holding events of different payload types; the snapshot append taking an async `FnMut` builder; erasure taking an `EraseScope`; `futures-core` as a new dependency of `gotoes`.
49. **The test kit (factoring finding 83; 2026-11-29 item 7, 2026-12-01 (edab7bf) item 8).** The founder approved it on 2026-12-05 as the next slice, with the ID `TK1` (PLAN's step A.8; slice "A8" remains the store traits). `gotoes-testkit` is a workspace crate whose public items have `MAPPING.md` rows (a new area, "Area T"), reviewed rows first like any slice: a `ManualClock` that implements `gotoes::Clock` (Go's `timeprovider.Mock`), replacing the crate-private and per-crate test clocks; Go's `internal/testutil` contract suites, generic over `gotoes::EventStore`, run on `gotoes-memorystore`, with the six that slice M1 ported onto `MemoryStore` moved into it; a stand-in store for tests of code generic over the traits; and the small shared helpers of finding 84 that more than one crate uses. Other crates take it as a dev-dependency only. Phases B step 5 and E step 9 run its suites on the client and the PostgreSQL store.
50. **`EventMetadata::new`'s arguments (factoring finding 82).** The founder adopted the review's proposal on 2026-12-05: `EventMetadata::new(seq, key, created, schema_type)`, with the origin set by `with_origin(origin)` as the erasure is by `with_erasure`, and `Origin::default()` when it is not set. The next slice that changes `gotoes` makes the change and its row; the library's argument limit is then no longer held at 5 by a public function.
51. **SHA-256 in `gotoes-projection` (slice D1, `TIDY.md` "2026-12-05, slice D1" item 1).** The founder chose `sha2` on 2026-12-05: `gotoes-projection` depends on `sha2`, already in `Cargo.lock` through `postgres-protocol`, and its private `sha256.rs` is deleted, with the rollup-ID tests against Go kept.
52. **Unused public server items (B3).** The founder agreed on 2026-12-06: `StreamSettings::query_options`, `StreamSettings::stream_options` and the parts of `StreamRequestError` that nothing uses are removed or made crate-private, in the next slice or tidy that changes `gotoes-server`.
53. **`Server::into_router` needs a `HealthReporter` (`TIDY.md` "2026-12-05, slice B4" item 1).** The founder kept it as built on 2026-12-06 (option (a)): a store served by `Server` reports its health, and `gotoes_client::Client` cannot be served, since serving a client is not in this plan.
54. **A wait for a sequence below 1 (B4 item 2).** The founder accepted 400 `invalid_request` on 2026-12-06. That Go's memory store answers at once and its PostgreSQL store waits until its 5 s deadline is reported to Go as a finding.
55. **A store's own wait deadline (B4 item 3).** The founder chose on 2026-12-06 that the server answers 408 `wait_timeout` when the store's wait ends at the store's own deadline, as it does at the route's limit, so a client sees the same answer from either store.
56. **Who settles `TIDY.md` items.** The founder said on 2026-12-06 that the lead may settle queued `TIDY.md` items itself by following its own recommendation, recording each as a lead decision in this section. An item that changes `PROTOCOL.md`, touches security, or changes this plan's scope still goes to the founder, as does any new public surface (`MAPPING.md` rows).
57. **One way to configure the PostgreSQL connections (TLS for `LISTEN`, decision 1's TIDY entry).** The founder agreed on 2026-12-06 to the direction: `PostgresStore` takes the connection settings and the TLS choice once (for example `PostgresStore::connect(config, tls)`, with a builder for pool tuning), and builds the pool and its own `LISTEN` and cancel connections from them, so the TLS choice applies to every connection. This replaces `new(pool, config)`. Tests keep using a real throwaway server (`scripts/test-postgres`) for the PostgreSQL store, and the memory store or the test kit's stand-in above the `EventStore` traits. The rows go to the founder before slice E5 builds them.
58. **Differences from Go in `gotoes-projection` (`TIDY.md` "2026-12-05, slice D1" items 2, 3, 5 and 6).** The lead settled on 2026-12-06 under decision 56: each is kept as built and recorded as a difference from Go. `Writer::write` returns the store's error as `WriteError::Store` when an `EventAlreadyExists` carries no sequence, where Go returns success with sequence 0 (item 2, option (a), as recommended); a rollup version is a `NonZeroU32`, so one above `u32::MAX` cannot be made (item 3); the rollup schema is a constant of the state type, so an empty one fails the build rather than Go's `FastLoad` at run time (item 5); the loader refuses an absent `projection`, `version`, `through_sequence` or `state`, and the first three `null`, as `DecodeRollup` (item 6). No slice changes anything.
59. **Points that wait on Go (`TIDY.md` "2026-12-05, slice B3" item 10, "2026-12-05, slice D1" item 4, "2026-12-05, slice TK1" item 1).** The lead settled on 2026-12-06 under decision 56. `GO-FINDINGS.md` at the repository root now holds every Go finding recorded so far, written for the Go project's maintainers. The stream route keeps refusing a schema type that holds a line break, as `PROTOCOL.md` section 7 says, and Go's `eventFrame` is reported (B3 item 10). The projection writer checks nothing when a scope lists a rollup schema among its source schema types, as Go checks nothing, and Go is asked whether its comment is a rule (D1 item 4); if Go enforces it, the port follows through the ledger. For the snapshot-append contract the recommendation, option (b), is taken: Go is asked to make the contract's append from another goroutine that the builder waits on, so that the contract keeps the builder's rule; until Go changes, the kit's `assert_snapshot_append` ports the case as Go has it, and the first slice that changes `gotoes-testkit` after Go's change follows it (TK1 item 1).
60. **The PostgreSQL store as built (`TIDY.md` "2026-12-05, slice E2c" items 5, 6 and 7; "2026-12-05, slice E3" items 3 and 4).** The lead settled on 2026-12-06 under decision 56: kept as built. An append result or stored duplicate whose sequence is below 1 is refused with `AppendError`, as decisions 18 and 25 imply, and is recorded as a difference from Go (E2c item 5). E2c item 6 is done by slice E3, which implements `EventStore` and `ConsistentSnapshotStore` on the store with the snapshot append and `event_by_seq`; what it named for others stays where it is: Go's `ReadOnly` with phase G, and the process-wide last ULID with "2026-12-05, slice A2c" item 8. E2c item 7 needs nothing: the lock-wait helper counts only client backends. A gap marker's id is a ULID of the store clock's millisecond and fresh random bits, where Go draws from a process-wide monotonic source; each fill still has its own id (E3 item 3). A failed identity sequence read in an at-least check is written with Go's `seqSequence` text when the connection cannot be had, and with the append's catalogue text when the catalogue read fails, since the store keeps one cache (E3 item 4; `GO-FINDINGS.md` section 17).
61. **`wait_for_sequence`'s cadence (`TIDY.md` "2026-12-05, slice E3" item 8).** The lead settled on 2026-12-06 under decision 56, following Go, which is the reference for behaviour: the store's `wait_for_sequence` starts a look at each 10 ms mark counted from the start of the wait on the store's clock (`Clock::instant`), as Go's ticker does, in place of waiting 10 ms after each look ends; a look that takes longer than 10 ms is followed at once by the next. No public item changes. The next slice that changes `gotoes-postgres`'s reads makes the change, with a test that a slow look does not delay the next by its length; that is slice E5 unless a tidy comes first.
62. **The test kit (`TIDY.md` "2026-12-05, slice TK1" items 2, 3 and 4).** The lead settled on 2026-12-06 under decision 56, each as recommended. The random sequence-reference case draws its payloads from the seed and its markers from the store, so a logged seed repeats the payloads only on a store with no seeded constructor; `gotoes-memorystore` keeps Go's seeded form (item 2). The kit's scripted stand-in store, which decision 49 named, comes with the first slice whose tests want one, made from `gotoes-server`'s `Scripted` and `gotoes-projection`'s `ScriptedStore`; its rows go to the founder as any slice's rows do (item 3). A suite stays one test, naming the failed case's Go name in its panic message, and `scripts/structure-check` keeps refusing `#[macro_export]` (item 4).
63. **The client's choices where the protocol leaves its behaviour open (`TIDY.md` "2026-12-05, slice K2" items 3 to 9).** The lead settled on 2026-12-06 under decision 56: each is kept as slice K2 built it, and `PROTOCOL.md` does not change. Before the first frame a live stream applies the retry deadline of slice K1, and then yields the last failure (item 3). `query_events`'s future completes when a historical response's status and headers are read, and when a live stream's first frame that is not a comment is read (item 4). The reconnect waits start again at 100 ms after a connection that sent a frame with an `id` (item 5). With no usable `GoToES-Heartbeat-Ms` the client takes section 11's 15 s, and it reads a stated interval above section 11's 5 minutes as 5 minutes (item 6). A historical response's body waits at most `Settings::request_timeout` for each piece, and is then treated as cut off (item 7). A filter or option the wire cannot carry is refused before sending with `Error::NotSupported`; an interval is sent in whole milliseconds rounded up; a time in UTC with RFC 3339 (item 8). A remote stream's position carries the sequence of each event and no timestamp, and the status of an error inside a 200 is 200 (item 9); whether a position carries a timestamp stays open with Go (`TIDY.md` "2026-12-05, slice A8" item 1, `GO-FINDINGS.md` section 7).
64. **A store error's details (factoring findings 86, 98 and 99).** The lead settled on 2026-12-06 under decision 56. Finding 86 is done: `gotoes_protocol::ErrorKind::store_error_kind` (slice B1) is the one statement of the pairing, and the client calls it (`refactor:` commit e351026). The founder's part of findings 98 and 99 was answered by slice B2's rows: `StoreError::held_store_error` and `detail`, and one `gotoes` type per Go error type held by each store's error. What is left is slice work in two crates. `gotoes-postgres` (`TIDY.md` "2026-12-05, slice B2" item 2, "2026-12-05, slice E3" item 12): `Error`'s `EventAlreadyExists` and `IdempotencyConflict` hold `gotoes::EventAlreadyExists` and `gotoes::IdempotencyConflict`, `go_seq` and the copies of Go's two texts go, and `Error` gives `held_store_error` in place of `existing_seq`; this changes public variants, so slice E5 puts the changed rows to the founder with its other new rows (decision 57) and makes the change before it runs the kit's `detail` cases. `gotoes-projection` (`TIDY.md` "2026-12-05, slice B2" item 3): `FoldError`, `WriteError` and `FastLoadError` give the trait's `held_store_error`, drop their three overrides and drop or rename their inherent `held_store_error`, in the next slice that changes that crate; a row that changes goes to the founder first.
65. **Slice E5's public rows (decision 57).** The founder approved on 2026-12-07 the rows slice E5 proposed at `490ee63` (`MAPPING.md` Area E, "The live half: connections, start, the shared reader and live streams (slice E5)"; rows review `reviews/E5/rows.md` at `d323ccf`): `PostgresStore::new(config, tls, table_name)`, `PostgresStoreBuilder` with `max_connections` and `connection_wait`, `from_source`, the cancel request under the store's TLS choice, `with_buffer_bytes` and `DEFAULT_BUFFER_BYTES`, `start`, `close`, `StartError` and `StartStep`, `Error::StoreClosed` and `Error::StreamClosed`, the `Error` variants holding the `gotoes` types, `buffer_stats`, live `query_events`, and `Warning::ListenFailed`. `TIDY.md` "2026-12-06, slice E5" items 1 and 2 are asked separately.
66. **`StoreErrorKind::WaitTimeout` (slice T12, decision 55).** The founder approved on 2026-12-07 the new kind `wait_timeout` in `gotoes::StoreErrorKind`, paired with the protocol's `wait_timeout` in `ErrorKind::store_error_kind`, so that a store's own wait deadline is answered 408 as decision 55 requires.
67. **`PostgresStore::from_source` (`TIDY.md` "2026-12-06, slice E5" item 1).** The founder chose on 2026-12-07 to drop it: `PostgresStore::new` and its builder are the only constructors, so one TLS choice serves every connection (decision 57). `ConnectionSource` becomes crate-private, or goes if nothing needs it. Slice E5b makes the change. Consequences, settled by the lead on 2026-12-07 under decision 56, since they remove public surface and add none: `PostgresStore` and `QueryStream` lose their connection-source type parameter `S` and always run on a `deadpool_postgres::Pool`; the cargo feature `deadpool` goes, and deadpool-postgres becomes a required dependency; `ConnectionSource` leaves the public surface and stays crate-private under the store's generic core (slice E5b, `MAPPING.md` "The store on its pool alone (slice E5b)").
68. **Dropping a started `PostgresStore` (`TIDY.md` "2026-12-06, slice E5" item 12).** The founder chose option (a) on 2026-12-07: dropping the last handle on a started store closes its live half as `close` does, without waiting for its tasks to end, as slice E5's row 7 says. Go has no counterpart; a Go store never closed runs until the process ends.
69. **Slice C3's public rows and its security questions.** The founder approved on 2026-12-07 the rows slice C3 proposed at `d2ddd35` with the records of `df81094` (`MAPPING.md` area S, "Authorisation, the observer and the write timeout (slice C3)", and area C's stamping row): `CallerResolver`, `caller_fn` and `CallerFn`, `Server::with_authorisation`, `Server::with_observer`, `Server::write_timeout_listener` with `WriteTimeoutListener` and `WriteTimeoutIo`, and `WriteGrant::stamp` with `EmptyOriginActor` made public. On `TIDY.md` "2026-12-07, slice C3" the founder chose each recommendation: item 2, a failed write-scope or origin resolution is 403; item 4, the wait route resolves the caller and no read scope, as Go; item 5, an event the filter/map leaves out is outside the read scope everywhere; item 9, the write deadline is held until the connection's flush completes, so a stalled or trickling reader is closed; item 12, `EventSent` and `HeartbeatSent` are observed when the frame is handed to the HTTP server. Items 3, 8 and 11 are settled by `PROTOCOL.md` section 3. The founder also confirmed `axum` for the server (section 4) on 2026-12-07, after asking whether it is the right library.
70. **The gate's feature stages (`TIDY.md` "2026-12-07, slice E5b" item 1).** Settled by the lead on 2026-12-07 under decision 56: with the `deadpool` feature gone (decision 67), the "feature forms" and "feature docs" stages of `scripts/check` and `FACTORY.md`'s "Feature forms" line check nothing the default stages do not. Slice E5b removes them with the feature, so the gate on main never runs them against a crate without the feature.
71. **Error bodies whose values a `gotoes` type cannot hold (`TIDY.md` "2026-12-05, slice B2" item 1).** The founder chose on 2026-12-07 to keep the slice's behaviour: `gotoes_client::Refusal::detail()` gives no typed detail for a value the type cannot hold (a sequence below 0, 0 where `None` is not allowed, a reason other than Go's two), and the refusal keeps its kind and its body. Decisions 18 and 25 stand; the detail types are not loosened to `i64` or free text. Go's `eventclient` accepts any `int64` and reason text; a difference from Go.
72. **Slice E6's public rows and its questions (`TIDY.md` "2026-12-07, slice E6" items 1 to 3).** The founder approved on 2026-12-08 the rows slice E6 proposed at `7398dd7` (`MAPPING.md` area E, "Reader failure, the reader failure handler and health (slice E6)"): `PostgresStore::with_reader_failure_handler`; `ReaderFailure::log_level` and `log_message` with a public `LogLevel { Warn, Error }`, so the crate takes no logging library (answering `TIDY.md` "2026-12-03, slice P9's records" item 7); `PostgresStore::with_health_change_handler`, a handler and not a `watch` receiver; `impl HealthReporter for PostgresStore`; `start`'s server-role check with `StartError::ServerRole`; and `Warning::CheckpointRefused` handed on only by a store not started, or closed. On items 1 to 3 the founder chose each recommendation: with no handler a reader failure is not logged (item 1) and a health change is not logged (item 3), as decision 3; a handler that panics is taken as a call that returned and the reader goes on (item 2). Each is a difference from Go.
73. **Store-generic tests and a deadline helper in the kit (factoring finding 128, `TIDY.md` "2026-12-07, factoring review 043d866" entry 6).** The founder accepted on 2026-12-08 the review's recommendation: `gotoes-testkit` gains an `assert_all_stores` suite, the port of Go's `RunWithAllStores` tests now in `gotoes-client/tests/contracts/all_stores.rs`, generic over the store trait, and a public `next_within` that takes the place of the copies of "the next item within a deadline" across the crates. Both are new public items: their `MAPPING.md` rows are proposed and reviewed rows-first, and the slice that builds them comes before phase E step 9.
