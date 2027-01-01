//! The alarm's storage calls as the store makes them: which call each step
//! makes, what a refused or dropped call leaves, and that a set is made
//! only when the alarm known to be set is later, at a time within the limits
//! workerd takes (founder decision 116). Not in Go, whose stores
//! erase on a fixed interval. The storage is a fake whose calls stay
//! pending until the test answers them, polled by hand.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use super::{Alarm, AlarmStorage, EARLIEST, LATEST};
use crate::Error;

/// A call's answer, empty until the test gives it: the alarm read, or
/// `None` for a set.
type Answer = Arc<Mutex<Option<Result<Option<i64>, Error>>>>;

/// A storage call the store made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Called {
    Get,
    Set(i64),
}

/// The storage: it records each call and answers it when the test says.
#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<(Called, Answer)>>,
}

impl Fake {
    /// Records `called`, and the future of its answer.
    fn call(
        &self,
        called: Called,
    ) -> impl Future<Output = Result<Option<i64>, Error>> + Send + use<> {
        let answer = Answer::default();
        self.calls().push((called, Arc::clone(&answer)));
        poll_fn(move |_| {
            let mut answer = answer.lock().unwrap_or_else(PoisonError::into_inner);
            answer.take().map_or(Poll::Pending, Poll::Ready)
        })
    }

    fn calls(&self) -> std::sync::MutexGuard<'_, Vec<(Called, Answer)>> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The calls made so far.
    fn made(&self) -> Vec<Called> {
        self.calls().iter().map(|(called, _)| *called).collect()
    }

    /// Answers call `index` with `answer`.
    fn answer(&self, index: usize, answer: Result<Option<i64>, Error>) {
        let slot = Arc::clone(&self.calls()[index].1);
        *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
    }
}

impl AlarmStorage for Arc<Fake> {
    async fn get(&self) -> Result<Option<i64>, Error> {
        self.call(Called::Get).await
    }

    async fn set(&self, at: i64) -> Result<(), Error> {
        self.call(Called::Set(at)).await.map(|_| ())
    }
}

/// An alarm on a new fake storage, and the storage.
fn alarm() -> (Alarm<Arc<Fake>>, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    (Alarm::new(Arc::clone(&fake)), fake)
}

/// Polls `future` once.
fn poll<F: Future>(future: std::pin::Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// A refusal from the storage.
fn refused() -> Error {
    Error::Storage {
        detail: "storage refused the call".to_owned(),
    }
}

#[test]
fn given_no_alarm_is_set_then_an_ask_reads_it_and_sets_it() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));

    assert!(poll(ask.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get]);
    fake.answer(0, Ok(None));
    assert!(poll(ask.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Set(1_000)]);
    fake.answer(1, Ok(None));
    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));
}

#[test]
fn given_an_earlier_alarm_is_read_then_an_ask_sets_nothing() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));

    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(Some(900)));

    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get]);
}

#[test]
fn given_an_alarm_set_by_an_ask_then_a_later_ask_makes_no_call() {
    let (alarm, fake) = alarm();
    let mut first = pin!(alarm.ask(1_000));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));

    let mut later = pin!(alarm.ask(2_000));

    assert_eq!(poll(later.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get, Called::Set(1_000)]);
}

#[test]
fn given_an_alarm_set_by_an_ask_then_an_earlier_ask_sets_it_earlier() {
    let (alarm, fake) = alarm();
    let mut first = pin!(alarm.ask(1_000));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));

    let mut earlier = pin!(alarm.ask(500));

    assert!(poll(earlier.as_mut()).is_pending());
    assert_eq!(
        fake.made(),
        [Called::Get, Called::Set(1_000), Called::Set(500)]
    );
    fake.answer(2, Ok(None));
    assert_eq!(poll(earlier.as_mut()), Poll::Ready(Ok(())));
}

#[test]
fn given_the_read_is_refused_then_the_ask_fails_and_the_next_reads_again() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));
    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Err(refused()));

    assert_eq!(poll(ask.as_mut()), Poll::Ready(Err(refused())));

    let mut next = pin!(alarm.ask(1_000));
    assert!(poll(next.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Get]);
}

#[test]
fn given_the_set_is_refused_then_the_ask_fails_and_the_next_reads_and_sets_the_earliest_time_asked()
{
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));
    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(1, Err(refused()));

    assert_eq!(poll(ask.as_mut()), Poll::Ready(Err(refused())));

    let mut next = pin!(alarm.ask(2_000));
    assert!(poll(next.as_mut()).is_pending());
    fake.answer(2, Ok(None));
    assert!(poll(next.as_mut()).is_pending());
    assert_eq!(
        fake.made(),
        [
            Called::Get,
            Called::Set(1_000),
            Called::Get,
            Called::Set(1_000)
        ]
    );
}

#[test]
fn given_an_ask_dropped_while_its_read_is_pending_then_the_next_reads_again() {
    let (alarm, fake) = alarm();
    {
        let mut ask = pin!(alarm.ask(1_000));
        assert!(poll(ask.as_mut()).is_pending());
    }
    fake.answer(0, Ok(Some(500)));

    let mut next = pin!(alarm.ask(1_000));

    assert!(poll(next.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Get]);
}

#[test]
fn given_an_ask_dropped_while_its_set_is_pending_then_the_next_reads_and_sets_again() {
    let (alarm, fake) = alarm();
    {
        let mut ask = pin!(alarm.ask(1_000));
        assert!(poll(ask.as_mut()).is_pending());
        fake.answer(0, Ok(None));
        assert!(poll(ask.as_mut()).is_pending());
    }

    let mut next = pin!(alarm.ask(1_000));
    assert!(poll(next.as_mut()).is_pending());
    fake.answer(2, Ok(None));

    assert!(poll(next.as_mut()).is_pending());
    assert_eq!(
        fake.made(),
        [
            Called::Get,
            Called::Set(1_000),
            Called::Get,
            Called::Set(1_000)
        ]
    );
}

