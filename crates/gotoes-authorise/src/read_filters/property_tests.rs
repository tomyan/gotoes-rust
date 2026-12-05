//! The intersection against a property that does not come from Go's table
//! or from the code under test: for generated grants and client lists, an
//! event is selected by the effective filters exactly when the grant
//! selects it and the client's filters select it. So the result never
//! selects an event the grant does not. The inputs come from a fixed seed
//! and an alphabet of values that holds blank, padded and differently
//! cased values and `"*"`.

use gotoes::{EventMetadata, Filter, matches_filters};

use super::tests::support::{go_owners, narrow};
use crate::ReadFilterError;

/// Values for namespaces, schema types, aggregate types and aggregate IDs.
const VALUES: [&str; 10] = ["a", "b", "A", " ", "\t", "a ", " a", "a/", "*", ""];

/// Owners. A grant names only concrete owners (`ReadGrant`), so `"*"` and
/// `""` are not drawn: they are refused before any intersection.
const OWNERS: [&str; 4] = ["owner-a", "owner-b", "Owner-A", "owner-a "];

/// A xorshift generator: the same numbers on every run.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % bound as u64).expect("below a usize")
    }

    fn pick(&mut self, values: &[&str]) -> String {
        values[self.below(values.len())].to_owned()
    }

    /// Half the time no value; otherwise one to three.
    fn list(&mut self, values: &[&str]) -> Vec<String> {
        let count = if self.below(2) == 0 {
            0
        } else {
            1 + self.below(3)
        };
        (0..count).map(|_| self.pick(values)).collect()
    }

    fn filter(&mut self, owners: Vec<String>) -> Filter {
        let namespace = if self.below(2) == 0 {
            String::new()
        } else {
            self.pick(&VALUES)
        };
        let aggregate_type = (self.below(2) == 0).then(|| self.pick(&VALUES));
        {
            let mut filter = Filter::default()
                .with_owners(go_owners(owners))
                .with_namespace(namespace)
                .with_schema_types(self.list(&VALUES))
                .with_aggregate_ids(self.list(&VALUES));
            filter.aggregate_type = aggregate_type;
            filter
        }
    }

    /// One to four filters, each with one to three owners: a valid grant.
    fn grant(&mut self) -> Vec<Filter> {
        (0..=self.below(4))
            .map(|_| {
                let owners = (0..=self.below(3)).map(|_| self.pick(&OWNERS)).collect();
                self.filter(owners)
            })
            .collect()
    }

    fn client(&mut self) -> Vec<Filter> {
        (0..self.below(4))
            .map(|_| self.filter(Vec::new()))
            .collect()
    }

    fn probe(&mut self) -> EventMetadata {
        let text = serde_json::json!({
            "seq": 1, "id": "event-1", "created": "2026-11-29T10:15:30Z",
            "owner": self.pick(&OWNERS),
            "namespace": self.pick(&VALUES),
            "schema_type": self.pick(&VALUES),
            "aggregate_type": self.pick(&VALUES),
            "aggregate_id": self.pick(&VALUES),
            "origin": {"actor": "user:42"},
        });
        serde_json::from_value(text).expect("a probe event decodes")
    }
}

/// What was seen over a run, so that the test cannot pass having checked
/// nothing.
#[derive(Debug, Default)]
struct Seen {
    results: usize,
    empty: usize,
    selected: usize,
    granted_only: usize,
}

fn granted(event: &EventMetadata, grant: &[Filter]) -> bool {
    grant.iter().any(|filter| filter.matches(event))
}

/// The owners of the effective filters, in order, are owners of granted
/// filters in the grant's order, each used at most once for each requested
/// filter.
fn assert_owners_are_granted(effective: &[Filter], grant: &[Filter], requested: usize) {
    let mut slots = grant
        .iter()
        .flat_map(|filter| std::iter::repeat_n(&filter.owners, requested));
    for filter in effective {
        assert!(
            slots.any(|owners| *owners == filter.owners),
            "owners {:?} are not the granted ones, in order: {grant:?}",
            filter.owners
        );
    }
}

fn check(grant: &[Filter], client: &[Filter], probes: &[EventMetadata], seen: &mut Seen) {
    let effective = match narrow(grant, client) {
        Ok(effective) => effective,
        Err(ReadFilterError::EmptyIntersection) => Vec::new(),
        Err(other) => panic!("{other} for {grant:?} and {client:?}"),
    };
    if client.is_empty() {
        assert_eq!(effective, grant);
    } else {
        assert_owners_are_granted(&effective, grant, client.len());
    }
    seen.results += usize::from(!effective.is_empty());
    seen.empty += usize::from(effective.is_empty());
    for event in probes {
        let by_grant = granted(event, grant);
        let wanted = by_grant && matches_filters(event, client);
        let selected = granted(event, &effective);
        assert_eq!(selected, wanted, "{event:?} with {grant:?} and {client:?}");
        seen.selected += usize::from(selected);
        seen.granted_only += usize::from(by_grant && !selected);
    }
}

#[test]
fn given_generated_grants_and_client_lists_then_an_event_is_selected_only_when_both_select_it() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    let probes: Vec<EventMetadata> = (0..400).map(|_| numbers.probe()).collect();
    let mut seen = Seen::default();
    for _ in 0..4000 {
        let grant = numbers.grant();
        let client = numbers.client();
        check(&grant, &client, &probes, &mut seen);
    }
    assert!(seen.results > 1000, "{seen:?}");
    assert!(seen.empty > 500, "{seen:?}");
    assert!(seen.selected > 10_000, "{seen:?}");
    assert!(seen.granted_only > 10_000, "{seen:?}");
}

#[test]
fn given_the_generator_then_its_values_include_the_blank_padded_and_wildcard_ones() {
    let mut numbers = Numbers(1);
    let mut picked = std::collections::BTreeSet::new();
    for _ in 0..500 {
        picked.insert(numbers.pick(&VALUES));
    }
    assert_eq!(picked.len(), VALUES.len(), "every value is drawn");
    for value in [" ", "\t", "a ", " a", "*", "A", ""] {
        assert!(picked.contains(value), "{value:?}");
    }
}
