Commit: 9beacd2c7ecace0bbb19206e2c603bab123e15ab
Verdict: fail

# Test adversary: slice P9

Base f0297ef77044e920e369c3715aea402aed095238. Code `crates/gotoes-postgres/src/reader_error.rs`, `reader_error_log.rs`, `reader_failure.rs`; tests `crates/gotoes-postgres/tests/public_api.rs`, `tests/internals/` and `golden/postgres_reader_error.json`. Go reference `/home/user/gotoes` at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514 (`postgresstore/reader_error.go`, `shared_reader_failure.go`, `health_evaluate.go`).

25 wrong implementations were tried in a scratch worktree at the commit. Each was formatted with `cargo fmt` and run with `cargo nextest run --workspace --all-targets`; each one the tests accepted was then run through `scripts/check full`. A variant counts as caught when either refused it. 15 were caught (14 by the tests, 1 by the gate's structure stage), 9 survived, and 1 more survived with a fault that is only a bound beyond the tested sizes.

Of the 9 survivors, 1 is class (a), 2 are class (b) and 6 are class (c). The verdict is fail because a wrong implementation other than a bound passed.

What the tests fix well: the level rules (both thresholds to the nanosecond, a clock set back, every combination of step, stopped, and the three erasure fields), the messages, the attribute keys and their order, the retry delay for every attempt Go's `int` can hold, and the counts of a problem over runs with successes, progress and a time that goes back. No variant of those survived.

What is not tested:

1. The `error` attribute for a cause that holds a SQLSTATE. Every logged cause in the tests has `sqlstate: None` (v01, class (a)).
2. The values of the logged attributes for more than one input. Every record whose attribute values are asserted has watermark 7, attempt 4, the cause `fill gap at sequence 8: refused` and, for a failed erasure run, `retry_in` of one minute, so each of those attributes can be a constant (v15, v16, v17, v18, v27). The inputs of the two agreement tests in `log.rs` already differ (table `agreement_events`, watermark 0, attempt 2), but those tests assert the level only.
3. That `record` writes the attempt's table: every attempt's table is `quote_events` (v14).
4. `retry_delay` of a problem with no failed attempt (v02).

Two more edits passed and are left out because they are not wrong: a back-off count capped at 40 (the delay is one minute from the seventh count on, so no result changes) and a `step` attribute that maps the erase step to `read` in the reader's and checkpoint's attributes (the erase step never reaches them).

## Survivors

### Class (a): a plausible careless mistake that affects real inputs

#### v01_error_appends_sqlstate

The `error` attribute has the SQLSTATE appended when the cause holds one.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -154,7 +154,11 @@ fn table(reader_error: &ReaderError) -> LogValue {
     }

     fn error(reader_error: &ReaderError) -> LogValue {
    -    LogValue::Error(reader_error.err.text.clone())
    +    let cause = &reader_error.err;
    +    LogValue::Error(cause.sqlstate.as_ref().map_or_else(
    +        || cause.text.clone(),
    +        |code| format!("{} (SQLSTATE {code})", cause.text),
    +    ))
     }

     /// The attributes for an unrecoverable failure.

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every cause the log tests build has `sqlstate: None`: `failed_for` and `agreement` in `tests/internals/log.rs`, and `cause()` in `tests/internals/golden.rs`, which builds every golden input. The only causes with a SQLSTATE are in `failure.rs` and `steps.rs`, which do not log. Go logs `readerError.Err`, whose text is `Err.Error()` and nothing else. Every failure that comes from PostgreSQL carries a SQLSTATE, so this changes the `error` attribute of nearly every record a running store logs. It is classed (a) because `ReaderErrorCause` has two fields where Go has one error value, and an author writing the logged value from that struct can plausibly write both; it is an addition and not a slip, so the class is arguable between (a) and (c).

Test needed: In `tests/internals/log.rs`: a recoverable read failure, an unrecoverable failure and a failed erasure run, each with `err.sqlstate: Some("08006".to_owned())`, asserting `attribute(&record, "error") == LogValue::Error(<the text alone>)`.

### Class (b): changes results only for inputs outside realistic use

#### v02_fresh_problem_delay_zero

`ReaderProblem::retry_delay` returns zero for a problem with no failed attempt.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -94,6 +94,9 @@ impl ReaderProblem {
         /// problem began or since one moved the watermark. Go's
         /// `readerRetryDelay(problem.backOff)`.
         pub(crate) fn retry_delay(&self) -> Duration {
    +        if self.back_off == 0 {
    +            return Duration::ZERO;
    +        }
             reader_retry_delay(self.back_off)
         }


Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: `retry_delay` is only called after `record` in every test. Go's `readerRetryDelay(0)` is one second, and the doc comment says the method is `reader_retry_delay` of the count. Go's callers call it only after `record` (`handleReadFailure`, `checkpointIfDue`), so no store reaches the changed value: class (b).

Test needed: In `tests/internals/failure.rs`: `assert_eq!(ReaderProblem::default().retry_delay(), READER_RETRY_FIRST)`, and the same after `end()`.

#### v27_stopped_watermark_is_attempt_path

A retried record's `watermark` attribute is never below zero.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -171,7 +171,7 @@ fn stopped_attributes(reader_error: &ReaderError) -> Attributes {
     fn retried_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
    -        ("watermark", LogValue::Int(reader_error.watermark)),
    +        ("watermark", LogValue::Int(reader_error.watermark.max(0))),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("step", LogValue::Step(reader_error.step)),
             ("since", LogValue::Time(reader_error.since)),

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: No tested watermark is negative. A watermark is a sequence and is never negative in a store.

Test needed: A record with a negative watermark, asserting the attribute; only worth adding with the second set of values of v15.

### Class (c): needs a deliberate, contrived edit

#### v14_record_table_constant

`record` writes the table `quote_events` whatever `FailedAttempt.table` holds.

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

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every `FailedAttempt` in `failure.rs` and `failure_table.rs` has the table `quote_events`. The edit hard-codes a tested input.

Test needed: In `tests/internals/failure.rs`: one `record` of an attempt whose table is not `quote_events` (for example `carrier_quote_events`), asserting `recorded.table`.

#### v15_log_watermark_constant

The stopped record's `watermark` attribute is always 7.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -161,7 +161,7 @@ fn error(reader_error: &ReaderError) -> LogValue {
     fn stopped_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
    -        ("watermark", LogValue::Int(reader_error.watermark)),
    +        ("watermark", LogValue::Int(7)),
             ("error", error(reader_error)),
         ]
     }

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every whole record in the golden file and every `failed_for` in `log.rs` has watermark 7. `agreement` sets watermark 0, but its two tests assert the level only.

