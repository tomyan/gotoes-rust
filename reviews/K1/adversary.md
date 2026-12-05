Commit: 4099a5f0b43531d8b9d56196da89457870b1e6ed
Verdict: fail

Test adversary, round 1 of at most two, for slice K1 (`crates/gotoes-client`), base `8fa936d`.

Each attempt was applied alone to a worktree of `4099a5f` and run with `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client --no-fail-fast`. The unchanged commit passes all 69 tests. The reference is `MAPPING.md`, section "HTTP client, the requests that are not streams (slice K1 ...)", and `PROTOCOL.md`.

Ten wrong implementations passed: four of class (a) and six of class (b). Two more passed but change no result (listed at the end).

## Passed, class (a)

### A1. An empty host is accepted (`BaseUrlReason::NoHost` for `http://:8080`)

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
@@ -77,7 +77,7 @@ pub(crate) fn path_prefix(url: &Uri) -> Result<String, BaseUrlError> {
-    if url.host().is_none_or(str::is_empty) {
+    if url.host().is_none() {
```

No test caught it. `http::Uri` parses `http://:8080` with `host() == Some("")`, so this branch can be reached. With the variant, `Client::new` returns `Ok` and every request then fails with a connection error, where the row promises `BaseUrlError` with `NoHost`. An application builds this URL whenever its host variable is empty (`http://${HOST}:8080`). No test uses `NoHost` at all.
Test needed: `Client::new("http://:8080")` and `Client::new("http://:8080/quote-store")` are refused with `BaseUrlReason::NoHost` and the text `base URL http://:8080/: a host is required`.

### A2. A batch whose attempt timed out is sent again

```diff
--- a/crates/gotoes-client/src/transport_error.rs
+++ b/crates/gotoes-client/src/transport_error.rs
@@ -52,8 +52,8 @@ impl TransportError {
-            Failure::Connect(_) => true,
-            Failure::Exchange(_) | Failure::TimedOut(_) => retry == Retry::AfterAnyFailure,
+            Failure::Connect(_) | Failure::TimedOut(_) => true,
+            Failure::Exchange(_) => retry == Retry::AfterAnyFailure,
```

No test caught it. The tests check a batch only after a closed connection (`batch::given_a_batch_whose_connection_closes_unanswered_then_it_is_not_sent_again`) and after a refused connection. A timeout is never tested on a batch. With this variant, a batch the server is slow to answer is sent a second time, and it may be stored twice, which the retries row exists to prevent. Treating a timeout as "nothing was sent" is an easy mistake to make.
Test needed: a batch against a server that answers later than `request_timeout` (`Step::Late`, with a retry deadline that allows more attempts) is a `TransportError` with `is_timeout()`, and the server receives exactly one request.

### A3. The attempt deadline covers the response head only, not the body

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -143,10 +143,7 @@ impl Client {
-        let sent = self.send(self.http_request(request)?);
-        tokio::time::timeout(deadline, sent)
-            .await
-            .unwrap_or(Err(Failure::TimedOut(deadline)))
+        self.send(self.http_request(request)?, deadline).await
@@ -172,8 +169,8 @@ impl Client {
-    async fn send(&self, request: Request<Full<Bytes>>) -> Result<Received, Failure> {
-        let response = self.http.request(request).await.map_err(|error| {
+    async fn send(&self, request: Request<Full<Bytes>>, deadline: Duration) -> Result<Received, Failure> {
+        let response = tokio::time::timeout(deadline, self.http.request(request)).await.map_err(|_| Failure::TimedOut(deadline))?.map_err(|error| {
```

No test caught it. Every timeout test delays the whole response (`Step::Late`), and the cut-off-body test closes the connection. No test has a server that sends the head and then stalls inside the body. With the variant, such a server or proxy makes the call hang with no deadline. That contradicts `Settings::request_timeout` ("from sending the request to reading the whole response") and the rule that every wait has a deadline.
Test needed: a server that writes `HTTP/1.1 200 OK`, `content-length: 100` and part of the body, then keeps the connection open. The call must end with `is_timeout()` within about `request_timeout`.

### A4. The retry deadline is counted from the first failure, not the first attempt's start

```diff
--- a/crates/gotoes-client/src/exchange.rs
+++ b/crates/gotoes-client/src/exchange.rs
@@ -117,7 +117,7 @@ impl Client {
-        let started = Instant::now();
+        let mut started: Option<Instant> = None;
@@ -125,6 +125,7 @@ impl Client {
                 Err(failure) => TransportError::new(&request.route(), failure),
             };
+            let started = *started.get_or_insert_with(Instant::now);
```

No test caught it. In every attempt-count test the first attempt fails at once (`Step::Hang`), so the two clocks agree. With the defaults (30 s attempt, 10 s retry deadline), the documented rule makes no second attempt after a first attempt that timed out. The variant makes further 30 s attempts, so a call against a hung server takes minutes instead of 30 s.
Test needed: `request_timeout` 300 ms, `retry_deadline` 200 ms, and a server that answers later than 300 ms. Expect one request received and a timeout error.

## Passed, class (b)

### B1. Health at status 400 is not read as an error response

```diff
--- a/crates/gotoes-client/src/read.rs
+++ b/crates/gotoes-client/src/read.rs
-        status if status.as_u16() >= 400 => Err(refusal(route, answer)),
+        status if status.as_u16() > 400 => Err(refusal(route, answer)),
```

No test caught it. `read_health` has its own `>= 400` boundary, and the health tests use only 401, 500 and 503. With the variant, a 400 error body on `GET /v1/health` becomes "the route answers with 200 OK or 503" instead of `Error::Refused`. A server does not send 400 for health, so the input is outside realistic use, but the mistake is an ordinary off-by-one.
Test needed: health answered 400 `{"error":{"kind":"invalid_request","message":"..."}}` is `Error::Refused`.

### B2. Only `https` and a missing scheme are refused

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
-    if url.scheme() != Some(&Scheme::HTTP) {
+    if url.scheme().is_none() || url.scheme() == Some(&Scheme::HTTPS) {
```

No test caught it. The tests refuse `https://...` and `/v1` only. With the variant, `ws://host`, `ftp://host` and `grpc://host` are accepted and then spoken to over `http://`.
Test needed: `ws://quotes.internal` (and one more scheme) is refused with `SchemeNotHttp`.

### B3. An empty query (`http://host/?`) is accepted

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
-    if url.query().is_some() {
+    if url.query().is_some_and(|query| !query.is_empty()) {
```

No test caught it. `http::Uri` reports `query() == Some("")` for a trailing `?`.
Test needed: `http://quotes.internal/?` is refused with `BaseUrlReason::Query`.

### B4. Only one trailing `/` is removed from the prefix

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
-    Ok(url.path().trim_end_matches('/').to_owned())
+    Ok(url.path().strip_suffix('/').unwrap_or(url.path()).to_owned())
```

No test caught it. The row says "without its trailing `/` characters". The test covers `quote-store` and `quote-store/` only. With the variant, `http://gateway/quote-store//` sends `/quote-store//v1/events`.
Test needed: add `quote-store//` to `append::given_a_base_url_with_a_path_then_the_route_is_under_it`, and `http://host//` giving `/v1/events`.

### B5. User information without a password is accepted

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
-        .is_some_and(|authority| authority.as_str().contains('@'))
+        .is_some_and(|authority| authority.as_str().split('@').next().is_some_and(|info| info.contains(':') && authority.as_str().contains('@')))
```

No test caught it. The only case is `user:secret@`. With the variant, `http://token@quotes.internal` is accepted, and its token is put on the request line's authority instead of being refused.
Test needed: `http://token@quotes.internal` is refused with `UserInformation`.

### B6. A health body's state is checked against the status

```diff
--- a/crates/gotoes-client/src/read.rs
+++ b/crates/gotoes-client/src/read.rs
-            decode(route, answer).map_err(|_| refusal(route, answer))
+            decode::<HealthResponse>(route, answer)
+                .map_err(|_| refusal(route, answer))
+                .and_then(|health| if health.state.to_string() == "ok" { Err(malformed(route, answer, "ok at 503")) } else { Ok(health) })
```

No test caught it. The row says "a 200 with `failed` or a 503 with `ok` is returned as sent". The tests use only 200 with `degraded`/`ok`/unknown and 503 with `failed`. An author who validates state against status would write this. The same holds for refusing a 200 with `failed`.
Test needed: a 503 with `"state":"ok"` and a 200 with `"state":"failed"` are both returned as sent.

## Caught

- `may_start` ignores the wait (`elapsed <= retry_deadline`). Caught by `retry::given_no_answer_then_attempts_are_made_100_ms_apart_doubling_until_the_retry_deadline` and `exchange::tests::given_an_attempt_that_would_start_at_the_retry_deadline_then_it_may_and_after_it_it_may_not`.
- An error body decoded at a fixed status, not the response's. Caught by `errors::given_an_unknown_kind_then_its_text_and_the_status_are_kept_and_no_kind_is_guessed` and `errors::given_each_kind_...`.
- `Authorization` sent only on requests with a body. Caught by `health::given_an_authorization_value_then_health_sends_it_too`.
- `request_timeout + extra_time` with `+` (panics on overflow). Caught by `read::given_a_wait_timeout_then_it_is_sent_in_whole_milliseconds`.
- `expect_status` with `> 400`. Caught by `errors::given_each_kind_...` and `errors::given_an_error_status_without_an_error_body_...`.
- `Error::source` returning the held error itself. Caught by `retry::given_an_attempt_past_its_deadline_then_it_is_a_timeout_and_is_made_again` and `public_api::given_only_public_items_then_a_refused_url_is_the_crate_error`.
- The wait's extra time not added to the attempt. Caught by `read::given_a_wait_then_the_attempt_has_the_wait_beyond_the_request_timeout`.

## Passed, class (c) or no change in result

- `Failure::Build(_) => true` (a request that cannot be built is retried). No test caught it. I found no base URL that reaches `Failure::Build`: `http://:8080`, `http://host/a%ZZ`, `http://host:99999/`, `http://[fe80::1%25eth0]/`, `http://host/{x}` and `http://host/a"b` all build, or are refused earlier. So the variant changes no result that I could produce. A test would need a URL that `Client::new` accepts and `Request::builder` refuses. If none exists, the `Build` branch is dead code.
- `request_timeout.checked_add(extra_time).unwrap_or(extra_time)` in place of `saturating_add`. No test caught it. It is equivalent in effect: on overflow both give a deadline beyond any run.
- Not run because no public API can observe them: dropping `set_sensitive(true)` from `with_authorization`, which hyper's HTTP/1 path ignores, and sending `Content-Type: application/json` on `GET`s. Neither changes any result an application can see.
