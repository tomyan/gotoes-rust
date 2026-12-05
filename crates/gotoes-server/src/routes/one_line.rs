//! JSON text on one line, for the lines of a historical query (section 6)
//! and the `data` of a stream frame (section 7).

/// `json` with each line feed and carriage return written as a space. In
/// JSON text those two bytes can stand only as white space between tokens
/// (inside a string they are escaped), so the value is unchanged (E5: the
/// same value, not the same bytes).
pub(super) fn one_line(mut json: Vec<u8>) -> Vec<u8> {
    for byte in &mut json {
        if matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
    json
}
