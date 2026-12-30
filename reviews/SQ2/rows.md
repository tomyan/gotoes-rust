Commit: 4368ccc6621c593d6086d1f2a8317bfeebe546aa
Verdict: fail

Rows-first review of slice SQ2 (founder decision 24): the changed text of `MAPPING.md` Area Q, `git diff ac4b8b2 4368ccc -- MAPPING.md`. That covers the new SQ2 paragraph and the changed rows for `seeded_after`, `OpenError`, `Error`, `QueryStream` and the trait impls. No code exists yet for SQ2. I checked each statement that describes existing behaviour against `crates/gotoes-sqlite/src` at `4368ccc`, and each statement about the reads against `gotoes::query_rules` (`crates/gotoes/src/store/query_rules.rs`, `query_rules/start.rs`, `query_rules/boundaries.rs`) and `crates/gotoes/src/filter.rs`. I did not run the gate, because no code changed.

## Findings

### 1. The `QueryStream` row's statement of the boundary and `LatestN` reads does not match the shared rules

`MAPPING.md` Area Q, `QueryStream` row, says: "a `LatestN(n)` start reads at most `n` rows a filter selects, newest first, and a `from_latest_schema_type` start reads its boundary as one row a filter selects, the highest of them taken".

- The boundary is not "a row a filter selects". `crates/gotoes/src/store/query_rules/boundaries.rs:22-50` (`Boundary::resolve`) defines it as the newest event that:
  - is of the start's schema type `t`;
  - some filter accepts *with its schema types left out*;
  - is not expired and not above `to_seq`.

  A filter whose `schema_types` exclude `t` still contributes a boundary (founder decisions 103 and 106). Read literally, the row selects with the filter's schema types applied, which would find no boundary in that case.
- With an empty filter list there is no filter, so by the row's wording there is no boundary row. The rules say "any event of `schema_type` when there are no filters" (`boundaries.rs:25`). `matches_filters` accepts every event for an empty list (`crates/gotoes/src/filter.rs:161-162`).
- The same empty-list case applies to the `LatestN` sentence: "rows a filter selects" reads as no rows when there are no filters.

The row has to state the boundary as the rules do (of type `t`, each filter without its schema types, any event of `t` when there are no filters), and state the empty filter list for both reads. Otherwise a build that matches the row's words differs from the memory store.

### 2. "Candidate rows" and "one statement of the rules" are not true for reads with a SQL limit

The new SQ2 paragraph says the SQL conditions "select the candidate rows; `gotoes::query_rules` still decides what is selected, applied to those rows, so the two stores keep one statement of the rules".

Four reads in the row carry a SQL limit:
- the `LatestN(n)` read ("at most `n` rows");
- the boundary read ("one row ... per filter branch");
- the live poll ("reads the next selected row");
- a historical read with `limit`, if its limit goes into SQL.

In each of these the SQL conditions decide which rows are returned. `query_rules` applied afterwards can drop a row but cannot recover one that the limit left out:
- `ResolvedStart::latest` (`query_rules/start.rs:66-106`) keeps reading until it has `n` accepted events. Given only `n` SQL rows, it finds fewer than `n` whenever SQL accepted a row the rules refuse.
- `Boundary::resolve` returns the first match it finds. Given one row per branch, it returns no boundary whenever the rules refuse that row.

