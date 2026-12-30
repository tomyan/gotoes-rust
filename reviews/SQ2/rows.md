Commit: 15363cf6a2d562f844773982e951a819fbfa9ccb
Verdict: pass

Confirm pass of the rows-first review of slice SQ2 (founder decision 24). I checked the changed text of `MAPPING.md` Area Q and `TIDY.md` ("2026-12-30, slice SQ2") in `git diff 4368ccc 15363cf -- MAPPING.md TIDY.md`, and read the whole SQ2 change again in `git diff ac4b8b2 15363cf -- MAPPING.md`. I checked each statement about existing behaviour against `crates/gotoes-sqlite/src` (`sql.rs`, `open.rs`, `lib.rs`, `fixture_tests.rs`) and each statement about the reads against `gotoes::query_rules` (`crates/gotoes/src/store/query_rules.rs`, `query_rules/start.rs`, `query_rules/boundaries.rs`), `crates/gotoes/src/filter.rs` and `crates/gotoes/src/event.rs`. No code changed, so I did not run the gate.

## First round (at `4368ccc`, verdict fail)

1. The `QueryStream` row's statement of the boundary and `LatestN` reads did not match the shared rules: it left out "schema types left out" and the empty filter list.
2. "Candidate rows" and "one statement of the rules" were false for reads with a SQL limit. A row that the limit leaves out cannot be put back by `query_rules`.
3. The `OpenError` row's account of `detail` left out two cases: missing columns (including an SQ1 file) and a counter value of the wrong type.
4. Idiom: `OpenError::Storage` and `Error::Storage` carry reasons the store decides itself as free text, where an enum fits.
5. The refusal of SQ1 files was a decision the store made itself, and the row did not mark it as a proposal.
6. The `seeded_after` row did not say that `open` creates indexes.

## Each finding at `15363cf`

1. **Closed.** The `QueryStream` row now states both reads correctly:
   - `LatestN(n)`: for each filter, or once when the list is empty, at most `n` of the rows it selects, newest first, then the newest `n` of them all. The newest `n` events the list accepts are all in that union. Each one is accepted by some filter, and fewer than `n` events that filter accepts are newer than it, so the result equals `ResolvedStart::latest` (`start.rs:66-106`).
   - `from_latest_schema_type(t)`: for each filter, the newest row of `t` that the filter accepts with its schema types left out (any row of `t` when the list is empty), then the highest of those. This matches `Boundary::resolve` (`boundaries.rs:22-50`).

   The paragraph makes `to_seq` and expiry conditions of every statement, as `within` applies them (`query_rules.rs:219-221`).
2. **Closed.** The paragraph now says that the limited reads stop at a number of rows in SQL, so the conditions must be the rules written exactly in SQL and not a looser preselection. I checked each condition it names against the code:
   - `Owners::listed`, where an empty `Only` matches no owner and the wildcard matches all (`filter.rs:129-145`);
   - `Some("")` matches only `""`, and an empty list of aggregate IDs or schema types matches all (`filter.rs:97-103`, `148-156`);
   - `matches_filters`, where an empty list accepts every event (`filter.rs:161-162`);
   - `is_expired`, where an expiry at or before now hides the event (`event.rs:130-135`);
   - `Selection::accepts` (`query_rules.rs:176-188`).

   The way they are kept in step is named and exists: the memory store's shared tests and `filter_contract_tests.rs` are compiled into this crate with `#[path]` (`crates/gotoes-sqlite/src/lib.rs:74-75`, `fixture_tests.rs`).
3. **Closed.** `detail` is now "the text of SQLite or of the driver over it", which names both missing cases:
   - a missing column as `no such column: …`. That is SQLite's text both for a prepare of a missing column and for `CREATE INDEX` on one, so it holds whichever statement an SQ1 file fails first.
   - a value of the wrong type in the counter, which is rusqlite's conversion error from `row.get` (`sql.rs:105-110`).

   The four texts of the store's own are unchanged and match `sql.rs:116-131` and `open.rs:191-193`.
4. **Answered as a proposal to the founder.** The row now states that a caller tells these cases apart only by the text, and that a reason enum would add public items. It leaves the enum to slice SQ3, marked as the lead's proposal, for the founder. `TIDY.md` "2026-12-30, slice SQ2" item 1 records it for the founder. This is the same handling the SQ1 rows review accepted. The founder approves rows, so this no longer blocks the rows review.
5. **Closed.** The paragraph now marks the refusal of SQ1 files as "the lead's proposal, for the founder: neither Go nor the store contract settles it, and no decision covers it". It gives the premise as well: the crate is not published and nothing depends on it, which is true (`publish.workspace = true`, and no crate depends on `gotoes-sqlite`). `TIDY.md` item 2 records it.
6. **Closed.** The `seeded_after` row now says that `open` creates "the tables, their indexes and the counter row where they are missing", "so an open of a database made before can add an index, and nothing else". For a database this store made, which has all its tables and its counter row, `CREATE ... IF NOT EXISTS` adds only what is missing, and that is an index. The `OpenError` row's "tables or indexes" now agrees with it.

## New text checked

- No public item is added, removed or reshaped. The changed text is all notes, so item 4 (idiom) raises nothing new beyond finding 4.
- The new text decides no behaviour where Go is silent other than the two items marked as proposals (findings 4 and 5).
- Note for the build review, not a finding: the `LatestN` read takes "the newest `n` of them all" from reads per filter. An event that two filters accept is one row and must count once. The review of the built slice should check that the code removes duplicates by sequence, for example with `UNION` and not `UNION ALL`, or by merging on `seq`. Otherwise a store with overlapping filters returns fewer than `n` distinct events.
