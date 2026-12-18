//! The suites' own tests: each case, run on a store that breaks what the
//! case checks, must fail, and each suite passes on the memory store
//! (`tests/memory_store.rs`). Not in Go: Go's suites have no tests of
//! their own; these show that the kit's cases can fail.

use std::future::Future;
use std::io::{self, Write as _};
use std::panic;
use std::pin::Pin;
use std::sync::Once;
use std::thread;
use std::time::{Duration, Instant};

use gotoes::Start;

use super::faulty_tests::{Fault, Faulty, Field};
use super::{
    all_stores, behind, latest_schema, lifecycle, lifecycle_close, ordering, seq_ref,
    seq_ref_random, start_position, start_race, start_time,
};

type Plain = Faulty<false, false>;
type Buffered = Faulty<true, false>;
type Reader = Faulty<false, true>;

/// A case or suite run on a factory.
type Run<F> = for<'a> fn(&'a F) -> Pin<Box<dyn Future<Output = ()> + 'a>>;

/// The name of the threads a case runs on in [`failure`]: its own thread
/// and the runtime's threads, its workers and its blocking pool.
const CASE_THREAD: &str = "contract-case";

/// Installs, once in the process, a panic hook that writes a panic on a
/// [`CASE_THREAD`] as its place and message only, with no backtrace, and
/// passes every other panic to the hook it replaces. Most of these tests
/// expect the case to panic, and with `RUST_BACKTRACE` set the standard
/// hook resolves a backtrace of this binary for each panic: about 70 ms of
/// processor time against 3 ms for the whole test (measured for slice T13
/// on `from_the_beginning_refuses_ignored_filters`). What a test asserts is
/// unchanged: [`failure`] still returns the panic's message, or `None`. The
/// hook writes to standard error directly, so a plain `cargo test` shows
/// these lines for tests that pass; nextest, which the gate runs, keeps
/// them with the test's output.
fn quiet_case_panics() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let replaced = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if thread::current().name() == Some(CASE_THREAD) {
                // A failed write to standard error leaves the panic as it is.
                let _ = writeln!(io::stderr(), "{CASE_THREAD} thread {info}");
            } else {
                replaced(info);
            }
        }));
    });
}

/// The panic message of `run` on `factory`, or `None` when it passed. Run
/// on a runtime of its own, of two threads, as the suites ask, on a thread
/// of its own, so that a panic is seen here.
fn failure<F: Send + 'static>(factory: F, run: Run<F>) -> Option<String> {
    quiet_case_panics();
    let case = thread::Builder::new().name(CASE_THREAD.to_owned());
    let joined = case
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name(CASE_THREAD)
                .enable_all()
                .build()
                .expect("a runtime");
            runtime.block_on(run(&factory));
        })
        .expect("a thread for the case")
        .join();
    joined.err().map(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_else(|| "a panic with no text".to_owned())
    })
}

/// A test that `$case` fails on a `$factory` store under `$fault`.
macro_rules! refused {
    ($test:ident: $factory:ident($fault:expr), $case:path) => {
        #[test]
        fn $test() {
            let failure = failure($factory::new($fault), |factory| Box::pin($case(factory)));
            assert!(
                failure.is_some(),
                "the case passed on a store that breaks it"
            );
        }
    };
}

/// A test that `$case` passes on a `$factory` store under `$fault`.
macro_rules! kept {
    ($test:ident: $factory:ident($fault:expr), $case:path) => {
        #[test]
        fn $test() {
            let failure = failure($factory::new($fault), |factory| Box::pin($case(factory)));
            assert_eq!(failure, None);
        }
    };
}

