Commit: 80e17d92a41323904a35f3a37c24c31932e4a050
Verdict: capped

# Adversary review, slice I3, round 2 (the last round)

This is a confirm, not a third round. The review of round 2 was made at a806511. Commit 51eaeed differs from a806511 only in `TIDY.md` and `reviews/`. Its `TIDY.md` adds item 6 of "2026-12-05, slice I3", the m22 entry below, and that entry names `reviews/I3/adversary.md`, class (b) and the test that would refuse the variant. `scripts/review-check` refuses any change outside `reviews/` after the reviewed commit, so this report is confirmed on the commit that holds the entry. The code and tests are those of a806511, so the findings below hold unchanged.

A second confirm, also not a new round, was made on 80e17d9. That commit merges origin/main at 54f6a9d (tidy-T5) into slice-I3. `git diff 54f6a9d 80e17d9 -- crates` and `git diff a2189b5 51eaeed -- crates` add and remove the same lines. They differ only in unchanged context lines: two `pub use` lines of `crates/gotoes-protocol/src/lib.rs` and `public-surface.txt`, which tidy-T5 renamed on main. `TIDY.md` at 80e17d9 still holds item 6, which names `reviews/I3/adversary.md`, class (b) and the test. `cargo nextest run --workspace` at 80e17d9 runs 1032 tests and all pass. So the findings below hold unchanged.

Base a2189b5. Round 1 reviewed 5100690 and passed with one class (c) survivor (m15). Since then, 3b3a39f has changed documentation and the golden stream test, which now builds the header with `HeaderValue::from_bytes`. a806511 has added a `LastEventIdNotText` row with no source. The library code's behaviour is unchanged.

I ran each attempt in a fresh worktree with `cargo nextest run --workspace --no-fail-fast` and CARGO_BUILD_JOBS=4. On the unchanged commit, all 1032 tests pass.

## Round 1 attempts, re-run at a806511

Their diffs are as written in the round 1 report on 5100690. They apply unchanged here because the code they touch did not change. All 21 are now caught. m15, the round 1 survivor, is caught by the new row.

| Attempt | Wrong implementation | Caught by |
|---|---|---|
| m01 | Read the configured historical read before the header | `resume::tests::given_a_historical_read_and_an_invalid_last_event_id_then_the_header_is_refused_first`; table test |
| m02 | Check `at_least` before `from_primary` | `resume::tests::given_a_configured_historical_read_then_the_request_is_refused_with_go_s_store_text`; table test |
| m03 | An empty header is read as a value | `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_the_delivery_is_live` and 2 more |
| m04 | Every value below 1 gives `Start::Beginning` | `resume::tests::given_an_invalid_last_event_id_then_the_request_is_refused_with_400` and 5 more |
| m05 | UTF-8 check instead of `to_str` | `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text` |
| m06 | Trim before parsing | `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`; table test |
| m07 | `0` read as no header | `resume::tests::given_a_resume_then_it_sets_the_start_it_is_given_and_keeps_the_rest`; table test |
| m08 | Default wait not lowered to a cap below it | `gotoes-protocol limits::tests::given_a_cap_below_the_default_then_the_default_is_lowered_to_it` |
| m09 | A requested wait of zero read as the default | `gotoes-protocol limits::tests` (2 tests) |
| m10 | Wait truncated to milliseconds | `gotoes-protocol limits::tests` (2 tests) |
| m11 | 500 for `LastEventIdNotText` | `request_error::tests::given_each_refusal_then_its_status_text_and_source_are_as_go_answers` and 3 more |
| m12 | `StreamRequestError` Display pads | `request_error::tests::given_a_width_then_the_text_is_written_as_it_is` |
| m13 | `Error` kind a fixed wrong kind | `error::tests::given_each_variant_then_its_text_says_what_failed_and_its_source_says_why` |
| m14 | `ObservationKind` Display ignores width | `observability::tests::given_a_width_or_a_precision_then_the_text_is_padded_or_cut_to_it` |
| m15 | `LastEventIdNotText` has a source (survived round 1) | `request_error::tests::given_each_refusal_then_its_status_text_and_source_are_as_go_answers` (the row a806511 added) |
| m16 | `NonZeroDuration` without `Ord` | does not compile (`non_zero_duration::tests::given_two_lengths_then_they_compare_and_hash_as_the_durations_do`) |
| m17 | `NonZeroDuration::new` refuses lengths under 1 ms | `non_zero_duration::tests::given_any_length_above_zero_then_it_is_held_unchanged` and 4 more |
| m18 | A header that is not text read as no header | `resume::tests::given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text` and 2 more |
| m19 | `Error::source` skips a level | `error::tests::given_each_variant_then_its_text_says_what_failed_and_its_source_says_why` |
| m20 | Live only when the header names a start | `resume::tests::given_no_header_then_every_configured_option_is_kept_and_only_the_delivery_is_live` and 3 more |
| m21 | `event_frame` writes lossy UTF-8 | `frame::tests::given_data_that_is_not_utf8_then_its_bytes_are_written_unchanged` and 2 more |

