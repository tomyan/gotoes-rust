//! Which value of serde's data model a sequence is encoded as. JSON writes a
//! positive `i64` and a `u64` the same way; a format that is not
//! self-describing does not (postcard and bincode write a signed integer
//! zigzag-encoded), so a sequence must be an `i64` in the data model, as
//! Go's `int64` is. `reviews/I1/adversary.md` found that no JSON test could
//! tell the two apart.

use std::fmt;

use serde::Serialize;
use serde::ser::{self, Impossible};

use super::Seq;

/// The refusal of every value but an `i64`.
#[derive(Debug)]
struct NotAnI64(String);

impl fmt::Display for NotAnI64 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for NotAnI64 {}

impl ser::Error for NotAnI64 {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// A serializer that accepts one `i64` and returns it.
struct OnlyI64;

/// Refuses a value of the data model the serializer does not accept.
macro_rules! refuse {
    ($($method:ident($($argument:ty),*)),* $(,)?) => {
        $(fn $method(self, $(_: $argument),*) -> Result<i64, NotAnI64> {
            Err(NotAnI64(stringify!($method).to_owned()))
        })*
    };
}

impl ser::Serializer for OnlyI64 {
    type Ok = i64;
    type Error = NotAnI64;
    type SerializeSeq = Impossible<i64, NotAnI64>;
    type SerializeTuple = Impossible<i64, NotAnI64>;
    type SerializeTupleStruct = Impossible<i64, NotAnI64>;
    type SerializeTupleVariant = Impossible<i64, NotAnI64>;
    type SerializeMap = Impossible<i64, NotAnI64>;
    type SerializeStruct = Impossible<i64, NotAnI64>;
    type SerializeStructVariant = Impossible<i64, NotAnI64>;

    fn serialize_i64(self, value: i64) -> Result<i64, NotAnI64> {
        Ok(value)
    }

    refuse!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i128(i128),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_u128(u128),
        serialize_f32(f32),
        serialize_f64(f64),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8]),
        serialize_none(),
        serialize_unit(),
        serialize_unit_struct(&'static str),
        serialize_unit_variant(&'static str, u32, &'static str),
    );

    fn serialize_some<T: ?Sized + Serialize>(self, _: &T) -> Result<i64, NotAnI64> {
        Err(NotAnI64("serialize_some".to_owned()))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: &T,
    ) -> Result<i64, NotAnI64> {
        Err(NotAnI64("serialize_newtype_struct".to_owned()))
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<i64, NotAnI64> {
        Err(NotAnI64("serialize_newtype_variant".to_owned()))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, NotAnI64> {
        Err(NotAnI64("serialize_seq".to_owned()))
    }

    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, NotAnI64> {
        Err(NotAnI64("serialize_tuple".to_owned()))
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, NotAnI64> {
        Err(NotAnI64("serialize_tuple_struct".to_owned()))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, NotAnI64> {
        Err(NotAnI64("serialize_tuple_variant".to_owned()))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, NotAnI64> {
        Err(NotAnI64("serialize_map".to_owned()))
    }

    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, NotAnI64> {
        Err(NotAnI64("serialize_struct".to_owned()))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, NotAnI64> {
        Err(NotAnI64("serialize_struct_variant".to_owned()))
    }
}

#[test]
fn given_a_sequence_when_encoded_then_it_is_an_i64_of_the_data_model() {
    for value in [1, 42, 1 << 53, i64::MAX] {
        let sequence = Seq::try_from(value).expect("1 or more is a sequence");
        let encoded = sequence.serialize(OnlyI64);
        assert_eq!(
            encoded.map_err(|refused| refused.to_string()),
            Ok(value),
            "{value}"
        );
    }
}

#[test]
fn given_the_test_serializer_then_it_refuses_a_u64() {
    let refused = 42_u64.serialize(OnlyI64).expect_err("a u64 is refused");
    assert_eq!(refused.to_string(), "serialize_u64");
}

impl serde::de::Error for NotAnI64 {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// A deserializer that holds one `i64` and gives it only to a type that
/// asks for an `i64`: every other hint, `deserialize_any` included, is
/// refused. `TIDY.md`, "2026-12-03, slice I1", item 8.
struct I64Source(i64);

impl<'de> serde::Deserializer<'de> for I64Source {
    type Error = NotAnI64;

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, NotAnI64> {
        Err(NotAnI64("not the i64 hint".to_owned()))
    }

    fn deserialize_i64<V: serde::de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, NotAnI64> {
        visitor.visit_i64(self.0)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

#[test]
fn given_an_i64_of_the_data_model_when_decoded_then_it_is_the_sequence() {
    use serde::Deserialize;
    for value in [1, 42, i64::MAX] {
        let seq = Seq::deserialize(I64Source(value)).expect("an i64 is a sequence");
        assert_eq!(seq.get(), value);
    }
    let refused = Seq::deserialize(I64Source(0)).expect_err("0 is not a sequence");
    assert!(!refused.0.is_empty());
}

#[test]
fn given_the_test_deserializer_then_it_refuses_every_hint_but_an_i64() {
    use serde::Deserialize;
    assert!(u64::deserialize(I64Source(1)).is_err());
    assert!(i128::deserialize(I64Source(1)).is_err());
    assert!(serde_json::Value::deserialize(I64Source(1)).is_err());
    assert_eq!(i64::deserialize(I64Source(7)).ok(), Some(7));
}
