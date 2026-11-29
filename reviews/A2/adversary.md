Commit: 826cc1b33b1c68309e2836b57e24a5a3af261099
Verdict: fail

# Test-adversary report, slice A2

Base commit b9690d5651bb93369c0a19cb133e331034eb542d. Each attempt was applied
to `crates/gotoes/src/event.rs` in a detached worktree of the commit and run
with `cargo nextest run --workspace --all-targets --no-tests=pass`. The
unmodified commit ran 9 tests, all passing.

22 attempts: 10 wrong implementations passed, 1 passed but is not wrong
(a19, the same behaviour), 11 were caught.

## Tests that are needed

1. **Each required field, when absent, is refused and named** (a09a, a09b,
   a09c). The present test removes only `owner`. A table test is needed that
   removes, in turn, `seq`, `id`, `created`, `schema_type`, `aggregate_type`,
   `aggregate_id`, `namespace`, `origin`, `origin.actor`, and also `metadata`
   and `data`, and checks that the error names the field.
2. **`seq` covers the whole of `i64`** (a10, a11). Decode and encode
   `9223372036854775807` and a negative value such as `-1` (Go's `int64`
   accepts both), and refuse `9223372036854775808`. A reference case with
   `seq` above 2^32 in `golden/events.json` would cover the `i32` variant
   through the existing reference test.
3. **An agent of white space only is encoded** (a13): `Origin { agent: " " }`
   encodes to `{"actor":"...","agent":" "}`. Go's `omitempty` omits only `""`.
4. **`expires_at` keeps its offset and its nanoseconds in the encoded bytes**
   (a14, a15). The present test compares decoded instants, so a changed
   offset is not seen, and uses `.5`, so truncation to milliseconds is not
   seen. Reference cases with `"expires_at":"2027-02-27T09:30:00.123456789+01:00"`
   in `golden/events.json` (written by `golden/gen/main.go`) would cover both
   through the existing reference test.
5. **An `expires_at` that is not RFC 3339 is refused** (a16). The present
   test covers only `created`.
6. **An unknown field is ignored when decoding** (a17), at each level:
   `Event`, `EventMetadata`, `Origin`, `ErasureConfig`. Go's `encoding/json`
   ignores unknown fields.

## Wrong implementations that passed