refused!(from_the_beginning_refuses_ignored_filters: Plain(Fault::IgnoreFilters), start_position::from_the_beginning);
refused!(after_a_sequence_refuses_an_ignored_start: Plain(Fault::IgnoreStart), start_position::after_a_sequence);
refused!(live_from_now_refuses_a_duplicate: Plain(Fault::DuplicateFirst), start_position::live_from_now);
refused!(live_from_now_refuses_the_newest_event_before_it: Plain(Fault::NowWithTheNewest), start_position::live_from_now);
kept!(live_from_now_from_the_reader_position_keeps_the_newest_event_before_it: Reader(Fault::NowWithTheNewest), start_position::live_from_now);
kept!(live_from_now_from_the_reader_position_keeps_a_store_that_starts_after_the_newest: Reader(Fault::Nothing), start_position::live_from_now);
refused!(historical_from_now_refuses_an_ignored_start: Plain(Fault::IgnoreStart), start_position::historical_from_now);
refused!(live_latest_window_refuses_an_ignored_start: Plain(Fault::IgnoreStart), start_position::live_latest_window);
refused!(live_latest_window_waits_for_the_reader: Plain(Fault::CaughtUpPanics), start_position::live_latest_window);
refused!(live_latest_refuses_an_ignored_start: Plain(Fault::IgnoreStart), start_position::live_latest_then_appends);
refused!(live_latest_schema_type_refuses_an_ignored_start: Plain(Fault::IgnoreStart), start_position::live_latest_schema_type_then_appends);
refused!(upper_bound_refuses_an_ignored_bound: Plain(Fault::IgnoreToSeq), start_position::upper_bound);
refused!(racing_appends_refuse_a_historical_read: Plain(Fault::NowAsHistorical), start_position::live_from_now_racing_appends);
refused!(racing_appends_refuse_the_event_before_the_open: Plain(Fault::FirstNowFromBeginning), start_position::live_from_now_racing_appends);
refused!(from_a_time_refuses_an_ignored_time: Plain(Fault::IgnoreTimeStart), start_time::from_a_time);
refused!(live_from_a_time_refuses_an_ignored_time: Plain(Fault::IgnoreTimeStart), start_time::live_from_a_time);
refused!(within_an_interval_refuses_an_ignored_interval: Plain(Fault::IgnoreTimeStart), start_time::within_an_interval);
refused!(live_within_an_interval_refuses_a_duplicate: Plain(Fault::DuplicateFirst), start_time::live_within_an_interval);
refused!(start_position_runs_its_historical_cases: Plain(Fault::IgnoreToSeq), super::assert_start_position);
refused!(start_position_runs_its_live_cases: Plain(Fault::NowAsHistorical), super::assert_start_position);
refused!(start_position_runs_its_time_cases: Plain(Fault::IgnoreTimeStart), super::assert_start_position);

refused!(boundary_and_tail_refuses_an_ignored_start: Plain(Fault::IgnoreStart), latest_schema::boundary_and_tail);
refused!(no_boundary_refuses_a_duplicate: Plain(Fault::DuplicateFirst), latest_schema::no_boundary);
refused!(other_owner_no_boundary_refuses_ignored_filters: Plain(Fault::IgnoreFilters), latest_schema::other_owner_no_boundary);
refused!(other_owner_after_boundary_refuses_ignored_filters: Plain(Fault::IgnoreFilters), latest_schema::other_owner_after_boundary);
refused!(each_branch_refuses_an_ignored_start: Plain(Fault::IgnoreStart), latest_schema::a_boundary_for_each_branch);
refused!(overlapping_branches_refuse_a_duplicate: Plain(Fault::DuplicateFirst), latest_schema::overlapping_branches);
refused!(boundary_type_not_in_the_filter_refuses_an_ignored_start: Plain(Fault::IgnoreStart), latest_schema::boundary_type_not_in_the_filter);
refused!(live_rewind_refuses_a_duplicate: Plain(Fault::DuplicateFirst), latest_schema::live_rewind);
refused!(latest_schema_type_runs_its_one_branch_cases: Plain(Fault::IgnoreSingleFilter), super::assert_latest_schema_type);

