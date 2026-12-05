Commit: 6929e5fb8d1b64cec3cc1788cc1dfefc91506957
Verdict: pass

# Adversary review, slice K2, round 2 (the last), re-stamped on 6929e5f

6929e5f is a089d04 with two merges of origin/main: e3a6183 (6a5cd28,
tidy-T8) and 6929e5f (f891219, T9).

- **Client code and tests:** across both merges, the only file changed in
  `crates/gotoes-client` is `public-surface.txt`, which loses 27 lines.
- **Outside the client:** e3a6183 changes `gotoes-memorystore`, the
  scripts, TIDY and reviews, and in `gotoes` only tests and test support.
  6929e5f changes `scripts/public-surface`, FACTORY.md and the other
  crates' `public-surface.txt`.

No code that the attempts below replace, or that the client depends on,
has changed. At both e3a6183 and 6929e5f,
`CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client`
passes all 153 tests (exit 0). The result below, recorded at a089d04,
stands.

## Result at a089d04

This round was reviewed at abd87e8 with the verdict `capped`: one class (a)
survivor, n03. a089d04 is the final commit. It changes no library code in
`gotoes-client` since abd87e8:

- 2b7aef4 adds
  `live_errors::given_a_5xx_whose_body_is_not_read_then_it_is_made_again`
  (n03, on a reconnect and on opening);
- 8d7f388 adds `tests/client/reserved_key.rs`;
- a089d04 merges origin/main (slice E2c, with nothing in `gotoes-client`).

In a fresh worktree at a089d04 I applied every wrong implementation of
both rounds again, each alone, and ran
`timeout 300 cargo nextest run -p gotoes-client --no-fail-fast` (153
tests at the commit, all passing). Every one is caught, so no class (a),
(b) or (c) survivor remains. This is a re-stamp of round two, not a third
round.

## n03, the survivor at abd87e8

```diff
--- a/crates/gotoes-client/src/stream/live.rs
+++ b/crates/gotoes-client/src/stream/live.rs
@@ -186,7 +186,7 @@ impl Live {
             .client
             .read_whole(&self.request, response, 1)
             .await
-            .map_err(interruption)?;
+            .map_err(Interruption::Final)?;
         Err(interruption(refusal(&self.route, &answer)))
     }
 
```

It is now caught by
`live_errors::given_a_5xx_whose_body_is_not_read_then_it_is_made_again`.
With it, a 5xx whose body cannot be read stops the stream rather than
reconnecting, which section 7 does not allow.

## Every attempt, run again at a089d04

| Attempt | Class when it passed | Caught by |
|---|---|---|
| m01 reconnect wait never reset to 100 ms | (a) | `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again` |
| m02 no 5-minute cap on the stated heartbeat | (b) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| m03 two heartbeat intervals | (a) | the same unit test; `live_timing::given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept` |
| m04 ten heartbeat intervals | (a) | the same unit test; `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` |
| m04b four heartbeat intervals | (round 2, caught) | the same unit test |
| m05 frame size not reset after a frame | (a) | `stream::frame::tests::given_frames_each_within_the_limit_then_the_limit_starts_again_at_each`; `live_timing::given_frames_each_within_the_limit_then_together_they_may_pass_it` |
| m06 media type checked with `contains` | (b) | `query::given_a_200_that_is_not_ndjson_then_it_is_a_response_error`; `live_errors::given_a_reconnect_answered_with_another_response_then_the_stream_stops_at_it` |
| m07 `EmptyNamespace` always names filter 0 | (c) | `query_request::given_a_filter_the_wire_cannot_carry_then_it_is_not_supported_and_nothing_is_sent` |
| m08 first `id` field of a frame wins | (b) | `stream::frame::tests::given_a_field_written_twice_in_a_frame_then_its_last_value_is_read` |
| m09 trailing carriage return not ended at the close | (caught in round 1) | `live::given_frames_ended_by_cr_lf_or_cr_and_split_anywhere_then_they_are_read` |
| m10 default heartbeat 60 s | (b) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| m11 any `done` value but `false` ends the stream | (b) | `query::given_lines_that_are_not_of_section_6_then_each_is_a_response_error` |
| m12 snapshot in reverse order | (caught in round 1) | `snapshot::given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended` |
| m13 `Last-Event-ID` appended rather than replaced | (a) | `live_timing::given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again` |
| m14 one deadline for the whole historical body | (a) | `query::given_a_body_whose_pieces_together_take_longer_than_the_request_timeout_then_it_is_read` |
| m15 lower-case percent-encoding | (caught in round 1) | `query::tests::given_bytes_then_only_unreserved_characters_are_written_as_they_are` |
| m16 resumed start frame refused only below the last id | (caught in round 1) | `live::given_a_resumed_start_frame_that_is_not_the_last_id_sent_then_it_is_a_response_error` |
| m17 snapshot read with no filters | (caught in round 1) | `snapshot::given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended` |
| m18 quiet deadline is `request_timeout` | (a) | `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after`; `live_timing::given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept` |
| m18 constant 2 s form | (c) | `live_timing::given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after` |
| n01 `Lines::end` ends only a trailing carriage return | (round 2, caught) | `stream::lines::tests::given_bytes_left_at_the_end_then_they_are_the_last_line`; `query::given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line` |
| n02 oversized heartbeat header read as absent | (round 2, caught) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| n03 unreadable 5xx body stops the stream | (a) | `live_errors::given_a_5xx_whose_body_is_not_read_then_it_is_made_again` |
| n04 empty heartbeat header accepted | (round 2, caught) | `stream::connection::tests::given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes` |
| n08 historical `ended` flag ignored | (round 2, caught) | it loops without end: `query::given_a_last_line_without_a_line_feed_then_it_is_read_as_a_line`, `query::given_a_response_that_ends_without_a_last_line_then_it_is_cut_off` and `snapshot::given_a_snapshot_whose_read_fails_then_the_builder_is_not_called` time out |

The diffs of the round-one attempts are in the round-one report
(c1d2f48), and those of n01–n08 in the round-two report written against
abd87e8 (the earlier version of this file). m04b's diff replaces `.saturating_mul(3)`
with `.saturating_mul(4)` in `stream/connection.rs::quiet`.

## Class (c) attempts that passed

None. Both class (c) attempts from round one (m07, and m18 in its
constant form) are now caught.
