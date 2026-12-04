//! Uses the crate as the server crate and the authorised client will: only
//! through its public items. Every other test is inside the crate and
//! would still pass if an item here stopped being public.

use gotoes::{Filter, StoreError, StoreErrorKind};
use gotoes_authorise::{ClientFilters, Error, FilterSource, ReadFilterError, ReadGrant, Selector};

fn owned_by(owner: &str) -> Filter {
    Filter {
        owners: vec![owner.to_owned()],
        ..Filter::default()
    }
}

fn in_namespace(namespace: &str) -> Filter {
    Filter {
        namespace: namespace.to_owned(),
        ..Filter::default()
    }
}

#[test]
fn given_only_public_items_then_the_limits_are_numbers_of_filters_and_values() {
    let limits: [usize; 4] = [
        ReadGrant::MAX_BRANCHES,
        ReadGrant::MAX_SELECTOR_VALUES,
        ClientFilters::MAX_BRANCHES,
        ClientFilters::MAX_SELECTOR_VALUES,
    ];
    assert_eq!(limits, [64, 100, 64, 100]);
}

#[test]
fn given_only_public_items_then_a_grant_and_a_client_list_are_made_and_narrowed() {
    let granted = vec![owned_by("carrier:north")];
    let requested = vec![in_namespace("quotes")];
    let grant: Result<ReadGrant, ReadFilterError> = ReadGrant::try_from(granted.clone());
    let grant = grant.expect("one owned filter is a grant");
    let filters: &[Filter] = grant.filters();
    assert_eq!(filters, granted.as_slice());
    let client: Result<ClientFilters, ReadFilterError> = ClientFilters::try_from(requested.clone());
    let client = client.expect("a namespace is a client filter");
    let client_filters: &[Filter] = client.filters();
    assert_eq!(client_filters, requested.as_slice());
    let effective: Result<ReadGrant, ReadFilterError> = grant.narrow(&client);
    let wanted = Filter {
        namespace: "quotes".to_owned(),
        ..owned_by("carrier:north")
    };
    let effective = effective.expect("the namespace is within the grant");
    assert_eq!(effective.filters(), [wanted]);
    let unnarrowed = grant.narrow(&ClientFilters::default());
    assert_eq!(unnarrowed, Ok(grant.clone()));
    assert_eq!(grant.filters(), granted.as_slice());
    assert_eq!(ClientFilters::default().filters(), &[] as &[Filter]);
}

/// The numbers and names of a refusal, reached by naming every variant and
/// every field with its type. The enum is `#[non_exhaustive]`, so a match
/// outside the crate has a wildcard arm.
fn describe(error: &ReadFilterError) -> (String, Vec<usize>) {
    match error {
        ReadFilterError::EmptyGrant => ("empty grant".to_owned(), vec![]),
        ReadFilterError::BranchLimit {
            from,
            branches,
            limit,
        } => {
            let (from, branches, limit): (&FilterSource, &usize, &usize) = (from, branches, limit);
            (format!("{from:?} branches"), vec![*branches, *limit])
        }
        // `vec![*branch]` is a `Vec<usize>` only when `branch` is a `&usize`.
        ReadFilterError::GrantFilterWithoutOwner { branch } => {
            ("no owner".to_owned(), vec![*branch])
        }
        ReadFilterError::GrantFilterNonConcreteOwner { branch } => {
            ("non-concrete owner".to_owned(), vec![*branch])
        }
        ReadFilterError::ClientFilterWithOwners { branch } => {
            ("client owners".to_owned(), vec![*branch])
        }
        ReadFilterError::SelectorLimit {
            from,
            branch,
            selector,
            values,
            limit,
        } => {
            let (from, selector): (&FilterSource, &Selector) = (from, selector);
            let numbers: [&usize; 3] = [branch, values, limit];
            let name = format!("{from:?} {selector:?}");
            (name, numbers.into_iter().copied().collect())
        }
        ReadFilterError::IntersectionBranchLimit { limit } => {
            ("intersection branches".to_owned(), vec![*limit])
        }
        ReadFilterError::EmptyIntersection => ("empty intersection".to_owned(), vec![]),
        _ => ("a refusal this test does not know".to_owned(), vec![]),
    }
}

fn assert_refusals(refusals: Vec<(Option<ReadFilterError>, &str, Vec<usize>)>) {
    for (refusal, name, numbers) in refusals {
        let described = refusal.as_ref().map(describe);
        assert_eq!(described, Some((name.to_owned(), numbers)), "{name}");
    }
}

fn grant(filters: Vec<Filter>) -> Option<ReadFilterError> {
    ReadGrant::try_from(filters).err()
}

fn client(filters: Vec<Filter>) -> Option<ReadFilterError> {
    ClientFilters::try_from(filters).err()
}

#[test]
fn given_each_refusal_of_a_grant_then_its_variant_and_fields_can_be_matched() {
    let many_owners = Filter {
        owners: vec!["carrier:north".to_owned(); 102],
        ..Filter::default()
    };
    assert_refusals(vec![
        (grant(vec![]), "empty grant", vec![]),
        (
            grant(vec![owned_by("carrier:north"); 65]),
            "Grant branches",
            vec![65, 64],
        ),
        (
            grant(vec![owned_by("carrier:north"), in_namespace("quotes")]),
            "no owner",
            vec![1],
        ),
        (grant(vec![owned_by("*")]), "non-concrete owner", vec![0]),
        (
            grant(vec![owned_by("carrier:north"), many_owners]),
            "Grant Owners",
            vec![1, 102, 100],
        ),
    ]);
}