m15, re-checked:

```diff
--- a/crates/gotoes-server/src/request_error.rs
+++ b/crates/gotoes-server/src/request_error.rs
@@ -82,8 +82,8 @@ impl std::error::Error for StreamRequestError {
     fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
         match self {
             Self::InvalidLastEventId(reason) => Some(reason),
-            Self::LastEventIdNotText
-            | Self::FromPrimaryOnLiveQuery
+            Self::LastEventIdNotText => Some(&crate::ZeroDurationError),
+            Self::FromPrimaryOnLiveQuery
             | Self::AtLeastSequenceOnLiveQuery => None,
         }
     }
```

Caught: `request_error::tests::given_each_refusal_then_its_status_text_and_source_are_as_go_answers`.

## New attempt on the changed behaviour

3b3a39f documents a rule that was not written down before. A value that `HeaderValue::to_str` refuses is `LastEventIdNotText`. A tab is read as text and refused as `InvalidLastEventId`, which carries the `ParseSeqError` as its source.

### m22_tab_not_text

This attempt checks for "visible ASCII" by hand, the wording of the round 1 documentation, so a tab gets `LastEventIdNotText`.

```diff
--- a/crates/gotoes-server/src/resume.rs
+++ b/crates/gotoes-server/src/resume.rs
@@ -76,6 +76,9 @@ fn resume_start(last_event_id: Option<&HeaderValue>) -> Result<Option<Start>, St
     let Some(value) = last_event_id.filter(|value| !value.is_empty()) else {
         return Ok(None);
     };
+    if !value.as_bytes().iter().all(|b| (0x20..0x7f).contains(b)) {
+        return Err(StreamRequestError::LastEventIdNotText);
+    }
     let text = value
         .to_str()
         .map_err(|_| StreamRequestError::LastEventIdNotText)?;
```

**Passed.** No test failed (1032 run, 1032 passed).

- The tests have tab values: `"\t"` and `"\t7"` in `resume::tests::given_text_that_is_not_a_sequence_then_it_is_refused`. That test asserts only `is_err()`.
- The golden table test compares only the status and the text. These are the same for both variants: 400, `invalid Last-Event-ID`.
- So nothing checks the variant or the source for a value that holds a tab.

**Class (b).** The mistake is plausible: the author implements "visible ASCII" literally (bytes 0x20 to 0x7e) instead of calling `to_str`, which also accepts a tab. So it is not class (c). But it changes results only for a `Last-Event-ID` that holds a tab, and the HTTP answer stays the same. HTTP parsers strip a tab at either end of a header value. A client resumes with an id the server wrote, which is a decimal number. So only a value with a tab in the middle reaches the code, which is outside any realistic use. What changes is the variant an application matches and whether `source()` gives the `ParseSeqError`. That contradicts the documentation of `StreamRequestError::LastEventIdNotText` at this commit.

**The test that would refuse it:** a `resume::tests` case that asserts `matches!(refusal, StreamRequestError::InvalidLastEventId(_))`, and a `Some` source, for each of `"\t"`, `"\t7"` and `"7\t8"` (each built with `HeaderValue::from_str`).

## Class (c) variants that passed

None in this round. m15, class (c) in round 1, is now caught.

## Entries for TIDY.md

- `reviews/I3/adversary.md`, m22_tab_not_text, class (b). If `stream_options` checks for visible ASCII by hand instead of calling `HeaderValue::to_str`, a `Last-Event-ID` holding a tab is refused as `StreamRequestError::LastEventIdNotText` (no source) instead of `InvalidLastEventId(ParseSeqError)`. The status and text are the same. The test that would refuse it: in `crates/gotoes-server/src/resume/tests.rs`, assert that `"\t"`, `"\t7"` and `"7\t8"` are refused as `StreamRequestError::InvalidLastEventId(_)`, with a source.
