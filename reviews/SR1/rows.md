Commit: c7c8c35c3987ee56d343e559ee4298b4ba655335
Verdict: fail

This is the confirm pass of the rows-first review (founder decision 24) of
"Shared query rules for stores (slice SR1)" in `MAPPING.md`, at c7c8c35.
The first round reviewed 707a1eb. I checked each earlier finding against
`git diff 707a1eb c7c8c35 -- MAPPING.md TIDY.md`. The behaviour to keep is
still the memory store's code at d7b0ab9, and the rows still match it, as
recorded in the first round:
- `accepts` and the schema-type boundaries;
- `position` and `start_after` (Go's `cursorBeforeLatestN`,
  `memorystore/store.go:240-255`);
- `window` and `into_latest` (`query.rs:68-83`, `window.rs:43-57`);
- `From<Vec<Filter>>` and the refusal of `Interval`.

## Findings from the first round, and their outcome

1. **Read failures went through a side channel: resolved.** Both
   constructors now take `impl IntoIterator<Item = Result<E, X>>` and return
   `Result<_, X>`, with `X: From<NotSupported>` on `Selection::new`. The
   first `Err` item ends the rule with that failure. A failed read can no
   longer produce an answer that looks valid.
2. **The expiry rule and the bounds took the whole event: resolved.** The
   new item is `EventMetadata::is_expired`, and `accepts` takes
   `&EventMetadata`. Items are `E: AsRef<EventMetadata>`, with a new row for
   `impl<T> AsRef<EventMetadata> for Event<T>`. `&Event` works through the
   standard `impl<T: AsRef<U>> AsRef<U> for &T`. See new finding 8 for one
   claim this row does not cover.
3. **`ResolvedStart::new` took `options` again: resolved.** The selection
   now keeps the start, the limit and whether the delivery is historical,
   and the call is `ResolvedStart::new(&selection, highest, now,
   newest_first)`. The two can no longer disagree.

   I also checked the change from "any start added later" to "an
   `Interval` start" in the error text. It is correct: the code now lives
   in `gotoes`, where `Start` is defined. `#[non_exhaustive]` does not
   apply inside the defining crate, so a new start becomes a compile error
   in the match, not a refusal at run time.
4. **The citations did not exist: resolved.**
   - `TIDY.md` "2026-12-26, slice SR1" now exists.
   - Its item 1 records that the approval of the SQLite store comes from
     the lead's brief and is not in `PLAN.md`, and asks for it to be
     recorded there.
   - Its item 2 records what the PostgreSQL store could take from the
     shared rules.
   - The preamble now says this and no longer claims the approval as a
     recorded fact.
5. **The `into_latest` wording was unclear: resolved.** It now says the
   events of the window: the last n selected, then the oldest `limit` of
   them, in ascending order, for a historical `LatestN` query only. This
   matches `query.rs:68-79`.
6. **A live `LatestN` stream buffered n events: resolved.** A live query
   keeps only the window's ends, and `into_latest` is `None` for it.
7. **The order precondition was not checked: resolved, as a recorded
   decision.** The row now gives the reason: the iterator is the store's own
   read of its own events, a check would need a new error type that every
   store converts from, and every start is read through it in each store's
   unit tests and the kit's contract suites. The reason holds.

## New finding

8. **The preamble claims more than `AsRef<EventMetadata>` gives (item 7;
   items 3 and 4 if the claim is kept).** The section's preamble says "an
   item is anything that is `AsRef<EventMetadata>`: a stored `Event` by
   reference or owned, or metadata a store decoded without the payload".
   The rows add only `impl<T> AsRef<EventMetadata> for Event<T>`. The
   standard library has no reflexive `AsRef`, so a bare `EventMetadata` (or
   `&EventMetadata`) is not `AsRef<EventMetadata>`. `git grep
   'AsRef<EventMetadata>' c7c8c35 -- crates` finds no impl, and no row adds
   one.

   As written, a store that decodes only metadata cannot pass it to
   `Selection::new` or `ResolvedStart::new`, and the statement is false.
   Building it as the preamble says would need
   `impl AsRef<EventMetadata> for EventMetadata`, which is a public item
   with no row. Either add that row, or reword the preamble: for example,
   it could say such a store passes an `Event` with a unit payload,
   `Event<()>`, which the `impl<T>` row covers.
