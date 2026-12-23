//! The forwarding store through the kit's public items (slice T21): every
//! variant and field of `Call` and `Method`, and the stream's type, named
//! as a test in another crate names them.

use std::time::Duration;

use futures_core::Stream;
use gotoes::{EventStore, Filter, QueryOptions, QueryStart};
use gotoes_memorystore::{Error, MemoryStore, QueryStream};
use gotoes_testkit::{Call, ForwardedStream, ForwardingStore, Method, assert_value_type, seq};

/// How long a call may take: the store is in memory.
const DEADLINE: Duration = Duration::from_secs(2);

// New: each call's variant, its fields and its method.
#[tokio::test]
async fn given_a_forwarding_store_then_its_calls_name_their_methods_and_arguments() {
    assert_value_type::<Call>();
    assert_value_type::<Method>();
    let store = ForwardingStore::new(MemoryStore::new())
        .with_refusal(Method::AddEvent, Error::StoreClosed)
        .with_hold(Method::AddEventBatch, || async {});
    let filters = vec![Filter::default()];
    let mut stream: ForwardedStream<QueryStream, Error> = store
        .query_events(filters.clone(), QueryOptions::default())
        .await;
    // A historical stream from the beginning starts at no sequence and
    // has no window (slice Q2).
    assert_eq!(stream.start_after().await.ok(), Some(None));
    assert_eq!(stream.window().await.ok(), Some(None));
    assert_eq!(stream.size_hint(), (0, Some(0)));
    assert!(store.event_by_seq(seq(1)).await.is_err());
    assert!(
        store.wait_for_sequence(seq(1)).await.is_err(),
        "nothing appended"
    );
    store
        .called_within(Method::WaitForSequence, 1, DEADLINE)
        .await;
    for call in store.calls() {
        assert_eq!(method_of(&call, &filters), Some(call.method()));
    }
    assert_eq!(store.streams_dropped(), 0);
    drop(stream);
    assert_eq!(store.streams_dropped(), 1);
}

/// The method `call` names, read from its variant, with its arguments
/// checked: `filters` and the default options for a query, sequence 1
/// for a read or a wait. `None` for a variant not named here.
fn method_of(call: &Call, filters: &[Filter]) -> Option<Method> {
    let method = match call {
        Call::QueryEvents {
            filters: given,
            options,
        } => {
            assert_eq!(
                (given, options),
                (&filters.to_vec(), &QueryOptions::default())
            );
            Method::QueryEvents
        }
        Call::EventBySeq(asked) => {
            assert_eq!(*asked, seq(1));
            Method::EventBySeq
        }
        Call::WaitForSequence(asked) => {
            assert_eq!(*asked, seq(1));
            Method::WaitForSequence
        }
        Call::AddEvent => Method::AddEvent,
        Call::AddEventBatch => Method::AddEventBatch,
        _ => return None,
    };
    Some(method)
}

// New (slice Q2): a forwarded stream gives the store's window, here the
// empty window of a `LatestN` query on an empty store.
#[tokio::test]
async fn given_a_latest_n_query_then_the_forwarded_stream_gives_the_stores_window() {
    let store = ForwardingStore::new(MemoryStore::new());
    let options =
        QueryOptions::default().with_start(gotoes::Start::LatestN(std::num::NonZeroU32::MIN));
    let mut stream: ForwardedStream<QueryStream, Error> =
        store.query_events(Vec::new(), options).await;
    let window = tokio::time::timeout(DEADLINE, stream.window()).await;
    assert_eq!(
        window.expect("a window within the deadline").ok(),
        Some(Some(gotoes::StartWindow::Empty))
    );
}
