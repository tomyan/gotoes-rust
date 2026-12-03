//! The retry after a gap marker takes one of the statement's sequences
//! (Go's `docs/design/event-storage.md`, section "Stream ordering
//! invariant", detail 2): a writer whose sequence a gap filler took first
//! runs the statement again with new sequences, at most five times.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use super::{AppendTable, WAIT, fixed_now, reference_event, referenced_seq, row_at, test_event};
use crate::TableName;
use crate::append::{AppendError, Duplicate};
use crate::database_tests::connect;

// Go: TestAppendRetry_GivenFourSequencesTakenByGapMarkers_WhenAppending_ThenTheFifthAttemptSucceeds
// (append_sequence_retry_test.go). The clock is read once for each
// attempt, as Go reads time.Now() in each.
#[tokio::test]
async fn given_four_sequences_taken_by_gap_markers_when_appending_then_the_fifth_attempt_succeeds()
{
    // Given
    let table = AppendTable::new("retry_four_").await;
    let next = table.next_identity_value().await;
    for seq in next..next + 4 {
        table.insert_gap_marker(seq).await;
    }
    let reads = AtomicUsize::new(0);

    // When
    let appended = table
        .appender()
        .append_batch(&[test_event("writer", "retried")], &|| {
            reads.fetch_add(1, Ordering::SeqCst);
            fixed_now()
        })
        .await
        .expect("the fifth attempt succeeds");

    // Then
    assert_eq!(appended.seqs, vec![next + 4]);
    assert_eq!(reads.load(Ordering::SeqCst), 5);
}

// Go: TestAppendRetry_GivenFiveSequencesTakenByGapMarkers_WhenAppending_ThenItFailsNamingEachLostSequence
// (append_sequence_retry_test.go). The whole text is asserted where Go
// asserts that it holds each sequence.
#[tokio::test]
async fn given_five_sequences_taken_by_gap_markers_when_appending_then_it_fails_naming_each_lost_sequence()
 {
    // Given
    let table = AppendTable::new("retry_five_").await;
    let next = table.next_identity_value().await;
    for seq in next..next + 5 {
        table.insert_gap_marker(seq).await;
    }

    // When
    let error = table
        .append(&[test_event("writer", "exhausted")])
        .await
        .expect_err("every attempt loses its sequence");

    // Then
    let lost: Vec<String> = (next..next + 5)
        .map(|seq| format!("sequence {seq}"))
        .collect();
    assert_eq!(
        error.to_string(),
        format!(
            "append failed: a gap marker took its sequence on all 5 attempts ({})",
            lost.join("; ")
        )
    );
    assert!(matches!(
        error,
        AppendError::SequenceTakenOnEveryAttempt { .. }
    ));
    let rows = table.rows().await;
    assert!(rows.iter().all(|row| row.schema_type == "gap_marker_v1"));
    assert_eq!(rows.len(), 5);
}

// Go: TestAppendRetry_GivenABatchWhoseSecondSequenceIsTaken_WhenAppended_ThenTheWholeBatchRetriesAndReferencesResolve
// (append_sequence_retry_test.go). Go reads the rows with GetEventBySeq.
// Go: also TestPostgresAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence
// (append_get_by_seq_test.go): the same batch, a reference to position 0.
#[tokio::test]
async fn given_a_batch_whose_second_sequence_is_taken_when_appended_then_the_whole_batch_retries_and_references_resolve()
 {
    // Given
    let table = AppendTable::new("retry_second_").await;
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next + 1).await;

    // When
    let seqs = table
        .append_seqs(&[
            test_event("domain-event", "domain"),
            reference_event("reference-event", 0),
        ])
        .await;

    // Then
    assert_eq!(seqs.len(), 2);
    assert!(
        seqs[0] > next + 1,
        "the retry takes new sequences for every event"
    );
    let rows = table.rows().await;
    assert!(
        rows.iter().all(|row| row.seq != next),
        "the first attempt rolled back"
    );
    assert_eq!(referenced_seq(row_at(&rows, seqs[1])), seqs[0]);
}

// Go: TestAppendRetry_GivenAConcurrentAppendOfTheSameEventKey_WhenItCommitsFirst_ThenTheDuplicateIsReportedAndNotRetried
// (append_sequence_retry_test.go). Go sleeps 200 ms for the append to
// reach its insert; here the test waits until the append's backend is
// waiting on the held insert's lock.
#[tokio::test]
async fn given_a_concurrent_append_of_the_same_event_key_when_it_commits_first_then_the_duplicate_is_reported_and_not_retried()
 {
    // Given
    let table = Arc::new(AppendTable::new("retry_held_").await);
    let mut holder = connect().await;
    let held = super::drop_tests::hold_insert(&mut holder, &table.table, "same-key").await;
    let appending = Arc::clone(&table);
    let append = tokio::spawn(async move {
        appending
            .append(&[test_event("same-key", "same payload")])
            .await
    });
    super::drop_tests::await_lock_wait(table.table.as_str()).await;
    // The append's connection waits; the sequence is read on another.
    let observer = connect().await;
    let after_blocked_insert = super::next_identity_value(&observer, &table.table).await;

    // When
    held.commit().await.expect("commit the held insert");

    // Then
    let result = tokio::time::timeout(WAIT, append)
        .await
        .expect("the append returns after the held insert commits")
        .expect("the append task ran");
    assert!(
        matches!(
            result,
            Err(AppendError::Duplicate(Duplicate::EventAlreadyExists { .. }))
        ),
        "want EventAlreadyExists, got {result:?}"
    );
    assert_eq!(
        table.next_identity_value().await,
        after_blocked_insert,
        "a duplicate event key must not take another sequence"
    );
}