refused!(time_erasure_refuses_another_sequence_named: Plain(Fault::OtherSeqNotFound), super::assert_time_erasure);
refused!(time_erasure_refuses_a_dropped_expiry: Plain(Fault::DropErasure), super::assert_time_erasure);
refused!(reserved_keys_refuse_appends_that_store_nothing: Plain(Fault::AppendsNothing), super::assert_reserved_keys);
refused!(snapshot_append_refuses_a_refused_append: Plain(Fault::Refuse("during")), super::assert_snapshot_append);
refused!(delivered_while_started_reads_what_was_stored_before_the_open: Plain(Fault::LiveFromNow), lifecycle::delivered_while_started);
refused!(snapshot_append_refuses_a_lock: Plain(Fault::SnapshotLocks), super::assert_snapshot_append);

refused!(behind_consumer_refuses_a_duplicate: Plain(Fault::DuplicateFirst), super::assert_behind_consumer);
kept!(behind_consumer_keeps_a_buffered_store: Buffered(Fault::Nothing), super::assert_behind_consumer);
refused!(stopped_reading_refuses_a_buffer_that_evicts_nothing: Buffered(Fault::NoEviction), behind::stopped_reading);
refused!(stopped_reading_refuses_a_duplicate: Plain(Fault::DuplicateFirst), behind::stopped_reading);
refused!(stopped_reading_reads_the_last_append: Plain(Fault::StopAfter(301)), behind::stopped_reading);
refused!(catching_up_refuses_a_duplicate: Plain(Fault::DuplicateFirst), behind::catching_up_while_evicted);
refused!(since_below_the_buffer_refuses_an_ignored_start: Plain(Fault::IgnoreStart), behind::since_below_the_buffer);
refused!(since_at_the_boundary_refuses_an_ignored_start: Plain(Fault::IgnoreStart), behind::since_at_the_boundary);
refused!(since_at_the_boundary_starts_below_the_buffer: Buffered(Fault::BelowBufferTwice), behind::since_at_the_boundary);

refused!(store_lifecycle_runs_its_refusal_cases: Plain(Fault::NowAsHistorical), super::assert_store_lifecycle);
refused!(store_lifecycle_runs_its_close_cases: Plain(Fault::StreamsOutliveClose), super::assert_store_lifecycle);
refused!(store_lifecycle_runs_its_transition_cases: Plain(Fault::StartIgnoresRefusal), super::assert_store_lifecycle);
refused!(delivered_while_started_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), lifecycle::delivered_while_started);
refused!(historical_without_start_refuses_a_duplicate: Plain(Fault::DuplicateFirst), lifecycle::historical_without_start);
refused!(historical_after_close_refuses_a_duplicate: Plain(Fault::DuplicateFirst), lifecycle::historical_after_close);
refused!(blocked_read_refuses_a_stream_that_outlives_the_close: Plain(Fault::StreamsOutliveClose), lifecycle_close::blocked_read_woken);
refused!(idle_stream_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), lifecycle_close::idle_stream_ended);
refused!(every_stream_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), lifecycle_close::every_stream_ended);
refused!(started_twice_refuses_an_ignored_refusal: Plain(Fault::StartIgnoresRefusal), lifecycle_close::started_twice);
refused!(started_after_close_refuses_an_ignored_refusal: Plain(Fault::StartIgnoresRefusal), lifecycle_close::started_after_close);
refused!(closed_twice_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), lifecycle_close::closed_twice);
refused!(closed_unstarted_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), lifecycle_close::closed_unstarted);

#[test]
fn refused_before_start_refuses_a_store_started_at_first() {
    let failure = failure(Plain::new(Fault::StartedAtFirst), |factory| {
        Box::pin(lifecycle::refused_before_start(factory, &Start::Beginning))
    });
    assert!(failure.is_some());
}

