//! A historical query's response whose status is not 200.

use http::StatusCode;

use super::{Historical, Interrupted, ROUTE, Refused, line};
use crate::exchange::Outgoing;
use crate::response::expect_status;

impl Historical {
    /// The error of `response`, a refusal of `request`: one more attempt
    /// may be made after a 5xx.
    pub(super) async fn refused(&self, request: &Outgoing, response: Refused) -> Interrupted {
        let status = response.status();
        let read = self
            .client
            .read_whole(request, response, self.attempts)
            .await;
        let error = match read.and_then(|answer| expect_status(ROUTE, &answer, StatusCode::OK)) {
            Err(error) => error,
            Ok(()) => line::malformed("a status other than 200 OK read as 200 OK", &[]),
        };
        if status.is_server_error() {
            Interrupted::Retry(error)
        } else {
            Interrupted::Final(error)
        }
    }
}
