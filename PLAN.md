# Rust port of the server and client: plan

Status: proposal, written 2026-11-29 against `gotoesdev/gotoes` `main` at `9bdd029`. Unless a path says otherwise, file and package paths in this plan are in that repository. Nothing here is built. Section 2 lists the decisions that are the founder's, one of them taken (2.4); the rest of the plan assumes the lean stated there and changes if a decision goes the other way.

## 1. What "server and client" covers

Today the server and client are two prototypes under `internal/`:

- `internal/eventserver` (about 400 lines without tests): three routes, `POST /events`, `GET /events` and `GET /events/wait/{seq}`. It accepts one filter with namespace and aggregate type only, has no owner, origin, batch append, `GetEventBySeq` or authorisation, and delivers live events by long-poll with a control event for the position.
- `internal/eventclient` (about 420 lines): an `EventStore` over those routes. `AddEventBatch` and `GetEventBySeq` return `ErrNotSupported`.

The `sse` and `authorise` packages are current and are the boundary for untrusted callers, but nothing connects them to `eventserver`.

A Rust server cannot embed the Go stores, so a port of the server is mostly a port of what sits under it. By non-test line count the Go code in scope is roughly:

| Go package | Lines | Needed by the Rust server because |
|---|---|---|
| `internal/event`, `store`, `stream`, `registry` | 1,300 | event model, filters, query options, idempotency, sequence references |
| `memorystore` | 600 | tests and development, and the first store behind the server |
| `postgresstore` | 6,000 | the production store |
| `authorise` | 400 | read and write scope, origin |
| `sse` | 300 | live delivery with resumable cursors |
| `internal/eventserver`, `eventclient` | 800 | the HTTP surface itself, redesigned (section 4) |

The tests for these packages are about 25,000 lines, 18,000 of them for `postgresstore`. They hold most of the knowledge about the stream ordering invariant, and porting them is the larger part of the work.

Out of scope: `workflows`, `coordination`, `periodic`, `projection` and `internal/commands`. They stay in Go and keep using the Go stores. Once the Go client speaks the new protocol they could also run against the Rust server, but this plan does not depend on that.

## 2. Decisions for the founder

These shape behaviour or public API. Each is stated with the reasoning and a lean.

### 2.1 The two implementations share one table

The Rust PostgreSQL store would read and write the same table as the Go store: the schema in `postgresstore/schema.sql`, the gap marker rows, the `gap_filled_checkpoint_v1` rows and their ids, the reserved keys, the notification channel and its payload, and the one-statement append. A Go store and a Rust store started on one table at the same time would both keep the stream ordering invariant.

The reasoning: the workflow engine stays in Go and embeds the Go store, so any deployment that uses both the Rust server and workflows has both implementations on one table. It also gives a migration path with no data conversion, and it gives the strongest test available, which is to run the existing Go contract suites and the Rust ones against one table concurrently.

The cost is that the table format becomes a contract between two code bases. A change to gap filling, checkpoints or the append statement must land in both, or behind a version check. `docs/design/event-storage.md`, section "Stream ordering invariant", would become the specification both follow, and it would need the details that today live only in Go code (the exact marker and checkpoint row contents, the notification payload).

The alternative is a Rust store with its own table format. It would be free to differ, and it would lose all three benefits. My lean is the shared table.

### 2.2 The HTTP protocol is designed, not ported

The prototype protocol cannot express what the stores do: several filters, owners, schema types and aggregate IDs in a filter, every start selector, `ToSequence`, batches with sequence references, `GetEventBySeq`, erasure configuration, or the typed errors. Porting it route for route would produce a Rust prototype with the same limits.

I would write a versioned protocol first (section 4) and implement it in the Rust server, the Rust client and the Go client. Live delivery would be Server-Sent Events with `Last-Event-ID` resume, as the `sse` package does now, in place of the long-poll and its control events. SSE holds one connection per stream, carries the position in each frame, and already has hardening tests in Go to port. Long-poll would be dropped unless there is a caller that cannot hold an SSE connection.

The open points inside this decision are in section 4: how a JSON client writes a sequence reference, and whether historical reads are paged JSON or one streamed response.

### 2.3 Authentication in a standalone server

In Go, `authorise` and `sse` are libraries: the application supplies the functions that turn a request into a subscriber, a read scope, a write scope and an origin. A standalone server binary has no application around it, so it needs a concrete answer to "who is this caller and what may they read and write".

