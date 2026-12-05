//! Tests for the checks on sequence references that need no store
//! (`PROTOCOL.md` section 5). The reference is the specification.

use gotoes::{MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefMarker};

use super::{BatchSeqRefError, CheckedBatch, SeqRefProblem};
use crate::BatchRequest;

/// A batch with one event for each element of `refs`: the event's
/// references as `(marker, batch_index)`. The event at position `p` has the
/// aggregate ID `quote-p`.
fn batch(refs: &[&[(i64, i64)]]) -> BatchRequest {
    let event = |(position, refs): (usize, &&[(i64, i64)])| {
        let seq_refs: Vec<String> = refs
            .iter()
            .map(|(marker, index)| format!(r#"{{"marker":{marker},"batch_index":{index}}}"#))
            .collect();
        format!(
            r#"{{"aggregate_type":"quote","aggregate_id":"quote-{}","schema_type":"s","data":1,"seq_refs":[{}]}}"#,
            position,
            seq_refs.join(",")
        )
    };
    let events: Vec<String> = refs.iter().enumerate().map(event).collect();
    let json = format!(r#"{{"events":[{}]}}"#, events.join(","));
    serde_json::from_str(&json).expect("the batch decodes")
}

fn refused(refs: &[&[(i64, i64)]]) -> BatchSeqRefError {
    CheckedBatch::try_from(batch(refs)).expect_err("the batch is refused")
}

/// Asserts that the batch of `refs` passes, and that the checked batch
/// holds each event, in order, with its references as markers whose
/// `batch_index` is the one sent and whose `start` and `end` are 0.
fn passes(refs: &[&[(i64, i64)]]) {
    let checked = CheckedBatch::try_from(batch(refs)).expect("the batch passes");
    assert_eq!(checked.len(), refs.len());
    assert_eq!(checked.is_empty(), refs.is_empty());
    let wanted: Vec<(String, Vec<SeqRefMarker>)> = refs
        .iter()
        .enumerate()
        .map(|(position, refs)| (format!("quote-{position}"), markers(refs)))
        .collect();
    let borrowed: Vec<(String, Vec<SeqRefMarker>)> = checked
        .events()
        .iter()
        .map(|event| {
            (
                event.event().aggregate_id.clone(),
                event.seq_refs().to_vec(),
            )
        })
        .collect();
    assert_eq!(borrowed, wanted);
    let owned: Vec<(String, Vec<SeqRefMarker>)> = checked
        .into_events()
        .into_iter()
        .map(|event| {
            let (request, seq_refs) = event.into_parts();
            (request.aggregate_id, seq_refs)
        })
        .collect();
    assert_eq!(owned, wanted);
}

/// The markers a checked event holds for `refs`: each `batch_index` as
/// sent, `start` and `end` 0.
fn markers(refs: &[(i64, i64)]) -> Vec<SeqRefMarker> {
    let marker = |&(marker, index): &(i64, i64)| SeqRefMarker {
        marker,
        batch_index: usize::try_from(index).expect("an earlier index"),
        start: 0,
        end: 0,
    };
    refs.iter().map(marker).collect()
}

const A: i64 = 4_821_093_372_651_044;
const B: i64 = 4_821_093_372_651_045;
const C: i64 = 7_000_000_000_000_000;

#[test]
fn given_the_range_of_section_5_then_the_constants_are_its_ends() {
    assert_eq!(MIN_SEQ_REF_MARKER, 1_000_000_000_000_000);
    assert_eq!(MAX_SEQ_REF_MARKER, 9_007_199_254_740_991);
}

#[test]
fn given_references_that_meet_every_rule_then_the_batch_passes() {
    passes(&[]);
    passes(&[&[], &[], &[]]);
    passes(&[&[], &[(A, 0)]]);
    passes(&[
        &[],
        &[(A, 0)],
        &[(B, 0), (C, 1)],
        &[],
        &[(MIN_SEQ_REF_MARKER, 3)],
    ]);
    passes(&[&[], &[(MIN_SEQ_REF_MARKER, 0), (MAX_SEQ_REF_MARKER, 0)]]);
    passes(&[&[], &[(A, 0), (B, 0)]]);
    passes(&[&[], &[], &[], &[(A, 2), (B, 1), (C, 0)]]);
}

#[test]
fn given_a_marker_outside_the_range_then_the_batch_is_refused_with_the_events_position() {
    for marker in [
        MIN_SEQ_REF_MARKER - 1,
        MAX_SEQ_REF_MARKER + 1,
        0,
        1,
        -1,
        -A,
        999_999_999_999_999,
        i64::MAX,
        i64::MIN,
    ] {
        let error = refused(&[&[], &[], &[(marker, 0)]]);
        let problem = SeqRefProblem::MarkerOutOfRange { marker };
        assert_eq!(
            error,
            BatchSeqRefError {
                position: 2,
                problem
            }
        );
    }
}

#[test]
fn given_a_marker_repeated_in_the_request_then_the_batch_is_refused_at_the_second_use() {
    let problem = SeqRefProblem::MarkerRepeated { marker: A };
    let same_event = refused(&[&[], &[(A, 0), (A, 0)]]);
    assert_eq!(
        same_event,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
    let later_event = refused(&[&[], &[(A, 0)], &[(B, 0)], &[(C, 2), (A, 1)]]);
    assert_eq!(
        later_event,
        BatchSeqRefError {
            position: 3,
            problem
        }
    );
    let after_others = refused(&[&[], &[(A, 0), (B, 0), (C, 0), (B, 0)]]);
    let problem = SeqRefProblem::MarkerRepeated { marker: B };
    assert_eq!(
        after_others,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
}

#[test]
fn given_a_batch_index_that_is_not_earlier_then_the_batch_is_refused() {
    let own = refused(&[&[], &[(A, 1)]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 1 };
    assert_eq!(
        own,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
    let later = refused(&[&[], &[(A, 2)], &[]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 2 };
    assert_eq!(
        later,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
    let first_event = refused(&[&[(A, 0)]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 0 };
    assert_eq!(
        first_event,
        BatchSeqRefError {
            position: 0,
            problem
        }
    );
    let beyond = refused(&[&[], &[], &[(A, 1), (B, 900)]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 900 };
    assert_eq!(
        beyond,
        BatchSeqRefError {
            position: 2,
            problem
        }
    );
    passes(&[&[], &[], &[(A, 1), (B, 0)]]);
}

#[test]
fn given_several_faults_then_the_first_reference_in_order_is_reported() {
    let earlier_event = refused(&[&[], &[(A, 5)], &[(1, 0)]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 5 };
    assert_eq!(
        earlier_event,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
    let earlier_reference = refused(&[&[], &[(1, 0), (A, 5)]]);
    let problem = SeqRefProblem::MarkerOutOfRange { marker: 1 };
    assert_eq!(
        earlier_reference,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
}

#[test]
fn given_one_reference_with_several_faults_then_range_comes_before_repeat_before_position() {
    let range_first = refused(&[&[], &[(1, 9)]]);
    let problem = SeqRefProblem::MarkerOutOfRange { marker: 1 };
    assert_eq!(
        range_first,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
    let repeat_first = refused(&[&[], &[(A, 0), (A, 9)]]);
    let problem = SeqRefProblem::MarkerRepeated { marker: A };
    assert_eq!(
        repeat_first,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
}

// A marker that was refused for its range is not one "repeated": only the
// first fault of the first failing reference is reported, so this pins that
// an out-of-range marker seen twice reports the range.
#[test]
fn given_an_out_of_range_marker_twice_then_the_range_is_reported() {
    let error = refused(&[&[], &[(5, 0), (5, 0)]]);
    let problem = SeqRefProblem::MarkerOutOfRange { marker: 5 };
    assert_eq!(
        error,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
}

#[test]
fn given_a_marker_whose_first_use_names_a_later_event_then_that_use_is_what_is_reported() {
    let error = refused(&[&[], &[(A, 3)], &[(A, 0)]]);
    let problem = SeqRefProblem::NotEarlier { batch_index: 3 };
    assert_eq!(
        error,
        BatchSeqRefError {
            position: 1,
            problem
        }
    );
}

#[test]
fn given_each_problem_then_the_message_names_the_position_and_the_value() {
    let message = |position, problem| BatchSeqRefError { position, problem }.to_string();
    assert_eq!(
        message(2, SeqRefProblem::MarkerOutOfRange { marker: 7 }),
        "event 2: marker 7 is outside 1000000000000000 to 9007199254740991"
    );
    assert_eq!(
        message(3, SeqRefProblem::MarkerRepeated { marker: A }),
        "event 3: marker 4821093372651044 is repeated in the request"
    );
    assert_eq!(
        message(1, SeqRefProblem::NotEarlier { batch_index: 4 }),
        "event 1: batch_index 4 does not name an earlier event"
    );
    let error: &dyn std::error::Error = &BatchSeqRefError {
        position: 0,
        problem: SeqRefProblem::NotEarlier { batch_index: 0 },
    };
    assert!(error.source().is_none());
}

// Section 5 and decision W17: a negative `batch_index` is not earlier, and
// is checked where any other `batch_index` is, after the marker's range and
// its repeat.
#[test]
fn given_a_negative_batch_index_then_the_marker_is_checked_first() {
    let out_of_range = refused(&[&[], &[(1, -1)]]);
    assert_eq!(out_of_range.position, 1);
    assert_eq!(
        out_of_range.problem,
        SeqRefProblem::MarkerOutOfRange { marker: 1 }
    );
    let repeated = refused(&[&[], &[(A, 0), (A, -1)]]);
    assert_eq!(repeated.position, 1);
    assert_eq!(
        repeated.problem,
        SeqRefProblem::MarkerRepeated { marker: A }
    );
    let negative = refused(&[&[], &[(A, 0), (B, -1)]]);
    assert_eq!(
        negative.problem,
        SeqRefProblem::NotEarlier { batch_index: -1 }
    );
}

// Section 5: a `batch_index` that is an integer but not an earlier position
// is `invalid_seq_ref`, not `invalid_request`. A negative one decodes, and
// the check refuses it, as Go's `PrepareBatchEvent` refuses it as out of
// bounds.
#[test]
fn given_a_negative_batch_index_then_it_decodes_and_is_refused_as_not_earlier() {
    for index in [-1_i64, i64::MIN] {
        let body = format!(
            r#"{{"events":[{{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1}},{{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1,"seq_refs":[{{"marker":1000000000000000,"batch_index":{index}}}]}}]}}"#
        );
        let request: BatchRequest = serde_json::from_str(&body).expect("it decodes");
        assert_eq!(request.events[1].seq_refs[0].batch_index, index);
        let refused = CheckedBatch::try_from(request).expect_err("the index is not earlier");
        assert_eq!(refused.position, 1);
        assert_eq!(
            refused.problem,
            SeqRefProblem::NotEarlier { batch_index: index }
        );
    }
}

#[test]
fn given_a_refused_reference_then_its_batch_position_is_the_events_in_both_errors() {
    use gotoes::StoreError;
    let refusal = crate::BatchSeqRefError {
        position: 4,
        problem: crate::SeqRefProblem::NotEarlier { batch_index: 4 },
    };
    assert_eq!(refusal.batch_position(), Some(4));
    assert_eq!(crate::Error::from(refusal).batch_position(), Some(4));
}
