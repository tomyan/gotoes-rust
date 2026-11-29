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
| `EventSeqRef` | with payload typing | The markers that stand for a reference while a batch is stored are slice A6, below. The `EventSeqRef` type itself, and resolving it in a payload (`PrepareBatchEvent`, `PrepareEvent`, `internal/registry/seq_ref.go`), come with payload typing. | not yet mapped |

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
| `LatestN` comment "max 100" | not enforced here | Go's comment says at most 100. `ValidateQueryOptions` does not check it, and whether a store caps or refuses a larger value is settled when the stores are ported. | not yet mapped |

### Sequence reference markers (slice A6)

Internal in Go (`internal/store`), public here: the memory store and the PostgreSQL store are separate crates and both need them.

| Go | Rust | Notes | Status |
|---|---|---|---|
| `store.MinSeqRefMarker`, `store.MaxSeqRefMarker` | `gotoes::MIN_SEQ_REF_MARKER`, `gotoes::MAX_SEQ_REF_MARKER`, both `i64` | 10^15 and 2^53 - 1, checked against `golden/seq_ref.json`. | proposed |
| `store.SeqRefMarkerSource` (`func() (int64, error)`) | no named type: any `FnMut() -> Result<i64, E>` where `E: From<SeqRefError>` | `Box<dyn Error + Send + Sync>` is such an `E`, and so is `SeqRefError` itself. A store can hold its source as a boxed `Fn` and lend it to each append. | proposed |
| `store.RandomSeqRefMarker` | `gotoes::random_seq_ref_marker() -> Result<i64, SeqRefError>` | Draws 64 bits from the operating system with the `getrandom` crate, keeps the low 53, and draws again when the offset is past the range, as Go's `crypto/rand.Int` does, so every marker is equally likely. A failure of the random source is `SeqRefError::Draw` with the source's text; Go wraps the cause with `%w`. | proposed |
| `store.SeqRefMarkers`, `store.NewSeqRefMarkers` | `gotoes::SeqRefMarkers<S>`, `SeqRefMarkers::new(source: S) -> Self` | Not `Clone`; `Debug` when the source is. | proposed |
| `SeqRefMarkers.Next` | `SeqRefMarkers::next(&mut self) -> Result<i64, E>` | Same rules in the same order: the source's error is returned unchanged, a value outside the range is refused, a repeat is drawn again, at most 8 draws. The two refusals are converted into the source's error type. | proposed |
| `store.SeqRefMarker` | `gotoes::SeqRefMarker { marker: i64, batch_index: usize, start: usize, end: usize }`; derives `Debug`, `Clone`, `Copy`, `Default`, `PartialEq`, `Eq` | Go's `BatchIndex`, `Start` and `End` are `int` and can be negative; a negative one is refused by `PatchSeqRefMarkers`. Here they are `usize` and cannot be. | proposed |
| `store.FindSeqRefMarkers` | `gotoes::find_seq_ref_markers(data: &[u8], markers: &[SeqRefMarker]) -> Result<Vec<SeqRefMarker>, SeqRefError>` | Checked against Go for every case of `golden/seq_ref.json`, which includes each of the 256 byte values before and after a marker, for a positive marker and for a negative one. | proposed |
| `store.PatchSeqRefMarkers` | `gotoes::patch_seq_ref_markers<'a>(data: &'a [u8], markers: &[SeqRefMarker], seqs: &[i64]) -> Result<Cow<'a, [u8]>, SeqRefError>` | With no markers Go returns the slice it was given; here the data is returned borrowed. Checked against Go for every case of `golden/seq_ref.json`. Markers whose spans start at the same offset are checked in the order given; Go's `sort.Slice` does not promise an order for them. | proposed |
| the errors these return (text only) | `gotoes::SeqRefError`: `Draw(String)`, `MarkerOutOfRange(i64)`, `MarkerSourceRepeats`, `MarkerMissing { batch_index, marker }`, `MarkerRepeated { batch_index, marker, count }`, `MarkerInsideLongerToken { batch_index, marker }`, `NoSequence { batch_index, assigned }`, `SpanOutsideData { batch_index, start, end }`, `SpanHoldsOtherBytes { batch_index, found, start, end, marker }`; derives `Debug`, `Clone`, `PartialEq`, `Eq`, and implements `Display` and `std::error::Error`. `batch_index`, `count`, `assigned`, `start` and `end` are `usize`, `marker` is `i64`, `found` is `Vec<u8>` | Go returns untyped errors. `Display` gives Go's text word for word, with one exception: `SpanHoldsOtherBytes` quotes the bytes as Go's `%q` does for ASCII and for bytes that are not UTF-8 (each of the 256 byte values is checked against Go), and writes every UTF-8 character past ASCII as it is, where Go writes those its `unicode.IsPrint` table refuses (U+00A0, U+2028) as `\u00a0`, or as `\U` and eight digits above U+FFFF. `seq_ref/error_tests.rs` holds the form written here. | proposed |
| `store.SeqRefsAsWritten` | with in-batch duplicate classification, in the store slices | Defined in `seq_ref_patch.go`; it has no test of its own there and its only callers are the stores. | not yet mapped |

