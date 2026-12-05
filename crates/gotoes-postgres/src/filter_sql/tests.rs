//! Tests for the filter SQL. `golden/postgres_query.json` holds what Go's
//! `filterConditions` and `buildQueryAndArgsWithBoundaries` write for each
//! filter and filter list; `golden/gen/postgres_query_gen_test.go.txt`
//! writes it. Whether the SQL selects the filter contract's events needs a
//! database (Go: `filter_contract_test.go`), which a later slice has; here
//! the text and the parameters are held to Go's.

use gotoes::{Filter, Owners};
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
    /// The filter as Go reads it: an empty owner list is every owner, an
    /// empty namespace every namespace.
    fn from(filter: GoFilter) -> Self {
        let mut converted = Self::default()
            .with_owners(go_owners(filter.owners.unwrap_or_default()))
            .with_namespace(filter.namespace)
            .with_schema_types(filter.schema_types.unwrap_or_default())
            .with_aggregate_ids(filter.aggregate_ids.unwrap_or_default());
        converted.aggregate_type = filter.aggregate_type;
        converted
    }
}

/// The owners of a Go filter's list, as Go reads it: an empty list is
/// every owner.
fn go_owners(owners: Vec<String>) -> Owners {
    if owners.is_empty() {
        Owners::Any
    } else {
        Owners::Only(owners)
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
    assert_eq!(cases.len(), 396, "the cases the generator writes");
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
// of none, one, two, three, five, twelve, thirty and forty filters.
#[test]
fn given_each_filter_list_when_its_condition_is_built_then_text_and_parameters_are_gos() {
    let cases = golden().filter_lists;
    assert_eq!(cases.len(), 490, "the cases the generator writes");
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
    let review = Filter::default().with_owners(go_owners(vec!["review".to_owned()]));
    let payment = Filter::default()
        .with_namespace("payments".to_owned())
        .with_aggregate_ids(vec!["p-2".to_owned()]);

    let (condition, args) = filters_condition(&[review, payment]);

    assert_eq!(
        condition.as_deref(),
        Some("(owner IN ($1) OR namespace = $2 AND aggregate_id IN ($3))")
    );
    assert_eq!(args.values(), ["review", "payments", "p-2"]);
}

#[test]
fn given_the_wildcard_among_owners_then_no_owner_condition_and_no_owner_parameter() {
    let filter = Filter::default()
        .with_owners(go_owners(vec![
            "a".to_owned(),
            "*".to_owned(),
            "b".to_owned(),
        ]))
        .with_namespace("delivery".to_owned());
    let mut args = QueryArgs::default();

    let conditions = filter_conditions(&filter, true, &mut args);

    assert_eq!(conditions, ["namespace = $1"]);
    assert_eq!(args.values(), ["delivery"]);
}

// No Go test: Go cannot write an empty list of owners that matches no
// owner, or a namespace that is set and empty (slice I6).
#[test]
fn given_an_empty_list_of_owners_then_the_owner_condition_is_false_with_no_parameter() {
    let filter = Filter::default()
        .with_owners(Owners::Only(Vec::new()))
        .with_namespace("delivery")
        .with_aggregate_ids(["quote-1"]);
    let mut args = QueryArgs::default();
    args.add("earlier");

    let conditions = filter_conditions(&filter, true, &mut args);

    assert_eq!(
        conditions,
        ["FALSE", "namespace = $2", "aggregate_id IN ($3)"]
    );
    assert_eq!(args.values(), ["earlier", "delivery", "quote-1"]);
    let (condition, _) =
        filters_condition(&[Filter::default().with_owners(Owners::Only(Vec::new()))]);
    assert_eq!(condition.as_deref(), Some("(FALSE)"));
}

#[test]
fn given_an_empty_namespace_value_then_it_is_a_namespace_condition_with_an_empty_parameter() {
    let mut filter = Filter::default().with_owners(Owners::Only(vec!["team:demo".to_owned()]));
    filter.namespace = Some(String::new());
    let mut args = QueryArgs::default();

    let conditions = filter_conditions(&filter, true, &mut args);

    assert_eq!(conditions, ["owner IN ($1)", "namespace = $2"]);
    assert_eq!(args.values(), ["team:demo", ""]);
    let no_namespace = Filter::default().with_namespace("");
    assert_eq!(
        filter_conditions(&no_namespace, true, &mut QueryArgs::default()),
        Vec::<String>::new()
    );
}

/// A linear congruential sequence with a fixed seed (the multiplier and
/// increment are Knuth's for MMIX), so every run builds the same filters.
/// The same sequence as in `gotoes`'s `generated_tests.rs`.
struct Sequence(u64);

impl Sequence {
    /// The next number below `bound`, from the high bits of the state.
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let high = usize::try_from(self.0 >> 33).expect("31 bits fit");
        high % bound
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// White space, ASCII and not: a space, a tab, a carriage return, a line
/// feed, a no-break space, an em space and an ideographic space.
const WHITE_SPACE: [char; 7] = [' ', '\t', '\r', '\n', '\u{a0}', '\u{2003}', '\u{3000}'];

/// The characters a generated value is made from: the white space above,
/// NUL, letters in both cases, a digit, the wildcard, the characters `LIKE`
/// and SQL quoting treat specially, and a path separator. `generated_value`
/// adds `é`, a letter outside ASCII, as one character in ten.
const CHARACTERS: [char; 21] = [
    ' ', '\t', '\r', '\n', '\u{a0}', '\u{2003}', '\u{3000}', '\0', 'q', 'u', 'O', 'T', 'E', '7',
    '*', '%', '_', '/', '\'', '"', '\\',
];

/// A value of 0 to 200 characters. One value in three has a length of 0 to
/// 200 and the others a length of 0 to 5, so that short values, where an
/// edge is more likely to be hit, are the more common. Separately, one value
/// in five is white space only, at least one character long.
fn generated_value(sequence: &mut Sequence) -> String {
    let length = if sequence.below(3) == 0 {
        sequence.below(201)
    } else {
        sequence.below(6)
    };
    if sequence.below(5) == 0 {
        return (0..length.max(1))
            .map(|_| sequence.pick(&WHITE_SPACE))
            .collect();
    }
    (0..length)
        .map(|_| match sequence.below(10) {
            0 => '\u{e9}',
            _ => sequence.pick(&CHARACTERS),
        })
        .collect()
}

/// A list of 0 to 4 values. One list in eight also holds the wildcard `*`.
fn generated_list(sequence: &mut Sequence) -> Vec<String> {
    let mut values: Vec<String> = (0..sequence.below(5))
        .map(|_| generated_value(sequence))
        .collect();
    if sequence.below(8) == 0 {
        let position = sequence.below(values.len() + 1);
        values.insert(position, "*".to_owned());
    }
    values
}

fn generated_filter(sequence: &mut Sequence) -> GoFilter {
    let owners = Some(generated_list(sequence));
    let namespace = generated_value(sequence);
    let schema_types = Some(generated_list(sequence));
    let aggregate_type = (sequence.below(3) != 0).then(|| generated_value(sequence));
    let aggregate_ids = Some(generated_list(sequence));
    GoFilter {
        owners,
        namespace,
        schema_types,
        aggregate_type,
        aggregate_ids,
    }
}

/// Go's rule, from `filterConditions` and `placeholders` at 9bdd029: the
/// fields that set a condition, in order, each with its column, whether it
/// is a list, and its values unchanged. Owners count unless empty or one of
/// them is exactly `*`; the namespace unless empty; the aggregate type
/// whenever it is set; the aggregate IDs and schema types unless empty, and
/// schema types only when included.
fn gos_fields(filter: &GoFilter, include_schema_types: bool) -> Vec<(&str, bool, Vec<String>)> {
    let owners = filter.owners.clone().unwrap_or_default();
    let aggregate_ids = filter.aggregate_ids.clone().unwrap_or_default();
    let schema_types = filter.schema_types.clone().unwrap_or_default();
    let mut fields = Vec::new();
    if !owners.is_empty() && !owners.iter().any(|owner| owner == "*") {
        fields.push(("owner", true, owners));
    }
    if !filter.namespace.is_empty() {
        fields.push(("namespace", false, vec![filter.namespace.clone()]));
    }
    if let Some(aggregate_type) = &filter.aggregate_type {
        fields.push(("aggregate_type", false, vec![aggregate_type.clone()]));
    }
    if !aggregate_ids.is_empty() {
        fields.push(("aggregate_id", true, aggregate_ids));
    }
    if include_schema_types && !schema_types.is_empty() {
        fields.push(("schema_type", true, schema_types));
    }
    fields
}

/// The conditions and parameters Go writes for `filter` after `preceding`
/// parameters.
fn gos_conditions(
    filter: &GoFilter,
    include_schema_types: bool,
    preceding: usize,
) -> (Vec<String>, Vec<String>) {
    let mut conditions = Vec::new();
    let mut values = Vec::new();
    for (column, list, field_values) in gos_fields(filter, include_schema_types) {
        let placeholders: Vec<String> = (1..=field_values.len())
            .map(|offset| format!("${}", preceding + values.len() + offset))
            .collect();
        conditions.push(if list {
            format!("{column} IN ({})", placeholders.join(", "))
        } else {
            format!("{column} = {}", placeholders[0])
        });
        values.extend(field_values);
    }
    (conditions, values)
}

// Go: query_builder.go, filterConditions and placeholders pass every value
// to args.add unchanged. For 3000 generated filters, with and without schema
// types, after 0 to 3 earlier parameters, the parameters are the field
// values byte for byte in Go's order, and each contributing field has its
// one condition. The values hold NUL, control characters, white space
// outside ASCII, values of white space only, quotes, `%`, `_`, `/`, `\` and
// `é`, with lengths from 0 to 200.
#[test]
fn given_generated_filters_then_the_parameters_are_the_field_values_unchanged_in_gos_order() {
    let mut sequence = Sequence(29);
    for case in 0..3000 {
        let go_filter = generated_filter(&mut sequence);
        let filter = Filter::from(go_filter.clone());
        let include_schema_types = sequence.below(2) == 0;
        let preceding = sequence.below(4);
        let mut args = QueryArgs::default();
        for _ in 0..preceding {
            args.add("earlier");
        }

        let conditions = filter_conditions(&filter, include_schema_types, &mut args);

        let (wanted_conditions, wanted_values) =
            gos_conditions(&go_filter, include_schema_types, preceding);
        let label = format!("case {case}: {filter:?}, schema types {include_schema_types}");
        assert_eq!(conditions, wanted_conditions, "{label}");
        assert_eq!(args.values()[preceding..], wanted_values, "{label}");
    }
}
