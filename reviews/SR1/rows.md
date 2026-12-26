Commit: 707a1eb9e1951f0b5a02601bd282300ef0cd46a5
Verdict: fail

Rows-first review (founder decision 24) of the section "Shared query rules
for stores (slice SR1)" in `MAPPING.md` (lines 249-259 at 707a1eb). Base
d7b0ab9. The behaviour to keep is the memory store's code at that commit:
`crates/gotoes-memorystore/src/selection.rs`, `latest_schema.rs`,
`visibility.rs`, `window.rs`, `live/cursor.rs`, `query.rs`, `live.rs`. I
compared it with Go at d9c89c7 (`memorystore/store.go` 142, 195, 228-255).

## What I checked and found consistent

- `Selection::accepts`, as the row describes it, matches
  `selection.rs:81-101` with `visibility.rs:37-42`: not expired, not above
  `to_seq`, then the rule for each start. `LatestOfSchemaType` matches
  `latest_schema.rs:57-69`.
- The boundary read in `Selection::new` (newest first, stop at the first
  match for each filter, events above `to_seq` and expired events left
  out) matches `latest_schema.rs:23-53`. It gives the same sequence as Go's
  forward scan that keeps the last match.
- `position` matches `live/cursor.rs:15-33`. `start_after` matches
  `live/cursor.rs:41-67` and Go's `cursorBeforeLatestN`
  (`store.go:240-255`): the stored event before the first of the last n
  selected, `None` when n or fewer are selected. For `Now` it is `highest`,
  and otherwise `None`. Stopping at n + 1 selected events is enough to
  answer, because the stored event before the n-th newest selected is the
  next one read.
- `window` matches `window.rs:43-57` and `query.rs:80-83`: the last n
  selected, then the oldest `limit` of them, `Empty` when none.
- `From<Vec<Filter>>` matches `Selection::filters_only`
  (`selection.rs:72-78`, used at `traits.rs:161`). The error matches: the
  operation is `this start`, and an unresolved `Interval` is refused
  (`selection.rs:61-63`).
- Putting it in a module of `gotoes` rather than at the crate root is
  justified in the row. Struct fields are private, so `#[non_exhaustive]`
  is not needed. Five arguments is within `clippy.toml`'s limit.

## Findings

1. **Read failures go through a side channel (items 4 and 5).** The
   section's preamble decides that a store whose read can fail passes an
   iterator that stops at the first failure (`map_while`), and checks for
   that failure after the call. The rules then return an answer computed
   over a truncated table, and it looks valid:
   - a filter with no boundary selects from the beginning
     (`LatestOfSchemaType`);
   - a `LatestN` start gets a short window, a wrong `position` and a
     `start_after` of `None`.

   Whether this is caught depends on each store remembering to check a
   variable that the type system does not tie to the result. The SQLite
   store is the stated reason for the slice, and its reads can fail, so
   this is the main use, not an edge case. The idiomatic form is a fallible
   iterator:
   - take `newest_first: impl IntoIterator<Item = Result<E, X>>`;
   - return `Result<Self, X>`, with `X: From<NotSupported>` for
     `Selection::new`;
   - the memory store passes `Ok` items with `X = Error` or `Infallible`.

   This changes both constructors' signatures.

2. **`Event::is_expired` and the rule bounds read only metadata but take
   the whole event (item 4).** The row itself says `is_expired` "reads only
   the metadata", but it puts the method on `impl<T> Event<T>`. Nothing in
   `Event` at 707a1eb has methods yet, while `EventMetadata` already does
   (`event/builder.rs:9`).

   The PostgreSQL store's copy of this rule works on metadata:
   `crates/gotoes-postgres/src/query_match.rs:90-96`, `expired_at(metadata:
   &EventMetadata, now)`. It cannot call a method on `Event`, so the rule
   stays duplicated.

   Put the method on `EventMetadata` (or `ErasureConfig`). In the same way:
   - `Selection::accepts(&self, event: &Event, ..)` reads only
     `event.metadata`;
   - `E: Borrow<Event>` ties both constructors to
     `Event<Box<RawValue>>`, although they read only `seq`, `created` and
     the filter keys.

   Taking `&EventMetadata`, with a bound such as `E: AsRef<EventMetadata>`
   or `Borrow`, would let a store judge a row without decoding its data.
   This would be a design choice for the founder, but the current shape
   asks for more than the rules use.

