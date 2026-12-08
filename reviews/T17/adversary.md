Commit: cb03ab68a57799d65cf52d9cb7d33ace5ede2004
Verdict: pass

# Adversary review, slice T17, round 2 (confirm pass)

Base: 8f08b83713fb9b9e0f57e1220b7169d764136be8. Round 1 reviewed 7ab369d
(verdict pass); its attempts follow below, unchanged.

Since round 1, `git diff 7ab369d cb03ab6` changes, outside `reviews/`,
only `TIDY.md` (B7 recorded as "2026-12-08, slice T17" item 8, B5b as
item 9) and `database_tests::relayed_config`, which now sets
`.connect_timeout(CONNECT_DEADLINE)` (e953221). No library code changed, so
round 1's library variants (A1 to A5, B1 to B8) meet the same code and the
same tests, except the one test that goes through `relayed_config`.

Worked in a scratch worktree at cb03ab6 with its own `CARGO_TARGET_DIR`,
running `cargo nextest run -p gotoes-postgres --no-fail-fast` under a
timeout. The unchanged commit passes all 829 tests (9.9 s).

### D0b at HEAD: the relay refuses every connection after the pool's first one (caught)

The same diff as round 1's D0b (below), applied to `relay_one`. Caught by
`cancel_tests::given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server`
(828 passed, 1 failed). The connect deadline does not let a cancel request
that never arrives through.

### D0c: the relay accepts every later connection and never forwards it (caught)

```diff
--- src/database_tests.rs, relay_one
+    static SEEN: AtomicU64 = AtomicU64::new(0);
+    if delay > Duration::ZERO && SEEN.fetch_add(1, Ordering::SeqCst) >= 1 { std::future::pending::<()>().await; }
```

A cancel request that connects but hangs, the case a deadline could hide
behind. Caught by the same test (828 passed, 1 failed, in 5.4 s).

### B7 at HEAD (passed, class a, outside the slice)