/// Go: `raceBatches`, chosen there as enough collisions to exercise the
/// retry in a few seconds.
const RACE_BATCHES: usize = 300;

// Go: TestAppendStatement_GivenGapFillersRacingForTheNextSequence_WhenBatchesAppend_ThenEveryAppendSucceedsOrFailsLoudlyAndReferencesResolve
// (append_statement_race_test.go). A filler on its own connection keeps
// writing a gap marker at the identity sequence's next value while batches
// append; each append either succeeds, with its reference naming its own
// first row, or fails naming the sequences it lost, and the run must have
// had collisions.
#[tokio::test]
async fn given_gap_fillers_racing_for_the_next_sequence_when_batches_append_then_every_append_succeeds_or_fails_naming_its_sequences_and_references_resolve()
 {
    // Given
    let table = AppendTable::new("race_").await;
    let first_value = table.next_identity_value().await;
    let markers = Arc::new(AtomicI64::new(0));
    let filler = tokio::spawn(fill_gaps(table.table.clone(), Arc::clone(&markers)));

    // When
    let (mut succeeded, mut exhausted) = (0_i64, 0);
    for i in 0..RACE_BATCHES {
        if append_racing_batch(&table, i).await {
            succeeded += 1;
        } else {
            exhausted += 1;
        }
    }
    filler.abort();
    if let Err(ended) = filler.await {
        assert!(!ended.is_panic(), "the filler failed: {ended:?}");
    }

    // Then
    assert_eq!(
        succeeded + exhausted,
        i64::try_from(RACE_BATCHES).expect("small")
    );
    let consumed = table.next_identity_value().await - first_value;
    let failed_attempts = consumed / 2 - succeeded;
    assert!(
        markers.load(Ordering::SeqCst) > 0,
        "the filler inserted markers"
    );
    assert!(
        failed_attempts > 0,
        "a statement lost its sequence and retried"
    );
    let rows = table.rows().await;
    let events = rows.iter().filter(|row| row.schema_type != "gap_marker_v1");
    assert_eq!(
        events.count(),
        usize::try_from(2 * succeeded).expect("small")
    );
}

/// Appends the race's batch `i`, an event and a reference to it. True when
/// it succeeded with the reference naming the event's sequence; false when
/// it lost its sequence on every attempt; any other result fails the test.
async fn append_racing_batch(table: &AppendTable, i: usize) -> bool {
    match table
        .append(&[
            test_event(&format!("race-{i}-a"), "first"),
            reference_event(&format!("race-{i}-b"), 0),
        ])
        .await
    {
        Err(error) => {
            assert!(
                error
                    .to_string()
                    .contains("a gap marker took its sequence on all 5 attempts"),
                "batch {i}: {error}"
            );
            false
        }
        Ok(appended) => {
            let reference = table.row(appended.seqs[1]).await;
            assert_eq!(referenced_seq(&reference), appended.seqs[0], "batch {i}");
            true
        }
    }
}

/// Inserts a gap marker at the identity sequence's next value, over and
/// over, counting the rows inserted, until the task is aborted. Go:
/// `startGapFiller`. An insert that fails fails the test: Go collects the
/// filler's errors and requires none.
async fn fill_gaps(table: TableName, markers: Arc<AtomicI64>) {
    let client = connect().await;
    let sequence = super::sequence_of(&client, &table).await;
    let next = format!(
        "SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END FROM {sequence}"
    );
    let insert = format!(
        "INSERT INTO {table} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
         OVERRIDING SYSTEM VALUE VALUES ($1, $2, 'system', NOW(), 'gap_marker_v1', 'system', $3, 'system', '{{}}')
         ON CONFLICT (seq) DO NOTHING"
    );
    loop {
        let seq: i64 = client
            .query_one(&next, &[])
            .await
            .expect("read the next value")
            .get(0);
        let inserted = client
            .execute(
                &insert,
                &[&seq, &format!("gap-{seq}-race"), &format!("gap-{seq}")],
            )
            .await
            .expect("the filler's insert does not fail");
        markers.fetch_add(i64::try_from(inserted).expect("one row"), Ordering::SeqCst);
    }
}