#[test]
fn refused_after_close_refuses_a_close_that_does_nothing() {
    let failure = failure(Plain::new(Fault::CloseNothing), |factory| {
        Box::pin(lifecycle::refused_after_close(factory, &Start::Beginning))
    });
    assert!(failure.is_some());
}

refused!(stream_ordering_refuses_a_duplicate: Plain(Fault::DuplicateFirst), super::assert_stream_ordering);
refused!(latest_then_burst_refuses_an_ignored_start: Plain(Fault::IgnoreStart), ordering::latest_then_burst);
refused!(filtered_over_many_refuses_ignored_filters: Plain(Fault::IgnoreFilters), ordering::filtered_over_many);
refused!(filtered_over_many_reads_the_third: Plain(Fault::StopAfter(2)), ordering::filtered_over_many);
refused!(more_than_a_page_refuses_a_duplicate: Plain(Fault::DuplicateFirst), ordering::more_than_a_page);

refused!(seq_ref_encoding_refuses_replaced_data: Plain(Fault::DataReplaced), super::assert_seq_ref_encoding);
refused!(shown_refuses_replaced_data: Plain(Fault::DataReplaced), seq_ref::shown);
refused!(embedded_refuses_replaced_data: Plain(Fault::DataReplaced), seq_ref::embedded);
refused!(batch_retried_refuses_errors_without_details: Plain(Fault::ErrorsAsOther), seq_ref::batch_retried);
refused!(repeats_refuse_errors_without_details: Plain(Fault::ErrorsAsOther), seq_ref::repeat_kinds);
refused!(random_batch_refuses_replaced_data: Plain(Fault::DataReplaced), seq_ref_random::random_batch);

