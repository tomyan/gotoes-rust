//! The texts and sources of an erasure's errors that need no database.

use std::error::Error as _;

use super::{EraseError, EraseFailure};
use crate::persisted_watermark::WatermarkLoadError;

fn refused_connection() -> WatermarkLoadError {
    WatermarkLoadError::Connection {
        source: Box::new(std::io::Error::other("connection refused")),
    }
}

// Go: `erasureOverdue` returns a failed load of the persisted watermark
// unwrapped, so its text and the chain under it are the load's own;
// `eraseExpiredRun` wraps it with `erase expired events: %w`, whose source
// is the load.
#[test]
fn given_a_failed_watermark_load_then_the_text_and_source_are_gos_with_and_without_context() {
    let unwrapped = EraseError::new(EraseFailure::Watermark {
        context: None,
        source: refused_connection(),
    });
    let wrapped = EraseError::new(EraseFailure::Watermark {
        context: Some("erase expired events"),
        source: refused_connection(),
    });

    let text = "load the persisted watermark: connection refused";
    assert_eq!(unwrapped.to_string(), text);
    let source = unwrapped.source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("connection refused"));
    assert_eq!(wrapped.to_string(), format!("erase expired events: {text}"));
    let source = wrapped.source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some(text));
}
