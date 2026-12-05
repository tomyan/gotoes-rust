//! The requests that read: one event by its sequence, the wait for a
//! sequence, and the server's health (`PROTOCOL.md` section 9).

use std::future::Future;

use gotoes::{Event, Seq};
use gotoes_protocol::HealthResponse;
use http::StatusCode;

use crate::event_object::decode_event;
use crate::exchange::{Answer, Outgoing};
use crate::response::{decode, expect_status, malformed, refusal, unexpected_status};
use crate::{Client, Error};

impl Client {
    /// The visible event with sequence `seq`: `GET /v1/events/{seq}`. Go:
    /// `EventStore.GetEventBySeq`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] with kind `event_not_found` when no visible
    /// event has that sequence; [`Error::Response`] when the event's
    /// sequence is not `seq`, is above 2^53 − 1, or the body is not an
    /// event object; and the errors every request can have.
    pub fn get_event_by_seq(&self, seq: Seq) -> impl Future<Output = Result<Event, Error>> + Send {
        let request = Outgoing::get(format!("/v1/events/{seq}"));
        async move {
            let route = request.route();
            let answer = self.exchange(&request).await?;
            expect_status(&route, &answer, StatusCode::OK)?;
            let event = decode_event(&answer.body)
                .map_err(|problem| malformed(&route, &answer, problem))?;
            if event.metadata.seq != seq {
                let problem = format!("the event's sequence is {}", event.metadata.seq);
                return Err(malformed(&route, &answer, problem));
            }
            Ok(event)
        }
    }

    /// Waits until `seq` is visible to queries, or until the server's
    /// wait passes: `GET /v1/events/wait/{seq}`, asking for
    /// [`Settings::wait_timeout`](crate::Settings::wait_timeout).
    /// Go: `EventStore.WaitForSequence`.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] with kind `wait_timeout` when the wait passed
    /// first, and the errors every request can have.
    pub fn wait_for_sequence(&self, seq: Seq) -> impl Future<Output = Result<(), Error>> + Send {
        let wait = self.settings.wait_timeout;
        // A server reads `timeout_ms` as a 64-bit integer, and caps it.
        let timeout_ms = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
        let mut request = Outgoing::get(format!("/v1/events/wait/{seq}?timeout_ms={timeout_ms}"));
        request.extra_time = wait;
        async move {
            let answer = self.exchange(&request).await?;
            expect_status(&request.route(), &answer, StatusCode::NO_CONTENT)
        }
    }

    /// The server's health: `GET /v1/health`. Go: `HealthReporter.Health`.
    ///
    /// A health body is read at status 200 and at status 503, whatever its
    /// state says; a state or condition this crate does not know is kept
    /// as its text.
    ///
    /// # Errors
    ///
    /// [`Error::Refused`] for an error body, and the errors every request
    /// can have.
    pub fn health(&self) -> impl Future<Output = Result<HealthResponse, Error>> + Send {
        let request = Outgoing::get("/v1/health".to_owned());
        async move {
            let route = request.route();
            let answer = self.exchange(&request).await?;
            read_health(&route, &answer)
        }
    }
}

/// The health body of `answer`, or the error it stands for.
fn read_health(route: &str, answer: &Answer) -> Result<HealthResponse, Error> {
    match answer.status {
        StatusCode::OK => decode(route, answer),
        StatusCode::SERVICE_UNAVAILABLE => {
            decode(route, answer).map_err(|_| refusal(route, answer))
        }
        status if status.as_u16() >= 400 => Err(refusal(route, answer)),
        _ => Err(unexpected_status(
            route,
            answer,
            &[StatusCode::OK, StatusCode::SERVICE_UNAVAILABLE],
        )),
    }
}
