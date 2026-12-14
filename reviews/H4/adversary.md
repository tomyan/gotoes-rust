Commit: de2088a188c5719da3d437135be0cffc48c54ee6
Verdict: capped

# Test adversary, slice H4, round 2 (the last)

Base c0d7a1d03666970e8b5a8fe83b2518972a658ef7; round 1 reviewed 269a6e3. A fresh worktree at de2088a, with its own `CARGO_TARGET_DIR`. Each attempt was run with `timeout 600 cargo nextest run -p gotoes-server` or `-p gotoes-dev-server` (`--no-fail-fast`). Baseline: 360 tests, all pass. Between 269a6e3 and de2088a the `gotoes-server` library code did not change; only its tests did. So every round-1 server variant applies unchanged. The binary's last steps moved into `close_after` and `serving_result`.

## Summary

| # | Wrong implementation | Round 2 result | Class |
|---|---|---|---|
| M2 | wait races its whole handler against the shutdown, caller resolution included | **passes** | (a) |
| M3 | stream races read-scope resolution and the query together against the shutdown | **passes** | (a) |
| M4 | the observer is not told about a stream that was not yet open | refused by `given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails` | caught |
| M5 | `watch::Sender::send` with no receivers | refused by three tests | caught |
| M8 | `unless_ended` polls the shutdown first | refused by `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` | caught |
| M9 | a `with_` server shares the shutdown | refused by `given_a_clone_and_a_with_server_...` | caught |
| M10 | stream returns early on shutdown before reading the request | refused by `given_streams_ended_when_a_stream_with_a_refused_request_arrives_then_it_is_400` | caught |
| M11 | a second call flips the flag back | refused by `given_streams_and_waits_ended_twice_then_a_stream_and_a_wait_are_still_ended` | caught |
| M12 (new) | stream races the whole `open` (caller resolution included) against the shutdown | **passes** | (a) |
| D1 | `close_after` checks whether the store is held before shutting the runtime down | refused by `given_a_route_still_holding_the_store_then_close_after_drops_it_and_closes_the_store` | caught |
| D2 | `close_after` does not shut the runtime down | refused by the same test | caught |
| D3 | `REQUESTS_DEADLINE` is 300 s | refused by `given_the_binary_then_its_deadlines_are_15_s_and_5_s` | caught |
| D3b (new) | `main` passes `DEFAULT_MAX_CONNECTION_DURATION` to `serve` instead of `REQUESTS_DEADLINE` | nextest passes; refused by the gate's lints (`REQUESTS_DEADLINE` is never used, and clippy runs with `-D warnings`) | caught by the gate |
| D4 | `close_after` does not close the store | refused by `given_a_route_still_holding_the_store_...` (`StartError::Closed`) | caught |
| D5 | `serving_result` maps `AtDeadline` to an error | refused by `given_each_way_serving_ends_then_the_serving_result_is_as_the_row_says` | caught |
| D7 | second signal handled only while the serve future runs | **passes** | (b) |
| D8 (new) | `main` swaps the two deadlines: `serve(.., RUNTIME_DEADLINE)` and `close_after(.., REQUESTS_DEADLINE)` | **passes** | (a) |
| D9 (new) | `close_after` ignores how serving ended | refused by `given_an_address_already_in_use_then_the_binary_exits_with_status_1` | caught |

## Surviving variants

### M2 and M3: the new tests do not refuse them, because of the order of their steps (class (a))

The round-1 diffs apply unchanged:

```diff
diff --git a/crates/gotoes-server/src/routes/read.rs b/crates/gotoes-server/src/routes/read.rs
index 606039b..5a6795a 100644
--- a/crates/gotoes-server/src/routes/read.rs
+++ b/crates/gotoes-server/src/routes/read.rs
@@ -117,13 +117,7 @@ pub(crate) async fn wait<S: EventStore>(
         // `elapsed` is compared with `limit`, never added to an instant:
         // a cap may be as long as `Duration::MAX`.
         let started = Instant::now();
-        let waiting = tokio::time::timeout(limit, shared.store.wait_for_sequence(seq));
-        let Some(waited) = unless_ended(waiting, shared.shutdown.ended()).await else {
-            return Err(ErrorBody::new(
-                ErrorKind::WaitTimeout,
-                format!("sequence {seq} was not visible to queries before the server shut down"),
-            ));
-        };
+        let waited = tokio::time::timeout(limit, shared.store.wait_for_sequence(seq)).await;
         match waited {
             Ok(Ok(())) => Ok(()),
             Ok(Err(error)) if started.elapsed() < limit => {
@@ -138,6 +132,14 @@ pub(crate) async fn wait<S: EventStore>(
             )),
         }
     };
+    let answer = async {
+        unless_ended(answer, shared.shutdown.ended()).await.unwrap_or_else(|| {
+            Err(ErrorBody::new(
+                ErrorKind::WaitTimeout,
+                "the wait was not answered before the server shut down".to_owned(),
+            ))
+        })
+    };
     match answer.await {
         Ok(()) => StatusCode::NO_CONTENT.into_response(),
         Err(body) => error_response(&body),
diff --git a/crates/gotoes-server/src/routes/stream.rs b/crates/gotoes-server/src/routes/stream.rs
index 03081dc..8d0cada 100644
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -121,10 +121,16 @@ async fn open<S: EventStore>(
     let to_seq = options.to_seq;
     let at_sequence = starts_at_sequence(&options.start);
     let reads = async {
-        let access = read_access(caller.as_ref(), filters).await?;
-        let query = shared.store.query_events(access.filters, options);
-        let events = unless_ended(query, shared.shutdown.ended()).await;
-        Ok::<_, ErrorBody>((events, access.filter_map))
+        let opened = unless_ended(async {
+            let access = read_access(caller.as_ref(), filters).await?;
+            let events = shared.store.query_events(access.filters, options).await;
+            Ok::<_, ErrorBody>((events, access.filter_map))
+        }, shared.shutdown.ended()).await;
+        match opened {
+            Some(Ok((events, filter_map))) => Ok((Some(events), filter_map)),
+            Some(Err(body)) => Err(body),
+            None => Ok((None, None)),
+        }
     };
     let (events, filter_map) = tokio::time::timeout_at(timing.closes_at, reads)
         .await
```

`given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401` and `given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403` both call `server.end_streams_and_waits(); release.notify_one();` with no await between the two calls. Both the shutdown and the resolver become ready before the request's task next runs. `unless_ended` polls the guarded future first, so the resolver's refusal wins even when the race wraps the resolver. These tests pass with or without M2/M3.

I checked this. With a `tokio::time::sleep(Duration::from_millis(20)).await` between `end_streams_and_waits()` and `release.notify_one()` in the three held-resolver tests, the code at de2088a passes all 13 `shutdown_tests`. M2 then fails `given_a_wait_whose_caller_is_being_resolved_...` and M3 fails `given_a_stream_whose_read_scope_is_being_resolved_...`.

**Test that would refuse them:** the same tests, with a yield long enough for the request's task to see the shutdown (for example the 20 ms sleep) between `end_streams_and_waits()` and `release.notify_one()`.

### M12 (new): the stream races its whole `open` against the shutdown (class (a))

```diff
diff --git a/crates/gotoes-server/src/routes/stream.rs b/crates/gotoes-server/src/routes/stream.rs
index 03081dc..9b7c5ac 100644
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -85,7 +85,9 @@ pub(crate) async fn stream<S: EventStore>(
         heartbeat: shared.stream.heartbeat,
         closes_at: after(shared.stream.max_connection_duration.get()),
     };
-    let opened = open(&shared, &head, &timing).await;
+    let opened = unless_ended(open(&shared, &head, &timing), shared.shutdown.ended())
+        .await
+        .unwrap_or(Ok(None));
     let observing = shared.observer.as_ref().map(|observer| Observing {
         observer: Arc::clone(observer),
         head,
```

All 337 `gotoes-server` tests pass. While a stream's caller is still being resolved, a shutdown gets it 200 and a closed connection instead of 401. This is the cold-review F1 behaviour. `given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401` should refuse it, but has the same ordering flaw as the tests above. **Test that would refuse it:** that test with a yield between `end_streams_and_waits()` and `release.notify_one()`. Checked: with the 20 ms sleep, the code at de2088a passes it.

### D8 (new): `main` swaps the two deadlines (class (a))

```diff
diff --git a/crates/gotoes-dev-server/src/main.rs b/crates/gotoes-dev-server/src/main.rs
index f5673a2..4800970 100644
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ -64,8 +64,8 @@ fn main() -> ExitCode {
     if let Err(error) = runtime.block_on(async { store.start() }) {
         return failed(&error.to_string());
     }
-    let ended = runtime.block_on(serve(&store, address, REQUESTS_DEADLINE));
-    match close_after(runtime, &store, ended, RUNTIME_DEADLINE) {
+    let ended = runtime.block_on(serve(&store, address, RUNTIME_DEADLINE));
+    match close_after(runtime, &store, ended, REQUESTS_DEADLINE) {
         Ok(()) => {
             report("gotoes-dev-server: shut down");
             ExitCode::SUCCESS
```