### a09a: required fields `seq`, `id`, `schema_type`, `aggregate_type`, `aggregate_id`, `namespace`, `origin.actor` made optional with a default

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -27,8 +27,10 @@ pub struct Event<T = Box<RawValue>> {
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
+    #[serde(default)]
     pub seq: i64,
     /// The event ID: supplied by the caller, or a ULID the store generated.
+    #[serde(default)]
     pub id: String,
     /// The owner: the scope the event belongs to.
     pub owner: String,
@@ -36,12 +38,16 @@ pub struct EventMetadata {
     #[serde(with = "time::serde::rfc3339")]
     pub created: OffsetDateTime,
     /// The payload's schema name.
+    #[serde(default)]
     pub schema_type: String,
     /// The aggregate type.
+    #[serde(default)]
     pub aggregate_type: String,
     /// The aggregate instance.
+    #[serde(default)]
     pub aggregate_id: String,
     /// The namespace.
+    #[serde(default)]
     pub namespace: String,
     /// When the event may be erased; `None` for an event kept for ever.
     #[serde(default, skip_serializing_if = "Option::is_none")]
@@ -55,6 +61,7 @@ pub struct EventMetadata {
 #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
 pub struct Origin {
     /// The principal responsible for the event.
+    #[serde(default)]
     pub actor: String,
     /// The software or device acting for the principal; empty when none.
     #[serde(default, skip_serializing_if = "String::is_empty")]
```

Result: PASSED (9 of 9). No test caught it. JSON with any of these fields absent decodes to zero or the empty string, against the documented rule that only `erasure` and `origin.agent` may be absent.

### a09b: `origin` made optional with a default

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -47,6 +47,7 @@ pub struct EventMetadata {
     #[serde(default, skip_serializing_if = "Option::is_none")]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
+    #[serde(default)]
     pub origin: Origin,
 }
 
```

Result: PASSED (9 of 9). No test caught it.

### a09c: `created` made optional, defaulting to the Unix epoch

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -33,7 +33,7 @@ pub struct EventMetadata {
     /// The owner: the scope the event belongs to.
     pub owner: String,
     /// When the event was created.
-    #[serde(with = "time::serde::rfc3339")]
+    #[serde(with = "time::serde::rfc3339", default = "epoch")]
     pub created: OffsetDateTime,
     /// The payload's schema name.
     pub schema_type: String,
@@ -72,3 +72,7 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+fn epoch() -> OffsetDateTime {
+    OffsetDateTime::UNIX_EPOCH
+}
```

Result: PASSED (9 of 9). No test caught it.

### a10: `seq` as `u64`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -27,7 +27,7 @@ pub struct Event<T = Box<RawValue>> {
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
-    pub seq: i64,
+    pub seq: u64,
     /// The event ID: supplied by the caller, or a ULID the store generated.
     pub id: String,
     /// The owner: the scope the event belongs to.
```

Result: PASSED (9 of 9). No test caught it. Refuses negative sequences that Go decodes and accepts values above `i64::MAX` that Go refuses.

### a11: `seq` as `i32`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -27,7 +27,7 @@ pub struct Event<T = Box<RawValue>> {
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
-    pub seq: i64,
+    pub seq: i32,
     /// The event ID: supplied by the caller, or a ULID the store generated.
     pub id: String,
     /// The owner: the scope the event belongs to.
```

Result: PASSED (9 of 9). No test caught it. Refuses every sequence above 2147483647; the largest tested is 12346.

### a13: agent omitted when it is white space only, not only when empty

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -57,7 +57,7 @@ pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
     /// The software or device acting for the principal; empty when none.
-    #[serde(default, skip_serializing_if = "String::is_empty")]
+    #[serde(default, skip_serializing_if = "blank")]
     pub agent: String,
 }
 
@@ -72,3 +72,8 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+#[expect(clippy::ptr_arg, reason = "serde passes &String")]
+fn blank(s: &String) -> bool {
+    s.trim().is_empty()
+}
```

Result: PASSED (9 of 9). No test caught it. Only `""` and `"cli/1.2"` are tested.

### a14: `expires_at` encoded after conversion to UTC

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -67,8 +67,27 @@ pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
         default,
-        with = "time::serde::rfc3339::option",
+        with = "expiry",
         skip_serializing_if = "Option::is_none"
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+mod expiry {
+    use serde::{Deserializer, Serializer};
+    use time::{OffsetDateTime, UtcOffset};
+
+    pub(super) fn serialize<S: Serializer>(
+        value: &Option<OffsetDateTime>,
+        serializer: S,
+    ) -> Result<S::Ok, S::Error> {
+        let utc = value.map(|t| t.to_offset(UtcOffset::UTC));
+        time::serde::rfc3339::option::serialize(&utc, serializer)
+    }
+
+    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
+        deserializer: D,
+    ) -> Result<Option<OffsetDateTime>, D::Error> {
+        time::serde::rfc3339::option::deserialize(deserializer)
+    }
+}
```

Result: PASSED (9 of 9). No test caught it. `"2027-02-27T09:30:00+01:00"` is re-encoded as `"2027-02-27T08:30:00Z"`; Go keeps the offset. The only reference expiry is in UTC and the round-trip test compares instants.

### a15: `expires_at` encoded truncated to milliseconds

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -67,8 +67,27 @@ pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
         default,
-        with = "time::serde::rfc3339::option",
+        with = "expiry",
         skip_serializing_if = "Option::is_none"
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+mod expiry {
+    use serde::{Deserializer, Serializer};
+    use time::OffsetDateTime;
+
+    pub(super) fn serialize<S: Serializer>(
+        value: &Option<OffsetDateTime>,
+        serializer: S,
+    ) -> Result<S::Ok, S::Error> {
+        let millis = value.map(|t| t.replace_millisecond(t.millisecond()).unwrap_or(t));
+        time::serde::rfc3339::option::serialize(&millis, serializer)
+    }
+
+    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
+        deserializer: D,
+    ) -> Result<Option<OffsetDateTime>, D::Error> {
+        time::serde::rfc3339::option::deserialize(deserializer)
+    }
+}
```

Result: PASSED (9 of 9). No test caught it. The reference expiry has no fraction and the round-trip test uses `.5`.

### a16: `expires_at` that does not parse is decoded as absent

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -67,8 +67,28 @@ pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
         default,
-        with = "time::serde::rfc3339::option",
+        with = "expiry",
         skip_serializing_if = "Option::is_none"
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+mod expiry {
+    use serde::{Deserialize, Deserializer, Serializer};
+    use time::format_description::well_known::Rfc3339;
+    use time::OffsetDateTime;
+
+    pub(super) fn serialize<S: Serializer>(
+        value: &Option<OffsetDateTime>,
+        serializer: S,
+    ) -> Result<S::Ok, S::Error> {
+        time::serde::rfc3339::option::serialize(value, serializer)
+    }
+
+    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
+        deserializer: D,
+    ) -> Result<Option<OffsetDateTime>, D::Error> {
+        let text = Option::<String>::deserialize(deserializer)?;
+        Ok(text.and_then(|t| OffsetDateTime::parse(&t, &Rfc3339).ok()))
+    }
+}
```

Result: PASSED (9 of 9). No test caught it. `{"expires_at":"29/11/2026"}` decodes to no expiry, so an event that should be erased is kept for ever.

### a17: `deny_unknown_fields` on the metadata, origin and erasure structs

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -25,6 +25,7 @@ pub struct Event<T = Box<RawValue>> {
 /// Decoding refuses JSON in which a field other than `erasure` or
 /// `origin.agent` is absent, naming the field.
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(deny_unknown_fields)]
 pub struct EventMetadata {
     /// The sequence the store assigned. Sequences count from 1 and increase.
     pub seq: i64,
@@ -53,6 +54,7 @@ pub struct EventMetadata {
 /// The principal responsible for creating an event and, optionally, the
 /// software or device acting for it.
 #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(deny_unknown_fields)]
 pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
@@ -63,6 +65,7 @@ pub struct Origin {
 
 /// When an event is automatically deleted.
 #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(deny_unknown_fields)]
 pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
```

Result: PASSED (9 of 9). No test caught it. Go ignores unknown fields; this variant refuses JSON from a later Go version that adds a field.

## Passed, but not wrong

### a19: `default` dropped on `erasure`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -44,7 +44,7 @@ pub struct EventMetadata {
     /// The namespace.
     pub namespace: String,
     /// When the event may be erased; `None` for an event kept for ever.
-    #[serde(default, skip_serializing_if = "Option::is_none")]
+    #[serde(skip_serializing_if = "Option::is_none")]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
     pub origin: Origin,
```

Result: passed (9 of 9), and the behaviour is the same: serde decodes an absent `Option` field as `None` when the field has no `with` attribute. The `default` on `erasure` is redundant; this is not counted against the tests.

## Wrong implementations that were caught

### a01: `default` dropped on `agent`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -57,7 +57,7 @@ pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
     /// The software or device acting for the principal; empty when none.
-    #[serde(default, skip_serializing_if = "String::is_empty")]
+    #[serde(skip_serializing_if = "String::is_empty")]
     pub agent: String,
 }
 
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` and four other tests.

### a02: `default` dropped on `expires_at`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -66,7 +66,6 @@ pub struct Origin {
 pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
-        default,
         with = "time::serde::rfc3339::option",
         skip_serializing_if = "Option::is_none"
     )]
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` (case "erasure without expiry").

### a03: `skip_serializing_if` dropped on `erasure`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -44,7 +44,7 @@ pub struct EventMetadata {
     /// The namespace.
     pub namespace: String,
     /// When the event may be erased; `None` for an event kept for ever.
-    #[serde(default, skip_serializing_if = "Option::is_none")]
+    #[serde(default)]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
     pub origin: Origin,
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` and `given_no_erasure_when_encoded_then_the_erasure_field_is_absent`.

### a04: `skip_serializing_if` dropped on `agent`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -57,7 +57,7 @@ pub struct Origin {
     /// The principal responsible for the event.
     pub actor: String,
     /// The software or device acting for the principal; empty when none.
-    #[serde(default, skip_serializing_if = "String::is_empty")]
+    #[serde(default)]
     pub agent: String,
 }
 
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` and `given_an_empty_agent_when_encoded_then_the_agent_field_is_absent`.

### a05: `skip_serializing_if` dropped on `expires_at`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -67,8 +67,7 @@ pub struct ErasureConfig {
     /// The time after which the store may erase the event.
     #[serde(
         default,
-        with = "time::serde::rfc3339::option",
-        skip_serializing_if = "Option::is_none"
+        with = "time::serde::rfc3339::option"
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`.