// The faults of the first adversary review (reviews/TK1/adversary.md), one for each check it could
// take out with every test still passing.
refused!(from_the_beginning_refuses_another_order: Plain(Fault::SwapFirstTwo), start_position::from_the_beginning);
refused!(more_than_a_page_refuses_another_order: Plain(Fault::SwapFirstTwo), ordering::more_than_a_page);
refused!(idle_stream_refuses_another_kind: Plain(Fault::ErrorsAsOther), lifecycle_close::idle_stream_ended);
refused!(every_stream_refuses_another_kind: Plain(Fault::ErrorsAsOther), lifecycle_close::every_stream_ended);
refused!(every_stream_drops_one_stream_first: Plain(Fault::DroppedStreamBlocksClose), lifecycle_close::every_stream_ended);
refused!(blocked_read_reads_again_after_the_close: Plain(Fault::EndAfterError), lifecycle_close::blocked_read_woken);
refused!(started_twice_refuses_another_text: Plain(Fault::StartRefusalText), lifecycle_close::started_twice);
refused!(started_after_close_refuses_another_text: Plain(Fault::StartRefusalText), lifecycle_close::started_after_close);
refused!(time_erasure_refuses_an_expired_event_a_query_shows: Plain(Fault::ErasureWritesAnother), super::assert_time_erasure);
refused!(time_erasure_refuses_another_kind: Plain(Fault::ErrorsAsOther), super::assert_time_erasure);
refused!(reserved_keys_refuse_a_refusal_that_writes: Plain(Fault::RefusalWritesAnEvent), super::assert_reserved_keys);
refused!(reserved_keys_refuse_another_text: Plain(Fault::ErrorTextReplaced), super::assert_reserved_keys);
refused!(reserved_keys_refuse_another_kind: Plain(Fault::ErrorsAsOther), super::assert_reserved_keys);
refused!(reserved_keys_try_the_aggregate_type_system: Plain(Fault::AcceptsSystemType), super::assert_reserved_keys);
refused!(random_batch_reads_the_list_of_references: Plain(Fault::Changed(Field::Refs)), seq_ref_random::random_batch);
refused!(random_batch_reads_the_map_of_references: Plain(Fault::Changed(Field::Nested)), seq_ref_random::random_batch);
refused!(random_batch_reads_the_integers: Plain(Fault::Changed(Field::Ints)), seq_ref_random::random_batch);
refused!(random_batch_reads_the_floats: Plain(Fault::Changed(Field::Floats)), seq_ref_random::random_batch);
refused!(random_batch_reads_the_strings: Plain(Fault::Changed(Field::Strings)), seq_ref_random::random_batch);
refused!(repeats_refuse_an_existing_sequence: Plain(Fault::InventedExistingSeq), seq_ref::repeat_kinds);
refused!(repeats_refuse_no_conflict_reason: Plain(Fault::NoConflictReason), seq_ref::repeat_kinds);
refused!(repeats_refuse_a_refusal_that_writes: Plain(Fault::RefusalWritesAnEvent), seq_ref::repeat_kinds);
refused!(batch_retried_refuses_no_existing_sequence: Plain(Fault::NoExistingSeq), seq_ref::batch_retried);
refused!(time_erasure_refuses_no_detail: Plain(Fault::NoDetail), super::assert_time_erasure);
refused!(repeats_refuse_no_detail: Plain(Fault::NoDetail), seq_ref::repeat_kinds);
refused!(time_erasure_refuses_a_detail_of_another_type: Plain(Fault::DetailOfAnotherType), super::assert_time_erasure);
refused!(repeats_refuse_a_detail_of_another_type: Plain(Fault::DetailOfAnotherType), seq_ref::repeat_kinds);
refused!(repeats_refuse_a_detail_naming_a_sequence: Plain(Fault::DetailNamesASequence), seq_ref::repeat_kinds);
refused!(repeats_refuse_a_detail_with_another_reason: Plain(Fault::DetailOtherReason), seq_ref::repeat_kinds);
refused!(shown_appends_before_the_batch: Plain(Fault::RefsAsFirstSeq), seq_ref::shown);
refused!(embedded_appends_before_the_batch: Plain(Fault::RefsAsFirstSeq), seq_ref::embedded);
refused!(racing_appends_refuse_an_earlier_iterations_event: Reader(Fault::NowFromEarlier), start_position::live_from_now_racing_appends);
refused!(racing_appends_refuse_the_racing_event_twice: Reader(Fault::RacingTwice), start_position::live_from_now_racing_appends);
refused!(racing_appends_refuse_a_refused_racing_append: Plain(Fault::Refuse("racing")), start_position::live_from_now_racing_appends);
refused!(live_latest_waits_for_the_reader: Plain(Fault::CaughtUpPanics), start_position::live_latest_then_appends);
refused!(stopped_reading_refuses_a_buffer_holding_the_first_behind: Buffered(Fault::BufferFromFirstBehind), behind::stopped_reading);
refused!(since_below_the_buffer_refuses_a_buffer_that_evicts_nothing: Buffered(Fault::NoEviction), behind::since_below_the_buffer);
refused!(live_rewind_refuses_a_second_delivery: Plain(Fault::DuplicateSecond), latest_schema::live_rewind);
refused!(historical_without_start_refuses_an_event_after_the_last: Plain(Fault::DuplicateLast), lifecycle::historical_without_start);
refused!(historical_without_start_reads_by_sequence: Plain(Fault::NotFoundBySeq), lifecycle::historical_without_start);

