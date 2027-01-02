Commit: 93b203dd7201344c5dd49f56ce5096cfb679c6ec
Verdict: fail

Rows review (founder decision 24) of slice SQS: the rows in `MAPPING.md` section "The start line and the start frame's data (slice SQS)" (Area B) and "SQLite as a backend (slice SQS)" (Area S), added by 93b203dd over c466c387. I checked them against the writers and readers they name, as the code stands at 93b203dd: `crates/gotoes-server/src/routes/window.rs`, `routes/query.rs`, `routes/stream.rs`, `src/frame.rs`; `crates/gotoes-client/src/stream/window.rs`, `stream/historical/start_line.rs`, `stream/live/start.rs`, `stream/fields.rs`; `crates/gotoes-protocol/src/time_text.rs`; `crates/gotoes-dev-server/src/main.rs`; `crates/gotoes-sqlite/src/open.rs`, `lifecycle.rs`, `store.rs`; `PLAN.md` decisions 105, 110, 112 and 115. I did not run the gate: this review covers rows only.

What holds. The refusal texts quoted in the StartLine, StartData and window rows match the client's texts word for word. The order of the checks also matches: for a start line, `start`, then `start` an object, then `after`, then `window`, then `from_time` (`start_line.rs:24-53`); for a start frame, data an object, then `from_time`, then `window` (`live/start.rs:118-141`). The window's checks follow `window.rs:26-96` in order. How `null` is read also matches: `after` uses `fields.get`, so `null` there is `NoSequence`, and the other fields use `field`, which treats `null` as absent. The written forms match as well: `"after":null|0|n`, `id:` / `id: 0` / `id: n` (`frame.rs:95-98`), the field order after, window, from_time (`query.rs:178-185`), `{"count":c,"first":E,"last":E}` (`window.rs:121-136`), and no `data:` line when both fields are absent (`stream.rs:174-177`). Go has no equivalent of the start types (`GO-FINDINGS.md` 31) and no server binary at 8fb72a1, as the rows say.

## Findings

### 1. StartData row: the time refusal's text and when it happens contradict themselves and the current code (behaviour, truth of a statement)

`MAPPING.md`, StartData row, says: "a time whose UTC form cannot be written (a year above 9999) fails with the serializer's error `the time cannot be written as RFC 3339 in UTC`, which the server answers `internal` with the text it gives now".

The current code does something else:
- `crates/gotoes-server/src/routes/window.rs:159-173` (`time_json`) refuses the time inside `open_read`, before any response is written.
- The refusal is `ErrorBody` `internal` with `the start could not be written: a time cannot be written as RFC 3339 in UTC` ("a time", with that prefix).
- The query route answers it as an error response (500) in place of the 200 (`query.rs:54-57`). The stream route sends it as `gotoes.error` in place of the start frame.
- The serializer's text (`gotoes-protocol/src/time_text.rs:53`, `NOT_IN_UTC`) is "the time cannot be written ...". That is a different sentence, with no prefix.

The row's rule, that the server serialises the new type and answers with the serializer's error, does not give "the text it gives now". It also fails at a different moment. If the query route writes the new `StartLine` through its `line` function (`query.rs:203-214`), as it writes every other line, the failure becomes a 200 followed by the error line `the line could not be written: the time cannot be written as RFC 3339 in UTC`. The stream route maps a serde error with no prefix (`stream.rs:177`).

This happens whenever the store reports a window time or a `from_time` whose UTC date falls after 9999-12-31, for example 9999-12-31T23:30:00-01:00. The workspace's `time` has no `large-dates`, so this offset conversion is the failure that can actually happen.

Fix: state that the server serialises the start before the 200 / before the start frame, as now, and the exact text it answers. Either keep today's text, in which case the serializer's text is not what is sent, or accept the new text as a change. The second is a behaviour change, not a wire-neutral refactor, and goes to the founder under decision 112.

### 2. Area B preamble: "the server's and the client's tests are unchanged" is not true as written (truth of a statement)

The functions these types replace have unit tests that cannot stay unchanged once the functions are removed:
- `crates/gotoes-server/src/routes/window/tests.rs` tests `window_json` (lines 20-45).
- `crates/gotoes-client/src/stream/window/tests.rs` tests `read_window` / `read_from_time`.

Fix: say that the integration tests and the route-level tests are unchanged, and that the unit tests of the removed functions move to `gotoes-protocol` (or say which of them are deleted and why).

### 3. `StartAt { After(Option<Seq>), NoSequence }`: a nested `Option` encodes a third state (Rust idiom, item 4)

The enum has three states, and the row states three meanings, but it spells the "before the first sequence" state as `After(None)`: "after nothing". That is the sentinel pattern inside an enum. A reader has to learn that `After(None)` means `after` 0, and a `match` needs two patterns to tell the three starts apart.

The idiomatic closed set is `StartAt { Beginning (or BeforeFirst), After(Seq), NoSequence }`. It is still exhaustive under decision 19's stated reason. Where the store's `QueryStart::start_after() -> Option<Seq>` needs bridging, a `From<Option<Seq>>` (or a constructor) does it. `after()` keeps its meaning.

The shape copies the server's crate-private `frame.rs::StartAt` (`frame.rs:74-85`). That is acceptable for a private item, not for a public one.

### 4. StartDecodeError row: its relation to `gotoes_protocol::Error` is left open (items 3 and 4)

The W-4 row (`MAPPING.md` line 1257) makes `gotoes_protocol::Error` "the crate's one error enum". It holds the response decoder's error `ErrorDecodeError` (`MalformedErrorBody`), which also implements `gotoes::StoreError` (kind `Other`).

