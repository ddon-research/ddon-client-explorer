//! Single-value serializers extracting a `$class` string or a map key's decimal/string text.

use super::Refused;
use serde::ser::{self, Serialize};

/// A string value's text; any non-string value is refused.
pub(super) struct StringText;

impl ser::Serializer for StringText {
    type Ok = String;
    type Error = Refused;
    type SerializeSeq = ser::Impossible<String, Refused>;
    type SerializeTuple = ser::Impossible<String, Refused>;
    type SerializeTupleStruct = ser::Impossible<String, Refused>;
    type SerializeTupleVariant = ser::Impossible<String, Refused>;
    type SerializeMap = ser::Impossible<String, Refused>;
    type SerializeStruct = ser::Impossible<String, Refused>;
    type SerializeStructVariant = ser::Impossible<String, Refused>;

    fn serialize_bool(self, _: bool) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_i8(self, _: i8) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_i16(self, _: i16) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_i32(self, _: i32) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_i64(self, _: i64) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_u8(self, _: u8) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_u16(self, _: u16) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_u32(self, _: u32) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_u64(self, _: u64) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_f32(self, _: f32) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_f64(self, _: f64) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_char(self, _: char) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_str(self, value: &str) -> Result<String, Refused> {
        Ok(value.to_owned())
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_none(self) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
    ) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<String, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeStruct, Refused> {
        Err(Refused("not a string".to_owned()))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, Refused> {
        Err(Refused("not a string".to_owned()))
    }
}

/// A map key's text: a string as it is, a number in decimal; another key is refused.
pub(super) struct KeyText;

macro_rules! key_numbers {
    ($($method:ident: $ty:ty),*) => {
        $(fn $method(self, value: $ty) -> Result<String, Refused> {
            Ok(value.to_string())
        })*
    };
}

impl ser::Serializer for KeyText {
    type Ok = String;
    type Error = Refused;
    type SerializeSeq = ser::Impossible<String, Refused>;
    type SerializeTuple = ser::Impossible<String, Refused>;
    type SerializeTupleStruct = ser::Impossible<String, Refused>;
    type SerializeTupleVariant = ser::Impossible<String, Refused>;
    type SerializeMap = ser::Impossible<String, Refused>;
    type SerializeStruct = ser::Impossible<String, Refused>;
    type SerializeStructVariant = ser::Impossible<String, Refused>;

    key_numbers!(serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_u8: u8, serialize_u16: u16, serialize_u32: u32, serialize_u64: u64,
        serialize_char: char, serialize_bool: bool);

    fn serialize_str(self, value: &str) -> Result<String, Refused> {
        Ok(value.to_owned())
    }

    fn serialize_f32(self, _: f32) -> Result<String, Refused> {
        Err(Refused("a float key".to_owned()))
    }

    fn serialize_f64(self, _: f64) -> Result<String, Refused> {
        Err(Refused("a float key".to_owned()))
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<String, Refused> {
        Err(Refused("a bytes key".to_owned()))
    }

    fn serialize_none(self) -> Result<String, Refused> {
        Err(Refused("an absent key".to_owned()))
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<String, Refused> {
        Err(Refused("a unit key".to_owned()))
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<String, Refused> {
        Ok(name.to_owned())
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<String, Refused> {
        Ok(variant.to_owned())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<String, Refused> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<String, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleVariant, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self::SerializeStruct, Refused> {
        Err(Refused("a compound key".to_owned()))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStructVariant, Refused> {
        Err(Refused("a compound key".to_owned()))
    }
}
