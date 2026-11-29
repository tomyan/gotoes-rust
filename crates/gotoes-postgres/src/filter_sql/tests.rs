//! Tests for the filter SQL. `golden/postgres_query.json` holds what Go's
//! `filterConditions` and `buildQueryAndArgsWithBoundaries` write for each
//! filter and filter list; `golden/gen/postgres_query_gen_test.go.txt`
//! writes it. Whether the SQL selects the filter contract's events needs a
//! database (Go: `filter_contract_test.go`), which a later slice has; here
//! the text and the parameters are held to Go's.

use gotoes::Filter;
use serde::Deserialize;

use super::{QueryArgs, filter_conditions, filters_condition};

const GOLDEN: &str = include_str!("../../../../golden/postgres_query.json");
const CONTRACT: &str = include_str!("../../../../golden/filter_contract.json");

#[derive(Deserialize)]
struct Golden {
    filter_conditions: Vec<ConditionsCase>,
    filter_lists: Vec<ListCase>,
}

#[derive(Deserialize)]
struct ConditionsCase {
    name: String,
    filter: GoFilter,
    include_schema_types: bool,
    preceding: usize,
    conditions: Vec<String>,
    args: Vec<String>,
}

#[derive(Deserialize)]
struct ListCase {
    name: String,
    filters: Vec<GoFilter>,
    condition: Option<String>,
    args: Vec<String>,
}

/// A Go `Filter` as the generators write it: a nil slice is `null`.
#[derive(Deserialize, Clone)]
struct GoFilter {
    owners: Option<Vec<String>>,
    namespace: String,
    schema_types: Option<Vec<String>>,
    aggregate_type: Option<String>,
    aggregate_ids: Option<Vec<String>>,
}

impl From<GoFilter> for Filter {
    fn from(filter: GoFilter) -> Self {
        Self {
            owners: filter.owners.unwrap_or_default(),
            namespace: filter.namespace,
            schema_types: filter.schema_types.unwrap_or_default(),
            aggregate_type: filter.aggregate_type,
            aggregate_ids: filter.aggregate_ids.unwrap_or_default(),
        }
    }
}

#[derive(Deserialize)]
struct Contract {
    cases: Vec<ContractCase>,
}

#[derive(Deserialize)]
struct ContractCase {
    name: String,
    filters: Vec<GoFilter>,
}

fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("the golden file decodes")
}

fn filters_of(filters: &[GoFilter]) -> Vec<Filter> {
    filters.iter().cloned().map(Filter::from).collect()
}

// Go: query_builder.go, queryArgs.add (no Go test of its own; every query
// test relies on it).
#[test]
fn given_query_args_when_values_are_added_then_each_placeholder_is_its_position_from_one() {
    let mut args = QueryArgs::default();
    assert_eq!(args.values(), &[] as &[String]);

    let placeholders: Vec<String> = (1..=11).map(|n| args.add(&format!("value-{n}"))).collect();

    let wanted: Vec<String> = (1..=11).map(|n| format!("${n}")).collect();
    assert_eq!(placeholders, wanted);
    let values: Vec<String> = (1..=11).map(|n| format!("value-{n}")).collect();
    assert_eq!(args.values(), values);
}

// Go: query_builder.go, filterConditions, as recorded by the generator for
// every combination of fields, each shape of selector, with and without
// schema types, after 0, 3 and 9 earlier parameters.
#[test]
fn given_each_filter_when_its_conditions_are_built_then_text_and_parameters_are_gos() {
    let cases = golden().filter_conditions;
    assert_eq!(cases.len(), 348, "the cases the generator writes");
    for case in cases {
        let label = format!(
            "{:?}, schema types {}, after {} parameters",
            case.name, case.include_schema_types, case.preceding
        );
        let mut args = QueryArgs::default();
        for _ in 0..case.preceding {
            args.add("earlier");
        }

        let conditions = filter_conditions(
            &Filter::from(case.filter),
            case.include_schema_types,
            &mut args,
        );

        assert_eq!(conditions, case.conditions, "{label}");
        let (earlier, added) = args.values().split_at(case.preceding);
        assert!(earlier.iter().all(|value| value == "earlier"), "{label}");
        assert_eq!(added, case.args, "{label}");
    }
}

// Go: query_builder.go, buildQueryAndArgsWithBoundaries with no options, as
// recorded by the generator: the cases of internal/filtercontract and lists
// of none, one, two, three, five and twelve filters.
#[test]
fn given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos() {
    let cases = golden().filter_lists;
    assert_eq!(cases.len(), 432, "the cases the generator writes");
    for case in cases {
        let (condition, args) = filters_condition(&filters_of(&case.filters));

        assert_eq!(condition, case.condition, "{:?}", case.name);
        assert_eq!(args.values(), case.args, "{:?}", case.name);
    }
}

// Go: filter_contract_test.go runs every case of internal/filtercontract
// against a database. The SQL of each case is in the table above; this
// checks that no contract case is missing from it or has other filters.
#[test]
fn given_the_filter_contract_then_every_case_has_its_sql_recorded_from_go() {
    let contract: Contract = serde_json::from_str(CONTRACT).expect("the contract decodes");
    assert_eq!(
        contract.cases.len(),
        15,
        "the cases internal/filtercontract defines"
    );
    let lists = golden().filter_lists;
    for case in contract.cases {
        let name = format!("filter contract: {}", case.name);
        let recorded = lists
            .iter()
            .find(|list| list.name == name)
            .unwrap_or_else(|| panic!("no SQL recorded for {name:?}"));
        assert_eq!(
            filters_of(&recorded.filters),
            filters_of(&case.filters),
            "{name:?}"
        );
    }
}

// The forms a careless port gets wrong, written out so that a failure names
// the rule. Each expectation is a row of the golden table.
#[test]
fn given_no_filters_then_there_is_no_condition_and_an_empty_filter_is_true() {
    assert_eq!(filters_condition(&[]), (None, QueryArgs::default()));
    assert_eq!(
        filters_condition(&[Filter::default()]),
        (Some("(TRUE)".to_owned()), QueryArgs::default())
    );
}

#[test]
fn given_two_filters_then_they_are_joined_with_or_in_one_pair_of_parentheses() {
    let review = Filter {
        owners: vec!["review".to_owned()],
        ..Filter::default()
    };
    let payment = Filter {
        namespace: "payments".to_owned(),
        aggregate_ids: vec!["p-2".to_owned()],
        ..Filter::default()
    };

    let (condition, args) = filters_condition(&[review, payment]);

    assert_eq!(
        condition.as_deref(),
        Some("(owner IN ($1) OR namespace = $2 AND aggregate_id IN ($3))")
    );
    assert_eq!(args.values(), ["review", "payments", "p-2"]);
}

#[test]
fn given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter() {
    let filter = Filter {
        owners: vec!["a".to_owned(), "*".to_owned(), "b".to_owned()],
        namespace: "delivery".to_owned(),
        ..Filter::default()
    };
    let mut args = QueryArgs::default();

    let conditions = filter_conditions(&filter, true, &mut args);

    assert_eq!(conditions, ["namespace = $1"]);
    assert_eq!(args.values(), ["delivery"]);
}
