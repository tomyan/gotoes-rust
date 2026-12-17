Commit: 6c20441755090176579a6622abe3fa456664bd0a
Verdict: pass

# Test-adversary review of slice C4, round 1

Base c82bcf6. Go reference d9c89c7 (`authorise/filter_map.go:83-98`,
`authorise/client.go:96-100`). Each attempt was applied in a scratch
worktree with its own `CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-authorise -p gotoes-server --no-fail-fast`
(unmutated: 456 tests, all pass). The worktree has been removed.

No wrong implementation of class (a) or (b) passed. Two attempts passed:
one is class (c), and the other is equivalent to the original, with no
caller that can tell the two apart. The public-surface check in
`scripts/check` refuses both, because `public-surface.txt` records the
derive line and the `+ Send` bound.

A note on behaviour. `Caller::write` now builds its intent with
`WriteIntent::from_params`, which reads a namespace `Some("")` as `None`.
The server's old code passed the namespace to `with_namespace`, which also
reads `""` as `None`, so the server's behaviour for a request with
`"namespace": ""` has not changed.

## Attempts

### 1. Scoped::apply boxes the callback's error, not the FilterMapError (caught)

```diff
-                .map_err(|failure| -> BoxError { Box::new(failure) })
+                .map_err(|failure| -> BoxError { Box::new(failure.into_inner()) })
```

Caught by `routes::visible::tests::given_a_filter_maps_failure_as_a_served_error_then_its_kind_is_other_with_no_details`,
`routes::visible::tests::given_a_filter_map_then_left_out_events_are_skipped_and_its_first_error_ends_the_stream`,
`routes::authorised_read_tests::given_a_filter_map_that_fails_when_querying_then_the_read_ends_with_its_error`,
`routes::authorised_read_tests::given_a_filter_map_that_fails_on_the_first_event_when_querying_then_the_error_is_the_answer`,
`routes::stream::authorised_tests::given_a_filter_map_that_fails_on_a_live_event_then_the_stream_ends_with_its_error`.

### 2. Caller::write's intent leaves out the namespace (caught)

```diff
-            let intent = WriteIntent::from_params(&params);
+            let intent = WriteIntent::new(&*params.aggregate_type, &*params.aggregate_id);
```

Caught by `routes::authorised_write_tests::given_an_append_when_resolving_the_write_scope_then_the_intent_is_the_requests_routing`.

### 3. Scoped::apply leaves out an event whose callback fails (caught)

```diff
-                .map_err(|failure| -> BoxError { Box::new(failure) })
+                .or(Ok(None))
```

Caught by the same five server tests as attempt 1.

### 4. FilterMapError::source gives the source of the callback's error (caught)

```diff
-        Some(&self.0)
+        self.0.source()
```

Caught by `filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source`,
`public_api_steps::given_only_public_items_then_a_callbacks_failure_is_wrapped_and_can_be_taken_back`,
`routes::visible::tests::given_a_filter_maps_failure_as_a_served_error_then_its_kind_is_other_with_no_details`.

### 5. FilterMapError without PartialEq (does not compile)

```diff
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone, Eq)]
```

Refused by the compiler, because `Eq` requires `PartialEq`.

### 6. filter_map_event delivers the stored data, not the callback's (caught)

```diff
         let Event { metadata, data } = event;
+        let kept = data.clone();
         let mapped = filter_map
             .filter_map(subscriber, &metadata, data)
             .await
             .map_err(FilterMapError)?;
-        Ok(mapped.map(|data| Event { metadata, data }))
+        Ok(mapped.map(|_| Event { metadata, data: kept }))
```

Caught by `filter_map::tests::given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata`,
`public_api_steps::given_only_public_items_then_the_step_delivers_the_callbacks_data_with_the_events_metadata`,
`routes::authorised_read_tests::given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data`,
and two others.

### 7. from_params keeps a namespace `Some("")` (caught)

```diff
-            namespace: params.namespace.clone().and_then(non_empty),
+            namespace: params.namespace.clone(),
```

Caught by `write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none`,
`public_api_steps::given_only_public_items_then_an_intent_is_built_from_the_parameters`.

### 8. from_params swaps the aggregate type and ID (caught)

```diff
-            aggregate_type: params.aggregate_type.clone(),
-            aggregate_id: params.aggregate_id.clone(),
+            aggregate_type: params.aggregate_id.clone(),
+            aggregate_id: params.aggregate_type.clone(),
```

Caught by `write_scope::tests::given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id`,
`public_api_steps::given_only_public_items_then_an_intent_is_built_from_the_parameters`,
`routes::authorised_write_tests::given_an_append_when_resolving_the_write_scope_then_the_intent_is_the_requests_routing`,
and one other.

### 9. FilterMapError's Display formats the callback's error with Debug (does not compile)

```diff
-        write!(out, "event filter/map failed: {}", self.0)
+        write!(out, "event filter/map failed: {:?}", self.0)
```

Refused by the compiler, because the `Display` impl does not bound `E` by
`Debug`. If the author also adds that bound, the text assertions in
`public_api_steps` and `filter_map::tests` catch it.

### 10. Served adds Go's prefix a second time (caught)

```diff
-            Self::FilterMap(failure) => fmt::Display::fmt(&**failure, formatter),
+            Self::FilterMap(failure) => write!(formatter, "event filter/map failed: {failure}"),
```

Caught by both `routes::visible::tests` failure tests and both
`routes::authorised_read_tests` failure tests.

### 11. FilterMapError's PartialEq ignores the callback's error (passed: class (c))

```diff
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone)]
 pub struct FilterMapError<E>(pub(crate) E);
+impl<E> PartialEq for FilterMapError<E> { fn eq(&self, _: &Self) -> bool { true } }
+impl<E> Eq for FilterMapError<E> {}
```

No test caught it: the only equality test compares a clone with its
original. Class (c), because the author has to replace the derive with a
hand-written impl that compares nothing. The public-surface check refuses
it, since the derive line in `crates/gotoes-authorise/public-surface.txt`
changes.

### 12. filter_map_event's future without the `+ Send` bound (passed: equivalent)

```diff
-) -> impl Future<Output = Result<Option<Event>, FilterMapError<M::Error>>> + Send
+) -> impl Future<Output = Result<Option<Event>, FilterMapError<M::Error>>>
```

No test caught it. The return type is opaque, so callers still see `Send`
whenever the hidden future is `Send`, and with the trait's bounds
(`EventFilterMap::filter_map` returns a `Send` future, `M: Sync`,
`C: Sync`) it always is. No behaviour changes and no caller breaks, so
this is not a wrong implementation. The public-surface check still refuses
it, since the signature line in `public-surface.txt` changes.

## Class (c) variants that passed

- Attempt 11: `FilterMapError`'s `PartialEq` returns `true` for any two
  errors. The test that would refuse it: in
  `crates/gotoes-authorise/tests/public_api_steps.rs`, get two failures
  from `filter_map_event` with different callback errors (for example
  `Unavailable("timed out")` and `Unavailable("refused")`) and
  `assert_ne!` them. The public-surface check in `scripts/check` refuses
  this variant now.
