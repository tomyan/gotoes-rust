Commit: 60503354799e588a2e83256907327ae29b97a2a8
Verdict: fail

Eighth cold review, at 6050335: a first review of the library change in
841bd25 (`ObjectOnly`, the hand-written serde traits) and of the factory
change in 6050335. I passed f5de904.

The library change is correct and I have no finding against it. The verdict
is fail on one finding, P1: two sentences added to `FACTORY.md` say the new
structure rule makes every public item a named line in `lib.rs`, and three
ways of making an item public without such a line were observed to pass the
whole gate.

## What was checked, and how

- `scripts/check full` at 6050335: exit 0, 92 tests. `scripts/commit-check`:
  exit 0. `scripts/mutation-gate` in a scratch clone: exit 0, "82 mutants
  tested in 86s: 70 caught, 12 unviable".
- `git diff f5de904 6050335` is empty for `golden/`, `filter.rs`,
  `query_options.rs`, `rfc3339.rs`, the manifests and every script but
  `structure-check`.
- 44 decodes were run in a scratch clone through `from_str`, `from_value`,
  `from_slice` and `from_reader`; the array cases were also given to Go
  (go1.24.7, `event.Event[json.RawMessage]`).
- The new structure rule was tried with six edits in a scratch clone; for
  the three that passed, `scripts/check full` was run with an integration
  test that reaches the unlisted item as `gotoes::...`. "Observed" below
  means that.
- Nothing in `/home/user/gotoes-rust` was changed except this file.

## Open finding

### P1. The new rule does not make each public item a named line in `lib.rs` (observed; `FACTORY.md:36` and `:100` say it does)

`FACTORY.md:36`: "A `lib.rs` has no public module and no glob re-export, so
each public item is a named line there." `FACTORY.md:100`: "An item made
public is a new `pub use` line in `lib.rs`, which the structure check
forces".

`scripts/structure-check:39-42` refuses a line of `lib.rs` that starts
`pub mod`, and a line that holds both `pub use` and `*`. Each of these
passed `scripts/check full` (exit 0, 93 tests, the added test reading the
item from outside the crate):

1. A module re-exported by name. `filter.rs` gains
   `pub mod widened { pub const UNLISTED: u8 = 1; }` and `lib.rs` reads
   `pub use filter::{Filter, OWNER_WILDCARD, matches_filters, widened};`.
   `gotoes::widened::UNLISTED` is public. The crate now has a public module,
   and everything public inside it, present and future, has no line in
   `lib.rs`.
2. A glob on its own line. With `#[rustfmt::skip]` on the item:

       pub use filter::{
           Filter, OWNER_WILDCARD, matches_filters,
           widened::*,
       };

   `gotoes::UNLISTED` is public. The `*` is not on the line that holds
   `pub use`. Without `rustfmt::skip` the same thing happens once the list is
   long enough for rustfmt to break it.
3. `#[macro_export]` on a `macro_rules!` in a private module:
   `gotoes::unlisted!()` is public with no line in `lib.rs` at all.

The first two sentences are therefore untrue as written. Refused, as the
rule intends (observed): `pub mod filter;` in `lib.rs`, and
`pub use filter::*;` on one line; `pub(crate) mod` passes, as it should.

A search of the text cannot settle what is public, as with `allow`. Say what
the check does (it refuses those two lines in `lib.rs`), list the three
forms under "What is not checked by a machine", and leave the claim to the
API snapshot that paragraph already names as the next addition. I read for
it at this commit: `lib.rs:11-13` are the only `pub use` lines, and there is
no `pub mod` and no `#[macro_export]` anywhere under `crates/`.

## First review: 841bd25

### How it works

Each of `Event`, `EventMetadata`, `Origin` and `ErasureConfig` keeps its
derive, with `#[serde(remote = "Self")]`, which makes the derive write
inherent `serialize` and `deserialize` functions and not the trait
implementations. The traits are then written by hand (`event.rs:102-134`):
`Serialize` calls the derived function unchanged; `Deserialize` calls the
derived function with the deserializer wrapped in `ObjectOnly`
(`object_only.rs:10-33`), whose `deserialize_struct` calls the inner
`deserialize_map`.

