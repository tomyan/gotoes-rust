//! The rollup ID against the IDs Go's `RollupID` (`projection/writer.go`
//! at d9c89c7) gives for the same values. The expected IDs were printed by
//! a Go 1.24 program holding a copy of `RollupID`.

use std::num::NonZeroU32;

use gotoes::Seq;

use super::rollup_id;

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

fn version(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a version")
}

#[test]
fn ids_are_gos() {
    let cases = [
        (
            ("counter_projection", 1, "scope-a", Some(seq(2))),
            "rollup-cd030c543fb3f79c13d616f8fccc4c3512cde094e2770ba635e26b5e6f28e591",
        ),
        (
            ("counter_projection", 1, "scope-a", None),
            "rollup-30ebc71aeed469361d129e1eb21444a09cca19f9293cea93eac76055efd2c2dc",
        ),
        (
            ("quotes_by_carrier", 3, "team:demo", Some(seq(i64::MAX))),
            "rollup-f445a7c9bb119633e74790dd7b96ac874949bb9b11a2fa620f7862faf1dddd07",
        ),
        (
            ("", 1, "", Some(seq(1))),
            "rollup-a6b3d624d56259300f2f1d6a562eac04736ea69e02313acfa54f8e75b2046f35",
        ),
    ];
    for ((projection, number, owner, through), expected) in cases {
        assert_eq!(
            rollup_id(projection, version(number), owner, through),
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
        rollup_id("a<b>&c", version(u32::MAX), owner, Some(seq(7))),
        "rollup-2b6c196d3161126b202368287d04075947ac8da91115b4a1e6daabb9b47dc1ec"
    );
}
