Commit: 1d4bf28f3cd379467742594205c2b0b03177fc72
Verdict: pass

Rows-first review (founder decision 24) of slice B4's proposed rows: `MAPPING.md`, area S, "Reads by sequence, the wait and health (slice B4)", and the edit to slice B1's `Server` row, read with `TIDY.md`, "2026-12-05, slice B4". This is the confirm pass. Round 1 was on c0cdfe3f43c926db887061e9688a8cad7982abb9 and failed with six findings. This pass checks each of them against 1d4bf28 (`git diff c0cdfe3 1d4bf28 -- MAPPING.md TIDY.md`). No code is built, so `scripts/check full` was not run: the commits change only `MAPPING.md`, `TIDY.md` and this file. Go is `d9c89c7` (`/home/user/gotoes`). `PROTOCOL.md` is not in this repository; section 9 was read as the task quotes it.

## Round 1 findings, with their status at 1d4bf28

### 1. The `HealthReporter` bound shuts out one of the two Rust stores, and the row states the cost wrongly. Resolved.

The row now states what the bound shuts out:

- `gotoes_client::Client`, whose `health` is an async request;
- Go's `internal/eventclient.Client`, which has no `Health`;
- the orphan rule, and the wrapper that would have to forward every `EventStore` method.

"Each Go store" now reads "Go's two stores", and the citation is now `memorystore/health.go`. The constant `ok` for a store with no health is dropped, with the reason ("it would report a health nobody measured"). `TIDY.md` B4 item 1 puts three alternatives to the founder: (a) as built; (b) `with_health`, with a 404 when none is given; (c) an async health trait. The choice is the founder's, and the row and item now describe it truly.

### 2. The `{seq}` route's refusal rule does not hold for every segment it names. Resolved.

The row now says that `axum` matches a fixed path first:

- `GET /v1/events/query` and `GET /v1/events/batch` are B1's 404 `not_found`;
- `GET /v1/events/stream` is B3's route.

The remaining rule (a segment that is not an integer is 400) holds for every other segment, `GET /v1/events/wait` with no sequence among them.

### 3. Decision 33 is not addressed for the path and query integers. Resolved.

`{seq}` and `timeout_ms` now refuse `-0` ("a `-` and only zeros"). `7.0` and `1e0` are already refused because they are not integers to `i64`'s `FromStr`. `TIDY.md` B4 item 7 records that slice B3's `Last-Event-ID` reading still accepts `-0`, and leaves to the lead or founder whether decision 33 covers a header. That is the right place for it: this slice does not change B3's route.

### 4. Two unrecorded choices on `timeout_ms`. Resolved.

- An empty value (`timeout_ms=`, or `timeout_ms` with no `=`) is now the default. That matches Go's prototype, whose `Get` gives `""` in both cases and takes the default. The citation `internal/eventserver/server.go:333-340` is correct.
- A positive integer above `i64::MAX` is now read as the cap, as section 9 asks.

Both are recorded in `TIDY.md` B4 item 5.

### 5. `TIDY.md` B4 item 4 drops the row's caveat. Resolved.

Item 4 and the row now both state that Go's PostgreSQL store, with no reachable primary, answers first with an error wrapping `ErrPrimaryUnavailable`. They cite `postgresstore/store.go:157-160`, which is `primaryReadEndpoint` and its early return. They also state that the route, not asking the store, does not give that error.

### 6. The bound is put on methods that do not use it. Resolved.

`into_router` is now in its own `impl` block with `S: EventStore + HealthReporter + 'static`. `new`, `with_limits`, `with_stream_settings`, `limits` and `stream_settings` keep slice B1's `S: EventStore + 'static`. B1's row (`MAPPING.md:403`) says the same.

## New point at 1d4bf28 (not a finding)

- `TIDY.md`'s B4 list is now written in the order 1, 2, 3, 4, 5, 7, 6. CommonMark numbers an ordered list from its first item, so when rendered, the item written "7." (decision 33) shows as 6 and the item written "6." (`HEAD`) shows as 7. No row cites item 6 or 7, so no statement in `MAPPING.md` is made false. Moving item 7 after item 6 would make the rendered numbers match the written ones.

## Checked and found consistent (unchanged from round 1)

- The Go line citations and test names.
- `gotoes_protocol::wait_timeout`, `DEFAULT_WAIT_TIMEOUT` and `RequestLimits::max_wait_timeout`.
- Tokio's `timeout` polls the wait once before it reads the clock.
- `HealthState` has exactly three states, so the 200/503 mapping covers all of them.
- `TIDY.md` B4 items 2, 3 and 6.
- The snapshot-append row restates K2's row without changing it.

Items 1, 2 and 3 of `TIDY.md` B4 remain for the founder, as the rows say, before the slice is built.
