Commit: 59ab8b996a21b0ce4bdc5f8a806e0e0acf4d834a
Verdict: pass

Rows-first review (founder decision 24) of slice I2, `gotoes-protocol`. This is the confirm pass. The first round was at `f630dc8bb602ce81e05c01087d3f6997dfd74ce5`, with verdict fail. This pass checks each finding of that round against `git diff f630dc8 59ab8b9 -- MAPPING.md TIDY.md`, and the rows that changed for new findings. Scope: the rows of `MAPPING.md` area B, section "Events, appends and errors (slice W1)", at `59ab8b9`, and the new `TIDY.md` section "2026-12-04, slice I2". The uncommitted crate code in the working tree is not part of this pass. No gate run, as asked.

Three points stay open because they are the founder's: `TIDY.md` "2026-12-04, slice I2" items 1, 3 and 4. Each is recorded there, and the rows that depend on them say so. They hold back the approval of those rows, not this review.

## First-round findings

### 1. The sequences of `ErrorKind` stay `i64`, against decisions 18 and 25. Status: raised to the founder; the row is now accurate.

At `f630dc8` the row cited a `TIDY.md` entry that did not exist. Now:
- `TIDY.md` "2026-12-04, slice I2" item 1 states the conflict between decisions 18 and 25 and W14, and gives three choices.
- The §10 error body row (`MAPPING.md`) says the sequences stay `i64` "against decisions 18 and 25, until the founder settles the conflict with W14", and cites that item.

The slice no longer decides this itself; the founder decides. The row cannot be approved until item 1 is decided.

### 2. `WireName<IdempotencyConflictReason>` had no source of names. Status: resolved.

- The §10 table of kinds row now says how the names are read. The crate lists the two variants and compares each variant's `Display` with the text, so no Go text is copied (decision 12).
- The trait the decoding uses is crate-private, so it is not a public item and needs no row.
- `TIDY.md` "2026-12-04, slice I2" item 2 sends a `FromStr` on the `gotoes` enum to slice I6, with its own area A row.

There is one consequence the row states: a reason that `gotoes` adds later is kept as text until the list names it. See the observation under "New in this pass".

### 3. The reasons given for exhaustive response types were contradicted by `PROTOCOL.md`. Status: resolved.

- The response types are now `#[non_exhaustive]`, each with a way to build it:
  - `AppendResponse`: `From<Seq>`.
  - `BatchResponse`: `From<Vec<Seq>>`.
  - `HealthResponse`: `From<&gotoes::Health>`.
  - `HealthEntry`: `From<&gotoes::HealthReason>`.
  - `ErrorBody`: `ErrorBody::new(kind, message: impl Into<String>)`.
- Each row cites section 2 ("a server may add response fields") and the removal of `existing`.
- The request types (`AppendRequest`, `BatchRequest`, `BatchEvent`, `SeqRef`) stay exhaustive, and their rows give a reason that holds. Section 2 reads requests strictly, so a server refuses a field it does not define, and adding a field to a request is a new protocol version. `TIDY.md` item 5 records this as the lead's choice.

### 4. `WireName`'s derived equality disagreed with its wire form. Status: resolved.

`WireName<T>` is now a struct with a private field. A caller can make one only from a known value (`From<T>`); text that is not a known name comes only from decoding. So the derived `PartialEq` and `Hash` follow the wire text. The row drops `#[non_exhaustive]` because the field is private, as the `gotoes::Seq` row does.

### 5. Server limits: decision 13 was half applied, and the open point went to an entry that did not exist. Status: resolved; the remaining question is raised to the founder.

- `DEFAULT_WAIT_TIMEOUT` stays in `gotoes-protocol`, and the §9 wait row gives the reason. Section 9 makes the 5000 ms default a rule of the protocol. This is the lead's choice, which `TIDY.md` left to the lead.
- `TIDY.md` "2026-12-04, slice I2" item 3 raises the cap, the body, batch and heartbeat limits, and the copies of `gotoes_authorise::ReadGrant::MAX_BRANCHES` and `MAX_SELECTOR_VALUES`. It includes a proposal.
- The §9 wait row and the limits row now cite that item.

### 6. `Error::ErrorDecode` stuttered. Status: resolved.

The variants are now `MalformedErrorBody(ErrorDecodeError)` and `SeqRef(BatchSeqRefError)`. "No source: neither error held has one" agrees with the two held types: neither has a field that holds another error.

### 7. `CheckedEvent::seq_refs` returned placeholder `start` and `end`. Status: resolved for this slice.

The §5 structural rules row now says why `start` and `end` are 0: they are the input `find_seq_ref_markers` takes, and that function sets them. It also says `seq_refs` returns the reference type if slice I6 splits it from the located marker. The sentinel remains in `gotoes::SeqRefMarker`, which belongs to slice I6, not this one.

### 8. Smaller points. Status: resolved.

- The row now gives the signatures `len(&self) -> usize` and `is_empty(&self) -> bool`.
- `ErrorDecodeError` no longer claims `#[non_exhaustive]`, for the reason the `gotoes::Seq` row gives.
- The row says the documentation of `CheckedBatch` states that only the structural rules are checked.

## New in this pass

No new finding.

Observation, for item 2 of `TIDY.md` "2026-12-04, slice I2" (not a finding). The `WireName` row says "two names are equal exactly when their text is". For `IdempotencyConflictReason` that holds only while the crate's list of variants is complete. The enum is `#[non_exhaustive]`. If `gotoes` adds a variant and the list is not updated, the new variant made with `From` and the same text decoded would encode the same but compare unequal. The row already says that such a reason "is kept as text until the list names it". The `FromStr` that item 2 sends to slice I6 removes the gap. Until then, adding a reason in `gotoes` should come with the list's update.

Also recorded, not a finding: `TIDY.md` item 4 sends the founder a difference from Go not covered before. `-0` in a request's `marker` or `batch_index` is refused as malformed, where Go reads 0. This is unchanged behaviour from slice W1.
