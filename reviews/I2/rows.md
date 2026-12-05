Commit: f630dc8bb602ce81e05c01087d3f6997dfd74ce5
Verdict: fail

Rows-first review (founder decision 24) of slice I2, `gotoes-protocol`. Scope: the rows of `MAPPING.md` area B that `git diff f630dc8~1 f630dc8 -- MAPPING.md` changes (the W1 section's lead paragraph, the §4 response, §5 request, §5 structural rules, §5 response, §9 health, §9 wait, §10 error body, §10 table of kinds, §10 unknown kind, the new `WireName` and `Error` rows, the §2/§11 limits row, and open points 6 and 12). Checked against `PLAN.md` sections 10 and 11, `TIDY.md` "2026-12-03, idiom review b4b35f6" item 2, idiom findings B-1 to B-5, W-2, W-3 and W-4, `PROTOCOL.md` at gotoes-meta `095fe02`, Go at `d9c89c7`, and the `gotoes` items at `f630dc8`. No code exists yet and the gate was not run.

## Findings

### 1. The sequences of `ErrorKind` stay `i64`, against decisions 18 and 25, on the strength of a `TIDY.md` entry that does not exist (items 2 and 3)

`MAPPING.md:472-473` (§10 error body, §10 table of kinds): `EventNotFound { sequence: i64 }`, `IdempotencyConflict { sequence: i64, .. }`, `EventAlreadyExists { sequence: i64, .. }`, `SequenceNotCommitted { wanted: i64, highest: i64 }`, `ReplicaBehind { wanted: i64, reached: i64, .. }`. The error-body row says they "stay `i64` (`TIDY.md`, slice I2)".

- Decision 18 (`PLAN.md` section 10): "Every public signature that takes or returns a sequence uses `Seq`." Decision 25 (section 11): "Where Go uses 0 for 'no sequence', Rust uses `Option<Seq>`." The 0 in `event_already_exists.sequence` for a key repeated inside a batch (S2; `PROTOCOL.md` section 5) is exactly Go's 0 for "no sequence". `highest` and `reached` can be 0 before any event is stored.
- `PROTOCOL.md` section 2 says error-body sequences "are not bounded so" (W14), so changing them to `Option<Seq>` changes what a client accepts (a negative value would become malformed). That is a real conflict between W14 and decisions 18 and 25. The slice cannot settle it: it goes to the founder.
- `TIDY.md` at `f630dc8` has no "slice I2" entry about error-body sequences. Its only I2 text is item 2 of "2026-12-03, idiom review b4b35f6" (lines 191-198), which says nothing about them. The row points at nothing. Before the row is approved, the point needs a real entry for the founder.

### 2. `WireName<IdempotencyConflictReason>` cannot be decoded from anything `gotoes` offers (item 3)

The `WireName` row says decoding gives `Known` "for every name this crate knows for `T`". It gives no trait bound and no source for the names. For `HealthState` and `HealthCondition`, `gotoes` has `FromStr` (`crates/gotoes/src/health.rs:103,273`). `IdempotencyConflictReason` has only `Display` (`crates/gotoes/src/idempotency.rs:29`), and no row in area A gives it `FromStr` (`MAPPING.md:154`). The decoder must do one of two things:
- add a public `FromStr` (or `TryFrom<&str>`) to `gotoes`. That is a public item outside every approved or proposed row, in another crate's area.
- keep a private table of Go's two texts in `gotoes-protocol`. That is the copy of `REASON_SCHEMA_TYPE_DIFFERS` and `REASON_PAYLOAD_DIFFERS` that decision 12 removes, in another form.

The row must name the bound decoding uses (for example `T: FromStr`), and area A must have a row for the `gotoes` item it needs. Otherwise the slice will make one up.

### 3. The reasons given for exhaustive response types are contradicted by `PROTOCOL.md` (item 4, decision 19)

`AppendResponse` (`MAPPING.md:465`), `BatchResponse` (`:468`), `HealthResponse` and `HealthEntry` (`:469`), and `ErrorBody` (`:472`) are exhaustive, with the reason that each is "a message of protocol version 1, whose fields `PROTOCOL.md` fixes".
- `PROTOCOL.md` section 2: "A client must ignore a response field this document does not define, so that a server may add response fields." Response bodies are designed to grow within version 1. This crate has already changed the fields of `AppendResponse` once: `existing` was removed (S4, W15, open point 15). The response types are "types that will grow", which decision 19 makes `#[non_exhaustive]` by default.
- The second reason, "a server builds it with a struct literal", does not say why the set is closed. It names the use that `#[non_exhaustive]` would forbid. The idiomatic form that keeps that use is `#[non_exhaustive]` with `From<Seq> for AppendResponse`, `From<Vec<Seq>>` (or `FromIterator<Seq>`) for `BatchResponse`, and the planned `From<&gotoes::Health>` and a constructor for the health types.
- Either change the rows that way, or record a founder exception with a reason that holds against section 2.

(Outside the diff: `AppendRequest`'s row, `MAPPING.md:463`, is exhaustive and gives no reason. The §5 request row, `:466`, says "All exhaustive" for types that contain it. Decision 19 asks for a reason in that row too.)

### 4. Under the derived `PartialEq` and `Hash` of `WireName`, two values with the same wire text are unequal (item 4)

The `WireName` row says it itself: "A caller can write `Other` holding a known name; it compares unequal to `Known` and encodes the same." So `WireName::Other("ok".into()) != WireName::Known(HealthState::Ok)`, even though both encode as `"ok"`, and `HashSet<WireName<_>>` keeps both. A `HealthResponse` that a caller builds and one decoded from its own encoding then compare unequal. A public enum whose derived equality does not follow its meaning is not idiomatic. The usual forms are:
- a type with a private representation, made only through a constructor that normalises (`From<T>`, and a `From<String>`/`FromStr` that gives `Known` for a known name), with `known()` and `as_str()`-style accessors; or
- a hand-written `PartialEq`/`Hash` over the wire text.

The row records the problem but does not resolve it. That is a choice about the public API the founder should see.

### 5. Server limits: decision 13 left half applied, and the open point sent to an entry that does not exist (items 2 and 7)

- Limits row (`MAPPING.md:476`). `PROTOCOL.md` section 11 calls every limit in its table "The Rust server's defaults". Decision 13: "`gotoes-server` owns the server's default limits." The row removes `MAX_LIVE_CONNECTION` and `FRAME_WRITE_TIMEOUT` but keeps `MAX_REQUEST_BODY_BYTES`, `MAX_BATCH_EVENTS`, `MAX_QUERY_FILTERS`, `MAX_FILTER_VALUES` and `HEARTBEAT_INTERVAL`. It says "whether they move with them is in `TIDY.md`, slice I2". At `f630dc8` there is no such entry (see finding 1).
- Wait row (`:470`). The cap is "the Rust server's (section 11), which under decision 13 may move to `gotoes-server` (`TIDY.md`, slice I2)". `PROTOCOL.md` section 9 makes the default 5000 a protocol value and the cap 60000 the Rust server's. That reverses B-1's guess, which the row correctly follows. `TIDY.md` line 195 says "the lead decides that with the slice, and asks the founder if it is not clear". The row should record the decision. It must not be approved with "may move".
- `MAX_QUERY_FILTERS` (64) and `MAX_FILTER_VALUES` (100) are copies of `gotoes_authorise::ReadGrant::MAX_BRANCHES` and `ReadGrant::MAX_SELECTOR_VALUES` (`crates/gotoes-authorise/src/read_filters.rs:71,75`). `PROTOCOL.md` section 11 says "The filter limits are the Go `authorise` package's." That is the class of copy finding 47 part 1 and decision 12 remove for the marker and reason constants. The row neither removes them nor says why they stay.

Each of these goes in a real `TIDY.md` entry, or is decided in the row, before approval.

### 6. `Error::ErrorDecode` stutters (item 4, low)

The new `Error` row (`MAPPING.md:475`): `gotoes_protocol::Error::ErrorDecode(ErrorDecodeError)` repeats "Error" in the enum's name and the variant's name, as the held type does. `gotoes::Error` names its variants after what failed (`Seq`, `ParseSeq`, `ReservedKey`, `SeqRef`, `ParseHealth`; `crates/gotoes/src/error.rs:181-192`). A name like `Error::ErrorBody(..)`, or `MalformedErrorBody` for the held type, follows that pattern.

### 7. `CheckedEvent::seq_refs` hands out placeholder `start` and `end` (item 4, low)

§5 structural rules row (`MAPPING.md:467`): "Each checked reference is a `gotoes::SeqRefMarker` with `batch_index` as `usize` and `start` and `end` 0". After checking, `start` and `end` are meaningless zeros that look like a real span at offset 0. That is a sentinel. It is Go's shape: `PrepareBatchEvent` returns `[]SeqRefMarker` with zero `Start` and `End` (`internal/store/prepare_batch_event.go:21`). The cause is `gotoes::SeqRefMarker`, which slice I6 is to rework (`TIDY.md` idiom item 6, A-5 and A-6; 2026-11-29 item 9). The row should say this is a stand-in until I6, or the checked type should expose only `(marker, batch_index)`.

### 8. Smaller points in the rows (item 7, low)

- `CheckedBatch`'s `len` and `is_empty` have no signatures in the row. Every other method's signature is given.
- `ErrorDecodeError` (no public field) is listed as `#[non_exhaustive]`. On a struct with only private fields the attribute does nothing. The area A row for `gotoes::Seq` (`MAPPING.md:68`) leaves it out for that reason. This does no harm, but the two rows disagree.
- `CheckedBatch` checks only the structural rules for references. The finding rules (E7) are still to come. The name and the note "a server cannot hand the store an unchecked one" can be read as "fully checked". The row's later sentence makes the limit clear; the type's documentation should repeat it.

## Checked and found sound

- `AppendResponse::seq: Seq` and `BatchResponse::seqs: Vec<Seq>`, with the protocol's narrower `MAX_SEQUENCE` check kept, agree with decision 18 and with the area A `Seq` row (`MAPPING.md:68`). `MAX_SEQUENCE` stays `i64` because `Seq` has no `const` constructor, and the row says so.
- `TryFrom<BatchRequest> for CheckedBatch` with `Error = BatchSeqRefError` (B-3, decision 14). The wire `batch_index` stays `i64`, so a negative index is still `NotEarlier` (B-4, W17). The marker range comes from `gotoes::MIN_SEQ_REF_MARKER` and `gotoes::MAX_SEQ_REF_MARKER` (decision 12). Check order and position are unchanged from the W1 rows.
- `BatchSeqRefError`, `SeqRefProblem`, `ErrorKind` and the crate's `Error` are `#[non_exhaustive]`, as decision 19 asks. The kinds `InvalidSeqRef` and `Other` for `gotoes::StoreError` exist in `gotoes::StoreErrorKind`.
- `http::StatusCode` in `ErrorKind::status`, `ErrorKind::Unknown` and `ErrorBody::decode` (B-5, decision 23 (a)).
- `wait_timeout(Option<Duration>) -> Duration` and the `Duration` constants (B-1). The default is attributed to section 9 and the cap to section 11, as `PROTOCOL.md` says.
- The Go names cited for the two reasons, `store.IdempotencySchemaTypeReason` and `store.IdempotencyPayloadReason`, are those at `internal/store/idempotency.go:15-16` at `d9c89c7`.
- The `HealthEntry` rename (B-2) removes the clash with `gotoes::HealthReason`. `WireName` covering `state` follows `PROTOCOL.md` section 9 ("a client must accept a value it does not know"). The reason given for `WireName` being exhaustive holds.
