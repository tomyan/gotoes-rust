//! The text of each refusal is Go's, word for word. Each number is
//! different from every other in its message, so that two fields written
//! in each other's place change the text.

use std::error::Error;

use super::{FilterSource, ReadFilterError, Selector};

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
            ReadFilterError::BranchLimit {
                from: FilterSource::Grant,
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
                from: FilterSource::Grant,
                branch: 2,
                selector: Selector::AggregateIds,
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
            ReadFilterError::BranchLimit {
                from: FilterSource::Client,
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
                from: FilterSource::Client,
                branch: 7,
                selector: Selector::SchemaTypes,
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
        from: FilterSource::Grant,
        branch: 11,
        selector: Selector::Owners,
        values: 22,
        limit: 33,
    };
    assert_eq!(
        error.to_string(),
        "read grant filter 11 owners has 22 values; limit is 33"
    );
    let grant = ReadFilterError::BranchLimit {
        from: FilterSource::Grant,
        branches: 8,
        limit: 9,
    };
    assert_eq!(grant.to_string(), "read grant has 8 branches; limit is 9");
    let client = ReadFilterError::BranchLimit {
        from: FilterSource::Client,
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

// Go: the words `validateSelectorCardinality` passes and writes,
// authorise/filters.go:28,47,60-66.
#[test]
fn given_each_list_and_selector_then_its_text_is_gos_word() {
    assert_eq!(FilterSource::Grant.to_string(), "read grant");
    assert_eq!(FilterSource::Client.to_string(), "client");
    assert_eq!(Selector::Owners.to_string(), "owners");
    assert_eq!(Selector::SchemaTypes.to_string(), "schema types");
    assert_eq!(Selector::AggregateIds.to_string(), "aggregate IDs");
}

#[test]
fn given_every_list_and_selector_then_the_selector_refusal_writes_both_words() {
    let lists = [
        (FilterSource::Grant, "read grant"),
        (FilterSource::Client, "client"),
    ];
    let selectors = [
        (Selector::Owners, "owners"),
        (Selector::SchemaTypes, "schema types"),
        (Selector::AggregateIds, "aggregate IDs"),
    ];
    for (list, list_word) in lists {
        for (selector, selector_word) in selectors {
            let error = ReadFilterError::SelectorLimit {
                from: list,
                branch: 4,
                selector,
                values: 105,
                limit: 100,
            };
            let wanted =
                format!("{list_word} filter 4 {selector_word} has 105 values; limit is 100");
            assert_eq!(error.to_string(), wanted);
        }
    }
}

// Finding 63: each word is written as a string is, with the width,
// fill, alignment and precision of the format applied.
#[test]
fn given_a_width_then_each_filter_source_is_padded() {
    assert_eq!(format!("[{:>12}]", FilterSource::Grant), "[  read grant]");
    assert_eq!(format!("[{:<8}]", FilterSource::Client), "[client  ]");
    assert_eq!(format!("[{:^8}]", FilterSource::Client), "[ client ]");
    assert_eq!(
        format!("[{:*>12.4}]", FilterSource::Grant),
        "[********read]"
    );
    assert_eq!(format!("[{:3}]", FilterSource::Grant), "[read grant]");
}

#[test]
fn given_a_width_then_each_selector_is_padded() {
    assert_eq!(format!("[{:>8}]", Selector::Owners), "[  owners]");
    assert_eq!(
        format!("[{:<14}]", Selector::SchemaTypes),
        "[schema types  ]"
    );
    assert_eq!(
        format!("[{:-^15}]", Selector::AggregateIds),
        "[-aggregate IDs-]"
    );
    assert_eq!(format!("[{:.6}]", Selector::SchemaTypes), "[schema]");
    assert_eq!(format!("[{:2}]", Selector::Owners), "[owners]");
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
        from: FilterSource::Client,
        branch: 1,
        selector: Selector::Owners,
        values: 101,
        limit: 100,
    };
    let branches = (65, 64);
    let all = [
        ReadFilterError::EmptyGrant,
        ReadFilterError::BranchLimit {
            from: FilterSource::Grant,
            branches: branches.0,
            limit: branches.1,
        },
        ReadFilterError::GrantFilterWithoutOwner { branch: 1 },
        ReadFilterError::GrantFilterNonConcreteOwner { branch: 1 },
        ReadFilterError::BranchLimit {
            from: FilterSource::Client,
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
