//! Splitting a body into lines as its bytes arrive.

use super::{LineTooLong, Lines, Next};

/// Every line `lines` gives after `pieces` arrive one by one.
fn split(mut lines: Lines, pieces: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for piece in pieces {
        lines.push(piece.as_bytes());
        while let Next::Line(line) = lines.next_line().expect("within the limit") {
            found.push(String::from_utf8(line).expect("UTF-8"));
        }
    }
    found
}

#[test]
fn given_line_feeds_then_each_ends_a_line_wherever_the_pieces_split() {
    let lines = Lines::at_line_feeds(100);
    assert_eq!(
        split(lines, &["{\"a\":1}\n{\"b\"", ":2}\n", "\n", "{\"c\":3}"]),
        ["{\"a\":1}", "{\"b\":2}", ""]
    );
}

#[test]
fn given_carriage_returns_then_only_the_any_line_end_form_splits_at_them() {
    assert_eq!(split(Lines::at_line_feeds(100), &["a\rb\n"]), ["a\rb"]);
    assert_eq!(
        split(
            Lines::at_any_line_end(100),
            &["a\rb\r\nc\n\nd\r", "\ne\r", "f\r"]
        ),
        ["a", "b", "c", "", "d", "e"]
    );
}

#[test]
fn given_bytes_left_at_the_end_then_they_are_the_last_line() {
    let mut lines = Lines::at_any_line_end(100);
    lines.push(b"data: {}\r");
    assert_eq!(lines.next_line(), Ok(Next::More));
    lines.end();
    assert_eq!(lines.next_line(), Ok(Next::Line(b"data: {}".to_vec())));
    assert_eq!(lines.next_line(), Ok(Next::More));
    lines.end();
    assert_eq!(lines.next_line(), Ok(Next::More));

    let mut lines = Lines::at_line_feeds(100);
    lines.push(b"x\r");
    assert_eq!(lines.next_line(), Ok(Next::More));
    lines.end();
    assert_eq!(lines.next_line(), Ok(Next::Line(b"x\r".to_vec())));
}

#[test]
fn given_a_line_at_the_limit_then_it_is_read_and_one_byte_more_is_too_long() {
    let mut lines = Lines::at_line_feeds(3);
    lines.push(b"abc\nabcd\n");
    assert_eq!(lines.next_line(), Ok(Next::Line(b"abc".to_vec())));
    assert_eq!(lines.next_line(), Err(LineTooLong));

    let mut lines = Lines::at_line_feeds(3);
    lines.push(b"abc");
    assert_eq!(lines.next_line(), Ok(Next::More));
    lines.push(b"d");
    assert_eq!(lines.next_line(), Err(LineTooLong));
}
