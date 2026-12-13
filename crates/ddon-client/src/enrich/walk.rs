//! A walk over a model's values through its `Serialize`: each integer it holds, with the place
//! in the document it is written at and the struct field that holds it.
//!
//! The place is spelled as a document's reader names a value it refuses: keys after dots and
//! indices in brackets, an enum's variant as a key (`data.tbl2.event_param.V18.records[0].stage`).
//! A list's elements are held by the field that holds the list.

use super::enum_rules::ENUM_RULES;
use super::rules::RULES;
use serde::Serialize;
use serde::ser::{
    self, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant,
};
use std::fmt;
use std::ops::Range;

/// The struct field an integer is written under: the struct's type name and the field's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Holder {
    pub(crate) record: &'static str,
    pub(crate) field: &'static str,
}

/// One integer of a model: where it is, what holds it, and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Leaf {
    pub(crate) path: String,
    pub(crate) holder: Option<Holder>,
    pub(crate) value: i128,
}

/// A walk's collected leaves and `rGUIMessage` message-list bounds.
pub(crate) struct Walked {
    pub(crate) leaves: Vec<Leaf>,
    pub(crate) message_lists: Vec<(String, usize)>,
}

/// Every integer `value` holds, in the order it writes them, under the place `root`, plus any
/// `rGUIMessage` `Package::messages` list bounds.
pub(crate) fn walk<T: Serialize + ?Sized>(value: &T, root: &str) -> Walked {
    let mut out = Out::default();
    let walk = Walk {
        out: &mut out,
        path: root.to_owned(),
        holder: None,
        direct_field: None,
    };
    // The walk itself never fails; a model's own `Serialize` refusing ends it where it stops.
    let _ = value.serialize(walk);
    Walked {
        leaves: out.leaves,
        message_lists: out.message_lists,
    }
}

#[derive(Default)]
struct Out {
    leaves: Vec<Leaf>,
    claimed: Vec<bool>,
    message_lists: Vec<(String, usize)>,
}

impl Out {
    fn push(&mut self, leaf: Leaf, claimed: bool) {
        self.leaves.push(leaf);
        self.claimed.push(claimed);
    }
}

/// The walk's error: a model's `Serialize` refusing a value.
#[derive(Debug)]
pub(crate) struct Refused(String);

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl ser::Error for Refused {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// The walk at one place.
struct Walk<'a> {
    out: &'a mut Out,
    path: String,
    holder: Option<Holder>,
    direct_field: Option<Holder>,
}

impl<'a> Walk<'a> {
    fn integer(self, value: i128) {
        let claimed = self.holder.is_some();
        self.out.push(
            Leaf {
                path: self.path,
                holder: self.holder,
                value,
            },
            claimed,
        );
    }

    /// The place `key` under this one.
    fn key(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    fn compound(self, path: String, record: &'static str, track_len: bool) -> Compound<'a> {
        Compound {
            out: self.out,
            path,
            record,
            holder: self.holder,
            index: 0,
            key: None,
            map_class: None,
            unresolved: Vec::new(),
            track_len,
        }
    }
}

/// A sequence, a map or a struct being walked.
struct Compound<'a> {
    out: &'a mut Out,
    path: String,
    /// The struct's type name, or a struct variant's name.
    record: &'static str,
    holder: Option<Holder>,
    index: usize,
    /// A map's last key, for its value.
    key: Option<String>,
    /// An XFS object map's `$class` value once seen.
    map_class: Option<String>,
    /// Map entries walked before `$class` was seen: `(leaf range, key)`.
    unresolved: Vec<(Range<usize>, String)>,
    /// Whether this sequence is `Package::messages` whose length is recorded at `end`.
    track_len: bool,
}

impl Compound<'_> {
    fn at(
        &mut self,
        path: String,
        holder: Option<Holder>,
        direct_field: Option<Holder>,
    ) -> Walk<'_> {
        Walk {
            out: self.out,
            path,
            holder,
            direct_field,
        }
    }

    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        let path = format!("{}[{}]", self.path, self.index);
        self.index += 1;
        let holder = self.holder;
        value.serialize(self.at(path, holder, None))
    }

    fn field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        let record = self.record;
        let path = if self.path.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.path)
        };
        let holder = Some(Holder { record, field: key });
        value.serialize(self.at(path, holder, holder))
    }
}

macro_rules! integers {
    ($($method:ident: $ty:ty),*) => {
        $(fn $method(self, value: $ty) -> Result<(), Refused> {
            self.integer(i128::from(value));
            Ok(())
        })*
    };
}

macro_rules! ignored {
    ($($method:ident: $ty:ty),*) => {
        $(fn $method(self, _: $ty) -> Result<(), Refused> {
            Ok(())
        })*
    };
}

impl<'a> ser::Serializer for Walk<'a> {
    type Ok = ();
    type Error = Refused;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    integers!(serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_i128: i128, serialize_u8: u8, serialize_u16: u16, serialize_u32: u32,
        serialize_u64: u64);
    ignored!(serialize_bool: bool, serialize_f32: f32, serialize_f64: f64, serialize_char: char,
        serialize_str: &str, serialize_bytes: &[u8]);

