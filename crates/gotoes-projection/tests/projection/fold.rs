//! Go's `fold_test.go` and `reducer_test.go` (`projection/` at d9c89c7).

use std::convert::Infallible;
use std::time::Duration;

use crate::counter::{CounterDelta, CounterReducer, CounterState, Refused, counter_event};
use futures_util::stream;
use gotoes::{Event, EventParams, EventStore, QueryOptions, Seq, StreamEvent, StreamState};
use gotoes_memorystore::MemoryStore;
use gotoes_projection::{Fold, FoldError, ReduceError, Reducer};

/// How long a test waits for a live stream to deliver: an event sent on a
/// channel arrives in microseconds, so a second is chosen, not measured,
/// and a wait still going has failed.
const DEADLINE: Duration = Duration::from_secs(1);

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Go: `stream.NewSliceStream`.
fn slice_stream(
    events: Vec<Event>,
) -> impl futures_core::Stream<Item = Result<StreamEvent, Infallible>> {
    stream::iter(events.into_iter().map(|event| {
        Ok(StreamEvent {
            event,
            state: StreamState::default(),
        })
    }))
}

/// Go: `liveStream`: a stream over a channel that a task feeds.
fn live_stream(
    events: Vec<Event>,
) -> impl futures_core::Stream<Item = Result<StreamEvent, Infallible>> {
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    tokio::spawn(async move {
        for event in events {
            let item = StreamEvent {
                event,
                state: StreamState::default().with_online(true),
            };
            if sender.send(Ok(item)).await.is_err() {
                return;
            }
        }
    });
    stream::poll_fn(move |context| receiver.poll_recv(context))
}

fn state(total: i64, applied: i64, sequences: &[i64]) -> CounterState {
    CounterState {
        total,
        applied,
        sequences: sequences.to_vec(),
    }
}

// Go: TestFold_GivenKnownEventSequences_WhenFolded_ThenReturnsGoldenStateAndPosition
#[tokio::test]
async fn known_sequences_fold_to_the_golden_state_and_position() {
    let cases = [
        (Vec::new(), CounterState::default(), None),
        (
            vec![
                counter_event(2, 4),
                counter_event(7, -1),
                counter_event(9, 3),
            ],
            state(6, 3, &[2, 7, 9]),
            Some(seq(9)),
        ),
    ];
    for (events, want_state, want_position) in cases {
        let mut fold = Fold::new(CounterReducer);
        fold.apply_stream(slice_stream(events))
            .await
            .expect("folded");
        assert_eq!(fold.state(), &want_state);
        assert_eq!(fold.position(), want_position);
    }
}

fn replay_events() -> Vec<Event> {
    vec![
        counter_event(1, 2),
        counter_event(2, -1),
        counter_event(3, 5),
    ]
}

/// The state and position every replay of [`replay_events`] gives.
fn replayed() -> (CounterState, Option<Seq>) {
    (state(6, 3, &[1, 2, 3]), Some(seq(3)))
}

fn parts(fold: Fold<CounterReducer>) -> (CounterState, Option<Seq>) {
    let position = fold.position();
    (fold.into_state(), position)
}

// Go: TestFold_GivenHistoricalLiveAndDuplicatedReplay_WhenFolded_ThenReturnsIdenticalStateAndPosition,
// case "historical QueryEvents pull"
#[tokio::test]
async fn a_historical_query_folds_as_every_replay_does() {
    let store = MemoryStore::new();
    for (index, change) in [2, -1, 5].into_iter().enumerate() {
        let params = EventParams::new("counter", "counter-a", CounterDelta { change })
            .with_namespace("projection-tests")
            .with_id(format!("{index}"));
        store.add_event(params).await.expect("appended");
    }
    let mut fold = Fold::new(CounterReducer);
    let query = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    fold.apply_stream(query).await.expect("historical");
    assert_eq!(parts(fold), replayed());
}

// Go: the same test, case "live delivery"
#[tokio::test]
async fn a_live_stream_folds_as_every_replay_does() {
    let mut fold = Fold::new(CounterReducer);
    tokio::time::timeout(DEADLINE, fold.apply_stream(live_stream(replay_events())))
        .await
        .expect("the live stream ended within the deadline")
        .expect("live");
    assert_eq!(parts(fold), replayed());
}

// Go: the same test, case "at-least-once replay"
#[tokio::test]
async fn an_at_least_once_replay_folds_as_every_replay_does() {
    let doubled = replay_events()
        .into_iter()
        .flat_map(|event| [event.clone(), event])
        .collect();
    let mut fold = Fold::new(CounterReducer);
    fold.apply_stream(slice_stream(doubled))
        .await
        .expect("replayed");
    assert_eq!(parts(fold), replayed());
}

// Go: TestFold_GivenRepeatedSequences_WhenFolded_ThenDoesNotApplyAnEventTwice
#[tokio::test]
async fn a_repeated_sequence_is_not_applied_twice() {
    let events = [1, 1, 2, 2, 1]
        .map(|sequence| counter_event(sequence, 1))
        .to_vec();
    let mut fold = Fold::new(CounterReducer);
    fold.apply_stream(slice_stream(events))
        .await
        .expect("folded");
    assert_eq!(fold.state(), &state(2, 2, &[1, 2]));
    assert_eq!(fold.position(), Some(seq(2)));
}

