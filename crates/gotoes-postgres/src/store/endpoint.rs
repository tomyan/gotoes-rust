//! The store's one endpoint: its checks under their deadline, the retry
//! of an endpoint down since `start`, the refusal of the calls that need
//! it while it is down, and the bound of a live stream opened before the
//! reader is ready. Go: `checkEndpoint` and `awaitCheck`
//! (`endpoint_checks.go`), `reconnect` (`endpoint_reconnect.go`),
//! `primaryReadEndpoint`, `historicalEndpoint` and `noEndpointUpError`
//! (`endpoint.go`), `refuseWriteIfReadOnly` (`read_only.go`) and
//! `fixOpenBound` (`live_start.go`) at commit d9c89c7.

use gotoes::{Clock, Seq, Start};
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::Store;
use super::start::START_CHECK_DEADLINE;
use crate::endpoint::{Endpoint, is_unreachable_start};
use crate::error::primary::Purpose;
use crate::error::read::ReadFailure;
use crate::health::details::cause;
use crate::health::endpoint::EndpointDown;
use crate::reader_problem::reader_retry_delay;
use crate::shared_reader::SharedReader;
use crate::{ConnectionSource, PrimaryUnavailable, ReadError, StartError};

impl<S, C> Store<S, C> {
    /// The store's endpoint.
    pub(crate) fn endpoint(&self) -> &Endpoint {
        &self.parts.shared.endpoint
    }

    /// The refusal of `purpose` while the endpoint is down. Go: the
    /// endpoint's routing, which refuses before any query.
    pub(crate) fn refuse_while_down(&self, purpose: Purpose) -> Result<(), PrimaryUnavailable> {
        self.endpoint().refusal(purpose, &self.parts.table_name)
    }

    /// A check that did not reply within its deadline. Go: `errNoReply`
    /// in an `endpointError`.
    fn no_reply(&self) -> StartError {
        StartError::Check {
            table_name: self.parts.table_name.clone(),
            source: ReadError::new(ReadFailure::NoReply {
                deadline: START_CHECK_DEADLINE,
            }),
        }
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// The endpoint's checks ([`checks`](Self::checks)) on a task of their
    /// own, waited for [`START_CHECK_DEADLINE`] on the store's clock. A
    /// check abandoned at its deadline goes on, and until it ends a later
    /// call sends nothing and is `no reply` at once. Go: `checkEndpoint`
    /// and `awaitCheck`, which takes a result already handed over first.
    pub(super) async fn check_endpoint(&self) -> Result<Option<String>, StartError> {
        let (sender, receiver) = oneshot::channel();
        let store = self.handle();
        let claimed = self.endpoint().claim_check(|| {
            tokio::spawn(async move {
                // The waiter may have gone; the result is then dropped.
                let _ = sender.send(store.checks().await);
            })
            .abort_handle()
        });
        if !claimed {
            return Err(self.no_reply());
        }
        tokio::select! {
            biased;
            checked = receiver => checked.unwrap_or_else(|_| Err(self.no_reply())),
            () = self.parts.clock.sleep(START_CHECK_DEADLINE) => Err(self.no_reply()),
        }
    }

    /// The checks at `start`: the refusal of writes they found, or `None`
    /// with the endpoint marked down when they could not reach it; a
    /// reachable endpoint that fails a check fails the start. Go:
    /// `checkEndpointsAtStart` for one endpoint.
    pub(super) async fn check_at_start(&self) -> Result<Option<String>, StartError> {
        match self.check_endpoint().await {
            Ok(refusal) => Ok(refusal),
            Err(failure) if is_unreachable_start(&failure) => {
                self.endpoint().mark_down(failure, self.timestamp());
                Ok(None)
            }
            Err(failure) => Err(failure),
        }
    }

    /// The endpoint's outage as the health records it, if it is down.
    pub(super) fn endpoint_down(&self) -> Option<EndpointDown> {
        let down = self.endpoint().down()?;
        let cause = cause(Some(&down.cause));
        Some(EndpointDown::new(&cause, down.check_failed, down.since))
    }

    /// Spawns the retry of the endpoint when it is down. Go: `begin`'s
    /// `reconnect` for each endpoint that is down.
    pub(super) fn spawn_reconnect(&self, runtime: &Handle) -> Option<JoinHandle<()>> {
        if self.endpoint().is_up() {
            return None;
        }
        let store = self.handle();
        Some(runtime.spawn(async move { store.reconnect().await }))
    }

    /// Tries the endpoint again 1 s after `start`, doubling to a minute,
    /// each wait on the store's clock, until its checks pass: then it is
    /// up and its outage clears. An attempt that cannot reach it records
    /// its cause; one that reaches it and fails a check records
    /// `endpoint_check_failed`. Go: `reconnect`.
    async fn reconnect(&self) {
        let mut attempt = 1;
        loop {
            self.parts.clock.sleep(reader_retry_delay(attempt)).await;
            let checked = self.check_endpoint().await;
            let at = self.timestamp();
            match checked {
                Ok(refusal) => {
                    self.endpoint().mark_up();
                    self.health().endpoint_up(refusal, at);
                    return;
                }
                Err(failure) if is_unreachable_start(&failure) => {
                    self.endpoint().mark_down(failure, at);
                }
                Err(failure) => self.endpoint().mark_check_failed(failure, at),
            }
            if let Some(down) = self.endpoint_down() {
                self.health().endpoint_down(down, at);
            }
            attempt += 1;
        }
    }

    /// The bound a live stream with `start` fixes at its open: none for a
    /// start that does not depend on what the table holds; the reader's
    /// watermark on a ready reader, with no query; on a reader not ready,
    /// while the endpoint is down, the persisted watermark the store's
    /// cache holds, with no query, and while it is up, the persisted
    /// watermark read through the cache. Go: `fixOpenBound`.
    pub(super) async fn open_bound(
        &self,
        reader: &SharedReader,
        start: &Start,
    ) -> Result<Option<Seq>, ReadError> {
        if !matches!(
            start,
            Start::Now | Start::LatestN(_) | Start::LatestOfSchemaType(_)
        ) {
            return Ok(None);
        }
        if reader.is_ready() {
            return Ok(reader.current());
        }
        if !self.endpoint().is_up() {
            return Ok(self.cached_persisted_watermark());
        }
        self.persisted_watermark_value(&|| self.timestamp())
            .await
            .map_err(|error| ReadError::new(ReadFailure::OpenBound(error)))
    }
}