The Rust server would be a library first: a function that builds the router from a store and the same four resolvers, which an application embeds. The binary would be a thin wrapper around it. That keeps the Go model and delays the choice of a built-in mechanism (static tokens mapped to scopes, or claims from a signed token) until there is a deployment that needs one. Until then the binary would refuse to start on a non-loopback address without a configured resolver. The queued provenance and tenancy conversation applies here, and I would not design the built-in mechanism before it.

### 2.4 Where the code lives (decided 2026-11-29)

The founder decided on 2026-11-29 that the Rust code lives in a new repository, and created `tomyan/gotoes-rust`, this one. The crate and binary names are open.

The two repositories would then depend on each other in three places, and each needs a pin:

- **The specifications stay in `gotoes`.** `docs/design/event-storage.md` (table format) and the protocol specification are the contract. The Rust repository would record the `gotoes` commit it implements.
- **Golden files are generated in `gotoes` and copied.** A Go test in `gotoes` would generate them and fail when the committed copies are stale. The Rust repository would hold a copy with the `gotoes` commit it came from, and a script that refreshes it.
- **The Go contract suites cannot be imported from another module.** They are in `internal/testutil`, and the Go client is in `internal/eventclient`. So the run of the Go suites against the Rust server (slice 1.9) and the Go half of the mixed-table tests (slice 2.9) would live in `gotoes`, as a CI job that builds the Rust server and store test binary from a pinned commit of the Rust repository. The alternative is to move the contract suites and the client to public packages, which is a public API change to `gotoes` and not one I would make for this.

A change to the table format or the protocol would land in order: the specification and golden files in `gotoes`, the Rust implementation against the new `gotoes` commit, then the pin in `gotoes` moved to the new Rust commit. Between the first and last step the `gotoes` conformance job runs against the old pin, so a format change must be one both versions can read, or be behind a version check.

### 2.5 When it starts, relative to the open store work

Three branches are unmerged (`claude/live-start-rule`, `claude/t3-live-from-replica`, `codex/workflow-11c-recovery`), and Health slice 5, T4 and T5 follow. Two of the branches and all of the follow-on work change `postgresstore`. Porting a package while it changes means doing parts twice.

Phase 1 (section 5) touches no PostgreSQL code and can start at any time. I would start phase 2, the single-primary PostgreSQL store, after `live-start-rule` merges, because it changes start positions that phase 2 ports. Phase 4, replicas and topology, would wait until T3 to T5 have landed in Go. From the start of phase 2, every merged Go change to the stores would need an entry in a ledger in this file saying whether the Rust store needs the same change and which slice carries it.

### 2.6 What the Rust client is for

Two readings are possible. One is a thin HTTP client: append, query, stream, with typed payloads through `serde`. The other is a Rust library with the Go library's shape, where the same `EventStore` trait is implemented by the memory store, the PostgreSQL store and the HTTP client, so a Rust application can embed a store or talk to a server through one interface.

The stores have to exist in Rust for the server anyway, so the second reading costs little more than the first: the trait and the contract suites are shared. My lean is the second, with the store crates published as usable on their own.

## 3. Shape of the Rust code

Proposed crates, one Cargo workspace in this repository:

- `core`: event metadata, `Origin`, `EventParams`, `Filter`, `QueryOptions` and its validation, filter matching, idempotency classification and JSON equality, sequence references, the error types, the `EventStore` and stream traits, `Health`, the clock trait.
- `memorystore`, `postgres`: the two stores.
- `authorise`: read grant intersection, filter/map, write scope and origin.
- `protocol`: the wire types, shared by server and client so that they cannot disagree.
- `server`: the router as a library, and the binary.
- `client`: the HTTP `EventStore`.
- `testkit`: the contract suites, generic over a store.

How the Go design would map:

