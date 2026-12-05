//! Decoding a struct from a JSON object only.
//!
//! A struct whose `Deserialize` is derived accepts an array of its fields in
//! order as well as an object. Go's decoder refuses an array for a struct,
//! and so do the rollup types of this crate: each decodes through
//! [`ObjectOnly`]. A copy of `gotoes`'s private `ObjectOnly` (`TIDY.md`,
//! "2026-12-05, slice D1", item 7).

use serde::de::{Deserializer, Visitor};

/// Wraps a deserializer so that a struct is read as a map and nothing else.
pub(crate) struct ObjectOnly<D>(pub(crate) D);

impl<'de, D: Deserializer<'de>> Deserializer<'de> for ObjectOnly<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.0.deserialize_any(visitor)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.0.deserialize_map(visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }
}
