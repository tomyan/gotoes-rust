Commit: fdf97a431a634a943b3e46551a18566e94d26f22
Verdict: pass

This is the second confirm pass of the rows-first review (founder decision
24) of "Shared query rules for stores (slice SR1)" in `MAPPING.md`, at
fdf97a4. Earlier rounds reviewed 707a1eb (first round) and c7c8c35 (first
confirm). From c7c8c35 to fdf97a4, `MAPPING.md` changes only in the
section's preamble: no table row changes, and `TIDY.md` does not change.

The behaviour to keep is the memory store's code at d7b0ab9, and the rows
still match it:
- `accepts` and the schema-type boundaries;
- `position` and `start_after` (Go's `cursorBeforeLatestN`,
  `memorystore/store.go:240-255`);
- `window` and `into_latest` (`query.rs:68-83`, `window.rs:43-57`);
- `From<Vec<Filter>>` and the refusal of `Interval`.

## Findings from earlier rounds, and their outcome

1. **Read failures went through a side channel (707a1eb): resolved at
   c7c8c35.** Both constructors take
   `impl IntoIterator<Item = Result<E, X>>` and return `Result<_, X>`, with
   `X: From<NotSupported>` on `Selection::new`. The first `Err` item ends
   the rule.
2. **The expiry rule and the bounds took the whole event (707a1eb):
   resolved at c7c8c35.** The rows now have `EventMetadata::is_expired`,
   `accepts(&EventMetadata, now)`, items `E: AsRef<EventMetadata>`, and the
   row `impl<T> AsRef<EventMetadata> for Event<T>`.
3. **`ResolvedStart::new` took `options` beside the selection (707a1eb):
   resolved at c7c8c35.** The selection keeps the start, the limit and
   whether the delivery is historical, and the call is
   `ResolvedStart::new(&selection, highest, now, newest_first)`.
4. **The rows cited records that did not exist (707a1eb): resolved at
   c7c8c35.** The `TIDY.md` entry "2026-12-26, slice SR1" exists. Its item
   1 records that the SQLite store's approval comes from the lead's brief
   and is not yet in `PLAN.md`, and the preamble says the same.
5. **The `into_latest` wording was unclear (707a1eb): resolved at
   c7c8c35.** It now says ascending order, the last n, then the oldest
   `limit`, and historical queries only.
6. **A live `LatestN` stream buffered n events (707a1eb): resolved at
   c7c8c35.** A live query keeps only the window's ends, and
   `into_latest` is `None` for it.
7. **The order precondition was not checked (707a1eb): resolved at c7c8c35
   as a recorded decision.** The row gives the reason the order is not
   checked, and the reason holds.
8. **The preamble claimed bare metadata is `AsRef<EventMetadata>`
   (c7c8c35): resolved at fdf97a4.** The preamble now says "or an
   `Event<()>` holding metadata a store read without the payload". The
   existing row `impl<T> AsRef<EventMetadata> for Event<T>` covers
   `Event<()>`. `Event`'s fields `metadata` and `data` are public
   (`crates/gotoes/src/event.rs:27-33` at fdf97a4), so a store can build
   one without a new item.

No open findings.