3. **`ResolvedStart::new` takes `options` again beside the `selection` built
   from them (items 2 and 4).** `Selection::new` already took
   `&QueryOptions` and keeps its `to_seq` and start rule. `ResolvedStart::new`
   then reads `options.start` and `options.limit` from a second argument.
   Nothing ties the two together.

   A caller can pass the unresolved options (an `Interval` start) or
   options with a different `LatestN` or `to_seq`, and the row does not say
   what then happens. The store has to keep the two arguments in step, and
   the result in that case is left undefined.

   Let the selection keep what the start needs (the start and the limit),
   and resolve from it alone. For example:
   - `ResolvedStart::new(&selection, highest, now, newest_first)`, or
   - `Selection::resolve_start(&self, highest, now, newest_first)`.

   This also drops an argument.

4. **The row cites records that do not exist at 707a1eb (item 7).**
   - The row says "The PostgreSQL store resolves its starts in SQL and does
     not use these items (`TIDY.md`, '2026-12-26, slice SR1')". `TIDY.md`
     at 707a1eb has no such entry: `git grep SR1 707a1eb -- TIDY.md` finds
     only an unrelated `SR10`.
   - The row says the SQLite store is one "the founder approved after spike
     SQ0". No file on main records that: `git grep -i 'sqlite\|SQ0'
     707a1eb` finds it only in this new `MAPPING.md` section, and there is
     no decision in `PLAN.md`.
   - The spike report it cites (`origin/spike-sqlite`, "Other questions"
     item 1) asks the founder whether the rules should move "into a shared
     crate"; it does not record an approval. The row then chooses a module
     in `gotoes` instead of a crate, which is a reasoned answer to a
     question the founder has not answered.

   The new public surface rests on that approval. Record the decision, and
   the `TIDY.md` entry, or remove the claims.

5. **The `into_latest` statement is unclear and partly contradictory
   (item 7).**
   - It says "those same events, in ascending sequence order, as
     `newest_first` yielded them". `newest_first` yields them in descending
     order. "As yielded" presumably means "the same items, borrowed or
     owned", but it reads as describing the order.
   - "Those same events" follows a sentence about the window, which applies
     `limit`. It does not state plainly whether `into_latest` applies
     `options.limit`. The behaviour to keep (`query.rs:68-79`) returns the
     oldest `limit` of the last n.

   Say that, and say the order is ascending.

6. **A live `LatestN` stream buffers n events it does not need (item 4).**
   `ResolvedStart<E>` keeps the last n selected events for every `LatestN`
   start. A live stream reads only `position`, `start_after` and `window`,
   which need the first and last of the window, its count, and the
   boundary sequence.

   For a store that hands owned events (the SQLite case the row names),
   opening a live `LatestN(n)` stream decodes and holds up to n events
   (`n` up to `u32::MAX`) only to throw them away. The memory store holds
   references today, so its behaviour does not change. The shape pushes the
   cost onto the store the slice is for, though.

   Either keep only the sequences and window ends, and have the historical
   path collect the events itself, or say in the row why the buffer is
   acceptable.

7. **The order precondition is not checked (items 2 and 5).** The row says
   `newest_first` "must yield the store's events in descending sequence
   order, each once; the rule does not check it". If the order is wrong,
   the boundaries, `position`, `start_after` and `window` are all silently
   wrong. Checking costs one comparison per event (each sequence below the
   previous), and the result could fail through the error path of finding
   1.

   Accepting the input unchecked is a decision the row makes for itself.
   Either check the order, or record why it is not checked.
