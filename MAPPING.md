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
| decoding JSON with a field absent or `null` | refused, naming the field | Go's decoder leaves an absent or `null` field at its zero value. Rust refuses, under the rule that input of an unrecognised shape is refused. `erasure`, `erasure.expires_at` and `origin.agent` may be absent, because Go omits them. | proposed |
| decoding JSON with a field the type does not have | ignored | As Go's decoder does. | proposed |
| JSON string escaping | `serde_json`'s | Go writes `<`, `>`, `&`, U+2028 and U+2029 in strings as `\u` escapes; `serde_json` writes them as they are. Both are the same JSON value. Byte equality with Go holds for strings without those characters. | proposed |
| `AssertEventType` | with payload typing, slice A2c | | not yet mapped |
| `StreamState`, `StreamPosition` | with streams, slice A5 | | not yet mapped |
| `StreamState.BufferedEvents`, `TakeEvent`, `TakeEvents`, `PeekEvents` | none | Filled by neither Go store; due for removal in Go. `TestStreamState_BufferOperations` has no Rust form. | left out |
| `EventSeqRef` | with batch append, slice A6 | | not yet mapped |

### Filters (slice A3)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.Filter` (`store.Filter`) | `gotoes::Filter { owners: Vec<String>, namespace: String, schema_types: Vec<String>, aggregate_type: Option<String>, aggregate_ids: Vec<String> }` | Field for field as Go: an empty `namespace` matches every namespace, `aggregate_type` is optional. `Default` is the filter that matches every event. | proposed |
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
| `store.ResolveTimeStart` (internal) | `QueryOptions::resolve_time_start(self, OffsetDateTime) -> Self` | | proposed |
| `store.AtLeastTarget` (internal) | `QueryOptions::at_least_target(&self) -> Option<i64>` | Go returns a value and `ok`. | proposed |
| `LatestN` comment "max 100" | not enforced here | Go's comment says at most 100. `ValidateQueryOptions` does not check it, and whether a store caps or refuses a larger value is settled with the stores (slice A5). | not yet mapped |
