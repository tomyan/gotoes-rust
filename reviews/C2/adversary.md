Commit: 28a47c93d5f831a60329e5bc5a4cc6c22ae02550
Verdict: pass

# Test adversary, round 2: slice C2 (write scope, origin, read scope, filter/map)

Base 8fa936d. Round 1 reviewed 2c1482472034b55578e8bba7040fe28ac122842e (verdict fail). Go
reference `gotoesdev/gotoes` at d9c89c7: `authorise/write_scope.go`, `read_scope.go`,
`filter_map.go`, `client.go` (`AddEvent`, lines 88-126).

Re-stamped: round 2 searched 5c3fc20b7e2a5a4651827b7f396313183e6329e7. The report now names
b71e9fbbc717287de301dd1b723e94853ce3a4b4 because the only change between them outside `reviews/` is one
citation line in `TIDY.md`. No code or test changed (`git diff 5c3fc20 b71e9fb -- crates` is empty),
so the findings below apply to it unchanged.

Re-stamped again: 2d129cae2603c9f87cd0ae01772fd7b0dbe49f57 is the merge of origin/main (31008eb,
slice E2b) into slice C2. `git diff b71e9fb 2d129ca -- crates/gotoes-authorise` is empty; the merge
changes only other crates (`gotoes`, `gotoes-postgres`). At the merge, `cargo nextest run -p
gotoes-authorise` passes 114 of 114 and the crate's doc tests pass, so the findings below apply
to it unchanged.

Re-stamped a third time: 28a47c93d5f831a60329e5bc5a4cc6c22ae02550 merges origin/main's docs commit
2b013f6 (founder decision 48, one line of `PLAN.md`). Since 2d129ca the only change outside
`reviews/` is that line (`git diff 2d129ca 28a47c9 -- . ':!reviews'` and `git diff 9a70292 28a47c9`
are `PLAN.md` only); no code or test changed, so the findings below apply to it unchanged.

Method: a scratch work tree at the reviewed commit. Each variant was applied to a file under
`crates/gotoes-authorise/src` and judged by
`timeout 600 cargo nextest run -p gotoes-authorise --no-fail-fast` (separate target directory).
The unmodified commit passes every test. All 30 round-1 variants were re-run, and 5 new ones
(N01 to N05) were tried, 35 in all: 32 caught and 3 equivalent. (Round 1 reported 29 variants; it ran 30, with 24 caught.) **No class (a), (b) or (c) wrong
implementation passed.**

## Round 1's survivors: outcome

| Variant | Class | Round 1 | Round 2: caught by |
|---|---|---|---|
| W06_namespace_map_caller (grant namespace applied only when the caller sent one) | (a) | passed | `write_scope::tests::given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent` |
| W09_origin_agent_merge (caller's agent kept when the resolved origin has none) | (a) | passed | `write_scope::tests::given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept` |
| W03_actor_trim (whitespace-only actor refused) | (b) | passed | `write_scope::tests::given_an_actor_of_white_space_then_it_is_stored_as_given` |
| W17_grant_ns_trim_check (`non_empty` trims) | (b) | passed | `write_scope::tests::given_white_space_then_the_intent_and_the_grant_keep_it` |

Every variant round 1 caught is still caught.

## New variants in round 2

- N01: a resolved agent `Some("")` falls back to the caller's agent. Caught.
- N02: `from_params` treats a whitespace-only namespace as none. Caught.
- N03: the scope becomes the owner only when the caller sent no owner or an empty one. Caught.
- N04: applies the grant's namespace only when `params.namespace.is_some() || params.owner.is_some()`.
  This is equivalent: the owner has already been set on the line before, so the condition is
  always true. It does not count.
- N05: when the resolved origin has no agent, only the actor is replaced. Caught.

## Wrong implementations that passed

None of class (a), (b) or (c).

## Passed, but equivalent (do not count)

- W16_ns_empty_caller_normalised: a caller namespace `Some("")` becomes `None` when the grant has
  none. `gotoes::prepare` reads `None` and `Some("")` alike (the default namespace,
  `crates/gotoes/src/prepare.rs:128,157`), so no stored event changes. `authorise` is
  `pub(crate)`.
- W22_intent_new_swap: the field initialisers of `WriteIntent::new` reordered; the same struct.
- N04 (above).

## All variants, round 2 (result, diff)

### W01_scope_trim
FAILED: write_scope::tests::given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace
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
FAILED: resolvers::tests::given_a_resolver_that_grants_an_empty_scope_then_it_fails_with_the_refusal_s_text | error::tests::given_an_empty_scope_then_the_error_has_no_source_and_kind_other | write_scope::tests::given_an_empty_scope_then_the_grant_is_refused_with_go_s_text | given_only_public_items_then_a_write_grant_is_made_and_an_empty_scope_refused | error::tests::given_an_empty_scope_then_the_error_holds_it_with_its_text_kind_and_no_source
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

### W03_actor_trim
FAILED: write_scope::tests::given_an_actor_of_white_space_then_it_is_stored_as_given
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

### W04_actor_and_agent
FAILED: write_scope::tests::given_an_origin_without_an_actor_then_the_append_is_refused_with_go_s_text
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
FAILED: write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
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

### W06_namespace_map_caller
FAILED: write_scope::tests::given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent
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

### W07_namespace_caller_first
FAILED: write_scope::tests::given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent | write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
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
FAILED: write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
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

### W09_origin_agent_merge
FAILED: write_scope::tests::given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept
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

### W10_origin_agent_empty_none
FAILED: write_scope::tests::given_an_origin_with_an_empty_agent_then_it_is_kept_as_given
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
FAILED: write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them | write_scope::tests::given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept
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
FAILED: write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none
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
FAILED: write_scope::tests::given_no_namespace_or_an_empty_one_then_the_intent_has_none | write_scope::tests::given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id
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
FAILED: write_scope::tests::given_a_namespace_then_the_grant_holds_it_and_an_empty_one_is_none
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
FAILED: write_scope::tests::given_routing_fields_then_the_intent_holds_them_and_an_empty_one_is_none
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

### W17_grant_ns_trim_check
FAILED: write_scope::tests::given_white_space_then_the_intent_and_the_grant_keep_it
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

### F01_data_kept
FAILED: filter_map::tests::given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata | filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one | filter_map::tests::given_a_filter_map_type_then_it_is_given_the_subscriber_and_the_metadata | filter_map::tests::given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it | filter_map::tests::given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index e1755ea..1b3be12 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -175,5 +175,5 @@ where
         .filter_map(subscriber, &metadata, data)
         .await
         .map_err(FilterMapError)?;
-    Ok(mapped.map(|data| Event { metadata, data }))
+    Ok(mapped.map(|_| Event { metadata, data: RawValue::from_string(String::new()).unwrap_or_else(|_| unreachable!()) }))
 }