### a06: `created` in the ISO 8601 module

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -33,7 +33,7 @@ pub struct EventMetadata {
     /// The owner: the scope the event belongs to.
     pub owner: String,
     /// When the event was created.
-    #[serde(with = "time::serde::rfc3339")]
+    #[serde(with = "time::serde::iso8601")]
     pub created: OffsetDateTime,
     /// The payload's schema name.
     pub schema_type: String,
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`.

### a07: `origin` placed before `erasure`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -43,11 +43,11 @@ pub struct EventMetadata {
     pub aggregate_id: String,
     /// The namespace.
     pub namespace: String,
+    /// The provenance of the event.
+    pub origin: Origin,
     /// When the event may be erased; `None` for an event kept for ever.
     #[serde(default, skip_serializing_if = "Option::is_none")]
     pub erasure: Option<ErasureConfig>,
-    /// The provenance of the event.
-    pub origin: Origin,
 }
 
 /// The principal responsible for creating an event and, optionally, the
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`.

### a08: `aggregate_id` renamed to `aggregateId`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -40,6 +40,7 @@ pub struct EventMetadata {
     /// The aggregate type.
     pub aggregate_type: String,
     /// The aggregate instance.
+    #[serde(rename = "aggregateId")]
     pub aggregate_id: String,
     /// The namespace.
     pub namespace: String,
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same`, `given_go_json_when_decoded_then_each_metadata_field_has_its_value` and `given_raw_data_when_decoded_then_the_stored_bytes_are_kept`.

### a12: default payload decoded to `serde_json::Value`

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -13,7 +13,7 @@ mod tests;
 /// stored JSON, kept byte for byte and not decoded; the stores and the
 /// server use it. The JSON form is the one Go's `event.Event` encodes to.
 #[derive(Debug, Clone, Serialize, Deserialize)]
-pub struct Event<T = Box<RawValue>> {
+pub struct Event<T = serde_json::Value> {
     /// The event's metadata.
     pub metadata: EventMetadata,
     /// The payload.
```

Result: caught: the tests do not compile (`event.data.get()` in `given_go_json_when_decoded_then_each_metadata_field_has_its_value` and `given_raw_data_when_decoded_then_the_stored_bytes_are_kept`).

### a18: `created` encoded after conversion to UTC

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -33,7 +33,7 @@ pub struct EventMetadata {
     /// The owner: the scope the event belongs to.
     pub owner: String,
     /// When the event was created.
-    #[serde(with = "time::serde::rfc3339")]
+    #[serde(serialize_with = "utc", deserialize_with = "time::serde::rfc3339::deserialize")]
     pub created: OffsetDateTime,
     /// The payload's schema name.
     pub schema_type: String,
@@ -72,3 +72,7 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+fn utc<S: serde::Serializer>(value: &OffsetDateTime, serializer: S) -> Result<S::Ok, S::Error> {
+    time::serde::rfc3339::serialize(&value.to_offset(time::UtcOffset::UTC), serializer)
+}
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` (case "created with an offset").

### a20: `erasure` omitted when it has no expiry

```diff
--- a/crates/gotoes/src/event.rs
+++ b/crates/gotoes/src/event.rs
@@ -44,7 +44,7 @@ pub struct EventMetadata {
     /// The namespace.
     pub namespace: String,
     /// When the event may be erased; `None` for an event kept for ever.
-    #[serde(default, skip_serializing_if = "Option::is_none")]
+    #[serde(default, skip_serializing_if = "no_expiry")]
     pub erasure: Option<ErasureConfig>,
     /// The provenance of the event.
     pub origin: Origin,
@@ -72,3 +72,7 @@ pub struct ErasureConfig {
     )]
     pub expires_at: Option<OffsetDateTime>,
 }
+
+fn no_expiry(e: &Option<ErasureConfig>) -> bool {
+    e.as_ref().is_none_or(|c| c.expires_at.is_none())
+}
```

Result: caught by `given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same` (case "erasure without expiry").

## Note, outside the verdict

Go's `encoding/json` does not refuse an absent field and treats `null` for a
string as no change; the Rust type refuses both by design (the doc comment on
`EventMetadata`). I did not find this recorded in `DIVERGENCE.md` at this
commit. It is a question for the slice's reviewer, not a test gap.