// The faults of the second adversary review (reviews/TK1/adversary.md, round 2).
refused!(reserved_keys_refuse_a_text_that_names_no_key: Plain(Fault::ErrorTextWithoutKey), super::assert_reserved_keys);
refused!(snapshot_append_refuses_a_failed_snapshot_append: Plain(Fault::SnapshotFails), super::assert_snapshot_append);
refused!(closed_twice_closes_twice: Plain(Fault::SecondClosePanics), lifecycle_close::closed_twice);
refused!(from_a_time_writes_its_boundary_away_from_utc: Plain(Fault::OffsetsAsUtc), start_time::from_a_time);
refused!(live_from_a_time_writes_its_boundary_away_from_utc: Plain(Fault::OffsetsAsUtc), start_time::live_from_a_time);
refused!(time_erasure_writes_its_expiry_away_from_utc: Plain(Fault::OffsetsAsUtc), super::assert_time_erasure);
refused!(live_from_a_time_hands_off_to_live: Plain(Fault::LiveAsHistorical), start_time::live_from_a_time);
refused!(more_than_a_page_reads_past_the_first_page: Plain(Fault::StopAfter(200)), ordering::more_than_a_page);
refused!(latest_then_burst_waits_for_the_reader: Plain(Fault::CaughtUpPanics), ordering::latest_then_burst);
refused!(delivered_while_started_reads_a_second_event: Plain(Fault::StopAfter(1)), lifecycle::delivered_while_started);
refused!(since_below_the_buffer_reads_the_append_after: Plain(Fault::StopAfter(290)), behind::since_below_the_buffer);
refused!(since_at_the_boundary_reads_the_append_after: Plain(Fault::StopAfter(151)), behind::since_at_the_boundary);

#[test]
fn refused_before_start_refuses_another_kind() {
    let failure = failure(Plain::new(Fault::ErrorsAsOther), |factory| {
        Box::pin(lifecycle::refused_before_start(factory, &Start::Beginning))
    });
    assert!(failure.is_some());
}

#[test]
fn refused_before_start_reads_twice() {
    let failure = failure(Plain::new(Fault::EndAfterError), |factory| {
        Box::pin(lifecycle::refused_before_start(factory, &Start::Beginning))
    });
    assert!(failure.is_some());
}

#[test]
fn a_failed_case_names_itself_before_the_failure() {
    let failure = failure(Plain::new(Fault::AppendsNothing), |factory| {
        Box::pin(super::assert_reserved_keys(factory))
    });

    assert_eq!(
        failure.as_deref(),
        Some(
            "contract case failed: Given an application event under namespace system and aggregate type watermark, when appended with AddEvent, then it is refused naming the key and nothing is written: Event: the reserved key was appended"
        )
    );
}

#[test]
fn a_race_case_checks_only_the_iteration_it_runs() {
    let ids = [
        "before-0".to_owned(),
        "racing-0".to_owned(),
        "after-0".to_owned(),
    ];
    let seen = [("after-0".to_owned(), 1)].into_iter().collect();

    start_race::check_seen::<Plain>(&seen, &ids);
}

