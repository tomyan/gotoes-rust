# Mapping from Go to Rust

Every public item of the Go module `github.com/gotoesdev/gotoes` and its form here, or the reason it has none. The founder approves rows per area before the area is built (`PLAN.md`, decision 10).

Status values: **approved** (by the founder, with the date); **proposed** (built on the founder's instruction of 2026-11-29 to start the port, and awaiting approval: a change to a proposed row is cheap and is made on request); **left out** (with the reason).

## Area A: event model, filters, query options (`gotoes` crate)

### Event model (slice A2)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.Event` (`event.Event[any]`), `event.Event[T]` | `gotoes::Event<T>`, default `T = Box<serde_json::value::RawValue>` | One generic type. The default payload is the stored JSON, not decoded. | proposed |
| `EventMetadata` and its fields | `gotoes::EventMetadata`, fields in snake case: `seq: i64`, `id`, `owner`, `created: time::OffsetDateTime`, `schema_type`, `aggregate_type`, `aggregate_id`, `namespace`, `erasure: Option<ErasureConfig>`, `origin` | JSON is byte for byte what Go encodes, checked against `golden/events.json`. | proposed |
| `Origin` | `gotoes::Origin { actor, agent }` | `agent` is absent from JSON when empty, as in Go. | proposed |
| `ErasureConfig` | `gotoes::ErasureConfig { expires_at: Option<OffsetDateTime> }` | | proposed |
| `EventMetadata.Clone` | `#[derive(Clone)]` | Go's method exists so that no pointer is shared. A Rust clone of these types shares nothing. `TestCloneSharesNoPointer` has no Rust form. | proposed |
| decoding JSON with a field absent | refused, naming the field | Go's decoder leaves an absent field at its zero value. Rust refuses, under the rule that input of an unrecognised shape is refused. `erasure` and `origin.agent` may be absent, because Go omits them. | proposed |
| JSON string escaping | `serde_json`'s | Go writes `<`, `>`, `&`, U+2028 and U+2029 in strings as `\u` escapes; `serde_json` writes them as they are. Both are the same JSON value. Byte equality with Go holds for strings without those characters. | proposed |
| `AssertEventType` | with payload typing, slice A2c | | not yet mapped |
| `StreamState`, `StreamPosition` | with streams, slice A5 | | not yet mapped |
| `StreamState.BufferedEvents`, `TakeEvent`, `TakeEvents`, `PeekEvents` | none | Filled by neither Go store; due for removal in Go. `TestStreamState_BufferOperations` has no Rust form. | left out |
| `EventSeqRef` | with batch append, slice A6 | | not yet mapped |