The new row gives `StartDecodeError` neither: no variant in `Error`, no `From`, no `StoreError`. It also does not say why it differs from the one precedent it cites ("Opaque, as `ErrorDecodeError` is").

Fix: state whether `Error` gains a variant (it is `#[non_exhaustive]`, so it can) and whether `StoreError` is implemented, or record why not.

### 5. Dev server row: "a seed mismatch" cannot happen (truth of a statement)

The row lists "a seed mismatch" among the `OpenError`s the binary can meet. The binary calls `SqliteStore::open(<the value>)`, which opens with no seed (`crates/gotoes-sqlite/src/store.rs:108`). `OpenError::SeedMismatch` comes only from `OpenOptions::seeded_after` (`open.rs:127-136`). A database created by a seeded store and opened unseeded is not refused by that variant. `open.rs:127-136` refuses only a seed asked for that differs from the stored one.

Fix: drop it, or say that the binary asks for a seed (it does not).

### 6. Dev server row: two behaviours left unstated (items 2 and 7)

- **How `<path>` is written** in `cannot open the SQLite database <path>: ...`. The value is an `OsString` that need not be UTF-8. Slice H5's row, beside it, fixes the form of its value exactly (Rust's `Debug` form for a string, after `to_string_lossy`). This row does not say whether the path is written with `Display`, `Debug` or lossy, or quoted.
- **Where the check goes in the order.** H5's row fixes the order: arguments, then `GOTOES_DEV_SERVER_TRUST`, then the address. This row says only that the empty value is refused "before anything listens". When both the trust variable and the SQLite variable are wrong, which message is written depends on an order the row does not give. The row should also say, as the code implies (`main.rs:67-84`), that the file is opened after the address checks and before binding, so a bad file never binds.

Also: `OpenError`'s `Display` already starts with `sqlite: ` (`open.rs:70`), so the line reads `... <path>: sqlite: ...`. If that is meant, the row should show it.

### 7. SQLite rows settle, under standing approval, what decision 105 leaves open, and touch security: these go to the founder (item 2; decision 112)

Decision 105 asks for SQLite "as a server backend beside memory and PostgreSQL: a config option". The row's reading has a sound technical basis. `gotoes-server` is a library generic over `S` (`Server::new(store: Arc<S>)`, `crates/gotoes-server/src/server.rs:53-57`). It has no configuration surface and should not gain one: an application picks a store by type, and a runtime backend option in the library would mean dynamic dispatch or an enum of stores, which the generic design avoids. So within this repository the only place a runtime option can live is a binary, and an environment variable matches H5's one precedent. I agree the variable is the right place if there is to be an option at all.

But the row settles four things the decision does not, and the first two change the development binary's scope:
- **(a) A persistent backend in the development binary.** Until now the development binary serves a memory store only. Its crate description says "over a memory store", and its docs (`main.rs:1-3`) say the same. This makes it a server that keeps data across restarts.
- **(b) PostgreSQL gets no option beside SQLite.** The decision says "beside memory and PostgreSQL", but the binary gets no PostgreSQL option, so the "config option" chooses between two backends, not three.
- **(c) The container image.** It sets `GOTOES_DEV_SERVER_TRUST=every-caller` and listens on `0.0.0.0:8080` (`deploy/Dockerfile`). With the variable documented in `deploy/README.md` and a mounted volume, the image becomes a durable event store that serves every caller with no authorisation. Before, its data ended with the container. That is a security matter as well as scope.
- **(d) Reading "the server's existing tests run against it"** as the served kit, start and shutdown tests in `gotoes-sqlite/tests/served/`, after the PostgreSQL precedent. I find this reading reasonable.

Decision 112 sends "security; scope; ... any row that ... settles a behaviour the decisions leave open" to the founder first. So the SQLite rows should not be approved by the lead under decision 112. They should go to the founder with (a) to (c) stated as the choices they are.

### 8. Minor statements to correct (truth of a statement)

- **SqliteStore row.** It says decision 115 (a)'s busy timeout of 1 s "is for a tool that opens the file briefly, such as a backup". Decision 115 (a) (`PLAN.md` line 336) states the timeout and the bound it puts on the lock wait. It gives no such purpose. Say "allows", not "is for", or cite where that purpose is recorded.
- **Dev server row: the variable's name.** `GOTOES_DEV_SERVER_SQLITE` holds a path, but the name does not say so and can be read as a switch. H5's row gives reasons for its name and this row gives none. This is not a library API, so it is not a blocker: either give a reason or use `GOTOES_DEV_SERVER_SQLITE_PATH`.

## Not findings, noted

- **`StartExpected`.** It is `#[non_exhaustive]` and made from `Default` with `with_window` / `with_from_time`, and the row gives its reason. `Default` asking for neither matches the reconnect case (`live/start.rs:128-130`).
- **`StartData` and `StartLine`.** Both are `#[non_exhaustive]` and made with `Default` + `with_*` or `new`. Neither derives `Deserialize`, because decoding needs `StartExpected`, which is consistent with `ErrorBody::decode`.
- **Writing a `Seq` above `MAX_SEQUENCE`.** The types write one unchecked, while the decoder refuses it, and the row says the server checks first (`window.rs:51-53, 141-143`). This matches how `gotoes::Event` is written today.
- **Dependencies row.** It adds no external crate. `deploy/Dockerfile`'s build stage (`rust:1.97.0-slim-bookworm`) has a C compiler. The runtime stage (`distroless/cc-debian12`) carries glibc, and bundled SQLite is linked statically.
