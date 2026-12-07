//! The step a failed advance is reported at.

use crate::error::read::ReadFailure;
use crate::fixture_tests::seq;
use crate::gap_fill::GapFillError;
use crate::{ReadError, ReaderStep};

// Go: TestReaderStep_IsFillForAGapFillAndReadOtherwise
// (reader_error_class_test.go). A refused fill's driver error cannot be
// made without a server, so the fill is one whose marker id had no random
// bits; the step depends only on the fill, as Go's `errors.As` on
// `*gapFillError` does.
#[test]
fn given_a_failed_advance_then_its_step_is_fill_for_a_gap_fill_and_read_otherwise() {
    let fill = ReadError::new(ReadFailure::Fill(GapFillError::Random {
        seq: seq(7),
        cause: getrandom::Error::UNSUPPORTED,
    }));
    assert_eq!(fill.reader_step(), ReaderStep::Fill);
    let query = ReadError::scan(
        "read sequences above 4",
        Box::new(std::io::Error::other("lock timeout")),
    );
    assert_eq!(query.reader_step(), ReaderStep::Read);
}