### Health (slice A7)

Go's types are in `internal/health` and aliased by the root package's `health.go`. The string of every state and condition is checked against `golden/health.json`, which the generator reads from the source of `internal/health/health.go`. No type here has a `serde` derive: the wire form of `Health` belongs to the protocol crate.

| Go | Rust | Notes | Status |
|---|---|---|---|
| `gotoes.Health` (`health.Health`) | `gotoes::Health { state: HealthState, reasons: Vec<HealthReason>, since: time::OffsetDateTime }` | Derives `Debug, Clone, PartialEq, Eq`. No `Default`: Go's zero `Health` has an empty `State`, which no Rust `HealthState` is, and a zero `Since`. | proposed |
| `gotoes.HealthState` and `HealthOK`, `HealthDegraded`, `HealthFailed` | `gotoes::HealthState`: `Ok`, `Degraded`, `Failed` | Derives `Debug, Clone, Copy, PartialEq, Eq`. `as_str(self) -> &'static str` and `Display` give Go's strings (`ok`, `degraded`, `failed`). `Display` applies a width, fill, alignment and precision as for a string, as Go does for its string type (`%12s`). Go's type is a string and can hold any text; the enum holds the three states only. | proposed |
| `gotoes.HealthReason` (`health.HealthReason`) | `gotoes::HealthReason { condition: HealthCondition, since: time::OffsetDateTime, detail: String }` | Derives `Debug, Clone, PartialEq, Eq`. | proposed |
| `gotoes.HealthCondition` and the fourteen `Condition...` constants | `gotoes::HealthCondition`: `ErasureOverdue`, `ReaderFailing`, `ReaderStopped`, `ReplicaOnWritableConnection`, `WritesRefused`, `PrimaryUnreachable`, `ReplicaUnreachable`, `EndpointCheckFailed`, `ReplicaMissedReadDeadline`, `HoleOpen`, `CheckpointsNotAdvancing`, `NotStreamingFromPrimary`, `NotStarted`, `Closed` | Derives `Debug, Clone, Copy, PartialEq, Eq`. Variants are in Go's declaration order; `as_str(self) -> &'static str` and `Display` give Go's strings, with a width and precision applied as for `HealthState`. No `Ord`: Go orders `Health.Reasons` by the condition's string (`postgresstore/health_evaluate.go`), which is not the declaration order, so a derived order would be a second, different one. | proposed |
| converting a string to `HealthState` or `HealthCondition` (a Go conversion, which accepts any string) | `impl FromStr for HealthState`, `Err = gotoes::UnknownHealthState { name: String }`; `impl FromStr for HealthCondition`, `Err = gotoes::UnknownHealthCondition { name: String }` | Not in Go. An unknown string is refused, under the rule that input of an unrecognised shape is refused; the match is exact. The errors derive `Debug, Clone, PartialEq, Eq`, implement `std::error::Error`, and display as `unknown health state "..."` and `unknown health condition "..."`, with the string quoted as Rust's `Debug` quotes it. | proposed |
| `gotoes.HealthReporter` | `gotoes::HealthReporter { fn health(&self) -> Health; }` | | proposed |
| `Health.Clone` | `#[derive(Clone)]` | Go's method exists so that `Reasons` is not shared. A Rust clone shares nothing. | proposed |
| `health.OK` (internal) | with the stores | Go returns a `Health` whose `Since` is the zero time. `OffsetDateTime` has no zero value, so what `since` holds for a store that has never changed state is settled with the first store that reports health. | not yet mapped |

