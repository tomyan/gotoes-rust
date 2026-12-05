//! The random case of the sequence-reference encoding contract: a long
//! batch of random content around random references. Go: the case "Given a
//! long batch of random payloads with random references ..." of
//! `RunSeqRefEncodingContract`, with the payload and generator of
//! `internal/testutil/seq_ref_random.go`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use gotoes::{
    EventBatch, EventParams, EventSeqRef, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, Payload, Seq,
};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::support::{named, same};
use crate::{ManualClock, StoreFactory};

/// Go's `randomSeqRefBatchSize`: long enough to hold hundreds of
/// references and thousands of random integers.
const BATCH_SIZE: usize = 200;

/// Go's `SeqRefRandom`: integers across the marker range, strings of
/// digits, and references in a list and in a map.
#[derive(Debug, Clone, Serialize)]
pub(super) struct RandomContent {
    refs: Vec<EventSeqRef>,
    #[serde(rename = "Nested")]
    nested: BTreeMap<String, EventSeqRef>,
    ints: Vec<i64>,
    floats: Vec<f64>,
    strings: Vec<String>,
}

impl Payload for RandomContent {
    const SCHEMA_TYPE: &'static str = "seq_ref_random_v1";
}

/// `RandomContent` as read back, each float as the JSON text stored, which
/// the standard library's parser reads exactly, whatever form the store
/// writes the number in.
#[derive(Deserialize)]
struct RandomRead {
    refs: Vec<EventSeqRef>,
    #[serde(rename = "Nested")]
    nested: BTreeMap<String, EventSeqRef>,
    ints: Vec<i64>,
    floats: Vec<Box<RawValue>>,
    strings: Vec<String>,
}

/// A generator of numbers from a seed, so that a failure can be repeated:
/// `SplitMix64`.
pub(super) struct Numbers(pub(super) u64);

impl Numbers {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `bound - 1`.
    pub(super) fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    pub(super) fn position_below(&mut self, bound: usize) -> usize {
        usize::try_from(self.below(u64::try_from(bound).expect("fits"))).expect("fits")
    }

    /// Go's `randomMarkerLikeInt`: with equal chance, an integer in the
    /// marker range, one below 10^17, or any non-negative `i64`.
    pub(super) fn marker_like(&mut self) -> i64 {
        match self.below(3) {
            0 => {
                let span =
                    u64::try_from(MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER + 1).expect("positive");
                MIN_SEQ_REF_MARKER + i64::try_from(self.below(span)).expect("fits")
            }
            1 => i64::try_from(self.below(100_000_000_000_000_000)).expect("fits"),
            _ => i64::try_from(self.next() >> 1).expect("fits"),
        }
    }
}

/// Go's `randomSeqRefPayload`. Each count is held to its range, so that a
/// generator that draws out of range cannot make a payload without end.
pub(super) fn random_content(numbers: &mut Numbers, position: usize) -> RandomContent {
    let mut content = RandomContent {
        refs: Vec::new(),
        nested: BTreeMap::new(),
        ints: Vec::new(),
        floats: Vec::new(),
        strings: Vec::new(),
    };
    if position > 0 {
        for _ in 0..numbers.below(4).min(3) {
            content
                .refs
                .push(EventSeqRef::new(numbers.position_below(position)));
        }
        if numbers.below(2) == 0 {
            let reference = EventSeqRef::new(numbers.position_below(position));
            content.nested.insert("ref".to_owned(), reference);
        }
    }
    for _ in 0..numbers.below(20).min(19) {
        content.ints.push(numbers.marker_like());
        #[expect(
            clippy::cast_precision_loss,
            reason = "Go's float64 conversion, as the payload is built"
        )]
        let float = numbers.marker_like() as f64 / (1 + numbers.below(1000)) as f64;
        content.floats.push(float);
        content.strings.push(numbers.marker_like().to_string());
    }
    content
}

/// Checks that `stored` holds `written` with each reference replaced by the
/// sequence of the position it named. Go: `requireRandomReferencesReadBack`.
fn check_read_back(written: &RandomContent, stored: &str, seqs: &[Seq], context: &str) {
    let read: RandomRead = serde_json::from_str(stored).expect("random content");
    same(&read.ints, &written.ints, context);
    same(&read.strings, &written.strings, context);
    let floats: Vec<f64> = read
        .floats
        .iter()
        .map(|float| float.get().parse().expect("a float"))
        .collect();
    same(&floats, &written.floats, context);
    let named =
        |reference: &EventSeqRef| seqs[usize::try_from(reference.get()).expect("a position")];
    let refs: Vec<Option<Seq>> = read.refs.iter().map(|reference| reference.seq()).collect();
    let wanted: Vec<Option<Seq>> = written
        .refs
        .iter()
        .map(|reference| Some(named(reference)))
        .collect();
    same(&refs, &wanted, context);
    let nested: BTreeMap<&String, Option<Seq>> = read
        .nested
        .iter()
        .map(|(key, reference)| (key, reference.seq()))
        .collect();
    let wanted: BTreeMap<&String, Option<Seq>> = written
        .nested
        .iter()
        .map(|(key, reference)| (key, Some(named(reference))))
        .collect();
    same(&nested, &wanted, context);
}

/// A seed from the system clock, as Go's `seededRandom`.
pub(super) fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_nanos() % u128::from(u64::MAX)).expect("fits")
        })
}

/// Go's random case, with the store's own markers: the seed, in every
/// failure message, repeats the payloads but not the markers.
pub(crate) async fn random_batch<F: StoreFactory>(factory: &F) {
    let name = "Given a long batch of random payloads with random references when appended with random markers then nothing is refused and every reference reads back";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let seed = clock_seed();
        let mut numbers = Numbers(seed);
        let contents: Vec<RandomContent> = (0..BATCH_SIZE)
            .map(|position| random_content(&mut numbers, position))
            .collect();
        let batch: EventBatch = contents
            .iter()
            .map(|content| {
                EventParams::new("item", "random", content.clone())
                    .with_owner("seqref")
                    .with_namespace("seqref")
            })
            .collect();

        let seqs = gotoes::EventStore::add_event_batch(&store, batch)
            .await
            .unwrap_or_else(|error| panic!("seed {seed}: {error}"));

        same(&seqs.len(), &BATCH_SIZE, &format!("seed {seed}"));
        for (position, written) in contents.iter().enumerate() {
            let stored = gotoes::EventStore::event_by_seq(&store, seqs[position])
                .await
                .unwrap_or_else(|error| panic!("seed {seed}, event {position}: {error}"));
            check_read_back(
                written,
                stored.data.get(),
                &seqs,
                &format!("seed {seed}, event {position}"),
            );
        }
    })
    .await;
}