So for these reads the SQL is a second statement of the rules (filters, owners wildcard, empty `Owners::Only`, empty `aggregate_ids` and `schema_types`, `to_seq`, expiry at `now`, the start's bound), and it must agree with `query_rules` exactly, not as a superset. That is the drift decision 104 relies on the shared rules to prevent ("The shared rules from slice SR1 keep the two stores from drifting"). The paragraph should say that the SQL conditions of a limited read must equal the rules, and say how that agreement is held (for example, which shared suites run on both stores). As written it states something the design cannot do.

### 3. The `OpenError` row's account of `detail` misses cases the code produces

The changed row says `detail` is "SQLite's message, or, for a database the store cannot use, the store's own text", followed by four texts. The code at `4368ccc` gives these other cases:
- A database whose tables lack a column the store uses is, by the row's own definition, "a database the store cannot use". Its `detail` is SQLite's prepare error (for example "no such column: ..."), not one of the four store texts. See `crates/gotoes-sqlite/src/sql.rs:91-96` (`create_tables` prepares `EVENT_COLUMNS` and `COUNTER`) and `open.rs:181`. The same holds for the SQ1-format file that the paragraph and the `seeded_after` row say is refused: it fails this way.
- A counter column holding a value of another type (for example `last_seq` as TEXT) fails in `row.get` (`sql.rs:105-110`). The `detail` is rusqlite's conversion error text, which is neither SQLite's message nor one of the store's texts.

The four store texts themselves match the code: `open.rs:191-193` and `sql.rs:116-131`.

### 4. Idiom (item 4): `OpenError::Storage { detail: String }` now carries store-defined reasons as fixed strings

The row now names four reasons the store decides itself:
- events and no counter;
- a counter below 0;
- a seed below 1;
- a counter below its seed.

It also says an SQ1-format file is refused through the same variant. All of these come through the free text of `Storage`, a variant documented as "SQLite could not open ...". A caller that wants to tell a damaged or foreign database (or an old-format file) apart from an I/O failure has to match on text. This is the "strings where an enum fits" case. Typed reasons would fit, for example a variant such as `Unusable { reason: UnusableReason }` with a `#[non_exhaustive]` reason enum, or one variant per reason, with `Storage` kept for SQLite's own failures. The same applies, more weakly, to `Error::Storage`, whose changed row now lists decode failures of a stored row beside failed statements.

The brief says SQ2 adds no public item, so the fix needs the founder. The rows should not fix these strings as the contract without that decision. (SQ3's schema-version variant is due to cover the old-format file; the corrupt-counter reasons are not covered by any planned variant.)

### 5. Item 2: refusing SQ1 files is a decision the row does not mark as a proposal

The paragraph says: "A database file created by slice SQ1's store is not opened by this one ... SQ1 files exist only in tests". Nothing in Go or the store contract settles this, and the decisions cited do not cover it:
- decision 107 records the approval of SQ1's rows and the adapter dependencies;
- decisions 96, 97 and 104 say nothing about older files.

The row marks the store's other self-made rules "the lead's proposal, for the founder" (for example the seed's read rule and the reopen rule in the `seeded_after` row), but does not mark this one. The factual premise holds: the crate is `publish = false` and no other crate depends on `gotoes-sqlite`. The decision still has to be marked so the founder approves it explicitly.

### 6. The `seeded_after` row's account of what `open` creates is now incomplete

The changed `OpenError` row says `open` creates "the tables or indexes". The `seeded_after` row still says "`open` creates the tables and the counter row where they are missing, in one transaction, and leaves alone the rows already there". If SQ2 creates indexes with `IF NOT EXISTS`, opening an existing database that lacks them changes its schema. That is consistent with "leaves alone the rows", but the row does not mention it, and the two rows now disagree about what an open writes. The `seeded_after` row should name the indexes.

## Statements checked and found true

- `QueryStream`'s `Debug` for an unresolved query is `QueryStream { unresolved: <its last failure's Debug> }`: `crates/gotoes-sqlite/src/stream.rs:252-262` (`debug_struct("QueryStream").field("unresolved", &unresolved.failure)`). This closes TIDY SQ1 item 6.
- A live query held unresolved on a store closed since it was made yields `Error::StreamClosed` from every poll and every `QueryStart` call:
  - `stream.rs:160-180` (`resolve` maps `Refused(StoreClosed)` to `refused(StreamClosed)`);
  - `stream/start.rs` (each method calls `resolve`, then `started`);
  - `live.rs:93` (`live_refusal` runs before any read, so a live query is held unresolved only on a started store, and a closed store cannot be started again).
- A historical query is resolved as before after `close`: `query.rs:54-71` (`open_query` makes no lifecycle check on the historical path). This closes TIDY SQ1 item 14(b).
- The four counter texts and their parenthetical reason match `sql.rs:98-131` and `open.rs:186-198`. This closes TIDY SQ1 item 14(a), subject to finding 3.
- The trait row's "exactly as appended" claims match the memory store's types, which store `EventMetadata` as it is:
  - `Some("")` agent (`crates/gotoes/src/event.rs:151`);
  - `Some(ErasureConfig::default())` versus `None` (`event.rs:118`, `event.rs:205-216`);
  - any `OffsetDateTime` (`time` has no `large-dates` in the workspace, so years are within ±9999, and seconds since the epoch fit in `i64`).

  "Every value `gotoes::EventMetadata` can hold has a stored form" is true of the types as they are today. `ErasureConfig` is `#[non_exhaustive]`, so a field added later will need a column too.
- No public item is added or removed by the diff.
