Commit: 1c9a8c782e82e330926bf9586406d4cc27458879
Verdict: fail

Cold review of slice E1: commits f030f46 (factory: one throwaway PostgreSQL cluster per nextest run) and 1c9a8c7 (schema apply and the start-up check's queries), on origin/main 70c947a. Go reference: gotoesdev/gotoes at d9c89c7.

## Gate

`scripts/check full` at 1c9a8c7: exit 0. 789 tests passed, the setup script started the cluster in 0.70 s, and the test stage took 21 s.

I also checked these by hand:
- With `PG_BIN=/nope`, `cargo nextest run -p gotoes-postgres database_tests` reported `SETUP FAIL` and ran 0 of 18 tests. Exit 105. The run fails; it does not skip.
- A run that holds only `driver_error` tests started no cluster.
- After each of my runs, the run's `/tmp/gotoes-test-pg.*` directory and its postmaster were gone within the watcher's 0.5 s poll. Other clusters that were alive during the review belonged to cargo-mutants runs of other agents, and their watchers stopped them once those nextest processes exited.
- `golden/postgres_schema.sql` is byte for byte Go's `postgresstore/schema.sql` (`cmp`).
- Query texts: `TABLE_EXISTS_QUERY`, `COLUMNS_QUERY`, `INDEXES_QUERY` and `CONSTRAINTS_QUERY` match `schema_check.go:21,72-77,96-100,63-64`.
- `apply_schema` follows Go's steps and context strings in Go's order, less the two migrations: `apply_schema.go:25-38`, `retired_columns.go:22-47` against `apply_schema.rs:43-82`.
- The commit messages' counts are true: 17 tests in `src/database_tests/` plus 1 in `tests/public_api.rs`, which nextest reports as 18 matching `database_tests`. The Go test mapping is also as stated.

## Findings

### 1. `apply_schema` reports success where Go's `ApplySchema` returns an error, and the slice settles this itself (behaviour; Go leaves it open for the port)

- Go: `apply_schema.go:32-37` runs `migrateTimestamps` and `migrateOrigin` before `dropRetiredColumns`.
  - `migrateTimestamps` returns an error for any `created` or `erasure_expires_at` column that is neither `timestamp with time zone` nor `timestamp without time zone` (`timestamp_migration.go:64`, `timestamp column %s has unsupported type %q`). That includes a column of another type, such as `TEXT`, and a missing column: the `CREATE ... IF NOT EXISTS` statements (`schema.go:78,91`) leave both in place.
  - Each migration's lock, inspection and ALTER failures are also errors.
- Rust: `apply_schema.rs:43-49` runs none of this, so it returns `Ok(())` for every such table.
- `PLAN.md` section 2 leaves the migrations out ("A Rust store creates the current schema and its start-up check refuses any other"). It does not say that `apply_schema` should report success for a table it has not brought up to date. That covers both the legacy shapes and the shapes for which Go fails hard.
- The slice decided this itself:
  - The new test `apply_schema_tests.rs:88` (`given_a_table_with_naive_timestamps_and_no_origin_when_applied_then_the_check_still_refuses_it`) asserts the success.
  - The MAPPING row "`migrateTimestamps` ... `legacyOriginActor`" records it with status `left out`.
  - The other option is to refuse such a table, as Go refuses an unsupported timestamp type. Choosing between the two belongs to the founder.
- The commit message ("apply_schema leaves such a table as it is and the check refuses it") describes the choice accurately but presents it as following from PLAN section 2, which it does not.

### 2. A behaviour that differs from Go is described as "Reported as an open point", but no open point records it (truth of a statement; behaviour)

- MAPPING.md line 337 (row "`checkSchema`'s errors") says that a catalogue value that is not UTF-8 fails the read. That is unlike Go, which scans the bytes into a string and prints them with `%q` (`schema_check.go:85,109,127`; `database.rs:113-133` through `try_get::<String>`). The row ends "Reported as an open point, with the `%q` row of slice P5".
- I found no such open point:
  - MAPPING.md has an open-points list only for `PROTOCOL.md` (line 398).
  - The P5 `%q` row (line 318) says only that "the slice that scans rows has to say what it does".
  - Neither TIDY.md, DIVERGENCE.md ("None so far") nor PLAN.md records it.
- Under CLAUDE.md, a behaviour where Go differs or looks wrong is reported, not settled in Rust. Here it is settled, the code fails the read, and it is not reported anywhere a founder would act on.
- The case is reachable only on a database whose server encoding is not UTF-8 (for example `SQL_ASCII`), so it is narrow. The statement is still untrue, and the behaviour differs from Go.

### 3. Public documentation says the error text is Go's, but it is not for server errors (truth of a statement)

- `apply_schema.rs:40-42` (`# Errors` of the public `apply_schema`): "Its text is Go's; its source, when a statement failed, is the driver's error."
- For a failed statement Go's text carries `lib/pq`'s `pq: ` before the server's message (for example `create table X: pq: column "owner" does not exist`), and the Rust text drops it. `driver_error.rs:15-18`; test `apply_schema_tests.rs`, `given_a_table_of_the_old_sql_file_shape_...`, asserts `create table {table}: column "owner" does not exist`.
- For a driver error that the server did not send, the texts differ altogether. MAPPING's `cause_text` row says so itself.
- The `ApplySchemaError` struct documentation (`apply_schema.rs:86-90`) and the MAPPING row state the difference correctly. The `# Errors` sentence on the public function does not.

### 4. A failed start in the setup script can leave a running postmaster with its directory deleted (cleanup; failure hidden)

- `scripts/test-postgres:58-62`: when `pg_ctl ... -w -t 10 start` exits non-zero, the script prints the server log and runs `rm -rf "$dir"` without stopping the server.
- `pg_ctl -w` exits non-zero when its 10 s wait runs out, and the postmaster it launched keeps starting and running. That is the path the 10 s deadline exists for.
- The result is a postmaster whose data directory and socket directory have been deleted, with no watcher started, because the watcher is launched only at line 70.
- The same applies if nextest's 30 s `terminate-after` (`.config/nextest.toml`) kills the script during the start. The worst case is initdb's 20 s plus the start's 10 s, which equals nextest's limit.
- FACTORY.md ("Tests that need PostgreSQL") says the watcher stops the cluster and deletes the directory once nextest has exited. That holds only when the start succeeded.
- A `pg_ctl -m immediate stop`, or a stop of the postmaster by its pid, is missing before the `rm -rf`.
- I could not reproduce this here: the user `postgres` cannot enter the scratch directory, so a wrapped `pg_ctl` could not run. The finding comes from reading the script against the documented behaviour of `pg_ctl -w -t`.

### 5. One wait in the setup script does not say where its number came from (CLAUDE.md, "Every wait has a deadline, and the code says where the number came from")

- `scripts/test-postgres:74`: the watcher's `pg_ctl ... -m immediate -w -t 10 stop` waits up to 10 s.
- The comment at lines 50-52 gives the source of the 20 s initdb and 10 s start deadlines. The comment at lines 64-68 gives the source of the watcher's 2 h deadline (true: `ci.yml` job `weekly`, `timeout-minutes: 120`). Nothing gives the source of the stop's 10 s.
- Commit f030f46's message says "Each wait has a deadline and says where its number came from", which is therefore not quite true.

## Checked and found as stated

- **Public surface.**
  - `public-items.txt` adds exactly `ApplySchemaError` and `apply_schema`, which match the rows of MAPPING section "Schema apply and the start-up check's queries (slice E1)" (status proposed, which MAPPING line 5 allows to be built).
  - `ApplySchemaError` has no public field, and is `Send + Sync + 'static` (`tests/public_api.rs`).
  - The future of `apply_schema` is `Send` (asserted).
  - `CheckTableError`, `check_table`, `cause_text` and the module `schema_check::database` are crate-private.
- **Lint relaxations.**
  - The `expect(dead_code)` removed from `mod schema` is no longer needed, because `apply_schema` uses `create_table_sql` and `RETIRED_COLUMNS`.
  - The `expect(dead_code)` kept on `mod table_name` still fires (the gate passes), so its reason still applies to the items of that module the library does not use.
- **`$1` declared text.** Declaring `$1` as `text` and casting it with `::regclass` (`database.rs:148`) differs from Go's server-inferred `regclass` parameter only for input `regclassin` takes and a text cast does not, such as a numeric OID. No name that `validate_table_name` accepts is such input.
- **`cause_text`.** It does not duplicate causes: `tokio-postgres` 0.7.18's `Display` (`error/mod.rs:380-405`) writes the kind only, so walking `source()` is correct.
- **Factory change.**
  - It does not loosen the gate: `scripts/check` is unchanged, `--no-tests=fail` and the 30 s bound stay, the per-test 10 s kill stays, and missing binaries fail the run.
  - `PG_BIN` is set for every CI job, all of which run on `ubuntu-latest`. The commit message and FACTORY.md say it has not run in CI yet.
- **Ported tests.** They assert what Go's assert, or more: exact texts where Go checks substrings, plus `source()` and the variant. The adaptations are recorded in MAPPING: `check_table` in place of `Store.Start`, an index dropped in place of `origin_agent`, and a closed client in place of `unconnectedDB`.