#[test]
fn given_an_alarm_known_to_be_set_then_a_rearm_reads_it_again_and_sets_the_next_time() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));
    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));

    let mut rearm = pin!(alarm.rearm(Some(5_000)));
    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(2, Ok(None));
    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(3, Ok(None));

    assert_eq!(poll(rearm.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(
        fake.made(),
        [
            Called::Get,
            Called::Set(1_000),
            Called::Get,
            Called::Set(5_000)
        ]
    );
}

#[test]
fn given_nothing_left_to_erase_then_a_rearm_reads_the_alarm_and_sets_nothing() {
    let (alarm, fake) = alarm();
    let mut rearm = pin!(alarm.rearm(None));
    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(0, Ok(None));

    assert_eq!(poll(rearm.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get]);
}

#[test]
fn given_a_rearm_that_passes_while_an_ask_reads_then_the_ask_still_sets_its_time() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(1_000));
    assert!(poll(ask.as_mut()).is_pending());
    let mut rearm = pin!(alarm.rearm(None));
    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(rearm.as_mut()), Poll::Ready(Ok(())));

    fake.answer(0, Ok(None));
    assert!(poll(ask.as_mut()).is_pending());

    assert_eq!(fake.made(), [Called::Get, Called::Get, Called::Set(1_000)]);
}

#[test]
fn given_a_set_pending_then_a_later_ask_does_not_rely_on_it_and_sets_again() {
    let (alarm, fake) = alarm();
    let mut first = pin!(alarm.ask(1_000));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(first.as_mut()).is_pending());

    let mut later = pin!(alarm.ask(2_000));

    assert!(poll(later.as_mut()).is_pending());
    assert_eq!(
        fake.made(),
        [Called::Get, Called::Set(1_000), Called::Set(1_000)]
    );
}

#[test]
fn given_an_ask_after_the_latest_time_then_the_alarm_is_set_at_the_latest() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(LATEST + 1));

    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(ask.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Set(LATEST)]);
    fake.answer(1, Ok(None));
    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));

    let mut later = pin!(alarm.ask(i64::MAX));

    assert_eq!(poll(later.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get, Called::Set(LATEST)]);
}

#[test]
fn given_the_latest_time_read_then_an_ask_after_it_sets_nothing() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(LATEST + 60_000));

    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(Some(LATEST)));

    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get]);
}

#[test]
fn given_an_ask_before_the_earliest_time_then_the_alarm_is_set_at_the_earliest() {
    let (alarm, fake) = alarm();
    let mut ask = pin!(alarm.ask(-300_000));

    assert!(poll(ask.as_mut()).is_pending());
    fake.answer(0, Ok(Some(5_000)));
    assert!(poll(ask.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Set(EARLIEST)]);
    fake.answer(1, Ok(None));
    assert_eq!(poll(ask.as_mut()), Poll::Ready(Ok(())));
}

#[test]
fn given_a_run_whose_next_time_is_after_the_latest_then_the_alarm_is_set_at_the_latest() {
    let (alarm, fake) = alarm();
    let mut rearm = pin!(alarm.rearm(Some(LATEST + 1)));

    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(rearm.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Set(LATEST)]);
    fake.answer(1, Ok(None));
    assert_eq!(poll(rearm.as_mut()), Poll::Ready(Ok(())));
}

#[test]
fn given_a_run_whose_next_time_is_before_the_earliest_then_the_alarm_is_set_at_the_earliest() {
    let (alarm, fake) = alarm();
    let mut rearm = pin!(alarm.rearm(Some(i64::MIN)));

    assert!(poll(rearm.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(rearm.as_mut()).is_pending());
    assert_eq!(fake.made(), [Called::Get, Called::Set(EARLIEST)]);
    fake.answer(1, Ok(None));
    assert_eq!(poll(rearm.as_mut()), Poll::Ready(Ok(())));
}

// The state holds the clamped time, so a later ask still past the latest
// time, but earlier than the first, sets nothing (`reviews/DO4/adversary.md`,
// round 1, A5: a clamp at the storage call only would set it again).
#[test]
fn given_the_alarm_at_the_latest_time_then_an_earlier_ask_still_after_it_makes_no_call() {
    let (alarm, fake) = alarm();
    let mut first = pin!(alarm.ask(i64::MAX));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));

    let mut earlier = pin!(alarm.ask(LATEST + 1));

    assert_eq!(poll(earlier.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get, Called::Set(LATEST)]);
}

// The state holds the clamped time at the early end too, so once an ask
// before the earliest time has set the alarm at `EARLIEST`, a later ask
// sets nothing (`reviews/DO4/adversary.md`, round 2, A14: a clamp at the
// storage call, with the clamped time recorded as the set's, left the
// state holding the time asked for, and the next ask set the alarm again;
// `TIDY.md`, "2027-01-01, slice DO4", item 6).
#[test]
fn given_the_alarm_set_at_the_earliest_time_then_a_later_ask_makes_no_call() {
    let (alarm, fake) = alarm();
    let mut first = pin!(alarm.ask(-300_000));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(0, Ok(None));
    assert!(poll(first.as_mut()).is_pending());
    fake.answer(1, Ok(None));
    assert_eq!(poll(first.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get, Called::Set(EARLIEST)]);

    let mut later = pin!(alarm.ask(5_000));

    assert_eq!(poll(later.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(fake.made(), [Called::Get, Called::Set(EARLIEST)]);
}
