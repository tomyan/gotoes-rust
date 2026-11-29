# Mapping from Go to Rust

Each public item of the Go module `github.com/gotoesdev/gotoes` and its form here, or the reason it has none. Rows are added with the slice that ports the item; an item with no row is not ported yet. The founder approves rows per area before the area is built (`PLAN.md`, decision 10).

Status values: **approved** (by the founder, with the date); **proposed** (built on the founder's instruction of 2026-11-29 to start the port, and awaiting approval: a change to a proposed row is cheap and is made on request); **left out** (with the reason).

## Area A: event model, filters, query options (`gotoes` crate)

### Event model (slice A2)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.Event` (`event.Event[any]`), `event.Event[T]` | `gotoes::Event<T>`, default `T = Box<serde_json::value::RawValue>` | One generic type. The default payload is the stored JSON, kept byte for byte and not decoded. This is a decision, not Go's behaviour: Go's `gotoes.Event` is `Event[any]`, whose payload is a decoded value, so Go re-encodes it (`2.50` becomes `2.5`, object keys are sorted). Keeping the bytes is what lets the stores and the server pass a payload on without decoding it. | proposed |
| `EventMetadata` and its fields | `gotoes::EventMetadata`, fields in snake case: `seq: i64`, `id`, `owner`, `created: time::OffsetDateTime`, `schema_type`, `aggregate_type`, `aggregate_id`, `namespace`, `erasure: Option<ErasureConfig>`, `origin` | For an event whose payload is compact JSON, the encoding is byte for byte what Go's `Event[json.RawMessage]` encodes, checked against `golden/events.json`. A raw payload holding white space is written as stored; Go compacts it. | proposed |
| `Origin` | `gotoes::Origin { actor, agent }` | `agent` is absent from JSON when empty, as in Go. | proposed |
| `ErasureConfig` | `gotoes::ErasureConfig { expires_at: Option<OffsetDateTime> }` | | proposed |
| `EventMetadata.Clone` | `#[derive(Clone)]` | Go's method exists so that no pointer is shared. A Rust clone of these types shares nothing. `TestCloneSharesNoPointer` has no Rust form. | proposed |
| decoding JSON with a field absent or `null` | refused; an absent field is named in the error, a `null` one is reported by its position in the text | Go's decoder leaves an absent or `null` field at its zero value. Rust refuses, under the rule that input of an unrecognised shape is refused. `erasure`, `erasure.expires_at` and `origin.agent` may be absent, because Go omits them; `null` is refused for them too. | proposed |
| decoding JSON with a field the type does not have | ignored | As Go's decoder does. | proposed |
| decoding a JSON array where an object is expected | refused | As Go's decoder does. A Rust struct with a derived decoder would accept an array of its fields in order; these types decode from an object only. | proposed |
| decoding JSON with a field written twice | refused, naming the field | Go takes the last; when the field is an object, it decodes the second into the first, so fields the second omits keep the first's values. | proposed |
| decoding JSON whose field names differ in case (`"Seq"`) | not matched, so the field is absent and refused | Go matches field names without regard to case. | proposed |
| decoding a string holding a lone surrogate escape (`"\ud800"`) | refused | Go replaces it with U+FFFD. | proposed |
| `data` absent | refused for every payload type, `Option` included; `null` decodes to `None` for an `Option` payload | | proposed |
| JSON string escaping | `serde_json`'s | Go writes `<`, `>`, `&`, U+2028 and U+2029 in strings as `\u` escapes; `serde_json` writes them as they are. Both are the same JSON value. Byte equality with Go holds for strings without those characters. | proposed |
| times in JSON: decoding | `crate::rfc3339` (private): the strings Go accepts, less four kinds | `golden/times.json` records, for each of its strings, whether Go's `time.Time` decoder accepts it. Rust accepts the same ones except four kinds that Go's standard library accepts and RFC 3339 does not: a comma before the fraction (`30,5Z`), a one-digit hour (`T1:15:30Z`), an offset of 60 minutes (`+01:60`), and an offset of 24 hours (`+24:00`, `-24:00`), which Go decodes and then fails to encode. A cold review gave 825 strings to both decoders and found no other difference. Like Go, it refuses lower-case `t` and `z`, a space for `T`, and a 60th second, and drops fraction digits past the ninth. Reported as a Go finding: whether those four should be accepted is Go's to say. | proposed |
| times in JSON: encoding | RFC 3339, fraction without trailing zeros, `Z` for UTC | The text Go encodes for every accepted case of `golden/times.json`. A time whose offset has seconds, or whose year is above 9999, fails to encode; Go truncates the offset's seconds and refuses the year. | proposed |
| `AssertEventType` | with payload typing, slice A2c | | not yet mapped |
| `StreamState`, `StreamPosition` | with streams, slice A5 | | not yet mapped |
| `StreamState.BufferedEvents`, `TakeEvent`, `TakeEvents`, `PeekEvents` | none | Filled by neither Go store; due for removal in Go. `TestStreamState_BufferOperations` has no Rust form. | left out |
| `EventSeqRef` | with batch append, slice A6 | | not yet mapped |

### Filters (slice A3)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.Filter` (`store.Filter`) | `gotoes::Filter { owners: Vec<String>, namespace: String, schema_types: Vec<String>, aggregate_type: Option<String>, aggregate_ids: Vec<String> }` | Field for field as Go: an empty `namespace` matches every namespace, `aggregate_type` is optional. `Default` is the filter that matches every event. | proposed |
| `Filter.Namespace` comment "Required if filter is provided" | an empty namespace matches every namespace | As with `Owners`: the Go comment disagrees with `MatchesFilter` and the filter contract, which Rust follows. Reported as a Go finding. | proposed |
| `store.OwnerWildcard` (internal) | `gotoes::OWNER_WILDCARD` | | proposed |
| `store.MatchesFilter` (internal) | `Filter::matches(&self, &EventMetadata) -> bool` | Internal in Go, public here: the memory store, the authorised boundary and the server are separate crates and all need it. | proposed |
| `store.MatchesFilters` (internal) | `gotoes::matches_filters(&EventMetadata, &[Filter]) -> bool` | As above. Checked against Go's `internal/filtercontract` table in `golden/filter_contract.json`. | proposed |
| `Filter.Owners` comment "empty = current owner" | empty matches every owner | The Go comment on the field says an empty list means the current owner. `MatchesFilter` and the filter contract say it matches every owner, and the code is what Rust follows. Reported as a Go finding: the comment is out of date. | proposed |

### Query options (slice A4)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.QueryOptions` (`store.QueryOptions`) | `gotoes::QueryOptions`, fields in snake case | A Go pointer field is an `Option`. `from_interval` is `std::time::Duration`, which cannot be negative; Go's can, and no Go test or document gives a negative interval a meaning. `latest_n` is `Option<u32>`; Go's `*int` can be negative. | proposed |
| `QueryOptions.DisableNotifications` | none | Accepted by Go and changes nothing. | left out |
| `store.ValidateQueryOptions` (internal) | `QueryOptions::validate(&self) -> Result<(), QueryOptionsError>` | Same rules in the same order. | proposed |
| the errors `ValidateQueryOptions` returns (text only) | `gotoes::QueryOptionsError`: `StartSelectorConflict`, `FromPrimaryOnLiveQuery`, `AtLeastSequenceOnLiveQuery`, `NegativeAtLeastSequence(i64)` | Go returns untyped errors. `Display` gives Go's text word for word, including the Go field names. | proposed |
| `store.ResolveTimeStart` (internal) | `QueryOptions::resolve_time_start(self, OffsetDateTime) -> Self` | The Rust types admit values Go's cannot hold: an interval longer than Go's 292-year `Duration`, and times whose UTC form is outside the years the `time` crate holds. The start is computed as an instant, in nanoseconds from the Unix epoch, so the result is exact whenever it is a time the crate holds. An instant before the earliest time held is the earliest time, and one after the latest is the latest; neither changes which events are selected. | proposed |
| `store.AtLeastTarget` (internal) | `QueryOptions::at_least_target(&self) -> Option<i64>` | Go returns a value and `ok`. | proposed |
| `LatestN` comment "max 100" | not enforced here | Go's comment says at most 100. `ValidateQueryOptions` does not check it, and whether a store caps or refuses a larger value is settled with the stores (slice A5). | not yet mapped |

## Area E: PostgreSQL store (`gotoes-postgres` crate)

### Append statement text (slice P3)

These items are internal in both languages: unexported in Go's package `postgresstore`, `pub(crate)` here. The crate exports nothing yet. They are listed because the statement's text is the contract of the one-statement append (Go's `docs/design/event-storage.md`, "Appends are one statement").

| Go | Rust | Notes | Status |
|---|---|---|---|
| `buildAppendStatement(table, sequenceName string, batch []preparedBatchEvent, created time.Time) appendStatement` (internal) | `append_statement_sql::append_statement_text(table: &str, sequence_name: &str, references: &[Vec<usize>]) -> AppendStatementText` (internal) | The text is Go's byte for byte, white space included, for every case of `golden/postgres_append.json`. Go's builder takes the prepared events and the creation time and returns the text with the argument values. The text depends only on the two names, the number of events and, for each event, the batch positions its markers name, so the Rust function takes those and returns the text with a description of each parameter; binding the values belongs to the slice that runs the statement. `references` has one entry per event, in batch order: the positions named by that event's markers, in marker order. Neither language checks the positions here. Neither quotes or checks the two names here; Go checks the table name when the store is built. | proposed |
| `sequenceName`, read by `Store.identitySequenceName` with `pg_get_serial_sequence` (internal) | the `sequence_name` argument | The name is derived from the table in the database, so this slice takes it as an input. Reading it is a later slice. | proposed |
| `appendStatement { sql string; args []any }` (internal) | `AppendStatementText { sql: String, parameters: Vec<AppendParameter> }` (internal) | `parameters[n]` describes `$n+1`. Go's `args` holds the values in the same order. | proposed |
| the order of `args`: `created`, then for each event its ten values followed by its markers (internal) | `AppendParameter`: `Created`, `Column { column: AppendColumn, event: usize }`, `Marker { event: usize, marker: usize }`; `AppendColumn`: `Id`, `Owner`, `SchemaType`, `AggregateType`, `AggregateId`, `Namespace`, `Data`, `ErasureExpiresAt`, `OriginActor`, `OriginAgent` (internal) | Checked against the order Go's builder produces, recorded in `golden/postgres_append.json`. In Go the marker argument is the marker's decimal digits as a string, the data argument is the encoded data as a string, an absent erasure expiry is a nil `*time.Time` and an absent origin agent is the empty string; none of these changes the text or the number of parameters. | proposed |
| `appendStatement.arg`, `inputRow`, `patchExpression` (internal) | private functions of the same module | | proposed |
| `preparedBatchEvent`, `prepareBatch`, `prepareBatchEvent` and `TestPrepareBatchEvent_GivenReferencesToTwoPositions_...` (`append_statement_as_written_test.go`) | with the append, slice E2 | They prepare the events and their markers; the test asserts the prepared data, not the statement's text. | not yet mapped |
| `appendStatementCache`, `maxPreparedAppendShapes` | with the append, slice E2 | The cache is keyed by the statement text; its bound and lifetime are not part of the text. | not yet mapped |

## Area S: the HTTP server (`gotoes-server` crate)

### SSE frames and resume (slice S1)

The pure parts of Go's package `sse`, with no HTTP dependency. The handler, the writer with its deadlines and authorisation come in later slices. Every public type here derives `Debug, Clone, PartialEq, Eq`; the two enums and `Observation` also derive `Copy`. No type derives `Default` or `Hash`, and none has a `serde` form.

| Go | Rust | Notes | Status |
|---|---|---|---|
| `sse.heartbeatFrame` (unexported variable) | `gotoes_server::heartbeat_frame() -> &'static [u8]` | The bytes `: heartbeat\n\n`. Checked against Go in `golden/sse_internal.json`. | proposed |
| `sse.eventFrame(event, data)` (unexported) | `gotoes_server::event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8>` | `id: <sequence>\nevent: <schema type>\ndata: <data>\n\n`. Go takes the event and reads its sequence and schema type; Rust takes the two values, so that a frame does not need a decoded event. As in Go, nothing is refused or escaped: a line feed or carriage return in the schema type or the data is written as it is. Reported as a Go finding. A Go string can hold bytes that are not UTF-8 and a `&str` cannot; the data is bytes in both. | proposed |
| `sse.streamOptions(configured, request)` (unexported) | `gotoes_server::stream_options(configured: &QueryOptions, last_event_id: Option<&str>) -> Result<QueryOptions, RequestRefusal>` | Takes the value of the `Last-Event-ID` header and not a request. `stream` is always set. An empty value is treated as no header, as Go's `Header.Get` makes it. A value is a sequence when Go's `strconv.ParseInt(value, 10, 64)` accepts it and the result is not negative: digits with at most one sign, so `+7`, `-0` and `07` are sequences, and ` 7`, `7.0`, `1e3` and `9223372036854775808` are refused. A header value that is not UTF-8 cannot be passed; the handler slice refuses it, as Go's `ParseInt` does. The result is not validated again, as in Go. Checked against Go for 2762 cases. | proposed |
| `sse.resumeAfter(options, sequence)` (unexported) | `gotoes_server::resume_after(options: QueryOptions, sequence: i64) -> QueryOptions` | Sets `since_sequence` and clears `from_now`, `from_time`, `from_interval`, `from_latest_schema_type` and `latest_n`. `to_sequence`, `stream`, `from_primary` and `at_least_sequence` are kept. Checked against Go for 1044 cases. | proposed |
| `sse.requestError` (unexported) | `gotoes_server::RequestRefusal { status: u16, message: String }` | `Display` is the message; it implements `std::error::Error` with no source. The only refusal this slice makes is status 400, `invalid Last-Event-ID`. | proposed |
| `sse.ObservationType` and its four constants | `gotoes_server::ObservationType`: `ConnectionOpened`, `ConnectionClosed`, `EventSent`, `HeartbeatSent`; `as_str(self) -> &'static str` (a `const fn`) and `Display` | A Go string type becomes an enum. `as_str` and `Display` give Go's value, checked against `golden/sse.json`. A Go `ObservationType` can hold any string; the enum holds only the four. | proposed |
| `sse.CloseReason` and its seven constants | `gotoes_server::CloseReason`: `RequestCancelled`, `MaxDuration`, `WriteTimeout`, `WriteError`, `StreamEnded`, `StreamError`, `MarshalError`; `as_str(self) -> &'static str` (a `const fn`) and `Display` | As above. | proposed |
| `sse.Observation` | `gotoes_server::Observation { kind: ObservationType, sequence: i64, close_reason: Option<CloseReason> }` | `Type` is `kind`, because `type` is a Rust keyword. `sequence` is zero when the observation is not `EventSent`, as in Go. Go's `CloseReason` is the empty string when the observation is not `ConnectionClosed`; that is `None`. | proposed |
| `sse.Observer` | with the handler, in a later slice | It takes the request. | not yet mapped |
| `sse.DefaultMaxConnectionDuration`, `sse.DefaultWriteTimeout` | `gotoes_server::DEFAULT_MAX_CONNECTION_DURATION`, `gotoes_server::DEFAULT_WRITE_TIMEOUT`, both `std::time::Duration` | Five minutes and fifteen seconds, checked against `golden/sse.json`. | proposed |
| `sse.Config[C]`: `Heartbeat`, `MaxConnectionDuration`, `WriteTimeout`, `QueryOptions` | `gotoes_server::StreamSettings { heartbeat: Duration, max_connection_duration: Duration, write_timeout: Duration, query_options: QueryOptions }` | The fields that can be checked without a store. The durations are `std::time::Duration`, which cannot be negative. | proposed |
| `sse.Config[C]`: `Store`, `Subscriber`, `ReadScope`, `Narrowing`, `MarshalData`, `Observe` | with the handler, in a later slice | So do the rules of `Config.validate` that need them: "SSE store is required", "SSE subscriber resolver is required", "SSE read-scope resolver is required", "SSE data marshaller is required". | not yet mapped |
| `Config.withDefaults` (unexported) | `StreamSettings::with_defaults(self) -> Self` | A limit of zero becomes its default. | proposed |
| `Config.validate`, `Config.validateQueryOptions` (unexported) | `StreamSettings::validate(&self) -> Result<(), StreamSettingsError>` | The heartbeat rule, then the query options, in Go's order. Checked against what `sse.NewHandler` returns for 3084 configurations in `golden/sse.json`. | proposed |
| the errors `Config.validate` returns (text only) | `gotoes_server::StreamSettingsError`: `HeartbeatNotPositive`, `QueryOptions(gotoes::QueryOptionsError)` | Go returns untyped errors. `Display` gives Go's text: `SSE heartbeat must be greater than zero`, and `SSE QueryOptions: ` before the store's reason, which is also the error's `source`, as Go wraps it with `%w`. | proposed |
| `Config.validate`: "SSE maximum connection duration must not be negative", "SSE write timeout must not be negative" | none | `std::time::Duration` cannot be negative, so the two rules have nothing to refuse. The same choice as `QueryOptions.from_interval`. | left out |