// The tests Go runs on every store (slice TK2): each case refuses a store
// that breaks it, and the suite runs each case, which its failure names.
refused!(two_appends_refuse_appends_that_store_nothing: Plain(Fault::AppendsNothing), all_stores::two_appends);
refused!(identical_retry_refuses_no_detail: Plain(Fault::NoDetail), all_stores::identical_retry);
refused!(identical_retry_refuses_no_existing_sequence: Plain(Fault::NoExistingSeq), all_stores::identical_retry);
refused!(namespace_query_refuses_another_order: Plain(Fault::SwapFirstTwo), all_stores::namespace_query);
refused!(namespace_query_reads_the_fifth: Plain(Fault::StopAfter(4)), all_stores::namespace_query);
refused!(aggregate_type_query_refuses_ignored_filters: Plain(Fault::IgnoreFilters), all_stores::aggregate_type_query);
refused!(waits_refuse_a_wait_that_returns_for_any_sequence: Plain(Fault::WaitReturns), all_stores::waits);
refused!(waits_refuse_appends_that_store_nothing: Plain(Fault::AppendsNothing), all_stores::waits);
kept!(waits_wait_for_the_sequence_1000_later: Plain(Fault::WaitReturnsUpTo(1000)), all_stores::waits);
refused!(identical_retry_refuses_a_retry_answered_with_another_sequence: Plain(Fault::RetryAsLaterSuccess), all_stores::identical_retry);
kept!(identical_retry_keeps_a_retry_answered_as_success: Plain(Fault::RetryAsSuccess), all_stores::identical_retry);
refused!(identical_retry_refuses_a_detail_naming_another_sequence: Plain(Fault::DetailOtherSeq), all_stores::identical_retry);
refused!(namespace_query_reads_the_namespace: Plain(Fault::NamespaceReplaced), all_stores::namespace_query);
refused!(aggregate_type_query_refuses_a_duplicate: Plain(Fault::DuplicateFirst), all_stores::aggregate_type_query);
refused!(aggregate_type_query_reads_the_third: Plain(Fault::StopAfter(2)), all_stores::aggregate_type_query);
refused!(aggregate_type_query_reads_the_aggregate_type: Plain(Fault::AggregateTypeReplaced), all_stores::aggregate_type_query);
refused!(namespace_query_refuses_an_error_at_the_end: Plain(Fault::ErrorAtEnd), all_stores::namespace_query);
refused!(streamed_refuses_another_order: Plain(Fault::SwapFirstTwo), all_stores::streamed);
kept!(streamed_reads_from_the_beginning: Plain(Fault::NowAsHistorical), all_stores::streamed);
refused!(streamed_refuses_a_historical_read: Plain(Fault::LiveAsHistorical), all_stores::streamed);
refused!(streamed_refuses_a_duplicate: Plain(Fault::DuplicateFirst), all_stores::streamed);
refused!(example_refuses_a_refused_append: Plain(Fault::RefuseUnnamed), all_stores::example);
kept!(all_stores_keeps_the_memory_store: Plain(Fault::Nothing), super::assert_all_stores);

// The limit cases (slice Q1) and the live start suite (slice T21), each
// in a file of its own.
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod live_start_tests;
#[cfg(test)]
mod window_tests;

/// The case named in the failure of [`super::assert_all_stores`] on a
/// store under `fault`.
fn all_stores_failure(fault: Fault) -> String {
    let failure = failure(Plain::new(fault), |factory| {
        Box::pin(super::assert_all_stores(factory))
    });
    failure.expect("the suite failed")
}

#[test]
fn all_stores_runs_each_case() {
    let cases = [
        (Fault::AppendsNothing, "TestAddEvent"),
        (Fault::NoExistingSeq, "TestIdempotency"),
        (Fault::SwapFirstTwo, "TestQueryEvents"),
        (Fault::IgnoreFilters, "TestQueryWithFilters"),
        (Fault::WaitReturns, "TestWaitForSequence"),
        (Fault::LiveAsHistorical, "TestStreaming"),
        (Fault::RefuseUnnamed, "TestExample_NewStyle"),
        (
            Fault::StartAboveByOne,
            "from now on an empty store reports no start",
        ),
        (
            Fault::StartAlwaysNone,
            "after a sequence reports that sequence",
        ),
        (
            Fault::StartNeverRefused,
            "a store not started gives its refusal",
        ),
    ];
    for (fault, case) in cases {
        let failure = all_stores_failure(fault);
        assert!(
            failure.starts_with(&format!("contract case failed: {case}: ")),
            "under {fault:?}: {failure}"
        );
    }
}

#[test]
fn streamed_reports_a_refused_append_with_its_cause() {
    let failure = failure(Plain::new(Fault::Refuse("stream-event-1")), |factory| {
        Box::pin(all_stores::streamed(factory))
    });

    let failure = failure.expect("the case failed");
    assert!(
        failure.starts_with("contract case failed: TestStreaming: append stream-event-1: "),
        "{failure}"
    );
}

/// How long `TestStreaming` may take when it does not wait out its 2 s
/// reading deadline: its writer appends within about 80 ms and a store
/// that keeps the case delivers each event at once. Chosen: half the
/// deadline, so a reading that waits it out fails.
const STREAMED_BOUND: Duration = Duration::from_secs(1);

