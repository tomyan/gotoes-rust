//! The JSON of a rollup: Go's field names, `through_sequence` 0 for no
//! sequence, and the refusals of absent and `null` fields
//! (`projection/rollup.go` at d9c89c7).

use std::num::NonZeroU32;

use gotoes::{Payload, Seq};
use serde::{Deserialize, Serialize};

use super::{Rollup, RollupState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Lowest(Option<u64>);

impl RollupState for Lowest {
    const ROLLUP_SCHEMA_TYPE: &'static str = "lowest_quote_rollup_v1";
}

fn rollup(through: Option<i64>, state: Option<u64>) -> Rollup<Lowest> {
    Rollup {
        projection: "lowest_quote".to_owned(),
        version: NonZeroU32::new(2).expect("a version"),
        through_seq: through.map(|value| Seq::try_from(value).expect("a sequence")),
        state: Lowest(state),
    }
}

#[test]
fn the_json_has_gos_field_names_in_gos_order() {
    let json = serde_json::to_string(&rollup(Some(9), Some(1150))).expect("encoded");
    assert_eq!(
        json,
        r#"{"projection":"lowest_quote","version":2,"through_sequence":9,"state":1150}"#
    );
    let decoded: Rollup<Lowest> = serde_json::from_str(&json).expect("decoded");
    assert_eq!(decoded, rollup(Some(9), Some(1150)));
}

#[test]
fn no_sequence_is_written_and_read_as_zero() {
    let json = serde_json::to_string(&rollup(None, None)).expect("encoded");
    assert_eq!(
        json,
        r#"{"projection":"lowest_quote","version":2,"through_sequence":0,"state":null}"#
    );
    let decoded: Rollup<Lowest> = serde_json::from_str(&json).expect("decoded");
    assert_eq!(decoded, rollup(None, None));
}

#[test]
fn a_state_whose_json_is_null_is_read_back() {
    let decoded: Rollup<Option<u64>> =
        serde_json::from_str(r#"{"projection":"p","version":1,"through_sequence":0,"state":null}"#)
            .expect("decoded");
    assert_eq!(decoded.state, None);
}

#[test]
fn absent_and_null_fields_and_bad_values_are_refused() {
    let refused = [
        r#"{"version":1,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":1,"state":null}"#,
        r#"{"projection":"p","version":1,"through_sequence":1}"#,
        r#"{"projection":null,"version":1,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":null,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":1,"through_sequence":null,"state":null}"#,
        r#"{"projection":"p","version":0,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":-1,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":4294967296,"through_sequence":1,"state":null}"#,
        r#"{"projection":"p","version":1,"through_sequence":-1,"state":null}"#,
    ];
    for json in refused {
        assert!(
            serde_json::from_str::<Rollup<Option<u64>>>(json).is_err(),
            "{json}"
        );
    }
}

#[test]
fn the_extremes_are_read() {
    let decoded: Rollup<Option<u64>> = serde_json::from_str(
        r#"{"projection":"p","version":4294967295,"through_sequence":9223372036854775807,"state":7}"#,
    )
    .expect("decoded");
    assert_eq!(decoded.version.get(), u32::MAX);
    assert_eq!(decoded.through_seq.map(Seq::get), Some(i64::MAX));
    let one: Rollup<Option<u64>> =
        serde_json::from_str(r#"{"projection":"p","version":1,"through_sequence":1,"state":7}"#)
            .expect("decoded");
    assert_eq!(one.through_seq.map(Seq::get), Some(1));
}

#[test]
fn the_payload_schema_type_is_the_states() {
    assert_eq!(
        <Rollup<Lowest> as Payload>::SCHEMA_TYPE,
        "lowest_quote_rollup_v1"
    );
}

/// Go's decoder refuses an array for a struct, as the workspace does.
#[test]
fn an_array_of_the_fields_is_refused() {
    let refused = serde_json::from_str::<Rollup<u32>>(r#"["p",1,0,3]"#);
    assert!(refused.is_err());
}

/// `Rollup::deserialize` named on the type, not through `serde_json`'s
/// functions, refuses an array too: the type has no inherent `deserialize`
/// that would skip the check.
#[test]
fn deserialize_named_on_the_type_refuses_an_array() {
    let mut array = serde_json::Deserializer::from_str(r#"["p",1,0,3]"#);
    assert!(Rollup::<u32>::deserialize(&mut array).is_err());
    let mut object = serde_json::Deserializer::from_str(
        r#"{"projection":"p","version":1,"through_sequence":0,"state":3}"#,
    );
    assert_eq!(
        Rollup::<u32>::deserialize(&mut object)
            .map(|rollup| rollup.state)
            .ok(),
        Some(3)
    );
}

/// A field the rollup does not have is ignored, as Go's decoder ignores
/// it (`MAPPING.md`, Area A). Asked for by the confirm of the second
/// adversary round of slice D1 (`reviews/D1/adversary.md`, survivor C-8):
/// `deny_unknown_fields` on the rollup's decoder passed every other test.
#[test]
fn a_field_the_rollup_does_not_have_is_ignored() {
    let decoded = serde_json::from_str::<Rollup<u32>>(
        r#"{"projection":"p","version":1,"through_sequence":0,"state":3,"extra":1}"#,
    )
    .expect("decoded");
    assert_eq!(decoded.state, 3);
}
