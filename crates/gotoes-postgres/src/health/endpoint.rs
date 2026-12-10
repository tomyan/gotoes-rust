//! The endpoint's input of a store's health: the store's one endpoint,
//! `primary`, while it is down. Go: `unreachableEndpoint`,
//! `recordUnreachable`, `recordCheckFailed`, `recordDown` and
//! `recordReachable` (`health_inputs.go`) and `endpointsDown`
//! (`health_evaluate.go`) at commit d9c89c7, for a store with one
//! endpoint.

use super::inputs::{HealthInputs, Tracked, WriteSource};
use crate::reader_problem::Timestamp;

/// The endpoint while it is down: since when, with its latest attempt's
/// cause as the detail, and whether that attempt reached it and a check
/// failed (`endpoint_check_failed`) rather than not reaching it
/// (`primary_unreachable`). Go: `unreachableEndpoint`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EndpointDown {
    pub(crate) reason: Tracked,
    pub(crate) check_failed: bool,
}

impl EndpointDown {
    /// The endpoint down since `since`, its latest attempt's cause written
    /// as `cause`.
    pub(crate) fn new(cause: &str, check_failed: bool, since: Timestamp) -> Self {
        Self {
            reason: Tracked {
                since,
                detail: format!("{}: {cause}", crate::error::primary::PRIMARY),
            },
            check_failed,
        }
    }
}

impl HealthInputs {
    /// Records the endpoint down with its latest attempt's detail and case,
    /// keeping the outage's `since`, and reports whether either changed.
    /// Go: `recordDown`.
    pub(crate) fn record_down(&mut self, down: EndpointDown) -> bool {
        match &mut self.endpoint_down {
            Some(held)
                if held.reason.detail == down.reason.detail
                    && held.check_failed == down.check_failed =>
            {
                false
            }
            Some(held) => {
                held.reason.detail = down.reason.detail;
                held.check_failed = down.check_failed;
                true
            }
            None => {
                self.endpoint_down = Some(down);
                true
            }
        }
    }

    /// Clears the endpoint's outage and records the refusal of writes its
    /// checks found, as `start` does. Go: `recordReachable`.
    pub(crate) fn record_reachable(&mut self, refusal: Option<String>, at: Timestamp) -> bool {
        let recorded = self.endpoint_down.take().is_some();
        match refusal {
            Some(detail) => {
                self.record_refusal(WriteSource::Start, detail, at);
                true
            }
            None => recorded,
        }
    }

    /// The reason of the down endpoint when its latest attempt's case is
    /// `check_failed`. Go: `endpointsDown`.
    pub(crate) fn endpoint_reason(&self, check_failed: bool) -> Option<Tracked> {
        self.endpoint_down
            .as_ref()
            .filter(|down| down.check_failed == check_failed)
            .map(|down| down.reason.clone())
    }
}
