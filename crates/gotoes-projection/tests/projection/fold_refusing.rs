//! A reducer that refuses every event, with the text `refused`.

use gotoes::Event;
use gotoes_projection::Reducer;

use crate::counter::{CounterState, Refused};

pub struct Refusing;

impl Reducer for Refusing {
    type State = CounterState;
    type Error = Refused;

    fn initial(&self) -> CounterState {
        CounterState::default()
    }

    fn reduce(&self, _state: &CounterState, _event: &Event) -> Result<CounterState, Refused> {
        Err(Refused("refused".to_owned()))
    }
}
