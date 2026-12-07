Commit: 9222bba80b860c6c02dbaf6995025bd43f2409f7
Verdict: pass

# Test adversary, slice B5, round 2

Round 1 reviewed 5f67c5e5722751599969ac3adfbd671bcf1af40d. It found 46
attempts, one class (a) survivor (s22), and gave `Verdict: fail`. This
round reviews 9222bba (`git diff 5f67c5e 9222bba`). It checks that s22 is
now refused. It then tries again what the changed checks might let through:
- only defined response fields are compared;
- media types are compared without parameters;
- the heartbeat deadline is three stated intervals plus 500 ms;
- frames are parsed by the event stream format;
- `other_methods` no longer requires a status of 400 or above;
- `any_refusal` no longer requires a non-empty message;
- the stream request with no `query` is no longer checked;
- `TestWaitForSequence` runs on both stores.

Each attempt was applied alone to a fresh worktree at 9222bba and run with
`CARGO_BUILD_JOBS=4 timeout 400 cargo nextest run -p gotoes-server -p gotoes-client --no-fail-fast`
(434 tests).

8 attempts this round: 6 refused, 2 passed. Both passing variants are
class (c). No class (a) or (b) variant passed.

## s22 re-checked: refused

```diff
--- a/crates/gotoes-server/src/routes/stream.rs  (read_request)
     let request: QueryRequest = serde_json::from_slice(&json)
-        .map_err(|error| ErrorBody::new(ErrorKind::InvalidRequest, error.to_string()))?;
+        .map_err(|_e| ErrorBody::new(ErrorKind::InvalidRequest, "the query parameter is malformed"))?;
```

Refused by `protocol streams::given_a_stream_request_the_server_refuses_then_it_has_the_error_body`
(through `named_in_the_query`).

## Refused attempts

- s23: a stream request with no `query` read as `{}` (every event), now
  that the protocol suite no longer checks it:
  `.ok_or_else(|| refused("the request has no `query` parameter"))?` replaced
  with `.unwrap_or_else(|| b"{}".to_vec())`. Refused by
  `routes::stream::request_tests::given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query`.
- s24: heartbeats sent at twice the interval the header states
  (`heartbeat.get() * 2` in `routes/stream/frames.rs`), aimed at the new
  three-intervals-plus-500-ms bound. Refused by
  `routes::stream::timing_tests::given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval`,
  `timing_tests::given_the_longest_durations_then_a_stream_is_served`.
- s25: the first heartbeat delayed to three intervals
  (`interval_at(after(interval * 3), interval)`). Refused by
  `timing_tests::given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval`.
- s26: `POST /v1/health` answered with health, now that `other_methods`
  accepts a status below 400 (`.post(health::<S>)` added to the route).
  Refused by `routes::health_tests::given_another_method_then_it_is_not_found`.
- s28: `/v1/events` routed with `axum::routing::any(append::<S>)`, so every
  method appends. Refused by
  `routes::append_tests::given_an_unknown_path_or_another_method_then_it_is_not_found`
  (it sends `GET /v1/events`).

The loosened field comparisons were read against PROTOCOL.md rather than
mutated blindly:
- `event_object` still compares every field section 8 defines
  (`seq`, `id`, `owner`, `created`, `schema_type`, `aggregate_type`,
  `aggregate_id`, `namespace`, `origin.actor`), and checks that `erasure`
  and `origin.agent` are absent.
- `query_lines` still wants a last line whose `done` is JSON `true` and that
  holds no `event`.
- `assert_event` wants `id`, `event` and `data` exactly once each.
- `media_type` still compares the essence exactly.
- The `nothing_stored` change (`lines.len() == 1`) is equivalent, because
  `query_lines` checks that the last line is the done line.

What these now accept is extra response fields, field order and media-type
parameters. Section 2 ("a server may add response fields") and the event
stream format allow all three, so they are not wrong implementations.

## Class (c) variants that passed

Neither of these fails the slice (founder decision, 2026-11-29). Both are
listed so that the founder can read what the rule let through.

### s27: `DELETE /v1/events` appends an event

```diff
--- a/crates/gotoes-server/src/server.rs
+++ b/crates/gotoes-server/src/server.rs
-            .route("/v1/events", post(append::<S>))
+            .route("/v1/events", post(append::<S>).delete(append::<S>))
```

434 passed. In round 1 `other_methods` required a status of 400 or above
for `DELETE /v1/events`, so it would have refused this. Since 9222bba it
checks the body only when the status is 400 or above, and the older
`append_tests` case sends `GET /v1/events`, not `DELETE`. Class (c): the
edit names one method on one route on purpose. The careless form, `any()`,
is refused (s28).

Test that would refuse it: in `other_methods`, require that a
method a path does not serve stores nothing and is not answered 200. For
example, after `DELETE /v1/events` with an append body, query the
request's namespace and want no event. Section 2 leaves the status open, so
this checks the effect rather than a status.

### s17: `not_found` written with an empty `message`

```diff
--- a/crates/gotoes-server/src/routes/error_body.rs  (not_found)
-        "the server has no route for this method and path",
+        "",
```

434 passed. In round 1 only the protocol suite refused it. Since 9222bba
`any_refusal` requires only that `message` is a string. PROTOCOL.md section
10 says `message` "is for people and must not be parsed" and does not
require it to be non-empty, so this edit breaks no rule of the protocol and
no application that uses the crate. It is listed as class (c) because
writing an empty message takes intent. Test that would refuse it: none is
needed by PROTOCOL.md. If the founder wants one, `any_refusal` can go back
to asserting a non-empty message.

## Notes

- Round 1 noted that
  `gotoes-client::client retry::given_no_server_until_later_then_the_request_is_sent_once_it_listens`
  failed once under heavier load. It did not fail in this round's runs.
