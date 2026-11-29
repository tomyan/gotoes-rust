# Tidy list

Factoring findings not yet fixed, with the date found and the review that found them.

- 2026-11-29, slice W2 (the author, while building). `crates/gotoes-protocol/src/utc_time.rs` checks the shape of a time with the same digit pattern as `crates/gotoes/src/rfc3339.rs`, which is also private. The wire form is narrower (`Z` only, at most nine fraction digits), so the two are not the same function; if `gotoes` exposes its time decoding, the wire form can be written as a check before it.
- 2026-11-29, slice P4 (the author's note, not a review). `gotoes-postgres::go_time::parse_rfc3339` is a second implementation of the RFC 3339 decoding in `gotoes::rfc3339`, which is private to the `gotoes` crate. Both are checked against `golden/times.json`. One of them should serve both crates; making the `gotoes` one reachable changes that crate's surface, which is the founder's decision.
