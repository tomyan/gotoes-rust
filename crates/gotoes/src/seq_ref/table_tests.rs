//! `find_seq_ref_markers` and `patch_seq_ref_markers` against Go.
//! `golden/seq_ref.json` records what Go's `FindSeqRefMarkers` and
//! `PatchSeqRefMarkers` return for each input, and `golden/gen/main.go`
//! describes its layout. Bytes are carried as text with one character for
//! each byte, the character whose code point is the byte's value.

use serde::Deserialize;

use super::patch::patch;
use super::{
    MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefMarker, find_seq_ref_markers,
    patch_seq_ref_markers,
};
use crate::Seq;

const GOLDEN: &str = include_str!("../../../../golden/seq_ref.json");

#[derive(Deserialize)]
struct Table {
    constants: Constants,
    find: Vec<FindCase>,
    edges: Edges,
    negative_edges: Edges,
    patch: Vec<PatchCase>,
    held: Held,
}

#[derive(Deserialize)]
struct Constants {
    min: i64,
    max: i64,
}

#[derive(Deserialize)]
struct FindCase {
    name: String,
    data: String,
    /// Marker and batch position.
    markers: Vec<(i64, usize)>,
    /// Marker, batch position, start and end; `null` when Go refuses.
    located: Option<Vec<(i64, usize, usize, usize)>>,
    error: String,
}

#[derive(Deserialize)]
struct Edges {
    marker: i64,
    batch_index: usize,
    prefix: String,
    suffix: String,
    /// The byte, Go's answer with it before the marker, and with it after.
    bytes: Vec<(String, String, String)>,
}

#[derive(Deserialize)]
struct PatchCase {
    name: String,
    data: String,
    markers: Vec<(i64, usize, usize, usize)>,
    seqs: Vec<i64>,
    patched: Option<String>,
    error: String,
}

#[derive(Deserialize)]
struct Held {
    marker: i64,
    batch_index: usize,
    /// The byte and the error Go returns for a span holding it.
    bytes: Vec<(String, String)>,
}

fn table() -> Table {
    let table: Table = serde_json::from_str(GOLDEN).expect("golden/seq_ref.json decodes");
    assert_eq!(table.find.len(), 82, "the find cases");
    assert_eq!(table.patch.len(), 79, "the patch cases");
    assert_eq!(table.edges.bytes.len(), 256, "every byte value");
    assert_eq!(table.negative_edges.bytes.len(), 256, "every byte value");
    assert_eq!(table.held.bytes.len(), 256, "every byte value");
    table
}

/// The bytes a text of the table stands for.
fn bytes(text: &str) -> Vec<u8> {
    text.chars()
        .map(|character| u8::try_from(u32::from(character)).expect("one byte for each character"))
        .collect()
}

fn located((marker, batch_index, start, end): (i64, usize, usize, usize)) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index,
        start,
        end,
    }
}

/// What `find_seq_ref_markers` returns, as the table records it.
fn find(data: &[u8], markers: &[SeqRefMarker]) -> (Option<Vec<SeqRefMarker>>, String) {
    match find_seq_ref_markers(data, markers) {
        Ok(found) => (Some(found), String::new()),
        Err(error) => (None, error.to_string()),
    }
}

#[test]
fn given_the_range_then_it_is_gos() {
    let table = table();
    assert_eq!(MIN_SEQ_REF_MARKER, table.constants.min);
    assert_eq!(MAX_SEQ_REF_MARKER, table.constants.max);
}

#[test]
fn given_each_find_case_when_found_then_the_result_is_gos() {
    let table = table();
    let mut refused = 0;
    for case in &table.find {
        let markers: Vec<SeqRefMarker> = case
            .markers
            .iter()
            .map(|&(marker, batch_index)| located((marker, batch_index, 0, 0)))
            .collect();
        let expected = case
            .located
            .as_ref()
            .map(|all| all.iter().copied().map(located).collect::<Vec<_>>());
        refused += usize::from(expected.is_none());
        assert_eq!(expected.is_none(), !case.error.is_empty(), "{}", case.name);

        let result = find(&bytes(&case.data), &markers);

        assert_eq!(result, (expected, case.error.clone()), "{}", case.name);
    }
    assert_eq!(refused, 47, "the cases Go refuses");
}