// Go: TestFold_GivenStaleAndRepeatedSequences_WhenFolded_ThenAppliesEventsInStrictlyAscendingOrder
#[tokio::test]
async fn stale_and_repeated_sequences_are_applied_in_ascending_order() {
    let events = [2, 4, 3, 4, 8]
        .map(|sequence| counter_event(sequence, 1))
        .to_vec();
    let mut fold = Fold::new(CounterReducer);
    fold.apply_stream(slice_stream(events))
        .await
        .expect("folded");
    assert_eq!(fold.state().sequences, [2, 4, 8]);
    assert_eq!(fold.position(), Some(seq(8)));
}

/// Go: `failingReducer`: refuses the event at `fail_at`, and reduces the
/// others as the counter does.
struct FailingReducer {
    fail_at: i64,
}

impl Reducer for FailingReducer {
    type State = CounterState;
    type Error = Refused;

    fn initial(&self) -> CounterState {
        CounterState::default()
    }

    fn reduce(&self, state: &CounterState, event: &Event) -> Result<CounterState, Refused> {
        if event.metadata.seq.get() == self.fail_at {
            return Err(Refused("event cannot be interpreted".to_owned()));
        }
        CounterReducer.reduce(state, event)
    }
}

// Go: TestFold_GivenReducerFailure_WhenFolded_ThenReturnsErrorAndLastCompletedStateAndPosition
#[tokio::test]
async fn a_reducer_failure_keeps_the_last_state_and_position() {
    let events = vec![
        counter_event(1, 2),
        counter_event(2, 3),
        counter_event(3, 4),
    ];
    let mut fold = Fold::new(FailingReducer { fail_at: 2 });

    let error = fold
        .apply_stream(slice_stream(events))
        .await
        .expect_err("refused");

    let FoldError::Reduce(ReduceError {
        seq: at, source, ..
    }) = &error
    else {
        panic!("not a reducer's refusal: {error:?}");
    };
    assert_eq!(*at, seq(2));
    assert_eq!(source, &Refused("event cannot be interpreted".to_owned()));
    assert_eq!(
        error.to_string(),
        "reduce event at sequence 2: event cannot be interpreted"
    );
    assert_eq!(fold.state(), &state(2, 1, &[1]));
    assert_eq!(fold.position(), Some(seq(1)));
}

/// A stream error stops the fold at once, with Go's text, and keeps what
/// was reduced before it. Not in Go's tests: Go's `Fold` returns the
/// stream's error wrapped as `read event stream: %w`.
#[tokio::test]
async fn a_stream_error_stops_the_fold_with_gos_text() {
    let items = vec![
        Ok(StreamEvent {
            event: counter_event(1, 2),
            state: StreamState::default(),
        }),
        Err(Refused("stream closed".to_owned())),
        Ok(StreamEvent {
            event: counter_event(2, 3),
            state: StreamState::default(),
        }),
    ];
    let mut fold = Fold::new(CounterReducer);

    let error = fold
        .apply_stream(stream::iter(items))
        .await
        .expect_err("refused");

    assert_eq!(
        error,
        FoldError::Stream(Refused("stream closed".to_owned()))
    );
    assert_eq!(error.to_string(), "read event stream: stream closed");
    assert_eq!(fold.state(), &state(2, 1, &[1]));
    assert_eq!(fold.into_state(), state(2, 1, &[1]));
}

/// Go: `versionedCounterReducer`.
trait VersionedReducer: Reducer<State = i64, Error = Infallible> {
    fn version(&self) -> &'static str;
}

fn change(event: &Event) -> i64 {
    serde_json::from_str::<CounterDelta>(event.data.get()).map_or(0, |delta| delta.change)
}

/// Go: `counterReducerV1`, which adds the change.
struct CounterReducerV1;

impl Reducer for CounterReducerV1 {
    type State = i64;
    type Error = Infallible;

    fn initial(&self) -> i64 {
        0
    }

    fn reduce(&self, state: &i64, event: &Event) -> Result<i64, Infallible> {
        Ok(state + change(event))
    }
}

impl VersionedReducer for CounterReducerV1 {
    fn version(&self) -> &'static str {
        "counter/v1"
    }
}

/// Go: `counterReducerV2`, which doubles the change.
struct CounterReducerV2;

impl Reducer for CounterReducerV2 {
    type State = i64;
    type Error = Infallible;

    fn initial(&self) -> i64 {
        0
    }

    fn reduce(&self, state: &i64, event: &Event) -> Result<i64, Infallible> {
        Ok(state + change(event) * 2)
    }
}

impl VersionedReducer for CounterReducerV2 {
    fn version(&self) -> &'static str {
        "counter/v2"
    }
}

// Go: TestReducerVersion_GivenChangedEventInterpretation_WhenExposed_ThenUsesANewVersion
#[test]
fn a_changed_interpretation_uses_a_new_version() {
    let cases: [(&dyn VersionedReducer, i64, &str); 2] = [
        (&CounterReducerV1, 2, "counter/v1"),
        (&CounterReducerV2, 4, "counter/v2"),
    ];
    for (reducer, want_state, version) in cases {
        let state = reducer
            .reduce(&reducer.initial(), &counter_event(1, 2))
            .expect("reduced");
        assert_eq!(state, want_state);
        assert_eq!(reducer.version(), version);
    }
}