- **Payloads are raw in the store, typed at the edge.** The Go registry maps schema types to Go types by reflection, and the server works around it with `FlexibleStore` and `RawEventPayload`. In Rust the store would hold the schema type and the stored JSON bytes, and decode nothing. Typed access would be a trait a payload type implements (its schema type as a constant, `serde` for the encoding) and a registry for callers that decode a stream of mixed types. The server would need no equivalent of `FlexibleStore`.
- **Contexts become cancellation by drop plus explicit deadlines.** A Go call ends when its `ctx` ends. A Rust future ends when it is dropped, which can happen at any `await`. Every place where the Go code relies on a statement being sent whole (the one-statement append, the simple-query gap fill, the checkpoint) would have to be checked for what a drop between two awaits leaves behind. This is the part of the port most likely to hide a defect that the Go tests never had to look for, and section 6 names the tests for it.
- **Streams.** `next` would take `&mut self` and return the event with its `StreamState`, or the end of the stream, or an error. The Go rule that several goroutines may call `Next` on one stream would not be ported; a caller that wants that wraps the stream. `GetChannel` would be replaced by an adapter to the `futures` `Stream` trait. `StreamState.BufferedEvents` and its take and peek methods, and `QueryOptions.DisableNotifications`, are documented as inert and would not be ported.
- **Callbacks.** `OnReaderError` and `OnHealthChange` have stated ordering and `Close` rules in `postgresstore/config.go`. They would be ported as channels the store sends on, with those rules restated and tested.
- **PostgreSQL driver.** The store needs protocol-level control: a simple-query message holding `SET LOCAL lock_timeout` and the marker insert, a dedicated `LISTEN` connection with read deadlines, and SQLSTATE values for classification. `tokio-postgres` exposes these directly, with a pool crate on top. `sqlx` hides more of the protocol. The Go code has workarounds specific to `lib/pq` (`listener_dialer.go`, `listener_deadline_conn.go`, `context_error.go`); the Rust store would port the behaviour they guarantee (a deadline on every wait, a listener that reports a failed connection) and write its own mechanism. I have not verified current crate versions and their behaviour on these points; slice 2.0 does that before any store code is written.
- **HTTP.** `axum` on `hyper` and `tokio` for the server, `reqwest` for the client. Same caveat on versions.

## 4. Protocol v1, in outline

A full specification would be written as `docs/design/wire-protocol.md` before slice 1.3. In outline:

| Route | Store operation |
|---|---|
| `POST /v1/events` | `AddEvent` |
| `POST /v1/events/batch` | `AddEventBatch` |
| `POST /v1/events/query` | historical `QueryEvents`; filters and options in a JSON body |
| `GET /v1/events/stream` | live `QueryEvents` over SSE; `Last-Event-ID` resumes |
| `GET /v1/events/{seq}` | `GetEventBySeq` |
| `GET /v1/events/wait/{seq}` | `WaitForSequence` |
| `GET /v1/health` | `Health` |

Event JSON would be the metadata and data shape `event.Event` already encodes to, so the Go and Rust encodings can be compared byte for byte. Errors would carry a machine-readable kind for each public error type (`event_already_exists`, `idempotency_conflict` with its reason, `event_not_found`, `replica_behind`, `sequence_not_committed`, `store_read_only`, and the rest), and the clients would turn each back into the typed error. The prototype answers an identical retry with 200 and the original sequence; v1 would keep that.

Points to settle in the specification:

- **Sequence references on the wire.** In Go an `EventSeqRef` is a typed field found by reflection and resolved through a random marker in the encoded payload. A JSON client has no type to mark. The wire form would need to be an explicit object that cannot be mistaken for payload data, and the server would resolve it to the same stored number the Go store produces.
- **Owner and origin** are set by the server from the write grant and the origin resolver, never read from the request body, as `authorise.Client.AddEvent` does now.
- **Historical reads**: one response streamed as newline-delimited JSON with the stream state in a final line, or pages with a cursor. Streaming matches the store's pull stream and has no page-size constant to choose.
- **Authorised batch append.** `authorise.Client.AddEventBatch` refuses today because the authoritative batch write path is not built. The batch route would stay refused through an authorised server until that is designed in Go.
- **Erasure.** `EraseAggregateEvents` is deliberately absent from `EventStore`. It would have no route in v1.

## 5. Slices

Each slice is the smallest step that shows something working end to end, runs tests first, and carries mutation proofs as the existing process requires. The order within a phase would be reviewed after each slice.

**Phase 0: agreement.** The decisions in section 2; the protocol specification; golden files generated from Go (event JSON, error bodies, the SQL text of the append statement for a set of batches, gap marker and checkpoint rows) that both implementations are tested against.

**Phase 1: server and client over the memory store.**

1. Workspace, CI job with a per-test timeout, `core` event types. Event JSON matches the Go golden files.
2. Memory store: append and historical query. The filter cases in `internal/store/filter_match_cases_test.go` pass.
3. Server `POST /v1/events` and `POST /v1/events/query`; client for both. A test appends through the client and reads the event back.
4. Idempotency: identical retry returns the original sequence; a different schema type or payload returns the conflict with its reason. JSON equality matches `EqualJSON`, including numbers written differently.
5. Start selectors, `ToSequence` and option validation. The start position contract passes.
6. Live streams in the memory store; the SSE route; client streaming with resume after a dropped connection.
7. Batch append with sequence references, and the reserved-key refusals.
8. `GetEventBySeq`, `WaitForSequence`, time-based erasure.
9. The Go client speaks v1. A CI job in `gotoes` builds the Rust server from a pinned commit and runs the Go contract suites in `internal/testutil` against it. This is the phase's exit: a Go test suite written for the Go stores passes through HTTP against Rust.

