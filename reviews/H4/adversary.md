Commit: 269a6e324fe582e99c0148a84a57b752069505df
Verdict: fail

# Test adversary, slice H4, round 1

Base c0d7a1d03666970e8b5a8fe83b2518972a658ef7. Worktree at the commit under the scratch directory, with its own `CARGO_TARGET_DIR`. Each attempt was run with `timeout 600 cargo nextest run -p gotoes-server` and/or `-p gotoes-dev-server` (`--no-fail-fast`). Baseline: 353 tests, all pass. None of the attempts touches `gotoes-postgres`, so its `served_shutdown` test was not run against them.

## Summary

| # | Wrong implementation | Caught by | Class |
|---|---|---|---|
| M1 | wait checks the shutdown before reading its path and `timeout_ms` | `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` | caught |
| M2 | wait races the whole handler (caller resolution included) against the shutdown | none | (a) |
| M3 | stream races read-scope resolution and the query together against the shutdown | none | (a) |
| M4 | a stream not yet open at the shutdown gets its 200 and fails, but the observer is never told | none | (a) |
| M5 | `Shutdown::end` uses `watch::Sender::send`, which does not store the value when nothing is subscribed | `given_streams_ended_when_a_stream_arrives_...`, `given_waits_ended_when_a_wait_arrives_...` | caught |
| M6 | a stream the shutdown ends finishes cleanly (`None`) instead of failing the body | four tests in `routes::shutdown_tests` | caught |
| M7 | observer told `MaxDuration` instead of `RequestCancelled` | `given_an_open_stream_...`, `given_streams_ended_when_a_stream_arrives_...` | caught |
| M8 | `unless_ended` polls the shutdown before the future | `given_waits_ended_when_the_store_wait_returns_at_once_then_it_is_204` | caught |
| M9 | a `with_` server shares its parent's shutdown | `given_a_clone_and_a_with_server_...` | caught |
| M10 | stream returns early on shutdown once the caller is identified, before reading the request and resolving the scope | none | (a) |
| M11 | a second `end_streams_and_waits` flips the flag back | none | (c) |
| D1 | binary checks whether the store is held before shutting the runtime down | the SIGTERM/SIGINT binary tests, in 5 of 6 runs (a race) | caught, but only some of the time |
| D2 | binary never calls `Runtime::shutdown_timeout` | the SIGTERM/SIGINT binary tests, in 4 of 6 runs (a race) | (a): passed 2 of 6 runs |
| D3 | requests deadline is `DEFAULT_MAX_CONNECTION_DURATION` (300 s) instead of 15 s | none | (a) |
| D4 | binary never closes the memory store | none | no observable change (see below) |
| D5 | requests still in progress at the deadline give exit status 1 | none | (a) |
| D6 | signal thread stops after the first signal (a second signal is ignored) | `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once` | caught |
| D7 | second signal handled only while the serve future runs (the shape before cold-review F2) | none | (b) |

## Surviving variants of class (a) and (b)

### M2: the wait races its whole handler against the shutdown (class (a))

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
```

All 333 `gotoes-server` tests pass. While a wait's caller is still being resolved (an asynchronous `CallerResolver`, such as a credential checked over the network), or when one arrives later and its resolver does not answer on the first poll, the wait gets 408 `wait_timeout`. It should get the resolver's 401, or whatever its read checks give. MAPPING.md says: "its caller is resolved and its request read first, as before". Slice H4 tests this ordering for the stream only (`given_a_stream_whose_caller_is_being_resolved_when_streams_are_ended_then_it_is_401`). Wrapping the whole handler is the obvious careless way to write the race, and it changes the answer an authorised application gets.
**Test needed:** the wait form of that test: a wait for 1 on a server whose `CallerResolver` is held, `end_streams_and_waits`, then release the resolver with a refusal; expect 401.

### M3: the stream races scope resolution and the query together (class (a))

```diff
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