### Reserved keys (slice A7)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `store.RefuseReservedKey(params EventParams) error` (internal) | `gotoes::refuse_reserved_key(namespace: &str, aggregate_type: &str) -> Result<(), ReservedKeyError>` | Internal in Go, public here: the stores are separate crates. The signature takes the two values the rule reads until `EventParams` exists, in a later slice; it may then take the parameters as Go's does. The comparison is exact, as Go's: namespace `system` with aggregate type `system` or `watermark`. Checked against `golden/reserved_keys.json`, which records Go's result for every pair of 32 values. | proposed |
| the error `RefuseReservedKey` returns (text only) | `gotoes::ReservedKeyError`, with `namespace(&self) -> &str` and `aggregate_type(&self) -> &str` | Go returns an untyped error. Derives `Debug, Clone, PartialEq, Eq`; implements `std::error::Error`. `Display` gives Go's text word for word. Go writes the two values with `%q`; the fields are private, so the error holds a reserved key and nothing else, and for those values `%q` is the value between double quotes. | proposed |

## Area C: the authorised boundary (`gotoes-authorise` crate)

### Read-filter rules (slice C1)

The Go functions of `authorise/filters.go` are private: Go's `authorise.Client` is their only caller. They are public here because the server crate and the authorised client are separate crates and both apply them. Checked against Go, case by case, in `golden/read_filters.json`.

| Go | Rust | Notes | Status |
|---|---|---|---|
| `authorise.MaxFilterBranches` | `gotoes_authorise::MAX_FILTER_BRANCHES: usize` (64) | | proposed |
| `authorise.MaxSelectorValues` | `gotoes_authorise::MAX_SELECTOR_VALUES: usize` (100) | | proposed |
| `validateReadGrant` (private) | `validate_read_grant(&[Filter]) -> Result<(), ReadFilterError>` | Same rules in the same order: the number of filters, then for each filter its selector limits, its having an owner, and no owner being empty or `*`. | proposed |
| `validateClientFilters` (private) | `validate_client_filters(&[Filter]) -> Result<(), ReadFilterError>` | Same rules in the same order: the number of filters, then for each filter its naming no owner and its selector limits. | proposed |
| `intersectReadFilters` (private) | `intersect_read_filters(grant: &[Filter], narrowing: &[Filter]) -> Result<Vec<Filter>, ReadFilterError>` | Validates `narrowing` and not `grant`, as Go does. With no `narrowing` the result is a copy of `grant`, whatever its size. Otherwise every possible conjunction, ordered by granted filter and then by requested filter; refused when there are none or more than 64. Go's result can hold a nil list where another holds an empty one; a Rust `Vec` has one empty form. | proposed |
| `validateSelectorCardinality`, `intersectReadFilter`, `intersectValue`, `intersectOptionalValue`, `intersectValues` (private) | private functions of the same names in snake case | | proposed |
| `cloneReadFilters`, `cloneString` (private) | `<[Filter]>::to_vec`, `Clone` | A Rust clone of a `Filter` shares nothing. | proposed |
| the errors these functions return (text only) | `gotoes_authorise::ReadFilterError`, derives `Debug, Clone, PartialEq, Eq`, implements `Display` and `std::error::Error`: `EmptyGrant`, `GrantBranchLimit { branches: usize, limit: usize }`, `GrantFilterWithoutOwner { branch: usize }`, `GrantFilterNonConcreteOwner { branch: usize }`, `ClientBranchLimit { branches: usize, limit: usize }`, `ClientFilterWithOwners { branch: usize }`, `SelectorLimit { source: &'static str, branch: usize, selector: &'static str, values: usize, limit: usize }`, `IntersectionBranchLimit { limit: usize }`, `EmptyIntersection` | Go returns untyped errors. `Display` gives Go's text word for word. `source` is `"read grant"` or `"client"` and `selector` is `"owners"`, `"schema types"` or `"aggregate IDs"`: the words of Go's message. Each `limit` is the constant; it is a field because Go's message carries it. `Display` writes the whole text whatever width or precision the format gives (`{error:>80.3}`); Go's `fmt` pads and cuts an error's text for a verb with a width or precision (`%40.4v`). | proposed |
| `authorise.Client`, the resolvers, filter/map, write scope, origin | later slices of area C | | not yet mapped |

