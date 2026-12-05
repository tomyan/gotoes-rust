//! The counter projection of Go's projection tests (`fold_test.go` and
//! `rollup_test.go` at d9c89c7): a delta event, the state that sums the
//! deltas and records the sequences applied, and its reducer.

use std::fmt;

use gotoes::{Event, EventKey, EventMetadata, Origin, Payload, Seq};
use gotoes_projection::{Reducer, RollupState};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use time::macros::datetime;

/// Go: `counterSchema`.
pub const COUNTER_SCHEMA: &str = "counter_delta_v1";
/// Go: `rollupSchema`.
pub const ROLLUP_SCHEMA: &str = "counter_projection_rollup_v1";

/// Go: `counterDelta`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterDelta {
    pub change: i64,
}

impl Payload for CounterDelta {
    const SCHEMA_TYPE: &'static str = COUNTER_SCHEMA;
}

/// Go: `counterState`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterState {
    pub total: i64,
    pub applied: i64,
    pub sequences: Vec<i64>,
}

impl RollupState for CounterState {
    const ROLLUP_SCHEMA_TYPE: &'static str = ROLLUP_SCHEMA;
}

/// A reducer's refusal of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Go: `counterReducer`.
#[derive(Debug, Clone, Copy)]
pub struct CounterReducer;

impl Reducer for CounterReducer {
    type State = CounterState;
    type Error = Refused;

    fn initial(&self) -> CounterState {
        CounterState::default()
    }

    fn reduce(&self, state: &CounterState, event: &Event) -> Result<CounterState, Refused> {
        let delta: CounterDelta = serde_json::from_str(event.data.get())
            .map_err(|_| Refused("event data is not a counter delta".to_owned()))?;
        let mut next = state.clone();
        next.total += delta.change;
        next.applied += 1;
        next.sequences.push(event.metadata.seq.get());
        Ok(next)
    }
}

/// Go: `counterEvent`.
pub fn counter_event(sequence: i64, change: i64) -> Event {
    let key = EventKey {
        owner: "scope-a".to_owned(),
        namespace: "projection-tests".to_owned(),
        aggregate_type: "counter".to_owned(),
        aggregate_id: "counter-a".to_owned(),
        id: format!("event-{sequence}"),
    };
    let metadata = EventMetadata::new(
        Seq::try_from(sequence).expect("a sequence"),
        key,
        datetime!(2026-12-05 09:30 UTC),
        COUNTER_SCHEMA,
        Origin::default(),
    );
    let data = serde_json::to_string(&CounterDelta { change }).expect("encoded");
    Event {
        metadata,
        data: RawValue::from_string(data).expect("raw JSON"),
    }
}