Test needed: A stopped record with a watermark that is not 7, asserting the attribute; the simplest is a second set of values in the generator's `records` (table, watermark, attempt, cause and `since` all different from the first set), which also refuses v17, v18 and v27.

#### v16_erase_retry_in_constant

A failed erasure run's `retry_in` attribute is always one minute.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -195,7 +195,7 @@ fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
             ("previous_overdue", previous),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("since", LogValue::Time(reader_error.since)),
    -        ("retry_in", LogValue::Duration(reader_error.retry_in)),
    +        ("retry_in", LogValue::Duration(Duration::from_mins(1))),
             ("step", LogValue::Step(reader_error.step)),
             ("error", error(reader_error)),
         ]

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every erasure record whose `retry_in` is asserted has one minute (`failed_run` in `log.rs`; the golden `erase` records). The test of the overdue age uses 8 s but asserts `overdue` only. Go's erasure loop always sets a minute, so a running store logs the same value; the fault is that the field is not read.

Test needed: A failed erasure run with `retry_in` that is not a minute (for example 90 s), asserting the `retry_in` attribute.

#### v17_log_attempt_constant

A retried record's `attempt` attribute is always 4.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -172,7 +172,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
         vec![
             ("table", table(reader_error)),
             ("watermark", LogValue::Int(reader_error.watermark)),
    -        ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
    +        ("attempt", LogValue::Int(4)),
             ("step", LogValue::Step(reader_error.step)),
             ("since", LogValue::Time(reader_error.since)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every record whose attributes are asserted has attempt 4. `agreement` sets attempt 2 and asserts the level only.

Test needed: A read, fill or checkpoint record with an attempt that is not 4, asserting the attribute (see v15).

#### v18_log_error_constant

The `error` attribute is always `fill gap at sequence 8: refused`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -154,7 +154,8 @@ fn table(reader_error: &ReaderError) -> LogValue {
     }

     fn error(reader_error: &ReaderError) -> LogValue {
    -    LogValue::Error(reader_error.err.text.clone())
    +    let _ = reader_error;
    +    LogValue::Error("fill gap at sequence 8: refused".to_owned())
     }

     /// The attributes for an unrecoverable failure.

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: That is the cause of `failed_for` in `log.rs` and of every golden whole record. The level table uses another cause but compares keys, not values.

Test needed: A record with another cause text, asserting the `error` attribute (see v15).

#### v25_stopped_erase_level_by_rule

An unrecoverable failure at the erase step is logged at Error only when `attempt` is above 0.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -95,7 +95,7 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
     /// `logErasureError`.
     pub(crate) fn default_log_level(reader_error: &ReaderError) -> LogLevel {
         let at_error = if reader_error.unrecoverable {
    -        true
    +        reader_error.step != ReaderStep::Erase || reader_error.attempt > 0
         } else if reader_error.step == ReaderStep::Erase {
             erasure_overdue_alerting(reader_error)
         } else {

Caught by: nothing. `cargo nextest run --workspace --all-targets` passed (257 of 257) and `scripts/check full` passed.

Why it passes: Every tested `ReaderError` has an attempt of 1 or more. `record` counts from 1, so no store builds the changed input; the edit is contrived.

Test needed: None is recommended: the input is one the crate does not produce. A level-table case with `attempt: 0` would refuse it.

## Survivors whose only fault is a bound beyond the tested sizes

#### v05_attempts_capped_at_1000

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

Caught by: nothing; the tests and `scripts/check full` passed. The count of attempts stops at 1000. The golden runs cover counts from 1 to 30 (`failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it`), which is a range of sizes, so this does not count.

## Caught

#### v03_since_is_earliest

`since` is the earliest time seen, so an attempt that ends before the problem began moves it back.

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

Caught by: gotoes-postgres::internals failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it (the run whose last attempt ends an hour before the first)

#### v04_cause_eq_text_only

`ReaderErrorCause` equality compares the text only.

    --- a/crates/gotoes-postgres/src/reader_error.rs
    +++ b/crates/gotoes-postgres/src/reader_error.rs
    @@ -69,7 +69,7 @@ pub struct ReaderError {
     /// The error of one failed attempt: what Go holds as `ReaderError.Err`, an
     /// error value. This type keeps the error's text and the one thing Go's
     /// code reads from the value besides its text, the SQLSTATE.
    -#[derive(Debug, Clone, PartialEq, Eq)]
    +#[derive(Debug, Clone, Eq)]
     pub struct ReaderErrorCause {
         /// The error's text, as Go's `Err.Error()` gives it.
         pub text: String,
    @@ -86,6 +86,12 @@ impl fmt::Display for ReaderErrorCause {

     impl std::error::Error for ReaderErrorCause {}

    +impl PartialEq for ReaderErrorCause {
    +    fn eq(&self, other: &Self) -> bool {
    +        self.text == other.text
    +    }
    +}
    +
     /// The step that failed: one of the shared reader's, or a run of the
     /// store's erasure.
     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]

Caught by: `scripts/check full`, stage `structure`: `public-surface.txt` does not match (the derive line changed and an `impl PartialEq` appeared). `cargo nextest run` passed.

#### v06_delay_wrapping_shift

The delay is `1 << (attempt - 1)` seconds with a wrapping shift, so attempts 33 to 38 get 1 s to 32 s.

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

`problem_escalated` uses the absolute time between `since` and `at`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -71,7 +71,7 @@ pub(crate) struct LogRecord {
     /// [`READER_ERROR_ESCALATION`] at `at`. It is the rule for logging a
     /// recoverable attempt at Error. Go's `problemEscalated`.
     pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bool {
    -    at - since >= READER_ERROR_ESCALATION
    +    (at - since).unsigned_abs() >= READER_ERROR_ESCALATION
     }

     /// Says whether a failed erasure run is one the default handler logs at

Caught by: gotoes-postgres::internals log::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes; log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos

#### v08_unknown_absolute

The unknown branch of `erasure_overdue_alerting` uses the absolute time.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -81,7 +81,7 @@ pub(crate) fn problem_escalated(since: OffsetDateTime, at: OffsetDateTime) -> bo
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
    @@ -94,10 +94,10 @@ pub(crate) fn erasure_overdue_alerting(reader_error: &ReaderError) -> bool {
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

#### v10_record_erase_before_stopped

The message and attributes check the erase step before `unrecoverable`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -127,13 +127,13 @@ pub(crate) fn reader_error_message(step: ReaderStep) -> &'static str {
     /// The record the default handler logs for `reader_error`: the level,
     /// message and attributes Go's `logReaderError` passes to its logger.
     pub(crate) fn default_log_record(reader_error: &ReaderError) -> LogRecord {
    -    let (message, attributes) = if reader_error.unrecoverable {
    -        (READER_STOPPED_MESSAGE, stopped_attributes(reader_error))
    -    } else if reader_error.step == ReaderStep::Erase {
    +    let (message, attributes) = if reader_error.step == ReaderStep::Erase {
             (
                 reader_error_message(reader_error.step),
                 erasure_attributes(reader_error),
             )
    +    } else if reader_error.unrecoverable {
    +        (READER_STOPPED_MESSAGE, stopped_attributes(reader_error))
         } else {
             (
                 reader_error_message(reader_error.step),

Caught by: gotoes-postgres::internals log_table::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos; log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v11_back_off_reset_after_count

The back-off count is reset after it is counted, so the attempt after a progressed one waits 1 s and not 2 s.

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

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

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

Caught by: gotoes-postgres::internals failure::given_the_problem_ended_then_the_next_failure_begins_a_new_one; failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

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

Caught by: gotoes-postgres::internals failure::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again; failure_table::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it

#### v19_cause_display_with_sqlstate

`ReaderErrorCause` is displayed with its SQLSTATE.

    --- a/crates/gotoes-postgres/src/reader_error.rs
    +++ b/crates/gotoes-postgres/src/reader_error.rs
    @@ -80,7 +80,11 @@ pub struct ReaderErrorCause {

     impl fmt::Display for ReaderErrorCause {
         fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    -        formatter.write_str(&self.text)
    +        formatter.write_str(&self.text)?;
    +        match &self.sqlstate {
    +            Some(code) => write!(formatter, " (SQLSTATE {code})"),
    +            None => Ok(()),
    +        }
         }
     }


Caught by: gotoes-postgres::internals steps::given_a_cause_then_it_is_displayed_as_its_text_and_has_no_source

#### v20_since_logged_as_at

A retried record's `since` attribute holds `at`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -174,7 +174,7 @@ fn retried_attributes(reader_error: &ReaderError) -> Attributes {
             ("watermark", LogValue::Int(reader_error.watermark)),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
             ("step", LogValue::Step(reader_error.step)),
    -        ("since", LogValue::Time(reader_error.since)),
    +        ("since", LogValue::Time(reader_error.at)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),
             ("error", error(reader_error)),
         ]

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order; log::given_a_problem_younger_than_the_threshold_then_it_logs_at_warn_naming_the_failure

#### v21_erase_since_logged_as_at

An erasure record's `since` attribute holds `at`.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -194,7 +194,7 @@ fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
             ("overdue", overdue),
             ("previous_overdue", previous),
             ("attempt", LogValue::Int(i64::from(reader_error.attempt))),
    -        ("since", LogValue::Time(reader_error.since)),
    +        ("since", LogValue::Time(reader_error.at)),
             ("retry_in", LogValue::Duration(reader_error.retry_in)),
             ("step", LogValue::Step(reader_error.step)),
             ("error", error(reader_error)),

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v22_unknown_previous_zero

`previous_overdue` is zero when the age is unknown.

    --- a/crates/gotoes-postgres/src/reader_error_log.rs
    +++ b/crates/gotoes-postgres/src/reader_error_log.rs
    @@ -188,7 +188,11 @@ fn erasure_attributes(reader_error: &ReaderError) -> Attributes {
         } else {
             LogValue::Duration(reader_error.erasure_overdue)
         };
    -    let previous = LogValue::Duration(reader_error.erasure_overdue_previous);
    +    let previous = LogValue::Duration(if reader_error.erasure_overdue_unknown {
    +        Duration::ZERO
    +    } else {
    +        reader_error.erasure_overdue_previous
    +    });
         vec![
             ("table", table(reader_error)),
             ("overdue", overdue),

Caught by: gotoes-postgres::internals log_table::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order

#### v23_record_sqlstate_dropped

`record` drops the cause's SQLSTATE.

    --- a/crates/gotoes-postgres/src/reader_failure.rs
    +++ b/crates/gotoes-postgres/src/reader_failure.rs
    @@ -75,7 +75,10 @@ impl ReaderProblem {
             self.back_off = self.back_off.saturating_add(1);
             ReaderError {
                 table: attempt.table,
    -            err: attempt.err,
    +            err: ReaderErrorCause {
    +                text: attempt.err.text,
    +                sqlstate: None,
    +            },
                 watermark: attempt.watermark,
                 since,
                 at: now,

Caught by: gotoes-postgres::internals failure::given_a_first_failure_then_the_error_carries_the_attempt_and_the_problem_began_then; failure::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them
