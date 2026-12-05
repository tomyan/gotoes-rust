Commit: 2c1482472034b55578e8bba7040fe28ac122842e
Verdict: fail

# Test adversary, round 1: slice C2 (write scope, origin, read scope, filter/map)

Base 8fa936d. Go reference `gotoesdev/gotoes` at d9c89c7: `authorise/write_scope.go`,
`read_scope.go`, `filter_map.go`, `client.go` (`AddEvent`, lines 88-126).

Method: a scratch work tree at the reviewed commit. Each variant was applied to a file under
`crates/gotoes-authorise/src` and judged by
`timeout 600 cargo nextest run -p gotoes-authorise --no-fail-fast` (separate target directory).
The unmodified commit passes 110 of 110 tests. Doc tests are not part of `cargo nextest run`;
none of the surviving variants below is refused by a doc test either.

29 variants were tried: 23 caught, 4 passed and change results (two class (a), two class (b)),
and 2 passed but are equivalent (no observable change). Each caught variant is listed with the
test that caught it.

## Wrong implementations that passed: class (a)

### W06_namespace_map_caller (class (a))

The grant's namespace is applied only when the caller sent a namespace. Go
(`client.go:121-124`) applies the grant's namespace whatever the caller sent. With the variant, a
caller that sends no namespace has its event stored in the default namespace when the application
granted `quotes`: the application's routing is bypassed by leaving the field out. Writing the
override as an `Option::map` over the caller's value is an easy careless form.

Caught by: none. `given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them`
always sends a namespace; `given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept`
uses a grant with none.

Test needed: a grant with a namespace applied to parameters with `namespace: None` (and with
`Some("")`) stores the grant's namespace.

```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..c83bcbd 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -182,9 +182,7 @@ impl WriteGrant {
         }
         params.owner = Some(self.scope.clone());
         params.origin = origin;
-        if let Some(namespace) = &self.namespace {
-            params.namespace = Some(namespace.clone());
-        }
+        params.namespace = params.namespace.map(|caller| self.namespace.clone().unwrap_or(caller));
         Ok(params)
     }
 }
```


### W09_origin_agent_merge (class (a))

The resolved origin's agent is kept only when it has one; otherwise the caller's agent survives.
Go replaces the whole origin (`authoritative.Origin = origin`). With the variant, an application
whose origin resolver returns an actor only (as `Origin::new("service:billing")` in the tests)
stores the agent an untrusted caller sent: a spoofed provenance field. "Keep the optional agent
when none is resolved" is a plausible careless reading.

Caught by: none. The spoofing test's resolved origin has an agent; the actor-only case
(`given_a_resolved_origin_then_its_actor_and_optional_agent_are_stored`) uses `sent_quote()`,
whose origin has no agent.

Test needed: parameters carrying `Origin::new("user:spoofed").with_agent("device:spoofed")`,
authorised with a resolved `Origin::new("service:billing")` (no agent), store exactly
`Origin::new("service:billing")`, agent `None`.

```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..3ec6db1 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -181,7 +181,7 @@ impl WriteGrant {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
-        params.origin = origin;
+        params.origin = Origin { agent: origin.agent.clone().or(params.origin.agent.clone()), ..origin };
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```


## Wrong implementations that passed: class (b)

### W03_actor_trim (class (b))

A whitespace-only origin actor is refused; Go refuses only `""` (`client.go:118`). Changes results
only for an actor such as `" "`, which no realistic resolver returns, but it is a mistake an author
makes without intent (the scope check has a `" "` test for exactly this; the actor check has none).

Caught by: none.

Test needed: `authorise` with `Origin::new(" ")` succeeds and stores the actor `" "`, mirroring
`given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace`.

```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..f8ef81f 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -177,7 +177,7 @@ impl WriteGrant {
         mut params: EventParams<P>,
         origin: Origin,
     ) -> Result<EventParams<P>, EmptyOriginActor> {
-        if origin.actor.is_empty() {
+        if origin.actor.trim().is_empty() {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
```


### W17_grant_ns_trim_check (class (b))

