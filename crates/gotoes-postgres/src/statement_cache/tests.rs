//! The order of last use and the bound, without a database. The tests that
//! prepare statements are in `crate::database_tests::statement_cache_tests`.

use std::sync::PoisonError;

use tokio_postgres::types::Type;

use super::{AppendStatementCache, MAX_PREPARED_APPEND_SHAPES, Shape};

const TEXT: [Type; 1] = [Type::TEXT];

fn shape_name(number: usize) -> String {
    format!("shape-{number}")
}

/// The texts the cache holds, the least recently used first.
fn texts(cache: &AppendStatementCache) -> Vec<String> {
    let shapes = cache.shapes.lock().unwrap_or_else(PoisonError::into_inner);
    shapes.iter().map(|shape| shape.text.clone()).collect()
}

/// A cache holding `shape-0` to `shape-31`, used in that order.
fn full_cache() -> AppendStatementCache {
    let cache = AppendStatementCache::default();
    for number in 0..MAX_PREPARED_APPEND_SHAPES {
        assert_eq!(cache.record_use(&shape_name(number), &TEXT), None);
    }
    cache
}

// Go: maxPreparedAppendShapes.
#[test]
fn given_the_bound_then_it_is_gos_32() {
    assert_eq!(MAX_PREPARED_APPEND_SHAPES, 32);
}

// Go: TestAppendStatementCache_GivenAShapeSeenBefore_WhenAsked_ThenItIsNotPreparedAgain,
// for the cache's part: a shape used again is held once.
#[test]
fn given_a_shape_used_before_when_used_again_then_it_is_held_once_and_nothing_is_evicted() {
    // Given
    let cache = AppendStatementCache::default();
    assert_eq!(cache.record_use("shape-a", &TEXT), None);

    // When
    let evicted = cache.record_use("shape-a", &TEXT);

    // Then
    assert_eq!(evicted, None);
    assert_eq!(texts(&cache), ["shape-a"]);
}

// Go: TestAppendStatementCache_GivenMaxShapesCached_WhenANewShapeIsAsked_ThenItIsNotPreparedAndTheCacheStaysAtTheBound,
// under founder decision 2: the new shape is kept and the least recently
// used is evicted; the cache stays at the bound.
#[test]
fn given_the_bound_reached_when_a_new_shape_is_used_then_the_least_recently_used_is_evicted() {
    // Given
    let cache = full_cache();

    // When
    let evicted = cache.record_use("one shape too many", &TEXT);

    // Then
    assert_eq!(
        evicted,
        Some(Shape {
            text: "shape-0".to_owned(),
            types: TEXT.to_vec(),
        })
    );
    let held = texts(&cache);
    assert_eq!(held.len(), MAX_PREPARED_APPEND_SHAPES);
    assert_eq!(held.first().map(String::as_str), Some("shape-1"));
    assert_eq!(held.last().map(String::as_str), Some("one shape too many"));
    let evicted_again = cache.record_use("shape-0", &TEXT);
    assert_eq!(
        evicted_again.map(|shape| shape.text),
        Some("shape-1".to_owned()),
        "the evicted shape comes back as a new one"
    );
}

// No Go test: Go's cache never reorders. Under founder decision 2 a shape
// used again becomes the most recently used, so it outlives shapes used
// after it the first time.
#[test]
fn given_the_bound_reached_when_the_oldest_shape_is_used_again_then_the_next_oldest_is_evicted() {
    // Given
    let cache = full_cache();
    assert_eq!(cache.record_use("shape-0", &TEXT), None);

    // When
    let evicted = cache.record_use("one shape too many", &TEXT);

    // Then
    assert_eq!(evicted.map(|shape| shape.text), Some("shape-1".to_owned()));
    let held = texts(&cache);
    assert!(held.contains(&"shape-0".to_owned()));
    assert_eq!(held.len(), MAX_PREPARED_APPEND_SHAPES);
}

// No Go test: a connection keeps a statement under its text and its
// parameter types, so the same text with other types is another shape.
#[test]
fn given_one_text_with_other_types_then_it_is_another_shape() {
    // Given
    let cache = AppendStatementCache::default();
    assert_eq!(cache.record_use("shape-a", &TEXT), None);

    // When
    let evicted = cache.record_use("shape-a", &[Type::TEXT, Type::TEXT]);

    // Then
    assert_eq!(evicted, None);
    assert_eq!(texts(&cache), ["shape-a", "shape-a"]);
    let shapes = cache.shapes.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(shapes[1].types, [Type::TEXT, Type::TEXT]);
}

// No Go test: Go's cache never reorders. A shape used again from the middle
// of the order moves to the end and the others keep their order, so the
// next evictions take the oldest in turn and pass over it.
#[test]
fn given_a_shape_in_the_middle_used_again_then_the_others_are_evicted_oldest_first() {
    // Given
    let cache = full_cache();
    assert_eq!(cache.record_use(&shape_name(5), &TEXT), None);

    // When
    let evicted: Vec<String> = (0..6)
        .filter_map(|number| cache.record_use(&format!("new-{number}"), &TEXT))
        .map(|shape| shape.text)
        .collect();

    // Then
    let expected: Vec<String> = [0, 1, 2, 3, 4, 6].into_iter().map(shape_name).collect();
    assert_eq!(evicted, expected);
}