```

### F02_err_to_none
FAILED: filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index e1755ea..c7a30c9 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -174,6 +174,6 @@ where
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
FAILED: filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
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
FAILED: filter_map::tests::given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source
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
FAILED: read_scope::tests::given_a_second_filter_map_then_it_replaces_the_first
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
FAILED: write_scope::tests::given_an_empty_scope_then_the_grant_is_refused_with_go_s_text | given_only_public_items_then_a_write_grant_is_made_and_an_empty_scope_refused | error::tests::given_an_empty_scope_then_the_error_has_no_source_and_kind_other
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
FAILED: resolvers::tests::given_a_resolver_that_grants_an_empty_scope_then_it_fails_with_the_refusal_s_text | error::tests::given_an_empty_scope_then_the_error_holds_it_with_its_text_kind_and_no_source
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
FAILED: write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them | write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept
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
FAILED: write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept | write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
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
FAILED: write_scope::tests::given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept | write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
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

### F05_metadata_erasure_stripped_for_callback
FAILED: filter_map::tests::given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one
```diff
diff --git a/crates/gotoes-authorise/src/filter_map.rs b/crates/gotoes-authorise/src/filter_map.rs
index e1755ea..7a7253e 100644
--- a/crates/gotoes-authorise/src/filter_map.rs
+++ b/crates/gotoes-authorise/src/filter_map.rs
@@ -171,8 +171,10 @@ where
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
FAILED: write_scope::tests::given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace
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

### N01_agent_empty_falls_back_to_caller
FAILED: write_scope::tests::given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept | write_scope::tests::given_an_origin_with_an_empty_agent_then_it_is_kept_as_given
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..766dd57 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -181,7 +181,7 @@ impl WriteGrant {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
-        params.origin = origin;
+        params.origin = Origin { agent: origin.agent.clone().filter(|a| !a.is_empty()).or(params.origin.agent.clone()), ..origin };
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

### N02_intent_from_params_trim
FAILED: write_scope::tests::given_white_space_then_the_intent_and_the_grant_keep_it
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..bd13368 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -88,7 +88,7 @@ impl WriteIntent {
     )]
     pub(crate) fn from_params<P>(params: &EventParams<P>) -> Self {
         Self {
-            namespace: params.namespace.clone().and_then(non_empty),
+            namespace: params.namespace.clone().filter(|n| !n.trim().is_empty()),
             aggregate_type: params.aggregate_type.clone(),
             aggregate_id: params.aggregate_id.clone(),
             schema_type: None,
```

### N03_owner_only_if_caller_empty
FAILED: write_scope::tests::given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..4d25611 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -180,7 +180,7 @@ impl WriteGrant {
         if origin.actor.is_empty() {
             return Err(EmptyOriginActor);
         }
-        params.owner = Some(self.scope.clone());
+        if params.owner.as_deref().unwrap_or_default().is_empty() { params.owner = Some(self.scope.clone()); }
         params.origin = origin;
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
```

### N04_grant_ns_only_if_caller_differs_from_empty
PASSED
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..075a542 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -183,7 +183,7 @@ impl WriteGrant {
         params.owner = Some(self.scope.clone());
         params.origin = origin;
         if let Some(namespace) = &self.namespace {
-            params.namespace = Some(namespace.clone());
+            if params.namespace.is_some() || params.owner.is_some() { params.namespace = Some(namespace.clone()); }
         }
         Ok(params)
     }
```

### N05_origin_actor_from_caller_when_agentless
FAILED: write_scope::tests::given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept
```diff
diff --git a/crates/gotoes-authorise/src/write_scope.rs b/crates/gotoes-authorise/src/write_scope.rs
index e7be0cd..2a6bb2b 100644
--- a/crates/gotoes-authorise/src/write_scope.rs
+++ b/crates/gotoes-authorise/src/write_scope.rs
@@ -181,7 +181,7 @@ impl WriteGrant {
             return Err(EmptyOriginActor);
         }
         params.owner = Some(self.scope.clone());
-        params.origin = origin;
+        if origin.agent.is_some() { params.origin = origin; } else { params.origin.actor = origin.actor; }
         if let Some(namespace) = &self.namespace {
             params.namespace = Some(namespace.clone());
         }
```

