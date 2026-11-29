Commit: f2f778f8a21eac56a3cbd977b380a38ee8a4b603
Verdict: fail

# Cold review of slice W2

Reviewed `git diff 70acd17f9dfe228262cb94f9247f354d32679c90 f2f778f8a21eac56a3cbd977b380a38ee8a4b603`.
Reference: `PROTOCOL.md` of gotoes-meta at `2cb2da4`, sections 2, 6 and 7, and
Go at `9bdd029` (`internal/store/store.go`, `query_options.go`,
`filter_match.go`) for what filters and options mean.

Gate: `scripts/check full` run by me on the reviewed commit with a clean tree:
exit code 0, 183 tests passed.

How the findings were checked: a scratch crate outside the repository, built
against the two crates at this commit, called the public functions with the
inputs quoted below; the outputs quoted are what it printed. Go's reading of a
number was checked with `encoding/json` on the Go toolchain of the machine.

The verdict is fail because of findings 1 and 2 (behaviour that contradicts a
statement in `MAPPING.md`) and findings 3 and 4 (behaviour decided in the
slice, and surface built without approval). Findings 5 to 9 are smaller.

## Findings that change behaviour or the truth of a statement

### 1. A field written twice inside an error body is accepted and the last value kept

`crates/gotoes-protocol/src/line.rs:43-54` (`LineErrorBody`, `#[serde(flatten)]
pub fields: Map<String, Value>`).

    {"error":{"kind":"a","message":"b","sequence":1,"sequence":2}}
      => Ok(Error(LineErrorBody { kind: "a", message: "b", fields: {"sequence": Number(2)} }))
    {"error":{"kind":"a","message":"b","x":{"y":1,"y":2}}}
      => Ok(Error(LineErrorBody { kind: "a", message: "b", fields: {"x": Object {"y": Number(2)}} }))

`kind` or `message` twice is refused; any other field twice is not. The
flattened fields are collected into a `serde_json::Map`, whose insert replaces.

