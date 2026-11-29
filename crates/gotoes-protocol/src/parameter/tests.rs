//! The `query` parameter: URL-encoding of the JSON text and its inverse.

use super::{decode_query_parameter, encode_query_parameter};
use crate::QueryDecodeError;

/// The characters RFC 3986 calls unreserved.
const UNRESERVED: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";

fn refused(value: &str) -> String {
    match decode_query_parameter(value) {
        Err(QueryDecodeError::InvalidRequest(message)) => message,
        other => panic!("{value:?} must be refused as an invalid request; got {other:?}"),
    }
}

#[test]
fn given_json_text_when_encoded_then_only_unreserved_characters_stay() {
    assert_eq!(
        encode_query_parameter(r#"{"options":{"latest_n":5}}"#),
        "%7B%22options%22%3A%7B%22latest_n%22%3A5%7D%7D"
    );
    assert_eq!(encode_query_parameter(UNRESERVED), UNRESERVED);
    assert_eq!(encode_query_parameter(""), "");
}

#[test]
fn given_each_ascii_character_when_encoded_then_it_is_itself_or_percent_and_two_upper_hex_digits() {
    for byte in 0..=127_u8 {
        let character = char::from(byte);
        let encoded = encode_query_parameter(&character.to_string());
        if UNRESERVED.contains(character) {
            assert_eq!(encoded, character.to_string());
        } else {
            assert_eq!(encoded, format!("%{byte:02X}"), "{character:?}");
        }
    }
}

#[test]
fn given_characters_a_query_string_gives_meaning_when_encoded_then_each_is_escaped() {
    assert_eq!(
        encode_query_parameter("a b+c&d=e%f#g?h/i\"j\n"),
        "a%20b%2Bc%26d%3De%25f%23g%3Fh%2Fi%22j%0A"
    );
}

#[test]
fn given_characters_outside_ascii_when_encoded_then_each_utf8_byte_is_escaped() {
    assert_eq!(encode_query_parameter("é"), "%C3%A9");
    assert_eq!(encode_query_parameter("引用"), "%E5%BC%95%E7%94%A8");
    assert_eq!(encode_query_parameter("🚚"), "%F0%9F%9A%9A");
}

#[test]
fn given_any_text_when_encoded_and_decoded_then_it_is_the_same_text() {
    let every_ascii: String = (0..=127_u8).map(char::from).collect();
    let texts = [
        "",
        r#"{"filters":[{"owners":["team:demo"]}],"options":{"from_now":true}}"#,
        "a b+c&d=e%f%%25",
        "quote é 引用 🚚 \u{0}\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}",
        every_ascii.as_str(),
        UNRESERVED,
    ];
    for text in texts {
        let encoded = encode_query_parameter(text);
        assert_eq!(decode_query_parameter(&encoded).as_deref(), Ok(text));
    }
}

#[test]
fn given_every_byte_as_an_escape_in_either_case_when_decoded_then_it_is_that_byte() {
    for byte in 0..=127_u8 {
        let expected = char::from(byte).to_string();
        for escape in [format!("%{byte:02X}"), format!("%{byte:02x}")] {
            assert_eq!(
                decode_query_parameter(&escape),
                Ok(expected.clone()),
                "{escape}"
            );
        }
    }
    assert_eq!(decode_query_parameter("%c3%A9"), Ok("é".to_owned()));
    assert_eq!(
        decode_query_parameter("%aB%Cd").ok(),
        None,
        "AB CD is not UTF-8"
    );
    assert_eq!(
        decode_query_parameter("%EF%BF%BD"),
        Ok("\u{fffd}".to_owned())
    );
}

#[test]
fn given_a_plus_when_decoded_then_it_is_a_space_and_an_escaped_plus_is_a_plus() {
    assert_eq!(decode_query_parameter("a+b"), Ok("a b".to_owned()));
    assert_eq!(decode_query_parameter("a%2Bb"), Ok("a+b".to_owned()));
    assert_eq!(decode_query_parameter("a%20b"), Ok("a b".to_owned()));
    assert_eq!(decode_query_parameter("+%2B+"), Ok(" + ".to_owned()));
}

#[test]
fn given_characters_that_need_no_escape_or_were_not_escaped_when_decoded_then_each_is_itself() {
    let raw = r#"{"options":{"latest_n":5}}"#;
    assert_eq!(decode_query_parameter(raw), Ok(raw.to_owned()));
    assert_eq!(decode_query_parameter("é&=#?/"), Ok("é&=#?/".to_owned()));
    assert_eq!(decode_query_parameter(""), Ok(String::new()));
}

#[test]
fn given_an_escape_next_to_other_text_when_decoded_then_what_follows_is_kept() {
    assert_eq!(decode_query_parameter("%7Bab%7D"), Ok("{ab}".to_owned()));
    assert_eq!(decode_query_parameter("%2525"), Ok("%25".to_owned()));
    assert_eq!(decode_query_parameter("%41%42C"), Ok("ABC".to_owned()));
    assert_eq!(decode_query_parameter("1%302"), Ok("102".to_owned()));
}

#[test]
fn given_a_percent_without_two_hex_digits_when_decoded_then_it_is_refused() {
    let escapes = [
        "%", "%4", "a%", "a%4", "%zz", "%4g", "%g4", "%%", "%%41", "% 41", "%+41", "%-1", "%4+",
        "%é", "%1é", "ab%7", "%0x41", "%x41", "%G0", "%0G", "%@A", "%A@", "%`a", "%a`", "%/0",
        "%0/", "%:0", "%0:",
    ];
    for value in escapes {
        assert_eq!(
            refused(value),
            "the query parameter has a % not followed by two hexadecimal digits",
            "{value:?}"
        );
    }
}

#[test]
fn given_bytes_that_are_not_utf8_when_decoded_then_it_is_refused() {
    for value in [
        "%FF",
        "%C3",
        "%C3%28",
        "a%80b",
        "%ED%A0%80",
        "%F8%88%80%80%80",
    ] {
        assert_eq!(
            refused(value),
            "the query parameter does not decode to UTF-8",
            "{value:?}"
        );
    }
}

#[test]
fn given_a_refused_parameter_then_its_kind_is_invalid_request() {
    let error = decode_query_parameter("%").expect_err("refused");
    assert_eq!(error.kind(), "invalid_request");
    assert_eq!(
        error.to_string(),
        "the query parameter has a % not followed by two hexadecimal digits"
    );
}