No test fails. While a stream's read scope is still being resolved (an asynchronous `ReadScopeResolver`, such as a membership lookup), a shutdown gets it 200 and a closed connection instead of 403. MAPPING.md: "its read scope resolved first, so a 401, 400 or 403 still answers it". TIDY item 3(b): "only the store's opening is raced against the shutdown". Only the 401 case is tested.
**Test needed:** a stream on a server whose read-scope resolver is held, `end_streams_and_waits`, then release the resolver with a refusal; expect 403.

### M4: the observer is not told about a stream that was not yet open (class (a))

```diff
diff --git a/crates/gotoes-server/src/routes/stream.rs b/crates/gotoes-server/src/routes/stream.rs
index 03081dc..7ac7f47 100644
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -97,11 +97,16 @@ pub(crate) async fn stream<S: EventStore>(
     let (opening, to_seq, ended): (_, _, Ended) = match opened {
         Ok(Some((opening, to_seq))) => (opening, to_seq, shared.shutdown.ended()),
         Err(body) => return error_response(&body),
-        Ok(None) => (
-            Box::pin(std::future::pending()) as Opening<_>,
-            None,
-            Box::pin(std::future::ready(())),
-        ),
+        Ok(None) => {
+            let frames = Frames::new(
+                Box::pin(std::future::pending()) as Opening<Visible<S::EventStream>>,
+                None,
+                &timing,
+                None,
+                Box::pin(std::future::ready(())),
+            );
+            return event_stream(frames, shared.stream.heartbeat);
+        }
     };
     let frames = Frames::new(opening, to_seq, &timing, observing, ended);
     event_stream(frames, shared.stream.heartbeat)
```

No test fails. Suppose a stream whose store had not opened its live query at the shutdown, which with PostgreSQL is a database round trip. It gets 200 and its body fails, but the observer hears neither `ConnectionOpened` nor `ConnectionClosed(RequestCancelled)`. MAPPING.md requires both "for one not yet open". `given_a_stream_not_yet_open_when_streams_are_ended_then_it_is_200_and_its_body_fails` uses no observer. The observed test of a stream arriving later goes through the `Ok(Some)` path, because the memory store opens at once. So the `Ok(None)` branch's observer is never checked.
**Test needed:** the `Unopened` test with an observer (`with_observer`), asserting `[(ConnectionOpened, None), (ConnectionClosed, Some(RequestCancelled))]`.

### M10: the stream returns early on shutdown before it reads the request (class (a))

```diff
diff --git a/crates/gotoes-server/src/routes/stream.rs b/crates/gotoes-server/src/routes/stream.rs
index 03081dc..2737a60 100644
--- a/crates/gotoes-server/src/routes/stream.rs
+++ b/crates/gotoes-server/src/routes/stream.rs
@@ -117,6 +117,9 @@ async fn open<S: EventStore>(
     timing: &Timing,
 ) -> Result<Option<(Opening<Visible<S::EventStream>>, Option<Seq>)>, ErrorBody> {
     let caller = identify(shared, head).await?;
+    if *shared.shutdown.is_ended() {
+        return Ok(None);
+    }
     let (filters, options) = read_request(head.uri.query(), head.headers.get(LAST_EVENT_ID))?;
     let to_seq = options.to_seq;
     let at_sequence = starts_at_sequence(&options.start);
diff --git a/crates/gotoes-server/src/shutdown.rs b/crates/gotoes-server/src/shutdown.rs
index 658c4c8..f649585 100644
--- a/crates/gotoes-server/src/shutdown.rs
+++ b/crates/gotoes-server/src/shutdown.rs
@@ -34,6 +34,8 @@ impl Shutdown {
         self.ended.send_replace(true);
     }
 
+    pub(crate) fn is_ended(&self) -> watch::Ref<'_, bool> { self.ended.borrow() }
+
     /// A future that completes once the streams and waits are ended: at
     /// once when they are already.
     pub(crate) fn ended(&self) -> Ended {
```

No test fails. A stream that arrives after the shutdown with an invalid request (a malformed `query`, a `Last-Event-ID` that is not a sequence) gets 200 and a closed connection instead of 400. The client then reconnects with the same bad request instead of reporting it. With authorisation, the same happens to a refused scope (403). The 401 still answers, because `identify` comes first. MAPPING.md and the doc comment on `Server::end_streams_and_waits` both say 400 and 403 still answer. A "return early if shutting down" check is the most natural careless way to write this.
**Test needed:** `end_streams_and_waits`, then a stream with an invalid request (for example `query=not-json`, or `Last-Event-ID: x`); expect 400 `invalid_request`. Ideally also a stream with a refused read scope after the shutdown; expect 403.

