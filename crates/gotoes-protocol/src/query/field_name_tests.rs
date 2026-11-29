//! Field names in a query: a field under another spelling, a field the
//! document does not define, and a field written twice are each refused,
//! and the refusal names the field (`PROTOCOL.md`, section 2).

use super::refusal_tests::{FIELDS, Place, member, query_with, refused};

/// The spellings of `name` that are not the document's.
fn other_spellings(name: &str) -> Vec<String> {
    let words: Vec<&str> = name.split('_').collect();
    let capitalised = |word: &str| {
        let (first, rest) = word.split_at(1);
        format!("{}{rest}", first.to_uppercase())
    };
    let pascal: String = words.iter().map(|word| capitalised(word)).collect();
    let camel = format!("{}{}", words[0], &pascal[words[0].len()..]);
    let mut spellings = vec![
        pascal,
        camel,
        name.to_uppercase(),
        name.replace('_', "-"),
        name.replace('_', ""),
        format!("{name} "),
        format!(" {name}"),
        format!("{name}s"),
        name[..name.len() - 1].to_owned(),
    ];
    spellings.retain(|spelling| spelling != name);
    spellings.dedup();
    spellings
}

#[test]
fn given_each_field_under_another_spelling_then_it_is_refused_and_named() {
    let mut rows = 0;
    for field in FIELDS {
        for spelling in other_spellings(field.name) {
            let text = query_with(field.place, &member(&spelling, field.valid));
            let message = refused(&text);
            assert!(
                message.contains(&format!("unknown field `{spelling}`")),
                "{text}: {message}"
            );
            let beside = format!(
                "{},{}",
                member(field.name, field.valid),
                member(&spelling, field.valid)
            );
            let message = refused(&query_with(field.place, &beside));
            assert!(
                message.contains(&format!("unknown field `{spelling}`")),
                "{text}: {message}"
            );
            rows += 1;
        }
    }
    assert!(rows > 100, "{rows} rows");
    assert_eq!(
        other_spellings("since_sequence"),
        [
            "SinceSequence",
            "sinceSequence",
            "SINCE_SEQUENCE",
            "since-sequence",
            "sincesequence",
            "since_sequence ",
            " since_sequence",
            "since_sequences",
            "since_sequenc",
        ]
    );
}

#[test]
fn given_a_field_the_document_does_not_define_then_it_is_refused_and_named() {
    let undefined = [
        (Place::Top, "extra", "1"),
        (Place::Top, "stream", "true"),
        (Place::Top, "filter", "[]"),
        (Place::Top, "owners", r#"["team:demo"]"#),
        (Place::Top, "since_sequence", "100"),
        (Place::Top, "", "1"),
        (Place::Filter, "extra", "null"),
        (Place::Filter, "owner", r#""team:demo""#),
        (Place::Filter, "schema_type", r#""quote_received_v1""#),
        (Place::Filter, "aggregate_id", r#""quote-1""#),
        (Place::Filter, "since_sequence", "100"),
        (Place::Filter, "filters", "[]"),
        (Place::Options, "extra", "{}"),
        (Place::Options, "stream", "true"),
        (Place::Options, "stream", "false"),
        (Place::Options, "from_interval", "1500"),
        (Place::Options, "disable_notifications", "true"),
        (Place::Options, "namespace", r#""delivery""#),
        (Place::Options, "options", "{}"),
    ];
    for (place, name, value) in undefined {
        let alone = query_with(place, &member(name, value));
        let message = refused(&alone);
        assert!(
            message.contains(&format!("unknown field `{name}`")),
            "{alone}: {message}"
        );
    }
    let after_valid = r#"{"filters":[{"owners":["team:demo"]},{"namespace":"delivery","colour":"red"}],"options":{"to_sequence":5}}"#;
    assert!(refused(after_valid).contains("unknown field `colour`"));
}

#[test]
fn given_a_field_written_twice_then_it_is_refused_and_named() {
    for field in FIELDS {
        for (first, second) in [
            (field.valid, field.valid),
            ("null", field.valid),
            (field.valid, "null"),
        ] {
            let twice = format!(
                "{},{}",
                member(field.name, first),
                member(field.name, second)
            );
            let text = query_with(field.place, &twice);
            let message = refused(&text);
            assert!(
                message.contains(&format!("duplicate field `{}`", field.name)),
                "{text}: {message}"
            );
        }
    }
}
