//! Tests for the crate's error enum.

use std::error::Error as _;

use gotoes::{IdempotencyConflictReason, Seq, SeqRefError, StoreError, StoreErrorKind};

use crate::append::AppendError as Failure;
use crate::{AppendError, EmptyOwner, Error, TableName, TableNameError};

#[test]
fn given_a_refused_table_name_then_the_error_holds_it_with_its_text_and_no_source() {
    let refusal = TableName::try_from("Quotes").expect_err("refused");

    let error = Error::from(refusal.clone());

    assert_eq!(error.to_string(), refusal.to_string());
    assert!(error.source().is_none());
    assert!(matches!(&error, Error::TableName(held) if *held == refusal));
}

#[test]
fn given_a_refused_table_name_then_the_question_mark_converts_it() {
    fn parse(text: &str) -> Result<TableName, Error> {
        Ok(text.parse::<TableName>()?)
    }

    let error = parse("").expect_err("refused");

    assert!(matches!(error, Error::TableName(TableNameError::Empty)));
    assert!(parse("carrier_quotes").is_ok());
}

// No Go test: Go's table name errors are untyped and none of the sentinels
// of `errors.go`, so `errors.Is` reports false for every sentinel. Slice
// I5b; founder decision 4.
#[test]
fn given_each_refused_table_name_then_its_kind_is_other_alone_and_in_the_crate_error() {
    let refusals = ["", "Quotes", &"q".repeat(63)]
        .map(|name| TableName::try_from(name).expect_err("each of the three rules refuses one"));
    let rules = refusals.each_ref().map(|refusal| match refusal {
        TableNameError::Empty => "empty",
        TableNameError::InvalidByte { .. } => "byte",
        TableNameError::DerivedNameTooLong { .. } => "length",
    });
    assert_eq!(rules, ["empty", "byte", "length"]);

    let kinds = refusals.each_ref().map(StoreError::kind);
    let errors = refusals.map(Error::from);
    let error_kinds = errors.each_ref().map(StoreError::kind);
    let closed = errors.each_ref().map(StoreError::is_store_closed);

    assert_eq!(kinds, [StoreErrorKind::Other; 3]);
    assert_eq!(error_kinds, [StoreErrorKind::Other; 3]);
    assert_eq!(closed, [false; 3]);
}

// Go: the texts of ErrEventAlreadyExists and ErrIdempotencyConflict
// (errors.go), with Go's 0 for an earlier event of the same batch; their
// sentinels through the kind; the stored sequence through existing_seq
// (founder decision 4; slice A8's StoreError).
#[test]
fn given_the_two_duplicates_then_each_has_go_s_text_its_kind_and_its_stored_sequence() {
    let seq = Seq::try_from(7).expect("a sequence");
    let stored = Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(seq)));
    let repeated = Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(None));
    let conflict = Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
        Some(seq),
        IdempotencyConflictReason::PayloadDiffers,
    ));
    let repeated_conflict = Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
        None,
        IdempotencyConflictReason::SchemaTypeDiffers,
    ));

    let all = [&stored, &repeated, &conflict, &repeated_conflict];

    let texts = all.map(ToString::to_string);
    let kinds = all.map(StoreError::kind);
    let seqs = all.map(StoreError::existing_seq);

    assert_eq!(
        texts,
        [
            "event already exists at sequence 7",
            "event already exists at sequence 0",
            &format!(
                "idempotency key conflicts with event at sequence 7: {}",
                IdempotencyConflictReason::PayloadDiffers
            ),
            &format!(
                "idempotency key conflicts with event at sequence 0: {}",
                IdempotencyConflictReason::SchemaTypeDiffers
            ),
        ]
    );
    let (exists, conflicts) = (
        StoreErrorKind::EventAlreadyExists,
        StoreErrorKind::IdempotencyConflict,
    );
    assert_eq!(kinds, [exists, exists, conflicts, conflicts]);
    assert_eq!(seqs, [Some(seq), None, Some(seq), None]);
    assert!(all.iter().all(|error| error.source().is_none()));
}

// No Go test: Go's owner refusal is untyped. Its kind is Other, it has no
// source, and the other errors carry no stored sequence.
#[test]
fn given_an_empty_owner_then_the_error_holds_it_with_kind_other_and_no_stored_sequence() {
    let error = Error::from(EmptyOwner);

    assert_eq!(error.kind(), StoreErrorKind::Other);
    assert_eq!(EmptyOwner.kind(), StoreErrorKind::Other);
    assert!(error.source().is_none());
    assert_eq!(error.existing_seq(), None);
    assert_eq!(Error::from(TableNameError::Empty).existing_seq(), None);
}

// No Go test: Go's append errors are untyped, and a reference whose
// marker is not in the data is Go's `SeqRefsAsWritten` error, which
// `errors.Is` matches against the reference sentinel. The public
// `AppendError` keeps Go's text, the wrapped error as its source, and the
// reference's kind; any other failure is kind Other.
#[test]
fn given_an_append_failure_then_the_public_error_keeps_its_text_source_and_kind() {
    let missing = SeqRefError::MarkerMissing {
        batch_index: 1,
        marker: 77,
    };
    let reference = AppendError::new(Failure::Prepare {
        position: 2,
        source: missing.clone(),
    });
    let taken = AppendError::new(Failure::SequenceTakenOnEveryAttempt {
        lost: vec!["sequence 4".to_owned()],
    });
    let text = format!("prepare event 2: {missing}");

    let error = Error::from(reference);

    assert_eq!(error.to_string(), text);
    assert_eq!(error.kind(), StoreErrorKind::InvalidSeqRef);
    let source = error.source().expect("the reference's error");
    assert_eq!(source.to_string(), missing.to_string());
    assert_eq!(taken.kind(), StoreErrorKind::Other);
    assert!(taken.source().is_none());
    assert!(Error::from(taken).existing_seq().is_none());
}

// No Go test: StoreError's conflict_reason and batch_position (slice B1),
// which the server reads into an error body. A conflict carries its reason;
// a reference refused at a position carries the position; every other
// error carries neither.
#[test]
fn given_each_error_then_its_conflict_reason_and_batch_position_are_what_it_holds() {
    let conflict = Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
        None,
        IdempotencyConflictReason::PayloadDiffers,
    ));
    let reference = Error::from(AppendError::new(Failure::Prepare {
        position: 3,
        source: SeqRefError::MarkerMissing {
            batch_index: 1,
            marker: 77,
        },
    }));
    let taken = Error::from(AppendError::new(Failure::SequenceTakenOnEveryAttempt {
        lost: Vec::new(),
    }));
    let stored = Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(None));
    let all = [&conflict, &reference, &taken, &stored];
    assert_eq!(
        all.map(StoreError::conflict_reason),
        [
            Some(IdempotencyConflictReason::PayloadDiffers),
            None,
            None,
            None
        ]
    );
    assert_eq!(
        all.map(StoreError::batch_position),
        [None, Some(3), None, None]
    );
}
