Commit: fa2e6d4248c5985cc4daf8c26679d51d3e364255
Verdict: fail

# Cold review of slice W2, confirm pass

Reviewed `git diff 70acd17f9dfe228262cb94f9247f354d32679c90 fa2e6d4248c5985cc4daf8c26679d51d3e364255`,
and the change since the first report (`f2f778f8a21eac56a3cbd977b380a38ee8a4b603`).
Reference: `PROTOCOL.md` of gotoes-meta at `2cb2da4`, sections 2, 6 and 7, and
Go at `9bdd029` (`internal/store/store.go`, `query_options.go`,
`filter_match.go`) for what filters and options mean.

The hash: I was asked to review `fa2e6d480a6ffaf1c9d7c64e4b1cb0a8a1fd9c03`.
The repository has no such object. `git rev-parse fa2e6d4` prints
`fa2e6d4248c5985cc4daf8c26679d51d3e364255`, whose subject is
"slice(W2): refusals name the field; a response line is one field and never
null; no field twice in an error body" and whose ancestors include the base
and `f2f778f`. That is the commit reviewed.

Gate: `scripts/check full` run by me in a detached worktree of that commit,
with a clean tree and its own target directory: exit code 0, 191 tests passed.

How the findings were checked: a scratch crate outside the repository, built
against the two crates of the worktree, called the public functions with the
inputs quoted below; the outputs quoted are what it printed. Go's reading of
`-0` was checked with `encoding/json` in the first pass and not run again.

The verdict is fail because of findings 3 and 4, which the new commit answers
in the records and not in substance: the public surface is still outside the
approved rows, and the open points are still settled in the slice. What stands
between this commit and a pass is not code. It is whether the founder, and not
the lead, has allowed area B to be built before its rows and its
specification are agreed. Every code finding of the first report is fixed, and
I found no new behaviour finding in the code.

## The findings of the first report, against this commit

### 1. A field written twice inside an error body: fixed

`crates/gotoes-protocol/src/line.rs:164-185` and `src/strict_value.rs`.

    {"error":{"kind":"a","message":"b","sequence":1,"sequence":2}}        => duplicate field `sequence`
    {"error":{"kind":"a","message":"b","x":{"y":1,"y":2}}}                => duplicate field `y`
    {"error":{"kind":"a","message":"b","x":[{"y":1,"y":2}]}}              => duplicate field `y`
    {"error":{"kind":"a","message":"b","x":[[{"z":{"y":null,"y":2}}]]}}   => duplicate field `y`
    {"error":{"kind":"a","kind":"a","message":"b"}}                       => duplicate field `kind`

The `QueryLine` and `LineErrorBody` rows of `MAPPING.md` and the type's
documentation now say what the code does.

### 2. `-0` refused for an integer option: the statements are fixed, the behaviour is not

    {"options":{"since_sequence":-0}}   => options: since_sequence: invalid type: floating point `-0.0`, expected i64 ...
    {"options":{"from_interval_ms":-0}} => options: from_interval_ms: invalid type: floating point `-0.0`, expected u64 ...

`MAPPING.md` (the `decode_query` row and founder point 2) and the
documentation of `decode_query` (`src/query.rs:155-156`) now state that `-0`
is refused and that Go's decoder accepts it. No statement is false any
longer. The behaviour is unchanged: section 2 says a sequence is "a JSON
number holding an integer" and a duration is "integer milliseconds", `-0` is
both, and it is refused with a message that tells the caller it sent a
floating point number. The reason recorded is the JSON reader in use, not a
reading of the document. It is one more point of finding 3.

### 3. The slice settles the open points of the specification itself: stands

No built choice was withdrawn. The list in `MAPPING.md` has grown from 17
points to 21: the three I named that were missing are now listed (17, `null`
in a response line; 19, unknown request fields, which `PROTOCOL.md` section
12 point 7 lists as needing a decision before it is built), with 18 (shape
before options) and 20 (the wording of refusals). So the reporting is now
complete as far as I can find, and each point still ends "Built:".

