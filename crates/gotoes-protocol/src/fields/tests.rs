//! Tests for reading a JSON object field by field (`PROTOCOL.md`
//! section 2), where the types that decode through it do not reach.

use serde::{Deserialize, Deserializer};

use super::{Fields, is_required, must_be};

struct Body(Fields);

impl<'de> Deserialize<'de> for Body {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Fields::read(deserializer).map(Self)
    }
}

fn fields(json: &str) -> Fields {
    serde_json::from_str::<Body>(json)
        .expect("the body is an object")
        .0
}

#[test]
fn given_a_field_then_take_raw_gives_the_text_sent_and_removes_it() {
    let mut fields = fields(r#"{"a": [1 , 2],"b":null}"#);
    assert_eq!(fields.take_raw("a").expect("a is present").get(), "[1 , 2]");
    assert!(fields.take_raw("a").is_none());
    assert_eq!(fields.take_raw("b").expect("b is present").get(), "null");
    assert!(fields.take_raw("c").is_none());
    assert_eq!(fields.finish(), Ok(()));
}

#[test]
fn given_fields_left_then_finish_names_the_first_in_byte_order_with_its_path() {
    assert_eq!(
        fields(r#"{"b":1,"a":null}"#).finish(),
        Err("unknown field `a`".to_owned())
    );
    let mut outer = fields(r#"{"inner":{"z":1,"y":2}}"#);
    let inner = outer
        .optional_object("inner")
        .expect("it is an object")
        .expect("it is present");
    assert_eq!(inner.path("y"), "inner.y");
    assert_eq!(inner.finish(), Err("unknown field `inner.y`".to_owned()));
    assert_eq!(outer.finish(), Ok(()));
}

#[test]
fn given_a_taken_field_then_it_is_not_left_whatever_its_value() {
    let mut fields = fields(r#"{"a":null,"b":"x","c":5}"#);
    assert_eq!(fields.optional::<String>("a", "a string"), Ok(None));
    assert_eq!(
        fields.optional::<String>("b", "a string"),
        Ok(Some("x".to_owned()))
    );
    assert_eq!(
        fields.optional::<String>("c", "a string"),
        Err("field `c` must be a string".to_owned())
    );
    assert_eq!(fields.finish(), Ok(()));
}

#[test]
fn given_a_list_then_each_element_has_its_path_and_text() {
    let mut fields = fields(r#"{"list":[1, "a",{"b":2}],"none":null,"wrong":{}}"#);
    let elements = fields
        .list("list")
        .expect("it is an array")
        .expect("it is present");
    let seen: Vec<(&str, &str)> = elements
        .iter()
        .map(|(path, raw)| (path.as_str(), raw.get()))
        .collect();
    assert_eq!(
        seen,
        [
            ("list[0]", "1"),
            ("list[1]", "\"a\""),
            ("list[2]", "{\"b\":2}")
        ]
    );
    assert_eq!(fields.list("none").map(|list| list.is_none()), Ok(true));
    assert_eq!(fields.list("absent").map(|list| list.is_none()), Ok(true));
    assert_eq!(
        fields.list("wrong").map(|_| ()),
        Err("field `wrong` must be an array".to_owned())
    );
}

#[test]
fn given_a_value_that_is_not_an_object_then_of_value_refuses_it_by_path() {
    let mut fields = fields(r#"{"a":[],"b":"{}","c":7}"#);
    for name in ["a", "b", "c"] {
        let raw = fields.take_raw(name).expect("it is present");
        let refused = Fields::of_value("at.path", &raw).map(|_| ());
        assert_eq!(refused, Err("field `at.path` must be an object".to_owned()));
    }
}

#[test]
fn given_the_refusals_then_each_sentence_names_the_path() {
    assert_eq!(
        is_required("events[0].data"),
        "field `events[0].data` is required"
    );
    assert_eq!(
        must_be("seq", "an integer"),
        "field `seq` must be an integer"
    );
}
