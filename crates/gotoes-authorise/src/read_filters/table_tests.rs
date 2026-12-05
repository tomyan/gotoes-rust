//! The two validated types and the intersection against Go.
//! `golden/read_filters.json` records, for each of its grants and client
//! filter lists, what Go's `validateReadGrant`, `validateClientFilters` and
//! `intersectReadFilters` return: the error text, or the effective filters.
//! The file is written by `golden/gen/read_filters_gen_test.go.txt`.
//! Go's `intersectReadFilters` does not check the grant; a `ReadGrant` is
//! checked when it is made, so only the cases whose grant Go accepts have an
//! intersection to compare, as in Go's client, which validates the grant
//! first.

use std::collections::BTreeSet;

use gotoes::Filter;
use serde::Deserialize;

use super::tests::support::{go_owners, validate_client_filters, validate_read_grant};
use crate::{ClientFilters, ReadFilterError, ReadGrant};

const GOLDEN: &str = include_str!("../../../../golden/read_filters.json");

/// A filter as the generator writes it: an empty field is left out.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct GoldenFilter {
    owners: Vec<String>,
    namespace: String,
    schema_types: Vec<String>,
    aggregate_type: Option<String>,
    aggregate_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    grant: Vec<GoldenFilter>,
    narrowing: Vec<GoldenFilter>,
    /// What `validateReadGrant` returns for `grant`; empty when accepted.
    grant_error: String,
    /// What `validateClientFilters` returns for `narrowing`.
    client_error: String,
    /// What `intersectReadFilters` returns: the error, or `effective`.
    intersect_error: String,
    effective: Option<Vec<GoldenFilter>>,
}

fn filters(golden: &[GoldenFilter]) -> Vec<Filter> {
    golden
        .iter()
        .map(|golden| {
            let mut filter = Filter::default()
                .with_owners(go_owners(golden.owners.clone()))
                .with_namespace(golden.namespace.clone())
                .with_schema_types(golden.schema_types.clone())
                .with_aggregate_ids(golden.aggregate_ids.clone());
            filter.aggregate_type = golden.aggregate_type.clone();
            filter
        })
        .collect()
}

fn cases() -> Vec<Case> {
    let cases: Vec<Case> = serde_json::from_str(GOLDEN).expect("golden/read_filters.json decodes");
    assert_eq!(
        cases.len(),
        2512,
        "the number of cases the generator writes"
    );
    cases
}

fn text(result: Result<(), ReadFilterError>) -> String {
    result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

#[test]
fn given_every_grant_of_the_table_when_validated_then_the_result_is_gos() {
    for case in cases() {
        let refusal = text(validate_read_grant(&filters(&case.grant)));
        assert_eq!(refusal, case.grant_error, "{}", case.name);
    }
}

#[test]
fn given_every_client_list_of_the_table_when_validated_then_the_result_is_gos() {
    for case in cases() {
        let refusal = text(validate_client_filters(&filters(&case.narrowing)));
        assert_eq!(refusal, case.client_error, "{}", case.name);
    }
}

/// What Go's client does: the grant is made, then narrowed by the client's
/// filters, which are made first. `None` when Go refuses the grant. Each
/// result is checked against the grant rules, as Go's client checks it
/// again (authorise/client.go:74).
fn narrowed(case: &Case) -> Option<Result<Vec<Filter>, ReadFilterError>> {
    let grant = ReadGrant::try_from(filters(&case.grant)).ok()?;
    let client = ClientFilters::try_from(filters(&case.narrowing));
    let narrowed = client.and_then(|client| grant.narrow(&client));
    Some(narrowed.map(|narrowed| {
        let effective = narrowed.filters().to_vec();
        assert_eq!(validate_read_grant(&effective), Ok(()), "{}", case.name);
        effective
    }))
}

#[test]
fn given_every_case_of_the_table_with_a_valid_grant_when_narrowed_then_the_result_is_gos() {
    let mut compared = 0;
    for case in cases() {
        let Some(result) = narrowed(&case) else {
            assert_ne!(case.grant_error, "", "{}", case.name);
            continue;
        };
        compared += 1;
        let wanted = match &case.effective {
            Some(effective) => Ok(filters(effective)),
            None => Err(case.intersect_error.clone()),
        };
        assert_eq!(
            result.map_err(|error| error.to_string()),
            wanted,
            "{}",
            case.name
        );
    }
    assert_eq!(compared, 2409, "cases whose grant is accepted");
}

#[test]
fn given_a_case_of_the_table_then_it_has_an_error_or_the_effective_filters_and_not_both() {
    for case in cases() {
        assert_eq!(
            case.intersect_error.is_empty(),
            case.effective.is_some(),
            "{}",
            case.name
        );
    }
}

/// A refusal's text with each number replaced by `N`.
fn kind(message: &str) -> String {
    let mut kind = String::new();
    for character in message.chars() {
        if !character.is_ascii_digit() {
            kind.push(character);
        } else if !kind.ends_with('N') {
            kind.push('N');
        }
    }
    kind
}

#[test]
fn given_the_table_then_it_holds_every_kind_of_refusal_and_many_results() {
    let cases = cases();
    let mut kinds = BTreeSet::new();
    for case in &cases {
        for message in [&case.grant_error, &case.client_error, &case.intersect_error] {
            kinds.insert(kind(message));
        }
    }
    let wanted = [
        "",
        "client filter N aggregate IDs has N values; limit is N",
        "client filter N must not contain owners",
        "client filter N schema types has N values; limit is N",
        "client read has N branches; limit is N",
        "read filter intersection exceeds the N-branch limit",
        "read filter intersection is empty",
        "read grant filter N aggregate IDs has N values; limit is N",
        "read grant filter N contains a non-concrete owner",
        "read grant filter N must contain at least one concrete owner",
        "read grant filter N owners has N values; limit is N",
        "read grant filter N schema types has N values; limit is N",
        "read grant has N branches; limit is N",
        "read grant must contain at least one filter",
    ];
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), wanted);
    let with_result = cases.iter().filter(|case| case.effective.is_some());
    assert_eq!(
        with_result.count(),
        1020,
        "cases that have effective filters"
    );
    let valid_grants = cases.iter().filter(|case| case.grant_error.is_empty());
    assert_eq!(valid_grants.count(), 2409, "cases whose grant is accepted");
}
