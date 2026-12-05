//! SHA-256 against the digests of FIPS 180-4's examples and of messages
//! whose lengths sit on each side of the padding's boundaries. The
//! expected digests are those `sha256sum` (GNU coreutils) prints.

use std::fmt::Write;

use super::sha256;

fn hex(digest: [u8; 32]) -> String {
    digest.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("written to a string");
        text
    })
}

#[test]
fn digests_of_the_fips_examples() {
    let cases: [(&[u8], &str); 3] = [
        (
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
    ];
    for (message, expected) in cases {
        assert_eq!(hex(sha256(message)), expected, "message {message:?}");
    }
}

#[test]
fn digest_of_a_million_letters() {
    let message = vec![b'a'; 1_000_000];
    assert_eq!(
        hex(sha256(&message)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

/// Messages of the letter `q`, by length, and their digests.
const PADDING_CASES: [(usize, &str); 9] = [
    (
        3,
        "a95bc16631ae2b6fadb455ee018da0adc2703e56d89e3eed074ce56d2f7b1b6a",
    ),
    (
        55,
        "85528b5baff5639cb8e7daca79d085ac29ac0978e873ed7527158616b2b6c379",
    ),
    (
        56,
        "f8ce2f8d6990c639668fe404262f35ed72d8bb145ad6bae786af7284447386df",
    ),
    (
        63,
        "9b49777003a4143d8c3f4d3002eb631c6bda8b030a3ccc87f8a21d5f61c89e87",
    ),
    (
        64,
        "ee8e658590c9a5e119400a774415a01db104de1ee6e2c29ec69aa73ef46544d2",
    ),
    (
        65,
        "2b6c3f7f12b1b12fc5409626dc4e5302d8d37082cbeddea7755eac43aba039c8",
    ),
    (
        119,
        "c8bc8a6e9626586bb888ad131d44ed2bd37fc608e902904ade3c566c4208e6ca",
    ),
    (
        120,
        "77a2d49d72a11e41678c51f8f0cb67f5cb570f30370c3aeffe266a0d1ee43209",
    ),
    (
        128,
        "652713bcb795a6978fa84aa8d071d13e9ee581a8e716e8ab18daa49d1e920360",
    ),
];

#[test]
fn digests_around_the_padding_boundaries() {
    for (length, expected) in PADDING_CASES {
        let message = vec![b'q'; length];
        assert_eq!(hex(sha256(&message)), expected, "{length} bytes");
    }
}