What changed is the ground given for building. `MAPPING.md`, area B, now
says: "The rows were built on the lead's instruction of 2026-11-29 to the
protocol sessions: implement the proposal as written, choose the most literal
reading where it or Go leaves something open, and list each such choice for
the founder. That instruction stands in for the rule to stop and report, for
this area only". `PLAN.md` (the paragraph added after phase B, item 5) says
the same.

Why I do not take that as clearing the finding:

- The rule set aside is `CLAUDE.md`'s: "Where Go leaves a behaviour open, or
  looks wrong, stop and report it; do not settle it in Rust." `CLAUDE.md` is
  unchanged at this commit and has no exception for an area.
- The exception is written by the slice under review, into `MAPPING.md` and
  `PLAN.md`, and it names the lead, not the founder. `PLAN.md` treats the two
  as different ("Lead: the protocol specification, for agreement"), and
  `MAPPING.md` itself separates "the founder's instruction of 2026-11-29 to
  start the port" from "the lead's instruction". Nothing in the repository
  shows the founder agreeing that the lead may suspend the rule.
- `PROTOCOL.md`, line 3, says of its section 12 points: "each needs a
  decision before it is built". Point 7 of that section is built here.

Two of the built choices go beyond "the most literal reading", which is what
the recorded instruction asks for:

- `-0` (finding 2 above): refused because of the reader, where the literal
  reading accepts it.
- Point 17 with point 13, `src/line.rs:106-120`: section 2's `null` rule and
  its undefined-field rule are written for a server reading a request; the
  slice applies the second to response lines and the opposite of the first.
  Both are recorded; neither is what the document says, because the document
  says nothing for a client reading a line.

### 4. The public surface is built without approved rows: stands

All eleven rows still read "proposed, pending agreement of PROTOCOL.md".
`MAPPING.md` now defines that status and says outright "no row here is
approved". `PLAN.md` now has the slice `W2`, which answers the last
paragraph of the first finding 4. The record is now true and complete. The
state it records is the one `CLAUDE.md` forbids: "A public item must match
its row in `MAPPING.md`. Anything outside the approved rows stops and goes to
the founder", and `PLAN.md` phase B still reads "Needs the protocol
specification agreed". The ground is the same lead's instruction as in
finding 3, with the same gap.

For comparison: area A's rows are "proposed" on the founder's own instruction
to start the port, and slice A4 passed cold review in that state. Area B has
no founder's instruction behind it in the files. A line in the repository
from the founder (not written by a slice) that area B may be built on
proposed rows ahead of the agreement would clear findings 3 and 4 as far as
this review is concerned; the choices would then be the founder's list to
work through, as area A's are.

The thirteen public names of `crates/gotoes-protocol/public-items.txt` are
unchanged by this commit. `LineErrorBody`'s `Deserialize` went from derived
to written by hand and `QueryLine`'s likewise; the traits implemented, the
derives the rows state, the variants and the fields are the same. I found no
public item that differs from its row or is missing from it.

### 5. The `from_time` refusal message: mostly fixed

`src/query/decode.rs:137-143`: the message is now "options: from_time: must
be an RFC 3339 time in UTC: a date and time that exist, at most nine fraction
digits, ending Z; it is ...". Ten fraction digits and an offset are now
covered. Two inputs are still refused with a text that does not describe
them:

    "2016-12-31T23:59:60Z"   a leap second that RFC 3339 allows and that did exist
    "2026-11-29t10:15:30Z"   lower-case t, which RFC 3339 allows

The documentation of `decode_query` (`src/query.rs:157-159`) and the
`MAPPING.md` row now name the 60th second; neither names the lower-case `t`,
which only the private `utc_time::parse` documents (`src/utc_time.rs:25-27`).
Small.

### 6. `decode_query`'s documentation of the null rule: fixed

`src/query.rs:145-148` now says the rule holds for fields only, and that
`null` as the text, as an element of `filters` and as an element of a list
of strings is refused. Checked: `{"options":null}` and `{"filters":null}`
decode; `null`, `{"filters":[null]}` and `{"filters":[{"owners":[null]}]}`
are refused.

### 7. `QueryLine`'s documentation and the `null` case: fixed