### Encoding

Unchanged. The hand-written `Serialize` passes `self` and the serializer
straight to the function the derive wrote from the same attributes as before
(`event.rs:106-110, 124-128`); an inherent function is chosen over the trait
method of the same name, so the call does not recurse. Observed: an event
decoded and encoded again equals its input byte for byte, and the 16 golden
cases still pass.

### Decoding an object: as before

Observed, each the same result as at f5de904:

- absent `owner`: "missing field `owner`"; absent `data` refused for raw
  and `Option` payloads; absent `erasure` and `agent` accepted;
- `null` for `owner` and for `erasure` refused; `null` data for an `Option`
  payload gives `None`;
- a field twice: "duplicate field `seq`"; a field the type lacks: ignored;
  `"Seq"`: "missing field `seq`";
- the raw payload kept byte for byte, with white space and as an array
  (`[1,2.50]`); a borrowed `&RawValue` payload; a typed payload;
- through `from_str`, `from_slice`, `from_reader` and `from_value`, the last
  with raw and typed payloads.

### An array is refused at every level

Observed through `from_str` and through `from_value`, each "invalid type:
sequence, expected struct ...": the event, `metadata`, `erasure` (with one
element and empty), `origin` (with two elements and one); and
`EventMetadata`, `Origin` and `ErasureConfig` decoded alone. Go refuses the
same five ("cannot unmarshal array into ..."). A string or a number for a
struct is refused by both, as before. Tested at `event/tests.rs:365` on.

### Forwarding every other method to `deserialize_any`

It cannot change what these types do. The derived `deserialize` function of
a struct makes exactly one call on the deserializer it is given,
`deserialize_struct`; that is the method `ObjectOnly` overrides. The wrapper
is consumed by that call. The fields are then decoded from the inner
deserializer's own map access, which is not wrapped, so `data`, the raw
payload, the times and the strings see the deserializer they saw before, and
each nested struct wraps for itself in its own `Deserialize`. The forwarded
methods are reachable only if a derived struct decoder called something
other than `deserialize_struct`, which it does not.

For a JSON deserializer `deserialize_map` and `deserialize_struct` differ
only in that the second also takes an array, which is the point. Callers
that buffer still work (observed): a `#[serde(flatten)]` field of `Origin`,
an internally tagged enum holding `Origin`, an untagged enum (an object
selects the `EventMetadata` arm, an array no longer does), `Vec<Origin>`,
and `Option<Origin>` from `null`.

One consequence, not a finding because the crate's contract is its JSON
form: in a format that is not self-describing, encoding still writes a
struct and decoding now reads a map, so a round trip through such a format
would not hold. Nothing claims it does.

### Records

- `MAPPING.md:20`, "decoding a JSON array where an object is expected:
  refused. As Go's decoder does": true, observed on both sides.
- No public item added or changed: `lib.rs:11-13` are as before, and
  `object_only` is a private module with `pub(crate)` items. The four types
  implement the same traits as before. No `#[expect]` added.
- `object_only.rs:1-5` and `event.rs:102-103` say what the code does.

## The other changed statements

- `FACTORY.md`, "Raising a limit", the entry of 2026-11-29: true of this
  commit. `.claude/agents/test-adversary.md` now excepts a variant whose only
  fault is a bound beyond every tested size, provided a test covers a range
  of sizes, which is what the entry says. The adversary report at f5de904 is
  headed "seventh round" and proposes that such a bound should not count.
  The change is recorded with its date and reason, as the section requires.
- `FACTORY.md:100`, the rest of the sentence ("a public field or method added
  to a type that is already public is not such a line"; the snapshot "would
  catch both"): true.

## Standing, unchanged

Known limits recorded in `FACTORY.md` ("What is not checked by a machine")
and the differences from Go recorded as proposed rows in `MAPPING.md`, which
await the founder's approval. None is a finding.
