//! Where the shared reader's failures are reported. Go: `report` and
//! `deliverReports` (`shared_reader_failure.go`) at commit d9c89c7. With no
//! handler a report is dropped (founder decision 3).

use crate::ReaderFailure;

/// The reader's reports: dropped when the store has no handler.
#[derive(Debug, Default)]
pub(crate) struct Reports;

impl Reports {
    /// Reports `failure`, and returns once it has been handled. Go:
    /// `report`.
    #[expect(
        clippy::unused_async,
        reason = "the handler that waits for the report comes with this slice's approved rows"
    )]
    pub(crate) async fn report(&self, failure: ReaderFailure) {
        drop(failure);
    }
}