/// Puts each byte value directly before the marker and directly after it,
/// and compares the result with Go's.
fn assert_edges_are_gos(edges: &Edges) {
    let marker = located((edges.marker, edges.batch_index, 0, 0));
    let digits = edges.marker.to_string();
    let (prefix, suffix) = (bytes(&edges.prefix), bytes(&edges.suffix));
    let mut refused = Vec::new();
    for (value, (byte, before, after)) in edges.bytes.iter().enumerate() {
        let byte = bytes(byte);
        assert_eq!(byte, [u8::try_from(value).expect("256 rows")]);
        let with_before = [&prefix[..], &byte, digits.as_bytes(), &suffix].concat();
        let with_after = [&prefix[..], digits.as_bytes(), &byte, &suffix].concat();

        let (_, error_before) = find(&with_before, &[marker]);
        let (_, error_after) = find(&with_after, &[marker]);

        assert_eq!(&error_before, before, "byte {value} before the marker");
        assert_eq!(&error_after, after, "byte {value} after the marker");
        if !before.is_empty() {
            refused.push(byte[0]);
        }
    }
    assert_eq!(refused, b"+-.0123456789Ee", "the bytes Go refuses");
}

#[test]
fn given_each_byte_before_or_after_the_marker_when_found_then_the_result_is_gos() {
    let table = table();
    assert_eq!(table.edges.marker, 1_234_567_890_123_456);
    assert_edges_are_gos(&table.edges);
}

#[test]
fn given_each_byte_before_or_after_a_negative_marker_when_found_then_the_result_is_gos() {
    let table = table();
    assert_eq!(table.negative_edges.marker, -1_234_567_890_123_456);
    assert_edges_are_gos(&table.negative_edges);
}

/// A patch's result as the table writes it: the bytes, or the refusal's
/// text.
fn outcome(
    result: Result<std::borrow::Cow<'_, [u8]>, crate::SeqRefError>,
) -> (Option<Vec<u8>>, String) {
    match result {
        Ok(patched) => (Some(patched.into_owned()), String::new()),
        Err(error) => (None, error.to_string()),
    }
}

#[test]
fn given_each_patch_case_when_patched_then_the_result_is_gos() {
    let table = table();
    let mut refused = 0;
    let mut with_seqs = 0;
    for case in &table.patch {
        let markers: Vec<SeqRefMarker> = case.markers.iter().copied().map(located).collect();
        let data = bytes(&case.data);
        let expected = case.patched.as_deref().map(bytes);
        refused += usize::from(expected.is_none());
        assert_eq!(expected.is_none(), !case.error.is_empty(), "{}", case.name);

        // Every case through the patch the public functions share, which
        // writes any i64; a case whose sequences are all 1 or more also
        // through `patch_seq_ref_markers`.
        let result = outcome(patch(&data, &markers, &case.seqs));
        assert_eq!(result, (expected, case.error.clone()), "{}", case.name);

        let as_seqs: Result<Vec<Seq>, _> = case.seqs.iter().copied().map(Seq::try_from).collect();
        if let Ok(seqs) = as_seqs {
            with_seqs += 1;
            let public = outcome(patch_seq_ref_markers(&data, &markers, &seqs));
            assert_eq!(public, result, "{}", case.name);
        }
    }
    assert_eq!(refused, 54, "the cases Go refuses");
    assert_eq!(with_seqs, 76, "the cases whose sequences are all 1 or more");
}

#[test]
fn given_each_byte_in_a_span_when_patched_then_the_refusal_quotes_it_as_go_does() {
    let table = table();
    let held = &table.held;
    let marker = located((held.marker, held.batch_index, 0, 1));
    for (value, (byte, error)) in held.bytes.iter().enumerate() {
        let data = bytes(byte);
        assert_eq!(data, [u8::try_from(value).expect("256 rows")]);

        let seqs: Vec<Seq> = (1..=5)
            .map(|seq| Seq::try_from(seq).expect("a sequence"))
            .collect();
        let refusal = patch_seq_ref_markers(&data, &[marker], &seqs)
            .expect_err("one byte is not the marker")
            .to_string();

        assert_eq!(&refusal, error, "byte {value}");
    }
}