### D2, D3, D5: the binary's deadline path is not tested (class (a))

```diff
diff --git a/crates/gotoes-dev-server/src/main.rs b/crates/gotoes-dev-server/src/main.rs
index 76e2f27..bc39238 100644
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ -109,12 +109,9 @@ async fn serve(store: &Arc<MemoryStore>, address: std::net::SocketAddr) -> Resul
     let listener = listen(&server, listener);
     match serve_until_signal(listener, server, signals, REQUESTS_DEADLINE).await {
         Ended::InTime => Ok(()),
-        Ended::AtDeadline => {
-            report(
-                "gotoes-dev-server: requests still in progress at the shutdown deadline are ended",
-            );
-            Ok(())
-        }
+        Ended::AtDeadline => Err(
+            "requests still in progress at the shutdown deadline are ended".to_owned(),
+        ),
         Ended::Failed(message) => Err(message),
     }
 }
diff --git a/crates/gotoes-dev-server/src/main.rs b/crates/gotoes-dev-server/src/main.rs
index 76e2f27..52ce657 100644
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ -39,7 +39,7 @@ use shutdown::{Ended, os_signals, serve_until_signal};
 /// end. With [`RUNTIME_DEADLINE`] it stays below the 30 s after which
 /// Kubernetes, by default, kills a container it has asked to stop
 /// (`terminationGracePeriodSeconds`).
-const REQUESTS_DEADLINE: Duration = StreamSettings::DEFAULT_WRITE_TIMEOUT.get();
+const REQUESTS_DEADLINE: Duration = StreamSettings::DEFAULT_MAX_CONNECTION_DURATION.get();
 
 /// How long the serving runtime's shutdown may wait for blocking work, of
 /// which the routes start none: 5 s, so that the shutdown stays within
diff --git a/crates/gotoes-dev-server/src/main.rs b/crates/gotoes-dev-server/src/main.rs
index 76e2f27..00d9d5f 100644
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ -67,7 +67,6 @@ fn main() -> ExitCode {
     let ended = runtime.block_on(serve(&store, address));
     // Every connection still open, and its route, is dropped here
     // (`MAPPING.md` "Shutdown (slice H4)", step 3).
-    runtime.shutdown_timeout(RUNTIME_DEADLINE);
     let held = held_by_a_route(&store);
     store.close();
     match shutdown_result(ended, held) {
```

- D5 passes every run. A request still in progress at the deadline (for example an append whose body has not all arrived) makes the binary exit 1. MAPPING.md step 5 and TIDY 3(i) require exit 0 "whether or not the deadline passed".
- D3 passes every run. A request in progress keeps the binary up for 5 minutes, past Kubernetes' 30 s, after which the container is killed and the store is never closed.
- D2 passes in 2 of 6 runs. The two live-stream binary tests catch it only when a connection task still holds the router at the moment of the check. In the deadline path it always gives exit 1, because a route holds the store.

`src/shutdown/tests.rs` tests `serve_until_signal` and `Runtime::shutdown_timeout` with their own deadlines. Nothing tests `main`'s sequence: which deadline it passes, how it maps `AtDeadline`, and that it shuts the runtime down before the check.
**Test needed:** a binary test like `given_a_request_in_progress_when_the_binary_receives_a_second_signal_then_it_exits_1_at_once`, but with one signal. The test sends part of an append, sends SIGTERM, and expects exit 0 with the lines `requests still in progress at the shutdown deadline are ended` and `shut down`, within the 15 s deadline plus a margin and not before it. That test takes about 15 s. The alternative, consistent with "no test-only behaviour in library code", is to move steps 2 to 5 of `main` into a function that takes the two deadlines as arguments, test it with short deadlines, and have `main` pass the constants. A unit test that `REQUESTS_DEADLINE == StreamSettings::DEFAULT_WRITE_TIMEOUT.get()` and `REQUESTS_DEADLINE + RUNTIME_DEADLINE < 30 s` refuses D3 on its own.

