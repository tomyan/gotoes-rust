Commit: 4d065f214f7c32702197363e7a8c871773f23670
Verdict: pass

# Test adversary: slice P9 (second round)

The attempts below were run at 9e0dcdf92990ec95712c45fe572ebb3b3fcfde7d. Between that commit and 4d065f214f7c32702197363e7a8c871773f23670 the only changes are one line of `MAPPING.md` and the review reports in `reviews/P9/` (`git diff --stat 9e0dcdf 4d065f2`). No code, test or golden file changed, so every result below holds at 4d065f2 without a re-run.

Base 67c49e8d6c65665b6a2c634589e12e36320017cb (slice P8's reviewed head). Code `crates/gotoes-postgres/src/reader_error.rs`, `reader_error_log.rs`, `reader_failure.rs`; tests `crates/gotoes-postgres/tests/public_api.rs`, `tests/internals/` and `golden/postgres_reader_error.json`. Go reference `/home/user/gotoes` at 9bdd029 (`postgresstore/reader_error.go`, `shared_reader_failure.go`, `health_evaluate.go`).

Every attempt of the first round's report (at 9beacd2) was tried again, except v04 and v10 (v04 is refused by the public-surface check, not by the tests; v10 is the same family as v09 and n28), and 30 new ones were added. Each was applied in a scratch worktree at the commit and run with `timeout 200 cargo nextest run -p gotoes-postgres --no-fail-fast` (154 tests; all pass at the commit).

Result: no class (a) or (b) variant survived. One class (c) variant survived (v25), and three variants survived whose only fault is a bound beyond the tested sizes (v05, n25, n26). The verdict is pass.

The first round's survivors are now refused:

- v01 (SQLSTATE appended to `error`, class (a)): refused by `log::given_a_cause_with_a_sqlstate_then_the_error_attribute_is_the_text_alone` and, for the whole family (any use of the SQLSTATE in any attribute, level or message), by `log_table::given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing`.
- v02 (delay zero with no failed attempt, class (b)): refused by `failure::given_no_failed_attempt_then_the_delay_is_the_first`.
- v27 (watermark floored at zero, class (b)), v15, v17, v18 (constant attributes, class (c)): refused by `log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order`, whose three new records (`other values: ...`) give every attribute a second value, including a negative watermark. That test refuses the family of attributes that are constants or that ignore part of their field's range.
- v14 (constant table in `record`): refused by `failure::given_an_attempt_on_another_table_then_the_error_names_that_table`.
- v16 (constant `retry_in` for an erasure run): refused by `log::given_a_failed_erasure_run_with_another_delay_then_retry_in_is_that_delay` and the golden `other values: erase` record.

Four further edits passed and are left out because they are not wrong (each gives the same result for every input the type can hold, or for every input the code reaches):

- n14: splitting the `Read | Fill` arm of `reader_error_message` into two arms with the same text.
- n19: the erasure attributes log `ReaderStep::Erase` as the step; `erasure_attributes` is only called for the erase step.
- n27: the delay as `if doublings >= 6 { READER_RETRY_MAX } else { 1 s * 2^doublings }`; 2^5 s is below a minute and 2^6 s above it, so every result is the same.
- n32: `record` clears `since` when the count of attempts is 0; `since` is already `None` then.

## Survivors

### Class (a)

None.

### Class (b)

None.

## Class (c) variants that passed

#### v25_stopped_erase_level_by_rule

An unrecoverable failure at the erase step is logged at Error only when `attempt` is above 0.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -98,7 +98,7 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
     /// `logErasureError`.
     pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
         let at_error = if reader_error.unrecoverable {
    -        true
    +        reader_error.step != ReaderStep::Erase || reader_error.attempt > 0
         } else if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)
         } else {

Caught by: nothing.

Why it passes: every tested `ReaderError` has an attempt of 1 or more, and `ReaderProblem::record` counts from 1, so the crate never builds the changed input; the documentation of `unrecoverable` also says it is never true for the erase step. The edit hides behind a condition (`attempt == 0` on an unrecoverable erase) that no test and no store reaches: class (c).

Test that would refuse it: a case of the level table in `golden/postgres_reader_error.json` with `unrecoverable: true`, `step: erase` and `attempt: 0`, expecting Error. Not recommended: the input is one the crate does not produce.

## Variants whose only fault is a bound beyond the tested sizes

`failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it` covers counts from 1 to 30 over many runs, and `failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos` covers the delay for every attempt in Go's table, so these do not fail the slice.

#### v05_attempts_capped_at_1000

The count of attempts stops at 1000.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -68,7 +68,7 @@ impl ReaderProblem {
             progressed: bool,
         ) -> ReaderError {
             let since = *self.since.get_or_insert(now);
    -        self.attempts = self.attempts.saturating_add(1);
    +        self.attempts = self.attempts.saturating_add(1).min(1000);
             if progressed {
                 self.back_off = 0;
             }

Caught by: nothing. Test that would refuse it: a run of more than 1000 failed attempts asserting the last `attempt`.

#### n25_back_off_wrapping

The back-off count wraps at `u32::MAX` instead of saturating, so attempt 4294967296 of a problem with no progress waits one second again.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -72,7 +72,7 @@ impl ReaderProblem {
             if progressed {
                 self.back_off = 0;
             }
    -        self.back_off = self.back_off.saturating_add(1);
    +        self.back_off = self.back_off.wrapping_add(1);
             ReaderError {
                 table: attempt.table,
                 err: attempt.err,

Caught by: nothing. Reaching it takes 2^32 failed attempts at least a second apart with no progress (over 136 years). Go's `int` count would also wrap, at 2^63. Test that would refuse it: a `ReaderProblem` driven to `u32::MAX` failures is too slow for the 30-second suite; a unit test would need a constructor or a field the crate does not expose, so none is recommended.

#### n26_attempts_wrapping

The count of attempts wraps at `u32::MAX` to 0 instead of saturating.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -68,7 +68,7 @@ impl ReaderProblem {
             progressed: bool,
         ) -> ReaderError {
             let since = *self.since.get_or_insert(now);
    -        self.attempts = self.attempts.saturating_add(1);
    +        self.attempts = self.attempts.wrapping_add(1);
             if progressed {
                 self.back_off = 0;
             }

Caught by: nothing. Same reach as n25: 2^32 failed attempts of one problem. No test is recommended, for the reason given under n25.

## Caught

#### v01_error_appends_sqlstate

The `error` attribute has the SQLSTATE appended when the cause holds one (first round's class (a) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -157,7 +157,8 @@ fn table(reader_error: &ReaderError) -> LogValue {
     }
     
     fn error(reader_error: &ReaderError) -> LogValue {
    -    LogValue::Error(reader_error.err.text.clone())
    +    let cause = &reader_error.err;
    +    LogValue::Error(cause.sqlstate.as_ref().map_or_else(|| cause.text.clone(), |code| format!("{} (SQLSTATE {code})", cause.text)))
     }
     
     /// The attributes for an unrecoverable failure.

Caught by: gotoes-postgres::internals log::given_a_cause_with_a_sqlstate_then_the_error_attribute_is_the_text_alone; gotoes-postgres::internals log_table::given_every_whole_record_then_a_sqlstate_in_the_cause_changes_nothing

#### v02_fresh_problem_delay_zero

`retry_delay` is zero for a problem with no failed attempt (first round's class (b) survivor).

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -94,6 +94,7 @@ impl ReaderProblem {
         /// problem began or since one moved the watermark. Go's
         /// `readerRetryDelay(problem.backOff)`.
         pub(crate) fn retry_delay(&self) -> Duration {
    +        if self.back_off == 0 { return Duration::ZERO; }
             reader_retry_delay(self.back_off)
         }
     

Caught by: gotoes-postgres::internals failure::given_no_failed_attempt_then_the_delay_is_the_first

#### v03_since_is_earliest

`since` is the earliest time seen.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -67,7 +67,8 @@ impl ReaderProblem {
             now: OffsetDateTime,
             progressed: bool,
         ) -> ReaderError {
    -        let since = *self.since.get_or_insert(now);
    +        let since = self.since.map_or(now, |since| since.min(now));
    +        self.since = Some(since);
             self.attempts = self.attempts.saturating_add(1);
             if progressed {
                 self.back_off = 0;

Caught by: gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### v06_delay_wrapping_shift

The delay uses a wrapping shift.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -24,9 +24,8 @@ pub(crate) const READER_RETRY_MAX: Duration = Duration::from_mins(1);
     /// `readerRetryDelay`.
     pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
         let doublings = attempt.saturating_sub(1);
    -    2_u32
    -        .checked_pow(doublings)
    -        .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))
    +    READER_RETRY_FIRST
    +        .checked_mul(1_u32.wrapping_shl(doublings))
             .map_or(READER_RETRY_MAX, |delay| delay.min(READER_RETRY_MAX))
     }
     

Caught by: gotoes-postgres::internals failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos

#### v07_escalated_absolute

`problem_escalated` uses the absolute time.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -74,7 +74,7 @@ pub(crate) struct LogRecord {
     /// the monotonic readings its times carry when both have one, which these
     /// times do not have (`MAPPING.md`, slice P9).
     pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bool {
    -    at - since >= READER_ERROR_ESCALATION
    +    (at - since).unsigned_abs() >= READER_ERROR_ESCALATION
     }
     
     /// Says whether a failed erasure run is one the default handler logs at

Caught by: gotoes-postgres::internals log::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### v08_unknown_absolute

The unknown branch of `erasure_overdue_alerting` uses the absolute time.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -84,7 +84,7 @@ pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bo
     /// than that. Go's `erasureOverdueAlerting`.
     pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
    -        return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
    +        return (reader_error.at - reader_error.since).unsigned_abs() > ERASURE_OVERDUE_ALERT;
         }
         reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
             && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### v09_level_erase_before_stopped

The level checks the erase step before `unrecoverable`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -97,10 +97,10 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
     /// [`READER_ERROR_ESCALATION`]. The levels of Go's `logReaderError` and
     /// `logErasureError`.
     pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
    -    let at_error = if reader_error.unrecoverable {
    -        true
    -    } else if reader_error.step == ReaderStep::Erase {
    +    let at_error = if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)
    +    } else if reader_error.unrecoverable {
    +        true
         } else {
             problem_escalated(reader_error.since, reader_error.at)
         };

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### v11_back_off_reset_after_count

The back-off count is reset after it is counted.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -69,10 +69,10 @@ impl ReaderProblem {
         ) -> ReaderError {
             let since = *self.since.get_or_insert(now);
             self.attempts = self.attempts.saturating_add(1);
    +        self.back_off = self.back_off.saturating_add(1);
             if progressed {
                 self.back_off = 0;
             }
    -        self.back_off = self.back_off.saturating_add(1);
             ReaderError {
                 table: attempt.table,
                 err: attempt.err,

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### v12_end_keeps_back_off

`end` keeps the back-off count.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -101,6 +101,7 @@ impl ReaderProblem {
         /// attempt is the first of a new problem. Go's owner sets the problem
         /// to its zero value.
         pub(crate) fn end(&mut self) {
    -        *self = Self::default();
    +        self.since = None;
    +        self.attempts = 0;
         }
     }

Caught by: gotoes-postgres::internals failure::given_no_failed_attempt_then_the_delay_is_the_first; gotoes-postgres::internals failure::given_the_problem_ended_then_the_next_failure_begins_a_new_one; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### v13_progress_restarts_since

A progressed attempt starts `since` again.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -71,6 +71,7 @@ impl ReaderProblem {
             self.attempts = self.attempts.saturating_add(1);
             if progressed {
                 self.back_off = 0;
    +            self.since = Some(now);
             }
             self.back_off = self.back_off.saturating_add(1);
             ReaderError {

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### v14_record_table_constant

`record` writes the table `quote_events` (first round's class (c) survivor).

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -74,7 +74,7 @@ impl ReaderProblem {
             }
             self.back_off = self.back_off.saturating_add(1);
             ReaderError {
    -            table: attempt.table,
    +            table: "quote_events".to_owned(),
                 err: attempt.err,
                 watermark: attempt.watermark,
                 since,

Caught by: gotoes-postgres::internals failure::given_an_attempt_on_another_table_then_the_error_names_that_table

#### v15_log_watermark_constant

The stopped record's `watermark` is always 7 (first round's class (c) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -164,7 +164,7 @@ fn error(reader_error: &ReaderError) -> LogValue {
     fn stopped_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
    -        ("watermark", LogValue::Int(reader_error.watermark)),
    +        ("watermark", LogValue::Int(7)),
             ("error", error(reader_error)),
         ]
     }

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v16_erase_retry_in_constant

A failed erasure run's `retry_in` is always a minute (first round's class (c) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -198,7 +198,7 @@ fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
             ("previous_overdue", previous),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("since", LogValue::Time(reader_error.since)),
    -        ("retry_in", LogValue::Duration(reader_error.retry_in)),
    +        ("retry_in", LogValue::Duration(Duration::from_mins(1))),
             ("step", LogValue::Step(reader_error.step)),
             ("error", error(reader_error)),
         ]

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_with_another_delay_then_retry_in_is_that_delay; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v17_log_attempt_constant

A retried record's `attempt` is always 4 (first round's class (c) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -175,7 +175,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
             ("watermark", LogValue::Int(reader_error.watermark)),
    -        ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
    +        ("attempt", LogValue::Int(4)),
             ("step", LogValue::Step(reader_error.step)),
             ("since", LogValue::Time(reader_error.since)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v18_log_error_constant

The `error` attribute is a constant text (first round's class (c) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -157,7 +157,8 @@ fn table(reader_error: &ReaderError) -> LogValue {
     }
     
     fn error(reader_error: &ReaderError) -> LogValue {
    -    LogValue::Error(reader_error.err.text.clone())
    +    let _ = reader_error;
    +    LogValue::Error("fill gap at sequence 8: refused".to_owned())
     }
     
     /// The attributes for an unrecoverable failure.

Caught by: gotoes-postgres::internals log::given_a_cause_with_a_sqlstate_then_the_error_attribute_is_the_text_alone; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v19_cause_display_with_sqlstate

`ReaderErrorCause` is displayed with its SQLSTATE.

    --- a/crates/gotoes-postgres/src/reader_error.rs
    +++ b/crates/gotoes-postgres/src/reader_error.rs
    @@ -85,7 +85,8 @@ pub struct ReaderErrorCause {
     
     impl fmt::Display for ReaderErrorCause {
         fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    -        formatter.write_str(&self.text)
    +        formatter.write_str(&self.text)?;
    +        match &self.sqlstate { Some(c) => write!(formatter, " (SQLSTATE {c})"), None => Ok(()) }
         }
     }
     

Caught by: gotoes-postgres::internals steps::given_a_cause_then_it_is_displayed_as_its_text_and_has_no_source

#### v20_since_logged_as_at

A retried record's `since` holds `at`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -177,7 +177,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
             ("watermark", LogValue::Int(reader_error.watermark)),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("step", LogValue::Step(reader_error.step)),
    -        ("since", LogValue::Time(reader_error.since)),
    +        ("since", LogValue::Time(reader_error.at)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),
             ("error", error(reader_error)),
         ]

Caught by: gotoes-postgres::internals log::given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v22_unknown_previous_zero

`previous_overdue` is zero when the age is unknown.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -191,7 +191,7 @@ fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
         } else {
             LogValue::Duration(reader_error.erasure_overdue)
         };
    -    let previous = LogValue::Duration(reader_error.erasure_overdue_previous);
    +    let previous = LogValue::Duration(if reader_error.erasure_overdue_unknown { Duration::ZERO } else { reader_error.erasure_overdue_previous });
         vec![
             ("table", table(reader_error)),
             ("overdue", overdue),

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v23_record_sqlstate_dropped

`record` drops the cause's SQLSTATE.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -75,7 +75,7 @@ impl ReaderProblem {
             self.back_off = self.back_off.saturating_add(1);
             ReaderError {
                 table: attempt.table,
    -            err: attempt.err,
    +            err: ReaderErrorCause { text: attempt.err.text, sqlstate: None },
                 watermark: attempt.watermark,
                 since,
                 at: now,

Caught by: gotoes-postgres::internals failure::given_a_first_failure_then_the_error_carries_the_attempt_and_the_problem_began_then; gotoes-postgres::internals failure::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them

#### v27_watermark_floor_zero

A retried record's `watermark` is never below zero (first round's class (b) survivor).

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -174,7 +174,7 @@ fn stopped_attributes(reader_error: &ReaderError) -> Attributes {
     fn retried_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
    -        ("watermark", LogValue::Int(reader_error.watermark)),
    +        ("watermark", LogValue::Int(reader_error.watermark.max(0))),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("step", LogValue::Step(reader_error.step)),
             ("since", LogValue::Time(reader_error.since)),

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### n01_escalated_gt

Escalation uses `>` and not `>=`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -74,7 +74,7 @@ pub(crate) struct LogRecord {
     /// the monotonic readings its times carry when both have one, which these
     /// times do not have (`MAPPING.md`, slice P9).
     pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bool {
    -    at - since >= READER_ERROR_ESCALATION
    +    at - since > READER_ERROR_ESCALATION
     }
     
     /// Says whether a failed erasure run is one the default handler logs at

Caught by: gotoes-postgres::internals log::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes; gotoes-postgres::internals log::given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n02_alert_or

The overdue rule needs either run over the alert, not both.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -87,7 +87,7 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
             return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
         }
         reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
    -        && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT
    +        || reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT
     }
     
     /// The level the default handler logs `reader_error` at: an unrecoverable

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds; gotoes-postgres::internals log::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n03_alert_ge

The overdue rule uses `>=`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -86,8 +86,8 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
             return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
         }
    -    reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
    -        && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT
    +    reader_error.erasure_overdue >= ERASURE_OVERDUE_ALERT
    +        && reader_error.erasure_overdue_previous >= ERASURE_OVERDUE_ALERT
     }
     
     /// The level the default handler logs `reader_error` at: an unrecoverable

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n04_unknown_ge

The unknown branch uses `>=`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -84,7 +84,7 @@ pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bo
     /// than that. Go's `erasureOverdueAlerting`.
     pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
    -        return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
    +        return reader_error.at - reader_error.since >= ERASURE_OVERDUE_ALERT;
         }
         reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
             && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n05_unknown_whole_seconds

The unknown branch compares whole seconds.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -84,7 +84,7 @@ pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bo
     /// than that. Go's `erasureOverdueAlerting`.
     pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
    -        return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
    +        return (reader_error.at - reader_error.since).whole_seconds() > 3600;
         }
         reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
             && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n06_alert_whole_seconds

The overdue rule compares whole seconds.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -86,8 +86,8 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
             return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
         }
    -    reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
    -        && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT
    +    reader_error.erasure_overdue.as_secs() > ERASURE_OVERDUE_ALERT.as_secs()
    +        && reader_error.erasure_overdue_previous.as_secs() > ERASURE_OVERDUE_ALERT.as_secs()
     }
     
     /// The level the default handler logs `reader_error` at: an unrecoverable

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n07_escalated_whole_secs_ceil

Escalation compares milliseconds with a one-millisecond allowance.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -74,7 +74,7 @@ pub(crate) struct LogRecord {
     /// the monotonic readings its times carry when both have one, which these
     /// times do not have (`MAPPING.md`, slice P9).
     pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bool {
    -    at - since >= READER_ERROR_ESCALATION
    +    (at - since).whole_milliseconds() >= READER_ERROR_ESCALATION.as_millis() as i128 - 1
     }
     
     /// Says whether a failed erasure run is one the default handler logs at

Caught by: gotoes-postgres::internals log::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n08_retry_delay_uses_attempts

`retry_delay` reads the count of attempts, not the back-off count.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -94,7 +94,7 @@ impl ReaderProblem {
         /// problem began or since one moved the watermark. Go's
         /// `readerRetryDelay(problem.backOff)`.
         pub(crate) fn retry_delay(&self) -> Duration {
    -        reader_retry_delay(self.back_off)
    +        reader_retry_delay(self.attempts)
         }
     
         /// Ends the problem, on the success that ends it: the next failed

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n09_progress_resets_attempts

A progressed attempt also resets the count of attempts.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -71,6 +71,7 @@ impl ReaderProblem {
             self.attempts = self.attempts.saturating_add(1);
             if progressed {
                 self.back_off = 0;
    +            self.attempts = 0;
             }
             self.back_off = self.back_off.saturating_add(1);
             ReaderError {

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n10_delay_off_by_one

The delay doubles from the first attempt (2 s first).

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -23,7 +23,7 @@ pub(crate) const READER_RETRY_MAX: Duration = Duration::from_mins(1);
     /// The delay after the given failed attempt, counted from 1. Go's
     /// `readerRetryDelay`.
     pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
    -    let doublings = attempt.saturating_sub(1);
    +    let doublings = attempt;
         2_u32
             .checked_pow(doublings)
             .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))

Caught by: gotoes-postgres::internals failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos; gotoes-postgres::internals failure::given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute

#### n11_delay_wrapping_sub

`attempt - 1` wraps, so attempt 0 gets a minute.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -23,7 +23,7 @@ pub(crate) const READER_RETRY_MAX: Duration = Duration::from_mins(1);
     /// The delay after the given failed attempt, counted from 1. Go's
     /// `readerRetryDelay`.
     pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
    -    let doublings = attempt.saturating_sub(1);
    +    let doublings = attempt.wrapping_sub(1);
         2_u32
             .checked_pow(doublings)
             .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))

Caught by: gotoes-postgres::internals failure::given_no_failed_attempt_then_the_delay_is_the_first; gotoes-postgres::internals failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos

#### n12_delay_cap_at_32

The delay stops doubling at 32 s.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -23,7 +23,7 @@ pub(crate) const READER_RETRY_MAX: Duration = Duration::from_mins(1);
     /// The delay after the given failed attempt, counted from 1. Go's
     /// `readerRetryDelay`.
     pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
    -    let doublings = attempt.saturating_sub(1);
    +    let doublings = attempt.saturating_sub(1).min(5);
         2_u32
             .checked_pow(doublings)
             .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))

Caught by: gotoes-postgres::internals failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos; gotoes-postgres::internals failure::given_the_bounds_then_they_are_one_second_and_one_minute

#### n13_unknown_uses_measurements

The unknown branch reads the previous measurement.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -84,7 +84,7 @@ pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bo
     /// than that. Go's `erasureOverdueAlerting`.
     pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
         if reader_error.erasure_overdue_unknown {
    -        return reader_error.at - reader_error.since > ERASURE_OVERDUE_ALERT;
    +        return reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT;
         }
         reader_error.erasure_overdue > ERASURE_OVERDUE_ALERT
             && reader_error.erasure_overdue_previous > ERASURE_OVERDUE_ALERT

Caught by: gotoes-postgres::internals log::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n14b_fill_message_is_checkpoints

The fill step gets the checkpoint message.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -115,13 +115,13 @@ pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
     /// `readerErrorMessage`.
     pub(crate) fn reader_error_message(step: ReaderStep) -> &'static str {
         match step {
    -        ReaderStep::Checkpoint => {
    +        ReaderStep::Checkpoint | ReaderStep::Fill => {
                 "shared reader could not load the persisted watermark or record its checkpoint; live reads go on and it tries again"
             }
             ReaderStep::Erase => {
                 "store could not erase expired events; it tries again at the next run, and overdue says how long the oldest row due for erasure has waited"
             }
    -        ReaderStep::Read | ReaderStep::Fill => {
    +        ReaderStep::Read => {
                 "shared reader could not advance the watermark; live reads wait and it tries again"
             }
         }

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### n15_record_step_read

`record` writes step `Read` whatever the attempt's step.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -81,7 +81,7 @@ impl ReaderProblem {
                 at: now,
                 attempt: self.attempts,
                 retry_in: Duration::ZERO,
    -            step: attempt.step,
    +            step: ReaderStep::Read,
                 erasure_overdue: Duration::ZERO,
                 erasure_overdue_unknown: false,
                 erasure_overdue_previous: Duration::ZERO,

Caught by: gotoes-postgres::internals failure::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n16_record_watermark_zero

`record` writes watermark 0.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -76,7 +76,7 @@ impl ReaderProblem {
             ReaderError {
                 table: attempt.table,
                 err: attempt.err,
    -            watermark: attempt.watermark,
    +            watermark: 0,
                 since,
                 at: now,
                 attempt: self.attempts,

Caught by: gotoes-postgres::internals failure::given_a_first_failure_then_the_error_carries_the_attempt_and_the_problem_began_then; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n17_end_keeps_since

`end` keeps `since`.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -101,6 +101,7 @@ impl ReaderProblem {
         /// attempt is the first of a new problem. Go's owner sets the problem
         /// to its zero value.
         pub(crate) fn end(&mut self) {
    -        *self = Self::default();
    +        self.attempts = 0;
    +        self.back_off = 0;
         }
     }

Caught by: gotoes-postgres::internals failure::given_the_problem_ended_then_the_next_failure_begins_a_new_one; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n18b_stopped_level_by_escalation

An unrecoverable failure is at Error only once the problem has escalated.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -98,7 +98,7 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
     /// `logErasureError`.
     pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
         let at_error = if reader_error.unrecoverable {
    -        true
    +        problem_escalated(reader_error.since, reader_error.at)
         } else if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)
         } else {

Caught by: gotoes-postgres::internals log::given_an_unrecoverable_failure_then_it_logs_at_error_that_the_reader_stopped; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n20_retried_step_const

A retried record logs `read` for the fill step.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -176,7 +176,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
             ("table", table(reader_error)),
             ("watermark", LogValue::Int(reader_error.watermark)),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
    -        ("step", LogValue::Step(reader_error.step)),
    +        ("step", LogValue::Step(if reader_error.step == ReaderStep::Checkpoint { ReaderStep::Checkpoint } else { ReaderStep::Read })),
             ("since", LogValue::Time(reader_error.since)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),
             ("error", error(reader_error)),

Caught by: gotoes-postgres::internals log::given_a_read_failure_then_it_says_live_reads_wait; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### n21_as_str_fill_wrong

`ReaderStep::Fill.as_str()` is `gap`.

    --- a/crates/gotoes-postgres/src/reader_error.rs
    +++ b/crates/gotoes-postgres/src/reader_error.rs
    @@ -115,7 +115,7 @@ impl ReaderStep {
         pub fn as_str(self) -> &'static str {
             match self {
                 Self::Read => "read",
    -            Self::Fill => "fill",
    +            Self::Fill => "gap",
                 Self::Checkpoint => "checkpoint",
                 Self::Erase => "erase",
             }

Caught by: gotoes-postgres::internals steps::given_each_step_then_its_name_is_the_string_value_of_the_go_constant; gotoes-postgres::public_api given_only_public_items_then_each_step_can_be_matched_named_and_displayed

#### n22_display_debug

`ReaderStep` is displayed with its Debug form.

    --- a/crates/gotoes-postgres/src/reader_error.rs
    +++ b/crates/gotoes-postgres/src/reader_error.rs
    @@ -124,6 +124,6 @@ impl ReaderStep {
     
     impl fmt::Display for ReaderStep {
         fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    -        formatter.write_str(self.as_str())
    +        write!(formatter, "{self:?}")
         }
     }

Caught by: gotoes-postgres::internals steps::given_each_step_then_it_is_displayed_as_its_name; gotoes-postgres::public_api given_only_public_items_then_each_step_can_be_matched_named_and_displayed

#### n23_overdue_unknown_attr_zero

`overdue` is zero, not `unknown`, when the age is unknown.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -187,7 +187,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
     /// `unknown` when the age could not be measured. Go's `logErasureError`.
     fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
         let overdue = if reader_error.erasure_overdue_unknown {
    -        LogValue::Text("unknown".to_owned())
    +        LogValue::Duration(Duration::ZERO)
         } else {
             LogValue::Duration(reader_error.erasure_overdue)
         };

Caught by: gotoes-postgres::internals log::given_a_failed_erasure_run_then_it_names_the_overdue_age; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### n24_since_first_now_ignored_when_progressed_first

A progressed attempt takes `now` as `since`.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -67,7 +67,7 @@ impl ReaderProblem {
             now: OffsetDateTime,
             progressed: bool,
         ) -> ReaderError {
    -        let since = *self.since.get_or_insert(now);
    +        let since = if progressed { now } else { *self.since.get_or_insert(now) };
             self.attempts = self.attempts.saturating_add(1);
             if progressed {
                 self.back_off = 0;

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### n28_stopped_uses_retried_attrs

An unrecoverable failure logs the retried attributes.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -131,7 +131,7 @@ pub(crate) fn reader_error_message(step: ReaderStep) -> &'static str {
     /// message and attributes Go's `logReaderError` passes to its logger.
     pub(crate) fn default_log_record(reader_error: &ReaderError) -> LogRecord {
         let (message, attributes) = if reader_error.unrecoverable {
    -        (READER_STOPPED_MESSAGE, stopped_attributes(reader_error))
    +        (READER_STOPPED_MESSAGE, retried_attributes(reader_error))
         } else if reader_error.step == ReaderStep::Erase {
             (
                 reader_error_message(reader_error.step),

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos; gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### n29_delay_no_cap

The delay has no one-minute cap.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -27,7 +27,7 @@ pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
         2_u32
             .checked_pow(doublings)
             .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))
    -        .map_or(READER_RETRY_MAX, |delay| delay.min(READER_RETRY_MAX))
    +        .unwrap_or(READER_RETRY_MAX)
     }
     
     /// What one failed attempt carries into its [`ReaderError`] besides the

Caught by: gotoes-postgres::internals failure::given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute; gotoes-postgres::internals failure_table::given_every_attempt_of_the_table_then_the_delay_is_gos

#### n30_checkpoint_escalates_never

A checkpoint failure never escalates.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -101,6 +101,8 @@ pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
             true
         } else if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)
    +    } else if reader_error.step == ReaderStep::Checkpoint {
    +        false
         } else {
             problem_escalated(reader_error.since, reader_error.at)
         };

Caught by: gotoes-postgres::internals log::given_an_attempt_of_a_reader_problem_then_it_is_logged_at_error_exactly_when_it_has_lasted_the_escalation; gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### n31_erase_unrecoverable_level_rule

An unrecoverable failure at the erase step takes the overdue rule.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -97,7 +97,7 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
     /// [`READER_ERROR_ESCALATION`]. The levels of Go's `logReaderError` and
     /// `logErasureError`.
     pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
    -    let at_error = if reader_error.unrecoverable {
    +    let at_error = if reader_error.unrecoverable && reader_error.step != ReaderStep::Erase {
             true
         } else if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