    fn serialize_u128(self, value: u128) -> Result<(), Refused> {
        if let Ok(value) = i128::try_from(value) {
            self.integer(value);
        }
        Ok(())
    }

    fn serialize_none(self) -> Result<(), Refused> {
        Ok(())
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Refused> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Refused> {
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Refused> {
        Ok(())
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
    ) -> Result<(), Refused> {
        Ok(())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        let path = self.key(variant);
        value.serialize(Walk {
            out: self.out,
            path,
            holder: self.holder,
            direct_field: None,
        })
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>, Refused> {
        let path = self.path.clone();
        let track_len = self.direct_field
            == Some(Holder {
                record: "Package",
                field: "messages",
            });
        Ok(self.compound(path, "", track_len))
    }

    fn serialize_tuple(self, _: usize) -> Result<Compound<'a>, Refused> {
        let path = self.path.clone();
        Ok(self.compound(path, "", false))
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Compound<'a>, Refused> {
        let path = self.path.clone();
        Ok(self.compound(path, "", false))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Refused> {
        let path = self.key(variant);
        Ok(self.compound(path, "", false))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Compound<'a>, Refused> {
        let path = self.path.clone();
        Ok(self.compound(path, "", false))
    }

    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Compound<'a>, Refused> {
        let path = self.path.clone();
        Ok(self.compound(path, name, false))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Refused> {
        let path = self.key(variant);
        Ok(self.compound(path, variant, false))
    }
}

impl SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.element(value)
    }

    fn end(self) -> Result<(), Refused> {
        if self.track_len {
            self.out.message_lists.push((self.path, self.index));
        }
        Ok(())
    }
}

impl SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.element(value)
    }

    fn end(self) -> Result<(), Refused> {
        Ok(())
    }
}

impl SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.element(value)
    }

    fn end(self) -> Result<(), Refused> {
        Ok(())
    }
}

impl SerializeTupleVariant for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        self.element(value)
    }

    fn end(self) -> Result<(), Refused> {
        Ok(())
    }
}

impl SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Refused> {
        self.key = Some(key.serialize(KeyText).unwrap_or_else(|_| "?".to_owned()));
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        let key = self.key.take().unwrap_or_else(|| "?".to_owned());
        if key == "$class" {
            if let Ok(class) = value.serialize(StringText) {
                self.map_class = Some(class);
            }
            return Ok(());
        }
        if is_xfs_meta_key(&key) {
            return Ok(());
        }
        let path = if self.path.is_empty() {
            key.clone()
        } else {
            format!("{}.{key}", self.path)
        };
        if let Some(class) = &self.map_class {
            let holder = xfs_holder(class, &key);
            let start = self.out.leaves.len();
            value.serialize(self.at(path, holder, holder))?;
            let end = self.out.leaves.len();
            for claimed in &mut self.out.claimed[start..end] {
                *claimed = true;
            }
            return Ok(());
        }
        let start = self.out.leaves.len();
        value.serialize(self.at(path, None, None))?;
        let end = self.out.leaves.len();
        if start < end {
            self.unresolved.push((start..end, key));
        }
        Ok(())
    }

    fn end(self) -> Result<(), Refused> {
        if let Some(class) = self.map_class {
            for (range, key) in self.unresolved {
                let holder = xfs_holder(&class, &key);
                for index in range {
                    if !self.out.claimed[index] {
                        self.out.claimed[index] = true;
                        self.out.leaves[index].holder = holder;
                    }
                }
            }
        } else if let Some(parent) = self.holder {
            for (range, _) in self.unresolved {
                for index in range {
                    if !self.out.claimed[index] {
                        self.out.leaves[index].holder = Some(parent);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Whether `key` is an XFS readable document metadata key whose own numbers are not property
/// values.
fn is_xfs_meta_key(key: &str) -> bool {
    matches!(
        key,
        "$id" | "$ref" | "$null" | "$raw" | "$properties" | "$custom"
    )
}

/// The static `(record, field)` rule holder for an XFS object property `(class, field)`, if any
/// rule names it.
fn xfs_holder(class: &str, field: &str) -> Option<Holder> {
    RULES
        .iter()
        .chain(ENUM_RULES.iter())
        .find(|rule| rule.record == class && rule.field == field)
        .map(|rule| Holder {
            record: rule.record,
            field: rule.field,
        })
}

/// A string value's text; any non-string value is refused.
struct StringText;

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

impl SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.field(key, value)
    }

    fn end(self) -> Result<(), Refused> {
        Ok(())
    }
}

impl SerializeStructVariant for Compound<'_> {
    type Ok = ();
    type Error = Refused;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        self.field(key, value)
    }

    fn end(self) -> Result<(), Refused> {
        Ok(())
    }
}

/// A map key's text: a string as it is, a number in decimal; another key is refused.
struct KeyText;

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