`src/line.rs:27-30` and the code agree:

    {"done":true,"event":null}                => refused (invalid type: null, expected struct Event)
    {"done":true,"event":null,"error":null}   => refused
    {"done":null}, {"event":null}, {"error":null} => refused
    {"done":true,"done":true}                 => a line holds exactly one field ...
    {"done":true,"error":{...}}               => a line holds exactly one field ...
    {}                                        => a line holds exactly one field ...
    {"done":true,"x":1}                       => unknown field `x`

### 8. `golden/protocol_query_examples.json` and `FACTORY.md`: fixed

`FACTORY.md`, Records, now says the file is copied by hand and names its
source commit inside itself.

### 9. `to_line`'s message names one cause: unchanged, no change was asked

`src/line.rs:73-77`. Still true: an error body whose `kind` is `"k\n\r"`
encodes on one line (checked), so the payload is the only way in.

## New in this commit

### 10. "The rest of the text is `serde_json`'s" is not true for two refusals (small)

`MAPPING.md`, the `decode_query` row: "A refusal of a field's value begins
with the names of the fields down to it (`options: since_sequence: ...`); the
rest of the text is `serde_json`'s." Founder point 20 says "The rest of each
message is `serde_json`'s wording". For `latest_n` outside 1 to 100 and for a
refused `from_time` the rest is worded in the slice
(`src/query/decode.rs:140` and `:150`), as founder point 3 itself says
("with a message worded here"). The first half of the sentence holds for
every refusal I tried, including syntax errors inside a field
(`{"options":{"from_now":tru}}` gives `options: from_now: expected ident`).

### 11. Founder point 12 names the line feed only (small)

`MAPPING.md`, point 12, puts to the founder a payload "holding a line feed".
`to_line` also refuses a lone carriage return between tokens
(`src/line.rs:73`; `{"a":\r1}` is refused, checked), and did at `f2f778f`.
The `QueryLine` row and the documentation say so; the point for the founder
does not, and a carriage return is not a line end in the newline-delimited
response of section 6, so it is a separate choice.

### 12. For the lead, not against this slice: an undefined field inside an event is accepted

    {"event":{"metadata":{...},"data":{"a":1},"zzz":2}}   => Ok(Event ...), `zzz` dropped

The line object refuses an undefined field (point 13); the event object
inside it does not. That is `gotoes::Event`'s decoding, from area A, and this
slice neither changes it nor states otherwise. It means the strictness point
13 describes stops at the line's own fields.

## Checked and found as stated

- The field path: wrong types, unknown fields and duplicates at the top, in a
  filter and in options begin with `filters: <field>: ` or
  `options: <field>: `; a refusal at the top has no prefix. A duplicate is
  refused whether the first value was `null` or not
  (`{"options":{"from_now":null,"from_now":true}}`).
- The macro `wire_object!` (`src/query/decode.rs:19-62`) reads an object
  only: an array, a string, a number and `null` are refused for the query, a
  filter and the options, each with its own expected text.
- Shape before options: `{"options":{"since_sequence":1,"from_now":true,"latest_n":0}}`
  is `invalid_request`; without `latest_n` it is `invalid_query_options`,
  "start selectors cannot be combined".
- Live queries: `from_primary: true` and `at_least_sequence: -1` are refused
  with the store's messages on the stream route; `from_interval_ms: 0` counts
  as a start selector, as a non-nil `FromInterval` does in
  `query_options.go`.
- The strict value: a `null` field of an error body is kept and written back;
  a number above `u64` is kept as a 64-bit float, which is what
  `serde_json::Value` does and what `fields` held before this commit.
- An event with `seq` or `data` written twice is refused; a payload with a
  field twice is kept byte for byte, which section 8 asks for.
- `to_line`: a payload with a line feed or carriage return between tokens is
  refused; one with `\n` and `\r` as escapes in a string, with a space
  between tokens, or with white space around the whole payload encodes.
- Encode, parameter and decode round trip a filter holding a space, a `+`
  and `aggregate_type: ""`; `%zz`, `%f` and `%ff` are refused.
- No `#[expect]`, `#[allow]`, ignored test, sleep or wait in the diff.
- `TIDY.md` no longer lists `object_only.rs`, and the file is gone.
