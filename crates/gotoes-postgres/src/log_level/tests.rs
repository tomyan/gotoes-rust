//! The public log level's order and names.

use super::LogLevel;

// No Go test: `slog`'s level names and order, as Go's text handler writes
// them and `golden/postgres_reader_error.json` records them.
#[test]
fn given_the_levels_then_warn_is_below_error_and_they_display_as_slog_names_them() {
    assert!(LogLevel::Warn < LogLevel::Error);
    assert_eq!(LogLevel::Warn.to_string(), "WARN");
    assert_eq!(LogLevel::Error.to_string(), "ERROR");
    assert_eq!(format!("[{:>6}]", LogLevel::Warn), "[  WARN]");
}