// Not in Go: the port's reading ends at three events, not at its deadline.
#[test]
fn streamed_on_a_store_that_keeps_it_ends_at_the_third_event() {
    let began = Instant::now();

    let failure = failure(Plain::new(Fault::Nothing), |factory| {
        Box::pin(all_stores::streamed(factory))
    });

    assert_eq!(failure, None);
    let took = began.elapsed();
    assert!(took < STREAMED_BOUND, "took {took:?}");
}

// Not in Go: the port's reading ends when the writer fails, not at its
// deadline.
#[test]
fn streamed_reports_a_refused_append_without_waiting_out_its_deadline() {
    let began = Instant::now();

    let failure = failure(Plain::new(Fault::Refuse("stream-event-1")), |factory| {
        Box::pin(all_stores::streamed(factory))
    });

    assert!(failure.is_some(), "the case failed");
    let took = began.elapsed();
    assert!(took < STREAMED_BOUND, "took {took:?}");
}

// Not in Go: Go's loop ends on any error of Next, and the port reports it.
#[test]
fn streamed_reports_a_stream_error_between_events() {
    let failure = failure(Plain::new(Fault::ErrorAfterFirst), |factory| {
        Box::pin(all_stores::streamed(factory))
    });

    // The whole text: the events read before the error, then the store's
    // error as its `Display` text (`store closed`), not its `Debug` form
    // and not left out (`reviews/T18/adversary.md`, K1 and K6).
    assert_eq!(
        failure.as_deref(),
        Some("contract case failed: TestStreaming: the stream failed after [Seq(1)]: store closed")
    );
}

// Not in Go: a store that delivers each event after its append has
// returned keeps the case; the reading does not end with the writer.
#[test]
fn streamed_keeps_a_store_that_delivers_after_the_writer_ends() {
    let failure = failure(Plain::new(Fault::SlowDelivery), |factory| {
        Box::pin(all_stores::streamed(factory))
    });

    assert_eq!(failure, None);
}

// Not in Go: Go joins its writer with no deadline; the port's join has one
// (CLAUDE.md: every wait has a deadline). The case takes the 2 s reading
// and the 2 s join, and not longer: a join that waits past the 2 s its
// message names is refused (`reviews/T18/adversary.md`, K4).
#[test]
fn streamed_reports_a_writer_whose_append_never_returns() {
    let began = Instant::now();

    let failure = failure(
        Plain::new(Fault::AppendHangs("stream-event-1")),
        |factory| Box::pin(all_stores::streamed(factory)),
    );

    let failure = failure.expect("the case failed");
    assert!(
        failure.starts_with("contract case failed: TestStreaming: the writer still runs after 2s"),
        "{failure}"
    );
    let took = began.elapsed();
    assert!(took < HUNG_WRITER_BOUND, "took {took:?}");
}

/// How long `TestStreaming` may take with a writer that never returns:
/// the 2 s reading and the 2 s join, and 1 s for the rest. Chosen: a join
/// that waited half as long again (3 s) would take the case past it.
const HUNG_WRITER_BOUND: Duration = Duration::from_secs(5);

// Not in Go: Go's writer goroutine cannot panic into its reader; the
// port's reading ends when the writer has panicked, as when it has failed,
// and does not wait out its deadline (`reviews/T18/adversary.md`, K3).
#[test]
fn streamed_reports_a_writer_that_panics_without_waiting_out_its_deadline() {
    let began = Instant::now();

    let failure = failure(
        Plain::new(Fault::AppendPanics("stream-event-1")),
        |factory| Box::pin(all_stores::streamed(factory)),
    );

    let failure = failure.expect("the case failed");
    assert!(
        failure.starts_with("contract case failed: TestStreaming: the writer does not panic"),
        "{failure}"
    );
    let took = began.elapsed();
    assert!(took < STREAMED_BOUND, "took {took:?}");
}