**Phase 2: PostgreSQL store, one primary.**

0. Driver check: a throwaway test shows the simple-query fill, `LISTEN` with a read deadline, and SQLSTATE access work as section 3 assumes. If one does not, the plan stops and the finding comes back to the founder.
1. Schema apply and the schema check that `Start` runs. The catalogue equals the one `schema.sql` produces.
2. One-statement append. The statement text equals the Go golden files; duplicate and conflict classification; the retry after a sequence taken by a gap marker.
3. Contiguity and gap fill, waiting and no-wait; the historical ordered reader. The history cases of the stream ordering contract pass.
4. Persisted watermark: load, cache, checkpoint when due, erased sequences below it.
5. Notification listener, shared reader and buffer; live streams; table mode below the buffer's floor. The live and concurrent cases of the stream ordering contract pass.
6. Reader failure and back-off, `OnReaderError`, `Health`.
7. Automatic erasure and `EraseAggregateEvents`, with buffer removal.
8. `AppendEventFromSnapshot`.
9. Mixed operation, run from the `gotoes` CI job against the pinned Rust commit: a Go store and a Rust store started on one table, each appending and streaming, with the stream ordering contract checked on both sides. This is the phase's exit.

**Phase 3: the authorised boundary.** Port `authorise`; put the stream route and the append route behind it in the server library; port the `sse` hardening tests (write timeout, maximum connection duration, close reasons). The built-in mechanism for the binary follows decision 2.3.

**Phase 4: replicas and topology.** Declared read-only stores, endpoints, `ReadFrom`, `FromPrimary`, `AtLeastSequence`, the replica sampler and the replica health conditions, ported from the Go code as it stands after T3 to T5.

**Phase 5: running it.** Binary configuration, shutdown that closes streams and the store in order, the container image, and a measurement of append and live-delivery latency against the Go store on the same machine, reported with any shortfall.

## 6. How it is checked

- **Contract suites, ported once.** `internal/testutil` holds the store contracts (stream ordering, start positions, lifecycle, payload isolation, reserved keys, sequence reference encoding, snapshot append, time erasure). `testkit` would port them generic over the `EventStore` trait, and run them against the memory store, the PostgreSQL store, and the client talking to a server over each.
- **Go suites against Rust.** After slice 1.9 the Go contract suites run against the Rust server in the `gotoes` CI, at a pinned Rust commit (section 2.4). A behaviour the Rust port got wrong fails a test that was written before the port existed.
- **Golden files** for everything two implementations must write identically.
- **Mixed-table tests** from slice 2.9, kept in CI for as long as both stores exist.
- **Cancellation tests.** For each store operation that sends SQL, a test drops the future at each await point in turn and checks the table and the store's state afterwards. Go has no equivalent because a Go call cannot be abandoned mid-function.
- **Mutation proofs** per slice, as now. `postgresstore` has a body of mutations already written against the Go code; the same guarded behaviours would be broken in the Rust code and the ported tests watched to fail.
- **Timeouts.** Every Rust test run has a timeout, as `CLAUDE.md` requires. PostgreSQL tests create run-unique table names and drop only those, as the Go ones do.

## 7. Risks

- **Two repositories drift.** A Rust change is checked against the Go suites only when the pin in `gotoes` moves. The Rust CI would also run the `gotoes` conformance job at its recorded `gotoes` commit, so a Rust change that breaks it fails before merge; without that, a break shows up at the next pin move.

- **The Go store changes during the port.** Addressed by the ordering in 2.5 and the ledger. If the ledger grows faster than phase 2 closes it, the port should pause until the Go store work settles.
- **Two implementations of the ordering invariant.** A defect in either breaks streams for both on a shared table. The mixed-table tests are the guard; the specification in `event-storage.md` must be complete enough that a difference is a defect in one of them and never a matter of reading.
- **Behaviour that exists only as a `lib/pq` workaround.** Some guarantees (listener deadlines, how a cancelled statement is reported) are stated in comments beside driver-specific code. Each needs restating as a requirement before it is ported, or it will be lost.
- **Test volume.** The 18,000 lines of `postgresstore` tests include characterisation of failure paths (unreachable start, recovery, freezing proxy) that need Rust equivalents of the Go test fixtures (`pgreplica`, the freezing proxy). These are a slice of their own inside phase 2 and are easy to underestimate.
- **Sequence references.** The Go mechanism depends on Go's encoder. The Rust server resolves references from wire JSON by a different route and must store the same bytes. Golden files cover the cases known today; a payload shape outside them could differ.