### D7: a second signal is handled only while the serve future runs (class (b))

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

All 20 `gotoes-dev-server` tests pass. This is the shape cold review F2 refused, and the variant takes no intent: it was the earlier version of this slice. It differs from the built code only when the second signal arrives after the serve future has returned, during `Runtime::shutdown_timeout`, the reference check and the store's close. With the memory store and no blocking work, that lasts milliseconds, so the inputs that tell the two apart are outside realistic use. That makes it class (b), which fails the slice under the rule.
**Test needed:** test the signal thread with no serving flow attached. For example, a test that runs the test binary itself as a child process (filtered to a helper test that calls `os_signals()`, ignores the receiver and parks on a plain thread), sends SIGTERM twice, and expects exit status 1 and `a second signal: exiting at once`. D7 does not exit, because nothing polls the serve future. Running `listen_for_signals` in a child process this way needs no test-only library code.

## Class (c) variants that passed

### M11: a second call flips the flag back

```diff
diff --git a/crates/gotoes-server/src/shutdown.rs b/crates/gotoes-server/src/shutdown.rs
index 658c4c8..64daa63 100644
--- a/crates/gotoes-server/src/shutdown.rs
+++ b/crates/gotoes-server/src/shutdown.rs
@@ -31,7 +31,7 @@ impl Shutdown {
 
     /// Ends the streams and waits, now and at each later request.
     pub(crate) fn end(&self) {
-        self.ended.send_replace(true);
+        self.ended.send_modify(|ended| *ended = !*ended);
     }
 
     /// A future that completes once the streams and waits are ended: at
```

No test calls `end_streams_and_waits` twice. With the toggle, a second call starts serving streams and waits again. Writing `!*ended` takes intent, so this is class (c). **Test that would refuse it:** call `end_streams_and_waits` twice, then a stream (200, body fails at once) and a wait (408 at once) still arrive ended. That covers MAPPING.md's "A second call does nothing more".

## Variants with no observable change

### D4: the binary never closes the memory store

```diff
diff --git a/crates/gotoes-dev-server/src/main.rs b/crates/gotoes-dev-server/src/main.rs
index 76e2f27..f51e4fb 100644
--- a/crates/gotoes-dev-server/src/main.rs
+++ b/crates/gotoes-dev-server/src/main.rs
@@ -69,7 +69,6 @@ fn main() -> ExitCode {
     // (`MAPPING.md` "Shutdown (slice H4)", step 3).
     runtime.shutdown_timeout(RUNTIME_DEADLINE);
     let held = held_by_a_route(&store);
-    store.close();
     match shutdown_result(ended, held) {
         Ok(()) => {
             report("gotoes-dev-server: shut down");
```

All tests pass. The process exits straight after this point, so for the memory store no output, exit status or client-visible behaviour changes. I record it because MAPPING.md step 4 says the store is closed. No test at process level can see it.

## Caught

M1, M5, M6, M7, M8, M9 and D6 were refused by the tests named in the summary table, on every run. D1 was refused in 5 of 6 runs, by a race in the two live-stream binary tests (whether a connection task still holds the router at the check). The deadline-path test asked for under D2/D3/D5 would refuse it on every run.

## Tests needed (round 1 failures)

1. Wait: a caller resolution in progress at the shutdown is still answered 401 (M2).
2. Stream: a read-scope resolution in progress at the shutdown is still answered 403 (M3).
3. Stream not yet open at the shutdown, with an observer: `ConnectionOpened`, then `ConnectionClosed(RequestCancelled)` (M4).
4. Stream after the shutdown with an invalid request: 400 (and, with authorisation, a refused scope: 403) (M10).
5. Binary: a request in progress at the requests deadline, one signal, exit 0 with the deadline line and `shut down`, after the deadline and within it plus a margin; or `main`'s steps 2 to 5 moved into a function tested with short deadlines, plus a check of the constants (D2, D3, D5).
6. Signal thread: a second signal exits 1 with no serve future being polled (D7).
