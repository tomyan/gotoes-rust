//! Tests of the default owner and its refusal.

use gotoes::{StoreError, StoreErrorKind};

use super::{DefaultOwner, EmptyOwner};

// Go: TestConstructors_ValidateInputOnce (validate_test.go), the cases
// "NewWithOwner accepts an owner" and "NewWithOwner refuses an empty
// owner"; and Go's default owner, `default`.
#[test]
fn given_an_owner_or_none_when_made_then_any_text_but_the_empty_string_is_accepted() {
    let accepted = ["tenant-1", " ", "parcel co"].map(DefaultOwner::try_from);
    let parsed = ["tenant-1", " ", " parcel co "].map(str::parse::<DefaultOwner>);
    let refused = [
        DefaultOwner::try_from("").err(),
        DefaultOwner::try_from(String::new()).err(),
        "".parse::<DefaultOwner>().err(),
    ];

    let texts = accepted.map(|owner| owner.expect("accepted").to_string());
    assert_eq!(texts, ["tenant-1", " ", "parcel co"]);
    let parsed = parsed.map(|owner| owner.expect("accepted").as_ref().to_owned());
    assert_eq!(parsed, ["tenant-1", " ", " parcel co "]);
    assert_eq!(refused, [Some(EmptyOwner); 3]);
    assert_eq!(DefaultOwner::default().as_str(), "default");
    assert_eq!(format!("{:>9}", DefaultOwner::default()), "  default");
}

// Go: validateConfig's text (validate.go). Go's error is untyped, so no
// sentinel matches it: kind Other.
#[test]
fn given_an_empty_owner_then_its_text_is_go_s_and_its_kind_other() {
    assert_eq!(EmptyOwner.to_string(), "postgresstore: owner is empty");
    assert_eq!(EmptyOwner.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&EmptyOwner).is_none());
}