Round 1's B7 diff on `WithTls::cancel` still passes all 829 tests at HEAD.
`WithTls::cancel` is unchanged from the base and the slice changes no
behaviour, so, as the lead holds, it is outside the slice's scope and does
not count against this verdict. It is recorded in `TIDY.md` ("2026-12-08,
slice T17", item 8) with the test that would refuse it.

### Round-2 verdict

No wrong implementation of class (a) or (b) in the slice's scope passes at
cb03ab6. The only in-scope survivor is B5b, class (c), recorded in
`TIDY.md` item 9. Round 1's verdict holds: pass.

---

# Adversary review, slice T17, round 1

Base: 8f08b83713fb9b9e0f57e1220b7169d764136be8. Worked in a scratch worktree
with its own `CARGO_TARGET_DIR`; every attempt was run with
`cargo nextest run -p gotoes-postgres --no-fail-fast` (829 tests). The
unchanged commit passes all 829 (12.1 s).

The slice is a tidy and adds no behaviour. The attempts below go at the code
it changed: `Store::timestamp` / `Timestamp::read`, the moved builder, the
`Connector` it now builds, and the test helpers the tests now go through.

## Item 1: `Store::timestamp` and `Timestamp::read`

### A1: `Timestamp::read` takes its monotonic reading from the system (caught)

```diff
--- src/reader_problem.rs
-            monotonic: clock.instant(),
+            monotonic: std::time::Instant::now(),
```

Caught by `reader_problem::tests::given_a_manual_clock_then_both_readings_are_the_clocks_own`
(the new test) and 12 database tests (health, checkpoint back-off, seam).

### A5: `Timestamp::read` takes its wall reading from the system (caught)

```diff
--- src/reader_problem.rs
-            wall: clock.now(),
+            wall: time::OffsetDateTime::now_utc(),
```

Caught by the new test and 12 others, such as
`live_tests::settings_tests::given_a_clock_past_an_events_erasure_time_then_a_live_stream_does_not_deliver_it`.

### A2: `Store::timestamp` reads the system clock, not the store's (caught)

```diff
--- src/store/read.rs
-        Timestamp::read(&self.parts.clock)
+        Timestamp::read(&gotoes::SystemClock)
```

Caught by 13 tests, such as
`live_tests::retry_tests::given_its_queries_fail_then_the_handler_sees_each_attempt_with_one_start_time_and_the_back_off_between_them`.

### A3: `Store::timestamp` with the system's monotonic time (caught)

```diff
--- src/store/read.rs
-        Timestamp::read(&self.parts.clock)
+        Timestamp { wall: self.parts.clock.now(), monotonic: std::time::Instant::now() }
```

Caught by 11 tests, such as
`live_tests::reader_tests::given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_tried_again_only_after_its_back_off`.

### A4: `Store::timestamp` with the system's wall time (caught)

```diff
--- src/store/read.rs
-        Timestamp::read(&self.parts.clock)
+        Timestamp { wall: time::OffsetDateTime::now_utc(), monotonic: self.parts.clock.instant() }
```

Caught by 9 tests, such as
`live_tests::settings_tests::given_a_clock_past_an_events_erasure_time_then_a_live_stream_does_not_deliver_it`.

## Item 2: the builder, `Store::from_connector` and `Connector`

### B1: the builder drops `max_connections` (caught)

```diff
--- src/postgres_store/builder.rs
-        if let Some(max) = self.max_connections {
-            pool = pool.max_size(max.get());
-        }
+        let _ = self.max_connections;
```

Caught by `live_tests::settings_tests::given_a_builder_of_one_connection_and_a_short_wait_then_a_second_append_fails_while_the_first_holds_it`.

### B6: the pool's bound is one more than asked (caught)

```diff
-            pool = pool.max_size(max.get());
+            pool = pool.max_size(max.get() + 1);
```

Caught by the same test.

### B2: the builder drops `connection_wait` (caught)

```diff
-            .wait_timeout(self.connection_wait);
+            .wait_timeout(None);
```

Caught by the same test.

### B8: `connection_wait` set as deadpool's create timeout, not its wait timeout (caught)

```diff
-            .wait_timeout(self.connection_wait);
+            .create_timeout(self.connection_wait);
```

Caught by the same test.

### B3: the connector ignores the TLS choice (caught)

```diff
-        let connector = Connector::new(self.config, self.tls);
+        let connector = Connector::new(self.config, tokio_postgres::NoTls);
```

Caught by `live_tests::settings_tests::given_a_tls_choice_then_the_pool_and_the_listen_connection_use_it`.

### B4: the pool ignores the TLS choice (caught)

```diff
-        let manager = Manager::new(self.config.clone(), self.tls.clone());
+        let manager = Manager::new(self.config.clone(), tokio_postgres::NoTls);
```

Caught by the same test.

### B5b: the connector's settings are rebuilt from the pool's host, port and user only (passed, class c)

```diff
-        let connector = Connector::new(self.config, self.tls);
+        let mut config = tokio_postgres::Config::new();
+        for host in self.config.get_hosts() { match host { tokio_postgres::config::Host::Tcp(h) => { config.host(h); } tokio_postgres::config::Host::Unix(p) => { config.host_path(p); } } }
+        for port in self.config.get_ports() { config.port(*port); }
+        if let Some(u) = self.config.get_user() { config.user(u); }
+        let connector = Connector::new(config, self.tls);
```

No test caught it: the `LISTEN` connection then has no `dbname` and no
password, and the run's cluster admits the user without a password to a
database the tests' table is also visible from. A first version that also
indexed `get_ports()[0]` failed seven `tests/*_api` tests that build a
store from settings without a port. Class (c): the builder holds one
`Config`, and making the connector a second, field-by-field copy of it takes
a deliberate edit; no slip of the hand gives it. See the heading below.

## Item 3: doc-comment-only changes and the module rename

`git diff` of `store/settings.rs`, `store/lifecycle.rs` and `store/traits.rs`
changes only doc comments and the one `use crate::query_stream::Refusal` to
`store_stream`. The four files under `query_stream/` are renamed to
`store_stream/` with no change of content (similarity 100 %). `lib.rs` drops
two `cfg_attr(not(test), expect(dead_code))` attributes and moves two `use`
lines; `public-surface.txt` and `MAPPING.md` follow the builder's move.
`Connector::new`'s bound `WithTls<T>: Connect + 'static` is the four bounds
of `WithTls`'s `impl Connect` and `'static`, as before. No code change.

## Item 4: the test helpers

- `database_tests::pool` is the old `pool_from` / `pool_of` (`NoTls`,
  `max_size`, a wait deadline of 5 s, Tokio runtime); `core_store` passes
  its `config` to `Connector::new` with `NoTls`, as the old
  `Store::from_source` calls did; `HeldClock::wall_at` reads as the two old
  `FixedClock`s did (fixed wall time, system monotonic time and sleep); the
  hand-written ULID decoder is replaced by `ulid::Ulid::timestamp_ms`, the
  same value. `next_within` and `stream_ids` are the public-store tests'
  old `next_within` and `ids_of`.
- The slow-relay cancel test now goes through its relay. Before this slice
  it added `127.0.0.1` to `cluster_config()`, whose first host is the Unix
  socket, so its connections reached the cluster through the socket and
  not through the relay. Check D0b below shows that the cancel request now
  travels through the relay.
- `await_lock_wait_of(pid)` matches the append's own session by process
  id. It is stricter than the old match on the text `pg_notify`, and the
  test still asserts the statement text `SELECT pg_notify($1, $2)`.

### D0b: the relay refuses every connection after the pool's first one (check of a test, caught)

```diff
--- src/database_tests.rs, relay_one
+    static SEEN: AtomicU64 = AtomicU64::new(0);
+    if delay > Duration::ZERO && SEEN.fetch_add(1, Ordering::SeqCst) >= 1 { return; }
```

Caught by `cancel_tests::given_connections_through_a_slow_tcp_relay_when_a_call_is_dropped_on_a_lock_then_the_cancel_reaches_the_server`.
So the cancel request goes through the relay, and a request that never
arrives fails the test.

## Outside the slice: a variant that passed in code the slice did not change

### B7: the cancel request ignores the TLS choice (passed, class a, gap present before the slice)

```diff
--- src/connector.rs, impl Connect for WithTls<T>
-        Box::pin(async move { token.cancel_query(tls).await })
+        let _ = tls; Box::pin(async move { token.cancel_query(tokio_postgres::NoTls).await })
```

All 829 tests pass. This changes results for applications: with
`sslmode=require`, `cancel_query(NoTls)` fails before it connects, so a
dropped append's statement is never cancelled, and with `sslmode=prefer`
the cancel key goes over the network without encryption. `WithTls::cancel`
is unchanged by T17, and the test it lacks (`CountingTls` counts the
pool's connections and the `LISTEN` connection, not a cancel request) is
the same at the base commit. So I have not counted it against this slice's
verdict. The test that would refuse it: drop an append that waits on a
lock, on a store made by `PostgresStore::new` with `CountingTls`, and
assert that the count rises once more after the drop (the cancel request's
`make_tls_connect`). I recommend it as a `TIDY.md` entry. If the lead
holds that the brief's "a connector that ignores its TLS choice" puts this
in scope, the verdict should be `fail`, and that test is the one needed.

## Class (c) variants that passed

- B5b (above): the connector made from a rebuilt `Config` that keeps only
  host, port and user. The test that would refuse it: a store whose
  settings name a database other than the user's default one (or a
  password the cluster requires) and whose live stream delivers an append,
  which needs the `LISTEN` connection to reach the same database.