### Idempotency (slice A5)

| Go | Rust | Notes | Status |
|---|---|---|---|
| `store.EqualJSON` (internal) | `gotoes::equal_json(left: &[u8], right: &[u8]) -> bool` | Internal in Go, public here: the stores and the server are separate crates and all need it. The answer is Go's for every ordered pair of the 852 texts in `golden/json_equality.json` and the 39 in `golden/json_equality_deep.json`. The rows below state the rules that are not plain from the name. | proposed |
| `EqualJSON`: a side that is not one JSON value | unequal to everything, itself included | As Go. One value with only JSON white space around it; trailing data, a second value and empty input are refused. What is JSON is what Go's `encoding/json` decoder accepts, which is not what `serde_json` accepts, so the text is read by this crate's own reader. | proposed |
| `EqualJSON`: numbers | compared exactly, from their digits | Go compares with `math/big.Rat`. Rust keeps the sign, the digits without leading or trailing zeros, and a power of ten, which is one form for each number; no arithmetic on large numbers is done and `serde_json`'s `arbitrary_precision` is not turned on. `-0` equals `0`. | proposed |
| `EqualJSON`: a number `big.Rat.SetString` refuses | equal only to a number written with the same characters | As Go, whose fallback is to compare the two texts. `SetString` refuses an exponent that does not fit an `int64`, and, for a mantissa that is not zero, a power of ten beyond a million either way, counted after taking off the digits behind the point. So `1e1000001` equals itself and neither `1E1000001` nor `10e1000000`, while `1.0e1000001` equals `10e1000000`. Reported as a Go finding. | proposed |
| `EqualJSON`: a key written more than once in an object | the last value counts | As Go's decoder. `{"a":1,"a":2}` equals `{"a":2}`. The values dropped must still be JSON. The event model's own decoding refuses a repeated field (slice A2); this comparison follows Go, because it classifies payloads Go stores have already accepted. Reported as a Go finding. | proposed |
| `EqualJSON`: strings | equal when they decode to the same characters | As Go: an escape equals the character it stands for, and no Unicode normalisation is applied. A byte that is not UTF-8, and a `\u` escape of a surrogate that is not half of a pair, each decode to U+FFFD as in Go, so strings that differ only in such places are equal. Reported as a Go finding. | proposed |
| `EqualJSON`: nesting | at most 10000 arrays and objects open at once | Go's decoder refuses one more, so a deeper value is not JSON here either. The limit is on how many are open at once: a value may hold any number side by side. Rust reads and compares with loops, so the depth does not use the call stack. | proposed |
| `store.IdempotencySchemaTypeReason`, `store.IdempotencyPayloadReason` (internal) | `gotoes::IdempotencyConflictReason { SchemaTypeDiffers, PayloadDiffers }` | Go has two string constants. `Display` gives Go's text word for word (`schema type differs`, `payload differs`), checked against `golden/idempotency.json`. Derives `Debug`, `Clone`, `PartialEq`, `Eq`. | proposed |
| `store.IdempotencyConflictReason` (internal) | `gotoes::idempotency_conflict_reason(prepared_schema_type: &str, prepared_data: &[u8], stored_schema_type: &str, stored_data: &[u8]) -> Option<IdempotencyConflictReason>` | Go takes a `PreparedEvent` and a `StoredEventContent` and reads only the schema type and data of each. Those structs come with appends in a later slice, so the Rust function takes the four values; when the structs exist a caller passes their fields. Go returns an empty string for an identical retry; Rust returns `None`. The schema type is compared first, as text, and the payloads are not read when it differs. | proposed |
| `store.StoredEventContent` (internal) | with appends, a later slice | | not yet mapped |
