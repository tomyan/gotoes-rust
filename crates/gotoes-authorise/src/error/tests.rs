//! The text of each refusal is Go's, word for word. Each number is
//! different from every other in its message, so that two fields written
//! in each other's place change the text.

use std::error::Error;

use super::ReadFilterError;

fn assert_texts(cases: &[(ReadFilterError, &str)]) {
    for (error, text) in cases {
        assert_eq!(error.to_string(), *text, "{error:?}");
    }
}

#[test]
fn given_each_refusal_of_a_grant_then_its_text_is_the_go_message() {
    assert_texts(&[
        (
            ReadFilterError::EmptyGrant,
            "read grant must contain at least one filter",
        ),
        (
            ReadFilterError::GrantBranchLimit {
                branches: 65,
                limit: 64,
            },
            "read grant has 65 branches; limit is 64",
        ),
        (
            ReadFilterError::GrantFilterWithoutOwner { branch: 3 },
            "read grant filter 3 must contain at least one concrete owner",
        ),
        (
            ReadFilterError::GrantFilterNonConcreteOwner { branch: 4 },
            "read grant filter 4 contains a non-concrete owner",
        ),
        (
            ReadFilterError::SelectorLimit {
                source: "read grant",
                branch: 2,
                selector: "aggregate IDs",
                values: 101,
                limit: 100,
            },
            "read grant filter 2 aggregate IDs has 101 values; limit is 100",
        ),
    ]);
}

#[test]
fn given_each_refusal_of_a_client_or_an_intersection_then_its_text_is_the_go_message() {
    assert_texts(&[
        (
            ReadFilterError::ClientBranchLimit {
                branches: 70,
                limit: 64,
            },
            "client read has 70 branches; limit is 64",
        ),
        (
            ReadFilterError::ClientFilterWithOwners { branch: 5 },
            "client filter 5 must not contain owners",
        ),
        (
            ReadFilterError::SelectorLimit {
                source: "client",
                branch: 7,
                selector: "schema types",
                values: 150,
                limit: 100,
            },
            "client filter 7 schema types has 150 values; limit is 100",
        ),
        (
            ReadFilterError::IntersectionBranchLimit { limit: 64 },
            "read filter intersection exceeds the 64-branch limit",
        ),
        (
            ReadFilterError::EmptyIntersection,
            "read filter intersection is empty",
        ),
    ]);
}

#[test]
fn given_the_fields_of_a_refusal_then_the_text_holds_them_and_not_the_limits() {
    let error = ReadFilterError::SelectorLimit {
        source: "a source",
        branch: 11,
        selector: "a selector",
        values: 22,
        limit: 33,
    };
    assert_eq!(
        error.to_string(),
        "a source filter 11 a selector has 22 values; limit is 33"
    );
    let grant = ReadFilterError::GrantBranchLimit {
        branches: 8,
        limit: 9,
    };
    assert_eq!(grant.to_string(), "read grant has 8 branches; limit is 9");
    let client = ReadFilterError::ClientBranchLimit {
        branches: 6,
        limit: 7,
    };
    assert_eq!(client.to_string(), "client read has 6 branches; limit is 7");
    let intersection = ReadFilterError::IntersectionBranchLimit { limit: 5 };
    assert_eq!(
        intersection.to_string(),
        "read filter intersection exceeds the 5-branch limit"
    );
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_with_no_source() {
    let error = ReadFilterError::EmptyIntersection;
    let standard: &dyn Error = &error;
    assert!(standard.source().is_none());
    assert_eq!(standard.to_string(), "read filter intersection is empty");
}

// Go's `fmt` pads and cuts an error's text when a verb has a width or a
// precision (`%40.4v`). Rust's `Display` here writes the whole text whatever
// the width, the precision or the alignment: this pins that.
#[test]
fn given_a_width_and_a_precision_then_every_refusal_is_written_whole_and_unpadded() {
    let selector = ReadFilterError::SelectorLimit {
        source: "client",
        branch: 1,
        selector: "owners",
        values: 101,
        limit: 100,
    };
    let branches = (65, 64);
    let all = [
        ReadFilterError::EmptyGrant,
        ReadFilterError::GrantBranchLimit {
            branches: branches.0,
            limit: branches.1,
        },
        ReadFilterError::GrantFilterWithoutOwner { branch: 1 },
        ReadFilterError::GrantFilterNonConcreteOwner { branch: 1 },
        ReadFilterError::ClientBranchLimit {
            branches: branches.0,
            limit: branches.1,
        },
        ReadFilterError::ClientFilterWithOwners { branch: 1 },
        selector,
        ReadFilterError::IntersectionBranchLimit { limit: 64 },
        ReadFilterError::EmptyIntersection,
    ];
    for error in all {
        let text = error.to_string();
        assert!(text.len() > 20 && text.len() < 80, "{text}");
        assert_eq!(format!("{error:>80.3}"), text);
        assert_eq!(format!("{error:<80}"), text);
        assert_eq!(format!("{error:.3}"), text);
    }
}