This contradicts `MAPPING.md`, the `QueryLine` row ("Decoding refuses an
object without exactly one of the three, `{"done": false}`, another field, and
a field written twice") and founder finding 7 in the same file ("A field
written twice. ... Built: refused, naming the field"). It is also input
accepted without being recognised: a client reading
`idempotency_conflict` with `sequence` written twice gets one of the two
values and no error. The tests cover only `kind twice` and `message twice`
(`src/line/tests.rs:222-226`), which is why the gate is green.

### 2. `-0` is refused for every integer option, as a floating point number

`crates/gotoes-protocol/src/query/decode.rs:34-44` (`WireOptions`: `i64`,
`u64`, `u32` fields read by `serde_json`).

    {"options":{"since_sequence":-0}}
      => Err(InvalidRequest("invalid type: floating point `-0.0`, expected i64 at line 1 column 31"))
    {"options":{"to_sequence":-0}}      => same, "expected i64"
    {"options":{"from_interval_ms":-0}} => same, "expected u64"
    {"options":{"latest_n":-0}}         => same, "expected u32"

`-0` is a JSON number holding an integer, with no fraction and no exponent.
`MAPPING.md` (the `decode_query` row) and the documentation of `decode_query`
(`src/query.rs:150-155`) say an integer is refused when it is "a number with a
fraction or an exponent"; this one has neither. Founder finding 2 in
`MAPPING.md` gives the reason for refusing `100.0` and `1e2` as "as Go's
decoder refuses them for an `int64`". Go's decoder accepts `-0` for an
`int64` (checked: `json.Unmarshal([]byte(`{"a":-0}`), &v)` with `A *int64`
returns no error and 0, and refuses `1.0`). So the behaviour differs from the
rule the slice states and from the Go decoder it names, and the message
tells the caller it sent a floating point number. For `from_interval_ms` the
message also differs from the "negative `from_interval_ms`" refusal the row
lists. No test has `-0`.

### 3. The slice settles seventeen open points of the specification itself (review item 2)

`MAPPING.md`, "Findings for the founder (`PROTOCOL.md` at `2cb2da4`)", points
1 to 17: each records a place the document leaves open and then says
"Built:" with a choice. `CLAUDE.md`: "Where Go leaves a behaviour open, or
looks wrong, stop and report it; do not settle it in Rust." `PLAN.md`
section 3: "Rust decides no behaviour." Reporting them is right; building a
choice for each is the part that is not the port's to do. The ones that are
behaviour a client or server can observe:

- Point 1, `src/utc_time.rs:28-37`: `from_time` with an offset
  (`+01:00`, `+00:00`) or a tenth fraction digit is refused. Go's decoder
  accepts all three, and section 2 does not say a server refuses them.
- Point 2, `src/query/decode.rs:35,41,43`: the three sequence options take
  any 64-bit integer, including 0, negatives and values above 2^53 − 1, where
  section 2 says "integers from 1" and caps issued sequences at 2^53 − 1.
- Point 3, `src/query/decode.rs:112-120` and `src/query/encode.rs:47-54`:
  `latest_n` outside 1 to 100 is `invalid_request` with a message worded in
  the slice, and `encode_query` refuses it. Go's `ValidateQueryOptions`
  (`internal/store/query_options.go:19-50`) does not check `LatestN`; the
  `MAPPING.md` row under slice A4 ("`LatestN` comment 'max 100'", status
  "not yet mapped") says this is to be settled with the stores. The slice
  settles it for the wire while that row is open, so a remote and an embedded
  query differ.
- Point 4, `src/query/decode.rs:37`: a negative `from_interval_ms` is
  `invalid_request`; any `u64` of milliseconds is accepted, which Go's
  `time.Duration` cannot hold above about 9.2e12 ms.
- Point 5, `src/query/decode.rs:18-19,67-72`: `filters` and `options` are
  optional when read.
- Point 6: empty strings are accepted everywhere (`aggregate_type: ""`
  decodes to `Some("")`, checked).
- Point 7: a field written twice is refused (Go takes the last).
- Point 8: a body that is `null`, and `null` as a list element, are refused.
- Point 9, `src/parameter.rs:60`: `+` in the parameter is read as a space,
  while the encoder writes `%20`.
- Point 12, `src/line.rs:65-73`: `to_line` refuses an event whose stored
  payload holds a line feed, so such an event cannot be sent on the
  historical route at all.
- Point 13, `src/line.rs:89-108`: response lines are decoded strictly
  (`{"done":false}` and unknown fields refused), where section 2's rule is for
  request bodies only.
- Point 14, `src/query.rs:164-169`: `from_primary` and `at_least_sequence` on
  a live query are `invalid_query_options`; section 7 names no kind.

In addition, `PROTOCOL.md` section 12 point 7 ("Unknown request fields are
refused") is listed by the document itself among the points where "each needs
a decision before it is built" (line 3 and section 12). The slice builds it
(`deny_unknown_fields`, `src/query/decode.rs:16,23,33`) and neither the
commit message nor `MAPPING.md` records that decision as taken.

One choice is not in the list of seventeen: a response line treats `null` as
absent, so `{"done":true,"event":null,"error":null}` decodes to `Done`
(`src/line.rs:88-95`, checked). Section 2's `null` rule is stated for a
server reading a request.

### 4. The public surface is built without approved rows, on a specification that is not agreed (review item 3)

Every one of the eleven built rows in `MAPPING.md` "Query and stream requests
(slice W2)" has the status "proposed, pending agreement of PROTOCOL.md". None
is approved. `CLAUDE.md`: "Public surface is approved before it is built ...
Anything outside the approved rows stops and goes to the founder." `PLAN.md`
section 7, phase B: "Needs the protocol specification agreed"; section 5: "It
is agreed with the founder before the server slices start." The commit
message says the document "is a proposal the founder has not agreed".

The status itself is not one of the three `MAPPING.md` defines at its head.
"proposed" there means "built on the founder's instruction of 2026-11-29 to
start the port"; nothing in the repository shows that instruction covering
area B, whose prerequisite `PLAN.md` states separately. If the founder has
given such an instruction, it should be recorded where the status is defined;
as the files stand, the thirteen public names of
`crates/gotoes-protocol/public-items.txt` are outside the approved rows.

The thirteen names, their signatures, their derives and the variants and
fields of the four types do match what the proposed rows say; I found no
public item that differs from its row or is missing from it.

Also: `FACTORY.md` says "Each slice has an ID from `PLAN.md`". `PLAN.md` has
no `W2` (or `W1`); the nearest is phase B item 1.

## Smaller findings

### 5. The `from_time` refusal message says something false for some inputs

`src/query/decode.rs:104-110`: every refused time gets "options.from_time
must be an RFC 3339 time in UTC ending Z; it is ...". For
`2026-11-29T10:15:30.1234567890Z` (ten fraction digits) and
`2016-12-31T23:59:60Z` (a 60th second) the text is an RFC 3339 time in UTC
ending `Z`, and it is refused for another reason. The `# Errors` section of
`decode_query` (`src/query.rs:155`) leaves out both reasons too; `MAPPING.md`
states the nine-digit limit and not the 60th second.

### 6. `decode_query`'s documentation of the null rule is wider than the code

`src/query.rs:145-146`: "A field whose value is `null` is read as absent."
True for the fields of the three objects. `null` for the body, for an element
of `filters` and for an element of a list is refused (checked;
`MAPPING.md` finding 8 says so). The sentence does not say which.

### 7. `QueryLine`'s documentation and the `null` case

`src/line.rs:24-26`: "Decoding refuses an object that does not hold exactly
one of the three". `{"done":true,"event":null,"error":null}` holds all three
names and is accepted (see finding 3, last paragraph).

### 8. `golden/protocol_query_examples.json` is not what `FACTORY.md` says `golden/` holds

`FACTORY.md`, Records: "`golden/`: files generated from the Go code, with the
Go commit in `golden/SOURCE`. `scripts/gen-golden` regenerates them." The new
file is copied by hand from `PROTOCOL.md` (its own `note` says so), is not
written by `scripts/gen-golden`, and `golden/SOURCE` names only
`gotoesdev/gotoes`. The file is honest about itself; the record in
`FACTORY.md` is now untrue and was not changed. I checked the one derived
value in it: the `parameter` equals Python's
`urllib.parse.quote(json.dumps(json, sort_keys=True, separators=(',',':')), safe='')`.

### 9. `to_line`'s message names one cause

`src/line.rs:67-70`: the message says "the event's payload has one". I found
no other way for the text to hold a line feed (strings are escaped: a `kind`
of `"k\n"` encodes on one line, checked), so the statement holds today; it
would stop holding if another raw value were added to a line. No change asked.

## Checked and found as stated

- Filter meaning against `internal/store/filter_match.go:30-36` and
  `store.go:82-88`: an absent `owners`, `schema_types`, `aggregate_ids`
  decodes to an empty list, an absent `namespace` to `""`, an absent
  `aggregate_type` to `None`, and `aggregate_type: ""` to `Some("")`, which
  are the values `MatchesFilter` distinguishes. The encoder leaves out exactly
  the values that decode back to themselves.
- Option meaning against `store.go:27-79`: the nine wire fields map to the
  nine Go fields of the table in section 6; `Stream` comes from the route;
  `DisableNotifications` has no wire form, as `MAPPING.md` leaves it out.
- Validation against `query_options.go:19-50`: start selector with
  `latest_n` refused; `from_interval_ms: 0` counts as a start selector, as a
  non-nil `FromInterval` does in Go; `from_now: false` does not; on a live
  query `from_primary: true` and any `at_least_sequence` are refused with
  Go's order (`at_least_sequence: -1` live gives the live refusal, not the
  negative one).
- A shape refusal is reported before validation
  (`{"at_least_sequence":-1,"latest_n":101}` gives `invalid_request`), as the
  `QueryDecodeError` row says.
- Refused, as the rows say: unknown field at each level (named), `stream` in
  either object, a field of another case, a duplicate field of the three
  query objects (including `null` then a value), an array for an object,
  trailing text, a byte order mark, a lone surrogate escape, `1.0`, an `i64`
  above its range, a `u64` above its range.
- Times: `.5Z` round trips without trailing zeros; year 0000 is accepted;
  `+00:00`, 30 February, hour 24, an empty fraction and the empty string are
  refused; encoding converts to UTC and refuses a UTC year outside 0 to 9999
  on both sides.
- `encode_query` refuses in the order of the variants, writes `filters` and
  `options` always, omits `stream`.
- Parameter: the encoder's output decodes to its input; `%zz`, a `%` with one
  digit, `%+1` and `%ff` are refused; raw non-ASCII text passes through.
- No `#[expect]`, `#[allow]`, ignored test, sleep or wait in the diff. The
  `unwrap_or_default` and `unwrap_or(false)` calls in `src/query/decode.rs`
  turn an absent field into the "not set" value, which is the meaning
  section 2 gives absence; they hide no failure.
- The manifest note in `MAPPING.md` holds: `deny.toml` line 9 is
  `wildcards = "deny"`.
- The constants in `src/stream.rs` are the numbers of section 7.
