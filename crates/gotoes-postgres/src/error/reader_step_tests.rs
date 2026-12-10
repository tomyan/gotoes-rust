//! The step a failed advance is reported at.

use crate::error::read::ReadFailure;
use crate::fixture_tests::seq;
use crate::gap_fill::GapFillError;
use crate::go_time::YearOutOfRange;
use crate::system::EncodeError;
use crate::{ReadError, ReaderStep};

/// The step of an advance that failed with `fill`.
fn step_of(fill: GapFillError) -> ReaderStep {
    ReadError::new(ReadFailure::Fill(fill)).reader_step()
}

// Go: TestReaderStep_IsFillForAGapFillAndReadOtherwise
// (reader_error_class_test.go): a fill Go wraps in `gapFillError` is at
// the fill step, and a failed query at the read step. A refused fill's
// driver error cannot be made without a server; a fill whose connection
// failed is wrapped in `gapFillError` as Go's is (`gap_fill.go`), and is
// the case here.
#[test]
fn given_a_failed_advance_then_its_step_is_fill_for_a_gap_fill_and_read_otherwise() {
    let connection = GapFillError::Connection {
        seq: seq(7),
        source: Box::new(std::io::Error::other("connection refused")),
    };
    assert_eq!(step_of(connection), ReaderStep::Fill);
    let query = ReadError::scan(
        "read sequences above 4",
        Box::new(std::io::Error::other("lock timeout")),
    );
    assert_eq!(query.reader_step(), ReaderStep::Read);
}

// Go: `newGapMarkerRow`'s error, which `fillGap` returns as it is and not
// as a `gapFillError`, so `readerStep` says read; and `ulid.Make`, which
// panics where the port has no random bits, at the fill step (the port's
// choice).
#[test]
fn given_a_marker_that_did_not_encode_then_its_step_is_read_and_one_with_no_random_bits_fill() {
    let encode = GapFillError::Encode(EncodeError::GapMarker {
        seq: seq(7),
        cause: YearOutOfRange,
    });
    assert_eq!(step_of(encode), ReaderStep::Read);
    let random = GapFillError::Random {
        seq: seq(7),
        cause: getrandom::Error::UNSUPPORTED,
    };
    assert_eq!(step_of(random), ReaderStep::Fill);
}

// Go: `gapFillError.Unwrap` (gap_fill.go): a fill whose connection failed
// keeps the source's error as its source, so a report's cause can walk to
// it (and find its SQLSTATE, when it has one).
#[test]
fn given_a_fill_whose_connection_failed_then_its_source_is_the_sources_error() {
    let connection = GapFillError::Connection {
        seq: seq(7),
        source: Box::new(std::io::Error::other("connection refused")),
    };
    assert_eq!(
        connection.to_string(),
        "fill gap at sequence 7: connection refused"
    );
    let source = std::error::Error::source(&connection).map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("connection refused"));
}

// Go: the wrapping of `startup` (`shared_reader.go`) before
// `handleReadFailure`, which `readerStep` and `classifyReaderError` see
// through with `errors.As`: a deferred start's failed step is written
// `<step> of <table>: <cause>`, at its cause's step.
#[test]
fn given_a_deferred_starts_failed_step_then_it_names_the_step_and_the_table_and_keeps_its_causes_step()
 {
    let table = crate::TableName::try_from("quotes".to_owned()).expect("a table name");
    let fill = GapFillError::Connection {
        seq: seq(7),
        source: Box::new(std::io::Error::other("connection refused")),
    };
    let source = ReadError::new(ReadFailure::Fill(fill));
    let cause = source.to_string();
    let wrapped = ReadError::new(ReadFailure::StartStep {
        table_name: table,
        step: crate::StartStep::Prove,
        source,
    });
    assert_eq!(
        wrapped.to_string(),
        format!("prove contiguity of quotes: {cause}")
    );
    assert_eq!(wrapped.reader_step(), ReaderStep::Fill);
    let source = std::error::Error::source(&wrapped).expect("the cause");
    assert_eq!(source.to_string(), cause);
}

// Go: `fixOpenBound` (live_start.go): the bound of a stream opened while
// the reader is starting that did not load names the endpoint.
#[test]
fn given_an_open_bound_that_did_not_load_then_its_text_names_the_endpoint_and_the_cause() {
    let load = crate::persisted_watermark::WatermarkLoadError::Connection {
        source: Box::new(std::io::Error::other("connection refused")),
    };
    let error = ReadError::new(ReadFailure::OpenBound(load));
    assert_eq!(
        error.to_string(),
        "read the persisted watermark of primary for a live stream opened while the reader is starting: load the persisted watermark: connection refused"
    );
}
