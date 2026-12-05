//! The text and source of each failure to draw a marker: `DrawMarkerError`
//! and `RandomSourceError`.

use std::error::Error;

use super::super::DrawMarkerError;
use super::super::draw_error::RandomSourceError;

#[test]
fn given_each_failure_of_a_marker_source_then_its_text_is_gos() {
    let unsupported = getrandom::Error::UNSUPPORTED;
    let cases = [
        (
            DrawMarkerError::RandomSource(RandomSourceError::new(unsupported)),
            format!("draw a sequence reference marker: {unsupported}"),
        ),
        (
            DrawMarkerError::MarkerOutOfRange(-3),
            "sequence reference marker -3 is outside [1000000000000000, 9007199254740991]"
                .to_owned(),
        ),
        (
            DrawMarkerError::MarkerSourceRepeats,
            "the sequence reference marker source returned a marker already in use 8 times in a row"
                .to_owned(),
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text, "{error:?}");
    }
    let random = RandomSourceError::new(unsupported);
    assert_eq!(random.to_string(), unsupported.to_string());
    assert!(Error::source(&random).is_none());
}
