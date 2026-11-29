# Tidy list

Factoring findings not yet fixed, with the date found and the review that found them.

- 2026-11-29, slice W2 (the author, while building). `crates/gotoes-protocol/src/object_only.rs` is a copy of `crates/gotoes/src/object_only.rs`: both crates decode structs from a JSON object only, and the module is private to `gotoes`. Sharing it means a public item in `gotoes`, or a small crate both depend on; either is a public surface decision for the founder.
- 2026-11-29, slice W2 (the author, while building). `crates/gotoes-protocol/src/utc_time.rs` checks the shape of a time with the same digit pattern as `crates/gotoes/src/rfc3339.rs`, which is also private. The wire form is narrower (`Z` only, at most nine fraction digits), so the two are not the same function; if `gotoes` exposes its time decoding, the wire form can be written as a check before it.
