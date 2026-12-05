//! The texts Go writes: the queries, the errors, and the sequence a unique
//! violation's detail names.

use std::error::Error;

use gotoes::{IdempotencyConflictReason, SeqRefError};

use crate::append::MAX_SEQUENCE_ATTEMPTS;
use crate::append::catalogue::{PRIMARY_KEY_QUERY, SEQUENCE_NAME_QUERY};
use crate::append::error::{AppendError, DriverStep, Duplicate, PrimaryKeyReadError};
use crate::append::failure::{existing_event_query, taken_sequence_in};
use crate::table_name::tests::table_name;

// No Go test: Go's query texts, copied from append.go and
// sequence_taken.go at d9c89c7, white space included.
#[test]
fn given_the_queries_then_each_is_gos_text() {
    assert_eq!(
        existing_event_query(&table_name("quotes")),
        "\n\t\tSELECT seq, schema_type, data FROM quotes\n\t\tWHERE owner = $1\n\t\tAND namespace = $2\n\t\tAND aggregate_type = $3\n\t\tAND aggregate_id = $4\n\t\tAND id = $5"
    );
    assert_eq!(
        SEQUENCE_NAME_QUERY,
        "SELECT pg_get_serial_sequence($1, 'seq')"
    );
    assert_eq!(
        PRIMARY_KEY_QUERY,
        "SELECT conname::text FROM pg_constraint WHERE conrelid = to_regclass($1) AND contype = 'p'"
    );
    assert_eq!(MAX_SEQUENCE_ATTEMPTS, 5);
}

// No Go test. Go's regular expression \(seq\)=\((\d+)\) finds the first
// "(seq)=(" followed by ASCII digits and ")".
#[test]
fn given_violation_details_then_the_sequence_is_the_first_whole_match() {
    let cases = [
        ("Key (seq)=(42) already exists.", Some("42")),
        ("(seq)=(0)", Some("0")),
        (
            "Key (seq)=(9223372036854775807) already exists.",
            Some("9223372036854775807"),
        ),
        ("(seq)=(x) then (seq)=(7)", Some("7")),
        ("(seq)=(12a) then (seq)=(8)", Some("8")),
        ("(seq)=(12", None),
        ("(seq)=()", None),
        ("(seq)=(-3)", None),
        ("(seq)=(\u{663})", None),
        ("Key (seq, id)=(5, writer) already exists.", None),
        ("(Seq)=(5)", None),
        ("", None),
        ("(seq)=((seq)=(6))", Some("6")),
    ];
    for (detail, sequence) in cases {
        assert_eq!(taken_sequence_in(detail), sequence, "{detail:?}");
    }
}

// No Go test: Go's fmt.Errorf texts for every error the append makes
// without a driver error or a duplicate. The texts with a
// driver error are checked against real failures in the database tests.
#[test]
fn given_each_error_then_its_text_is_gos() {
    let cases = [
        (
            AppendError::NoIdentitySequence {
                table_name: table_name("quotes"),
            },
            "table quotes has no identity sequence on seq",
        ),
        (
            AppendError::SequenceTaken {
                detail: "sequence 12".to_owned(),
            },
            "sequence 12",
        ),
        (
            AppendError::SequenceTakenOnEveryAttempt {
                lost: vec!["sequence 1".to_owned(), "sequence 2".to_owned()],
            },
            "append failed: a gap marker took its sequence on all 5 attempts (sequence 1; sequence 2)",
        ),
        (
            AppendError::PositionOutOfRange {
                position: -1,
                batch_len: 2,
            },
            "append result names batch position -1 of 2",
        ),
        (
            AppendError::InsertedCount {
                inserted: 1,
                batch_len: 2,
            },
            "append statement inserted 1 of 2 events",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none(), "{text}");
    }
}

// No Go test: the texts of the two gotoes errors the duplicate stands in
// for.
#[test]
fn given_each_duplicate_then_its_text_is_gotoes() {
    let cases = [
        (
            AppendError::Duplicate(Duplicate::EventAlreadyExists { sequence: 3 }),
            "event already exists at sequence 3",
        ),
        (
            AppendError::Duplicate(Duplicate::IdempotencyConflict {
                sequence: 4,
                reason: IdempotencyConflictReason::SchemaTypeDiffers,
            }),
            "idempotency key conflicts with event at sequence 4: schema type differs",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none(), "{text}");
    }
}

// No Go test: the marker error is the source of Go's "prepare event" text.
#[test]
fn given_a_marker_error_then_the_prepare_text_wraps_it() {
    let prepare = AppendError::Prepare {
        position: 2,
        source: SeqRefError::MarkerMissing {
            batch_index: 1,
            marker: 77,
        },
    };
    assert_eq!(
        prepare.to_string(),
        "prepare event 2: reference to batch position 1: its marker 77 is missing from the encoded data"
    );
    let source = prepare.source().expect("the marker error");
    assert_eq!(
        source.downcast_ref::<SeqRefError>(),
        Some(&SeqRefError::MarkerMissing {
            batch_index: 1,
            marker: 77,
        })
    );
}

// No Go test: the context Go writes before each driver error.
#[test]
fn given_each_driver_step_then_its_context_is_gos() {
    let cases = [
        (
            DriverStep::InBatchDuplicateCheck { position: 3 },
            "check event 3 for duplicates",
        ),
        (
            DriverStep::SequenceNameRead {
                table_name: table_name("quotes"),
            },
            "read identity sequence of quotes",
        ),
        (
            DriverStep::PrepareStatement,
            "append statement: prepare append statement",
        ),
        (DriverStep::Statement, "append statement"),
        (
            DriverStep::ReadAfterDuplicate { position: 4 },
            "read event 4 after duplicate insert",
        ),
        (
            DriverStep::KeyConflictUnread,
            "event key conflicted but no stored event under the batch's keys could be read",
        ),
        (DriverStep::ReadResult, "read append result"),
    ];
    for (step, text) in cases {
        assert_eq!(step.to_string(), text);
    }
    assert_eq!(
        PrimaryKeyReadError::NoRows.to_string(),
        "sql: no rows in result set"
    );
}

// No Go test, and no Go text: database/sql takes a connection inside each
// statement, so Go reports a failed connection in the text of the statement
// that needed it. The source's error is the source and is in the text.
#[test]
fn given_no_connection_then_the_text_names_taking_one_and_the_source_is_the_sources_error() {
    // Given
    let refused = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused");

    // When
    let error = AppendError::Connection {
        source: Box::new(refused),
    };

    // Then
    assert_eq!(error.to_string(), "take a connection: connection refused");
    let source = error.source().expect("the source's error");
    assert_eq!(
        source
            .downcast_ref::<std::io::Error>()
            .map(std::io::Error::kind),
        Some(std::io::ErrorKind::ConnectionRefused)
    );
}
