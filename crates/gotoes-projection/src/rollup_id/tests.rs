//! The rollup ID against the IDs Go's `RollupID` (`projection/writer.go`
//! at d9c89c7) gives for the same values. The expected IDs of the first two
//! tests were printed by a Go 1.24 program holding a copy of `RollupID`;
//! those of the padding tests by a Go 1.24.7 program calling
//! `projection.RollupID` of the Go module at d9c89c7.

use std::num::NonZeroU32;

use gotoes::Seq;

use super::{identity, rollup_id};

fn version(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a version")
}

#[test]
fn ids_are_gos() {
    // The last value is Go's `throughSequence`; Go's 0 is `None`.
    let cases = [
        (
            ("counter_projection", 1, "scope-a", 2),
            "rollup-cd030c543fb3f79c13d616f8fccc4c3512cde094e2770ba635e26b5e6f28e591",
        ),
        (
            ("counter_projection", 1, "scope-a", 0),
            "rollup-30ebc71aeed469361d129e1eb21444a09cca19f9293cea93eac76055efd2c2dc",
        ),
        (
            ("quotes_by_carrier", 3, "team:demo", i64::MAX),
            "rollup-f445a7c9bb119633e74790dd7b96ac874949bb9b11a2fa620f7862faf1dddd07",
        ),
        (
            ("", 1, "", 1),
            "rollup-a6b3d624d56259300f2f1d6a562eac04736ea69e02313acfa54f8e75b2046f35",
        ),
    ];
    for ((projection, number, owner, through), expected) in cases {
        assert_eq!(
            rollup_id(
                projection,
                version(number),
                owner,
                Seq::try_from(through).ok()
            ),
            expected,
            "{projection:?} {number} {owner:?} {through:?}"
        );
    }
}

/// Go's encoder writes `<`, `>`, `&`, U+2028 and U+2029 in a string as a
/// backslash, `u` and four hexadecimal digits, which `serde_json` does not;
/// the ID is a digest of Go's bytes. Go writes DEL as it is, and the
/// other control characters here as `serde_json` does.
#[test]
fn ids_of_strings_go_escapes_are_gos() {
    let owner = "o\u{2028}\u{2029}\"\\\n\t\u{8}\u{c}\u{1}\u{7f} é";
    assert_eq!(
        rollup_id("a<b>&c", version(u32::MAX), owner, Seq::try_from(7).ok()),
        "rollup-2b6c196d3161126b202368287d04075947ac8da91115b4a1e6daabb9b47dc1ec"
    );
}

/// The owners of the padding tests are this text's first bytes.
const LONG_OWNER: &str = "carrier:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

/// The length in bytes of the identity of projection `q`, version 1,
/// owner `""` and sequence 9.
const SHORTEST: usize = 62;

/// SHA-256 pads its input with one byte, zeros and an eight-byte length to
/// a multiple of 64 bytes, so an input of 55 bytes takes one block and one
/// of 56 takes two, and so on every 64 bytes; at 64, 128 and 192 the input
/// fills whole blocks. An identity is at least 61 bytes, so 55 and 56
/// cannot be reached. Each case is the length of the identity, whose owner
/// is that many bytes of `LONG_OWNER` beyond `SHORTEST`, and Go's ID.
const PADDING_CASES: [(usize, &str); 13] = [
    (
        62,
        "rollup-4d1a01f843a6d34fe29678fe0bd2384812f3846c88f91f8b07bcbf0cb9cced93",
    ),
    (
        63,
        "rollup-7d83cd0bff48235a3b9ced758eb6b391456cdd59195d0e8d07c23a46e180b08b",
    ),
    (
        64,
        "rollup-f689bbaf03e60471e9f2222be5ed89547f9754832ae1ac96894fa63cbe1762cc",
    ),
    (
        65,
        "rollup-2dca15b61ca67d9bdb492bf1bdd08073e9f5f6fa9fa589c6a687fdfa569f4a88",
    ),
    (
        119,
        "rollup-7601b87dda7bc265a708022445c09dfe25068897596c719af57af7520f330789",
    ),
    (
        120,
        "rollup-4662d68f2dcc69bda25c0a165e25d7907d1288f662c0624165ba6d01c835f07d",
    ),
    (
        127,
        "rollup-c0cd89b9f4400c4207df6f9519afbdfdf06c19a6cb4e82e5db93c08392fb20ce",
    ),
    (
        128,
        "rollup-68dd103d178474d5c8a334486b3f72255a2c7f1630f8069611bf6a9d0bb21da4",
    ),
    (
        129,
        "rollup-0da1ae0731c8a746e588ef63e5ca3bdb62eff0f9cb36f25422347b59ecb21ec6",
    ),
    (
        183,
        "rollup-f3a55746df6c24763326392fa30b0983609270a2337df8f87dcb24f029c4cbc6",
    ),
    (
        184,
        "rollup-f73b2306368183ba856e788171bcc2fdf79824662d21cf6c076b00e5147c024d",
    ),
    (
        191,
        "rollup-855a75c07c1b855f664f1b4775294831b207a8fc7e8e60a2bd58bdfa4584406f",
    ),
    (
        192,
        "rollup-d970d3ed0ac1aca7e14134f5fb5d087e33b655cf9222b01a0cd7acdf972e01b3",
    ),
];

#[test]
fn ids_at_the_padding_boundaries_are_gos() {
    let through = Seq::try_from(9).ok();
    for (length, expected) in PADDING_CASES {
        let owner = &LONG_OWNER[..length - SHORTEST];
        assert_eq!(
            identity("q", version(1), owner, through).len(),
            length,
            "owner {owner:?}"
        );
        assert_eq!(
            rollup_id("q", version(1), owner, through),
            expected,
            "{length} bytes"
        );
    }
}

/// Identities at a padding boundary only once Go's escapes and UTF-8 are
/// counted: `é` is two bytes, `<` six once escaped, U+2028 three bytes and
/// six once escaped.
#[test]
fn ids_at_the_padding_boundaries_with_escapes_are_gos() {
    let cases = [
        (
            "é".to_owned(),
            64,
            "rollup-cc79f683822e0928f1f48ae57e434ffbc95268459ac746846f700487a0b7ddba",
        ),
        (
            "carrier:<<<<<<<<é".to_owned(),
            120,
            "rollup-26b8c5e94b1e3ed8f404231a4e5191f3920e8930bec123fe3bc64658b7ff821d",
        ),
        (
            format!("carrier:{}xxxx", "\u{2028}".repeat(9)),
            128,
            "rollup-5d2a075fde9cdb1ec9d74968823a584e362b61a1046a4a08a9e4b8a24574ab3a",
        ),
    ];
    let through = Seq::try_from(9).ok();
    for (owner, length, expected) in cases {
        assert_eq!(
            identity("q", version(1), &owner, through).len(),
            length,
            "owner {owner:?}"
        );
        assert_eq!(
            rollup_id("q", version(1), &owner, through),
            expected,
            "owner {owner:?}"
        );
    }
}