`non_empty` treats a whitespace-only string as empty. Effects: `WriteGrant::with_namespace(" ")`
becomes `None` (Go's grant namespace `" "` is not `""`, so Go stores `" "`; the variant keeps the
caller's), and `WriteIntent::with_namespace(" ")`, `with_schema_type(" ")` and
`WriteIntent::from_params` with namespace `Some(" ")` give `None` where Go hands the resolver
`" "`. Only whitespace-only namespaces change.

Caught by: none. Every empty-value test uses `""` only.

Test needed: `with_namespace(" ")` on a grant and on an intent, and `with_schema_type(" ")`, keep
`Some(" ")`; and `from_params` with namespace `Some(" ")` gives `Some(" ")`.

```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..8f79fed 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -190,5 +190,5 @@ impl WriteGrant {
 }
 
 fn non_empty(value: String) -> Option<String> {
-    Some(value).filter(|value| !value.is_empty())
+    Some(value).filter(|value| !value.trim().is_empty())
 }
```


## Class (c) variants that passed

None.

## Passed, but equivalent (do not count)

- W16_ns_empty_caller_normalised: a caller namespace `Some("")` becomes `None` when the grant has
  none. `gotoes::prepare` reads `None` and `Some("")` alike (the default namespace,
  `crates/gotoes/src/prepare.rs:128,157`), so no stored event changes. `authorise` is
  `pub(crate)`.
- W22_intent_new_swap: the field initialisers of `WriteIntent::new` reordered; the same struct.

## Variants caught

### W01_scope_trim
FAILED: FAIL [   0.072s] (109/110) gotoes-authorise write_scope::tests::given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..c32b1c3 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -127,7 +127,7 @@ impl WriteGrant {
     /// [`EmptyScope`] when the scope is the empty string.
     pub fn new(scope: impl Into<String>) -> Result<Self, EmptyScope> {
         let scope = scope.into();
-        if scope.is_empty() {
+        if scope.trim().is_empty() {
             return Err(EmptyScope);
         }
         Ok(Self {
```

### W02_scope_no_check
FAILED: FAIL [   0.069s] ( 29/110) gotoes-authorise error::tests::given_an_empty_scope_then_the_error_has_no_source_and_kind_other | FAIL [   0.069s] (100/110) gotoes-authorise write_scope::tests::given_an_empty_scope_then_the_grant_is_refused_with_go_s_text | FAIL [   0.070s] (109/110) gotoes-authorise::public_api_resolvers given_only_public_items_then_a_write_grant_is_made_and_an_empty_scope_refused | FAIL [   0.076s] ( 32/110) gotoes-authorise error::tests::given_an_empty_scope_then_the_error_holds_it_with_its_text_kind_and_no_source | FAIL [   0.094s] (102/110) gotoes-authorise resolvers::tests::given_a_resolver_that_grants_an_empty_scope_then_it_fails_with_the_refusal_s_text
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..c8a5c6c 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -127,7 +127,7 @@ impl WriteGrant {
     /// [`EmptyScope`] when the scope is the empty string.
     pub fn new(scope: impl Into<String>) -> Result<Self, EmptyScope> {
         let scope = scope.into();
-        if scope.is_empty() {
+        if false {
             return Err(EmptyScope);
         }
         Ok(Self {
```

### W04_actor_and_agent
FAILED: FAIL [   0.096s] (109/110) gotoes-authorise write_scope::tests::given_an_origin_without_an_actor_then_the_append_is_refused_with_go_s_text
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..0d3e255 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -177,7 +177,7 @@ impl WriteGrant {
         mut params: EventParams<P>,
         origin: Origin,
     ) -> Result<EventParams<P>, EmptyOriginActor> {
-        if origin.actor.is_empty() {
+        if origin.actor.is_empty() && origin.agent.is_none() {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
```

### W05_namespace_always_grant
FAILED: FAIL [   0.091s] (109/110) gotoes-authorise write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..97613ad 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -182,9 +182,7 @@ impl WriteGrant {
         }
         params.owner = Some(self.scope.clone());
         params.origin = origin;
-        if let Some(namespace) = &self.namespace {
-            params.namespace = Some(namespace.clone());
-        }
+        params.namespace = self.namespace.clone();
         Ok(params)
     }
 }
```

### W07_namespace_caller_first
FAILED: FAIL [   0.086s] (109/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..b22b7ff 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -182,9 +182,7 @@ impl WriteGrant {
         }
         params.owner = Some(self.scope.clone());
         params.origin = origin;
-        if let Some(namespace) = &self.namespace {
-            params.namespace = Some(namespace.clone());
-        }
+        params.namespace = params.namespace.or_else(|| self.namespace.clone());
         Ok(params)
     }
 }
```

### W08_owner_keep_caller
FAILED: FAIL [   0.119s] (109/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..c3cba7b 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -180,7 +180,7 @@ impl WriteGrant {
         if origin.actor.is_empty() {
             return Err(EmptyOriginActor);
         }
-        params.owner = Some(self.scope.clone());
+        params.owner = params.owner.or_else(|| Some(self.scope.clone()));
         params.origin = origin;
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
```

### W10_origin_agent_empty_none
FAILED: FAIL [   0.081s] (109/110) gotoes-authorise write_scope::tests::given_an_origin_with_an_empty_agent_then_it_is_kept_as_given
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..698bfff 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -181,7 +181,7 @@ impl WriteGrant {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
-        params.origin = origin;
+        params.origin = Origin { agent: origin.agent.clone().filter(|a| !a.is_empty()), ..origin };
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

### W11_origin_keep_caller_actor
FAILED: FAIL [   0.074s] (109/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..0653383 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -181,7 +181,7 @@ impl WriteGrant {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
-        params.origin = origin;
+        if params.origin.actor.is_empty() { params.origin = origin; }
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

### W12_intent_ns_unfiltered
FAILED: FAIL [   0.077s] (109/110) gotoes-authorise write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..ab9000e 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -88,7 +88,7 @@ impl WriteIntent {
     )]
     pub(crate) fn from_params<P>(params: &EventParams<P>) -> Self {
         Self {
-            namespace: params.namespace.clone().and_then(non_empty),
+            namespace: params.namespace.clone(),
             aggregate_type: params.aggregate_type.clone(),
             aggregate_id: params.aggregate_id.clone(),
             schema_type: None,
```

### W13_intent_swap
FAILED: FAIL [   0.073s] (103/110) gotoes-authorise write_scope::tests::given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id | FAIL [   0.088s] (109/110) gotoes-authorise write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..b6ee0a9 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -89,8 +89,8 @@ impl WriteIntent {
     pub(crate) fn from_params<P>(params: &EventParams<P>) -> Self {
         Self {
             namespace: params.namespace.clone().and_then(non_empty),
-            aggregate_type: params.aggregate_type.clone(),
-            aggregate_id: params.aggregate_id.clone(),
+            aggregate_type: params.aggregate_id.clone(),
+            aggregate_id: params.aggregate_type.clone(),
             schema_type: None,
         }
     }
```

### W14_grant_ns_unfiltered
FAILED: FAIL [   0.090s] (109/110) gotoes-authorise write_scope::tests::given_a_namespace_then_the_grant_holds_it_and_an_empty_one_is_none
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..e5cead6 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -140,7 +140,7 @@ impl WriteGrant {
     /// `None`, which keeps the namespace the caller gave.
     #[must_use]
     pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
-        self.namespace = non_empty(namespace.into());
+        self.namespace = Some(namespace.into());
         self
     }
 
```

### W15_intent_with_ns_unfiltered
FAILED: FAIL [   0.075s] (109/110) gotoes-authorise write_scope::tests::given_routing_fields_then_the_intent_holds_them_and_an_empty_one_is_none
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..590dada 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -63,7 +63,7 @@ impl WriteIntent {
     /// Sets the namespace; the empty string sets `None`.
     #[must_use]
     pub fn with_namespace(mut self, namespace: impl Into<String>) -> Self {
-        self.namespace = non_empty(namespace.into());
+        self.namespace = Some(namespace.into());
         self
     }
 
```

### F01_data_kept
FAILED: FAIL [   0.074s] (  8/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered | FAIL [   0.077s] (  9/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one | FAIL [   0.077s] ( 10/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata | FAIL [   0.081s] ( 11/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it | FAIL [   0.084s] ( 44/110) gotoes-authorise filter_map::tests::given_a_filter_map_type_then_it_is_given_the_subscriber_and_the_metadata
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index febe621..0301c2f 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -177,5 +177,5 @@ where
         .filter_map(subscriber, &metadata, data)
         .await
         .map_err(FilterMapError)?;
-    Ok(mapped.map(|data| Event { metadata, data }))
+    Ok(mapped.map(|_| Event { metadata, data: RawValue::from_string(String::new()).unwrap_or_else(|_| unreachable!()) }))
 }
```

### F02_err_to_none
FAILED: FAIL [   0.079s] ( 39/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index febe621..f4e4db3 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -176,6 +176,6 @@ where
     let mapped = filter_map
         .filter_map(subscriber, &metadata, data)
         .await
-        .map_err(FilterMapError)?;
-    Ok(mapped.map(|data| Event { metadata, data }))
+        .unwrap_or(None);
+    Ok::<_, FilterMapError<M::Error>>(mapped.map(|data| Event { metadata, data }))
 }
```

### F03_display_no_prefix
FAILED: FAIL [   0.089s] ( 46/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
```diff
diff --git a/crates/gotoes-authorise/src/filter_map/error.rs b/crates/gotoes-authorise/src/filter_map/error.rs
index 014fbbd..a4d40ec 100644
--- a/crates/gotoes-authorise/src/filter_map/error.rs
+++ b/crates/gotoes-authorise/src/filter_map/error.rs
@@ -18,7 +18,7 @@ pub(crate) struct FilterMapError<E>(pub(crate) E);
 
 impl<E: fmt::Display> fmt::Display for FilterMapError<E> {
     fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
-        write!(out, "event filter/map failed: {}", self.0)
+        write!(out, "{}", self.0)
     }
 }
 
```

### F04_source_none
FAILED: FAIL [   0.086s] ( 42/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
```diff
diff --git a/crates/gotoes-authorise/src/filter_map/error.rs b/crates/gotoes-authorise/src/filter_map/error.rs
index 014fbbd..17fa540 100644
--- a/crates/gotoes-authorise/src/filter_map/error.rs
+++ b/crates/gotoes-authorise/src/filter_map/error.rs
@@ -24,6 +24,6 @@ impl<E: fmt::Display> fmt::Display for FilterMapError<E> {
 
 impl<E: std::error::Error + 'static> std::error::Error for FilterMapError<E> {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
-        Some(&self.0)
+        None
     }
 }
```

### R01_scope_with_fm_keep_first
FAILED: FAIL [   0.074s] ( 99/110) gotoes-authorise read_scope::tests::given_a_second_filter_map_then_it_replaces_the_first
```diff
diff --git a/crates/gotoes-authorise/src/read_scope.rs b/crates/gotoes-authorise/src/read_scope.rs
index 134d02f..d80b455 100644
--- a/crates/gotoes-authorise/src/read_scope.rs
+++ b/crates/gotoes-authorise/src/read_scope.rs
@@ -51,7 +51,7 @@ impl<M> ReadScope<M> {
     /// The same grant, with `filter_map` applied to each event it selects.
     #[must_use]
     pub fn with_filter_map(mut self, filter_map: M) -> Self {
-        self.filter_map = Some(filter_map);
+        self.filter_map = self.filter_map.or(Some(filter_map));
         self
     }
 }
```

### E01_emptyscope_kind
FAILED: FAIL [   0.077s] (109/110) gotoes-authorise::public_api_resolvers given_only_public_items_then_a_write_grant_is_made_and_an_empty_scope_refused | FAIL [   0.078s] ( 33/110) gotoes-authorise error::tests::given_an_empty_scope_then_the_error_has_no_source_and_kind_other | FAIL [   0.092s] (108/110) gotoes-authorise write_scope::tests::given_an_empty_scope_then_the_grant_is_refused_with_go_s_text
```diff
diff --git a/crates/gotoes-authorise/src/write_scope/refusal.rs b/crates/gotoes-authorise/src/write_scope/refusal.rs
index e3e8a91..6033557 100644
--- a/crates/gotoes-authorise/src/write_scope/refusal.rs
+++ b/crates/gotoes-authorise/src/write_scope/refusal.rs
@@ -34,7 +34,7 @@ impl std::error::Error for EmptyScope {}
 /// Kind `Other`: no Go sentinel stands for it.
 impl StoreError for EmptyScope {
     fn kind(&self) -> StoreErrorKind {
-        StoreErrorKind::Other
+        StoreErrorKind::StreamClosed
     }
 }
 
```

### E02_error_display_write_str
FAILED: FAIL [   0.073s] (100/110) gotoes-authorise resolvers::tests::given_a_resolver_that_grants_an_empty_scope_then_it_fails_with_the_refusal_s_text | FAIL [   0.090s] ( 42/110) gotoes-authorise error::tests::given_an_empty_scope_then_the_error_holds_it_with_its_text_kind_and_no_source
```diff
diff --git a/crates/gotoes-authorise/src/error.rs b/crates/gotoes-authorise/src/error.rs
index ba20dad..7d8f940 100644
--- a/crates/gotoes-authorise/src/error.rs
+++ b/crates/gotoes-authorise/src/error.rs
@@ -42,7 +42,7 @@ impl fmt::Display for Error {
     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
         match self {
             Self::ReadFilter(refusal) => fmt::Display::fmt(refusal, formatter),
-            Self::EmptyScope(refusal) => fmt::Display::fmt(refusal, formatter),
+            Self::EmptyScope(_) => formatter.write_str("write authorisation failed: scope is required"),
         }
     }
 }
```

### W19_erasure_dropped
FAILED: FAIL [   0.093s] (100/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them | FAIL [   0.097s] (103/110) gotoes-authorise write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..f7f4840 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -182,6 +182,7 @@ impl WriteGrant {
         }
         params.owner = Some(self.scope.clone());
         params.origin = origin;
+        params.erasure = None;
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

### W20_owner_is_actor
FAILED: FAIL [   0.093s] (101/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them | FAIL [   0.097s] (103/110) gotoes-authorise write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..4b31056 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -180,7 +180,7 @@ impl WriteGrant {
         if origin.actor.is_empty() {
             return Err(EmptyOriginActor);
         }
-        params.owner = Some(self.scope.clone());
+        params.owner = Some(origin.actor.clone());
         params.origin = origin;
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
```

### W21_id_dropped
FAILED: FAIL [   0.071s] ( 95/110) gotoes-authorise write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them | FAIL [   0.097s] (105/110) gotoes-authorise write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..898e954 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -182,6 +182,7 @@ impl WriteGrant {
         }
         params.owner = Some(self.scope.clone());
         params.origin = origin;
+        params.id = None;
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

### F05_metadata_erasure_stripped_for_callback
FAILED: FAIL [   0.096s] ( 47/110) gotoes-authorise filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index febe621..2dbd24d 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -173,8 +173,10 @@ where
     M: EventFilterMap<C>,
 {
     let Event { metadata, data } = event;
+    let mut shown = metadata.clone();
+    shown.erasure = None;
     let mapped = filter_map
-        .filter_map(subscriber, &metadata, data)
+        .filter_map(subscriber, &shown, data)
         .await
         .map_err(FilterMapError)?;
     Ok(mapped.map(|data| Event { metadata, data }))
```

### W23_scope_whitespace_trimmed_stored
FAILED: FAIL [   0.087s] (109/110) gotoes-authorise write_scope::tests::given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..bdfaa1d 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -131,7 +131,7 @@ impl WriteGrant {
             return Err(EmptyScope);
         }
         Ok(Self {
-            scope,
+            scope: scope.trim().to_owned(),
             namespace: None,
         })
     }
```

## Equivalent variants (diffs)

### W16_ns_empty_caller_normalised
PASSED
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..fbfc742 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -185,6 +185,7 @@ impl WriteGrant {
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
+        params.namespace = params.namespace.filter(|n| !n.is_empty());
         Ok(params)
     }
 }
```

### W22_intent_new_swap
PASSED
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..2d9a425 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -54,8 +54,8 @@ impl WriteIntent {
     pub fn new(aggregate_type: impl Into<String>, aggregate_id: impl Into<String>) -> Self {
         Self {
             namespace: None,
-            aggregate_type: aggregate_type.into(),
             aggregate_id: aggregate_id.into(),
+            aggregate_type: aggregate_type.into(),
             schema_type: None,
         }
     }
```