#[test]
fn given_each_refusal_of_a_client_list_then_its_variant_and_fields_can_be_matched() {
    let many_types = Filter {
        schema_types: vec!["quote_received_v1".to_owned(); 101],
        ..Filter::default()
    };
    let many_ids = Filter {
        aggregate_ids: vec!["delivery-1".to_owned(); 103],
        ..Filter::default()
    };
    assert_refusals(vec![
        (
            client(vec![in_namespace("quotes"); 66]),
            "Client branches",
            vec![66, 64],
        ),
        (
            client(vec![owned_by("carrier:south")]),
            "client owners",
            vec![0],
        ),
        (
            client(vec![in_namespace("quotes"), many_types]),
            "Client SchemaTypes",
            vec![1, 101, 100],
        ),
        (
            client(vec![many_ids]),
            "Client AggregateIds",
            vec![0, 103, 100],
        ),
    ]);
}

#[test]
fn given_each_refusal_of_a_narrowing_then_its_variant_and_fields_can_be_matched() {
    let wide = ReadGrant::try_from(vec![owned_by("carrier:north"); 64]).expect("64 filters");
    let two = ClientFilters::try_from(vec![Filter::default(); 2]).expect("two filters");
    let too_many = wide.narrow(&two).expect_err("128 branches");
    assert_eq!(
        describe(&too_many),
        ("intersection branches".to_owned(), vec![64])
    );
    let grant = ReadGrant::try_from(vec![Filter {
        namespace: "quotes".to_owned(),
        ..owned_by("carrier:north")
    }])
    .expect("an owned filter");
    let billing = ClientFilters::try_from(vec![in_namespace("billing")]).expect("a namespace");
    let outside = grant.narrow(&billing).expect_err("another namespace");
    assert_eq!(
        describe(&outside),
        ("empty intersection".to_owned(), vec![])
    );
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_with_gos_text() {
    let error = ReadGrant::try_from(Vec::new()).expect_err("an empty grant is refused");
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "read grant must contain at least one filter"
    );
    assert!(as_standard.source().is_none());
}

#[test]
fn given_the_words_of_a_refusal_then_they_are_gos() {
    let words = [
        FilterSource::Grant.to_string(),
        FilterSource::Client.to_string(),
        Selector::Owners.to_string(),
        Selector::SchemaTypes.to_string(),
        Selector::AggregateIds.to_string(),
    ];
    let wanted = [
        "read grant",
        "client",
        "owners",
        "schema types",
        "aggregate IDs",
    ];
    assert_eq!(words, wanted);
}

/// The refusal an error holds. `Error` is `#[non_exhaustive]`, so a match
/// outside the crate has a wildcard arm.
fn read_filter(error: &Error) -> Option<&ReadFilterError> {
    match error {
        Error::ReadFilter(inner) => Some(inner),
        _ => None,
    }
}

#[test]
fn given_a_refusal_then_the_crate_error_holds_it_as_its_source() {
    let refusal = ReadFilterError::EmptyIntersection;
    let error: Error = Error::from(refusal.clone());
    assert_eq!(error.to_string(), "read filters refused");
    let standard: &dyn std::error::Error = &error;
    let source = standard.source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("read filter intersection is empty"));
    assert_eq!(read_filter(&error), Some(&refusal));
}

fn assert_error<T: std::error::Error + Send + Sync + 'static>() {}

#[test]
fn given_a_refusal_then_its_kind_as_a_store_error_is_other() {
    let refusal = ReadFilterError::EmptyGrant;
    let kind: StoreErrorKind = StoreError::kind(&refusal);
    assert_eq!(kind, StoreErrorKind::Other);
    let error = Error::from(refusal);
    let as_store: &dyn StoreError = &error;
    assert_eq!(as_store.kind(), StoreErrorKind::Other);
    assert!(!as_store.is_idempotency_conflict());
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync + 'static>() {}

fn assert_word<T: Copy + std::fmt::Display + std::hash::Hash + Eq>() {}

#[test]
fn given_the_public_types_then_they_have_the_traits_an_application_relies_on() {
    assert_value_type::<ReadFilterError>();
    assert_error::<Error>();
    assert_error::<ReadFilterError>();
    assert_value_type::<ReadGrant>();
    assert_value_type::<ClientFilters>();
    assert_word::<FilterSource>();
    assert_word::<Selector>();
    let error = ReadFilterError::SelectorLimit {
        from: FilterSource::Grant,
        branch: 2,
        selector: Selector::Owners,
        values: 101,
        limit: 100,
    };
    let copy = error.clone();
    assert_eq!(copy, error);
    assert_ne!(copy, ReadFilterError::EmptyGrant);
    assert!(format!("{error:?}").contains("SelectorLimit"));
    let grant = ReadGrant::try_from(vec![owned_by("carrier:north")]).expect("a grant");
    assert_eq!(grant.clone(), grant);
    assert!(format!("{grant:?}").contains("carrier:north"));
    let client = ClientFilters::try_from(vec![in_namespace("quotes")]).expect("a client list");
    assert_ne!(client, ClientFilters::default());
}