All 23 `gotoes-dev-server` tests pass, and both constants stay in use, so no lint objects. Requests in progress at a signal get 5 s instead of 15 s; a request still running between 5 and 15 s is cut off. The runtime's shutdown may wait 15 s. The total is unchanged, so the Kubernetes bound still holds. I class it (a): the two constants are both shutdown deadlines, used on adjacent lines, and an author who confused their names would write exactly this. It takes no single-input edit or knowledge of a test. It could be argued (c), because it needs both names wrong and swapped. **Test that would refuse it:** one that pins which deadline `main` gives to which step. Either `main`'s sequence moves into a function that takes the two deadlines, with a test that the requests deadline goes to `serve_until_signal`. Or a binary test with a partial append and one signal, checking the binary does not exit before 15 s (slow: about 15 s).

### D7: a second signal is handled only while the serve future runs (class (b)), not addressed

```diff
diff --git a/crates/gotoes-dev-server/src/shutdown.rs b/crates/gotoes-dev-server/src/shutdown.rs
index 2d53f52..f735e36 100644
--- a/crates/gotoes-dev-server/src/shutdown.rs
+++ b/crates/gotoes-dev-server/src/shutdown.rs
@@ -64,7 +64,13 @@ where
     // The receiver lives in `graceful`, which `axum` holds until it
     // completes.
     let _ = signalled.send(());
-    closed_within(serving, deadline).await
+    tokio::select! {
+        ended = closed_within(serving, deadline) => ended,
+        () = next(&mut signals) => {
+            crate::report("gotoes-dev-server: a second signal: exiting at once");
+            std::process::exit(1);
+        }
+    }
 }
 
 /// Waits for the first signal; `Some` of [`Ended::Failed`] when `serving`
@@ -156,10 +162,7 @@ async fn listen_for_signals(
             _ = interrupt.recv() => {}
             _ = terminate.recv() => {}
         }
-        if count > 0 {
-            crate::report("gotoes-dev-server: a second signal: exiting at once");
-            std::process::exit(1);
-        }
+        let _ = count;
         let _ = forward.send(());
     }
 }
```

All 23 `gotoes-dev-server` tests pass. As in round 1, it differs only when the second signal arrives after the serve future has returned, during `Runtime::shutdown_timeout`, the reference check and the close. That lasts milliseconds with the memory store. **Test that would refuse it:** a child-process test of `os_signals` with no serve future being polled (the test binary re-run, filtered to a helper that calls `os_signals()` and parks a plain thread). Two SIGTERMs; expect exit 1 and `a second signal: exiting at once`.

## Class (c) variants that passed

None.

## Caught

M4, M5, M8, M9, M10 and M11 (server), and D1, D2, D3, D4, D5 and D9 (binary), are refused by the tests named in the summary. D3b is refused by the gate's `clippy -D warnings` stage, not by nextest. The new `close_after` test refuses both D1 and D2 every time, not by a race as in round 1.

## Entries for TIDY.md

1. `reviews/H4/adversary.md`, M2, class (a): the wait route may race its whole handler, caller resolution included, against the shutdown, and answer 408 to a wait whose caller is being resolved. Test that would refuse it: `given_a_wait_whose_caller_is_being_resolved_when_waits_are_ended_then_it_is_401` with a yield (for example `tokio::time::sleep(20 ms)`) between `end_streams_and_waits()` and `release.notify_one()`.
2. `reviews/H4/adversary.md`, M3, class (a): the stream route may race read-scope resolution and the query together against the shutdown, and send 200 and a close instead of 403. Test that would refuse it: `given_a_stream_whose_read_scope_is_being_resolved_when_streams_are_ended_then_it_is_403` with the same yield before the release.
3. `reviews/H4/adversary.md`, M12, class (a): the stream route may race its whole `open`, caller resolution included, against the shutdown, and send 200 and a close instead of 401 (cold-review F1). Test that would refuse it: `given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401` with the same yield before the release.
4. `reviews/H4/adversary.md`, D8, class (a): `main` may swap `REQUESTS_DEADLINE` and `RUNTIME_DEADLINE` between `serve` and `close_after`, so requests get 5 s instead of 15 s. Test that would refuse it: one that pins the requests deadline to `serve_until_signal`. Either `main`'s steps go into a function that takes both deadlines, tested for which goes where, or a binary test with one signal and a partial append, checking that the binary does not exit before 15 s.
5. `reviews/H4/adversary.md`, D7, class (b): the second signal may be handled only while the serve future runs (the shape cold-review F2 refused), so a second signal during the runtime's shutdown is ignored. Test that would refuse it: a child-process test of `os_signals` with no serve future being polled; two SIGTERMs; expect exit 1 and `a second signal: exiting at once`.
