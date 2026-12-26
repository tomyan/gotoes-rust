//! A long batch of random content around random references. Go: the case
//! "Given a long batch of random payloads with random references when
//! appended with random markers then nothing is refused and every reference
//! reads back" of `RunSeqRefEncodingContract`
//! (`internal/testutil/seq_ref_encoding_contract.go`, with the payload and
//! generator of `internal/testutil/seq_ref_random.go`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use gotoes::{EventParams, EventSeqRef, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, Payload, Seq};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::SqliteStore;
use crate::fixture_tests::Blocking;

/// Go's `randomSeqRefBatchSize`.
const BATCH_SIZE: usize = 200;

/// Go's `SeqRefRandom`: integers across the marker range, strings of
/// digits, and references in a list and in a map.
#[derive(Debug, Clone, Serialize)]
struct RandomContent {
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

/// `RandomContent` as read back, its floats as the JSON text stored, so
/// that they are compared exactly and not through a float parser.
#[derive(Deserialize)]
struct RandomRead {
    refs: Vec<EventSeqRef>,
    #[serde(rename = "Nested")]
    nested: BTreeMap<String, EventSeqRef>,
    ints: Vec<i64>,
    floats: Box<RawValue>,
    strings: Vec<String>,
}

/// A generator of numbers from a seed, so that a failure can be repeated:
/// `SplitMix64`.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `bound - 1`.
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn position_below(&mut self, bound: usize) -> usize {
        usize::try_from(self.below(u64::try_from(bound).expect("fits"))).expect("fits")
    }

    /// Go's marker draw: uniform over the production range.
    fn marker(&mut self) -> i64 {
        let span = u64::try_from(MAX_SEQ_REF_MARKER - MIN_SEQ_REF_MARKER + 1).expect("positive");
        MIN_SEQ_REF_MARKER + i64::try_from(self.below(span)).expect("fits")
    }

    /// Go's `randomMarkerLikeInt`: with equal chance, an integer in the
    /// marker range, one below 10^17, or any non-negative `i64`.
    fn marker_like(&mut self) -> i64 {
        match self.below(3) {
            0 => self.marker(),
            1 => i64::try_from(self.below(100_000_000_000_000_000)).expect("fits"),
            _ => i64::try_from(self.next() >> 1).expect("fits"),
        }
    }
}

/// Go's `randomSeqRefPayload`.
fn random_content(numbers: &mut Numbers, position: usize) -> RandomContent {
    let mut content = RandomContent {
        refs: Vec::new(),
        nested: BTreeMap::new(),
        ints: Vec::new(),
        floats: Vec::new(),
        strings: Vec::new(),
    };
    if position > 0 {
        for _ in 0..numbers.below(4) {
            content
                .refs
                .push(EventSeqRef::new(numbers.position_below(position)));
        }
        if numbers.below(2) == 0 {
            let reference = EventSeqRef::new(numbers.position_below(position));
            content.nested.insert("ref".to_owned(), reference);
        }
    }
    for _ in 0..numbers.below(20) {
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
    assert_eq!(read.ints, written.ints, "{context}");
    assert_eq!(read.strings, written.strings, "{context}");
    let floats = serde_json::to_string(&written.floats).expect("encodes");
    assert_eq!(read.floats.get(), floats, "{context}");
    let named =
        |reference: &EventSeqRef| seqs[usize::try_from(reference.get()).expect("a position")];
    let refs: Vec<Option<Seq>> = read.refs.iter().map(|reference| reference.seq()).collect();
    let wanted: Vec<Option<Seq>> = written
        .refs
        .iter()
        .map(|reference| Some(named(reference)))
        .collect();
    assert_eq!(refs, wanted, "{context}");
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
    assert_eq!(nested, wanted, "{context}");
}

#[test]
fn given_a_long_batch_of_random_content_and_references_with_random_markers_then_nothing_is_refused_and_every_reference_reads_back()
 {
    // Seeded from the clock, as Go's seededRandom is; the seed is in every
    // failure message.
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_nanos() % u128::from(u64::MAX)).expect("fits")
        });
    let markers = Arc::new(Mutex::new(Numbers(seed ^ 0x5EED)));
    let store = SqliteStore::with_parts(
        gotoes::SystemClock,
        Arc::new(move || Ok(markers.lock().expect("not poisoned").marker())),
    )
    .expect("a store opens");
    let mut numbers = Numbers(seed);
    let contents: Vec<RandomContent> = (0..BATCH_SIZE)
        .map(|position| random_content(&mut numbers, position))
        .collect();
    let batch: Vec<EventParams<RandomContent>> = contents
        .iter()
        .map(|content| {
            EventParams::new("item", "random", content.clone())
                .with_owner("seqref")
                .with_namespace("seqref")
        })
        .collect();

    let seqs = store
        .add_batch_now(batch)
        .unwrap_or_else(|error| panic!("seed {seed}: {error}"));

    assert_eq!(seqs.len(), BATCH_SIZE, "seed {seed}");
    for (position, written) in contents.iter().enumerate() {
        let stored = store.event_by_seq_now(seqs[position]).expect("stored");
        let context = format!("seed {seed}, event {position}");
        check_read_back(written, stored.data.get(), &seqs, &context);
    }
}
