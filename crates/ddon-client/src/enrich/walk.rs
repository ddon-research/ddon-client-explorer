//! A walk over a model's values through its `Serialize`: each integer it holds, with the place
//! in the document it is written at and the struct field that holds it.
//!
//! The place is spelled as a document's reader names a value it refuses: keys after dots and
//! indices in brackets, an enum's variant as a key (`data.tbl2.event_param.V18.records[0].stage`).
//! A list's elements are held by the field that holds the list.

mod text;

use serde::Serialize;
use serde::ser::{
    self, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant,
};
use std::fmt::{self, Write as _};
use std::ops::Range;
use text::{KeyText, StringText};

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
    pub(crate) element_index: Option<u32>,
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
    let mut out = Out {
        path: String::from(root),
        ..Out::default()
    };
    let walk = Walk {
        out: &mut out,
        holder: None,
        direct_field: None,
        element_index: None,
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
    path: String,
    leaves: Vec<Leaf>,
    claimed: Vec<bool>,
    message_lists: Vec<(String, usize)>,
}

impl Out {
    fn push(&mut self, leaf: Leaf, claimed: bool) {
        self.leaves.push(leaf);
        self.claimed.push(claimed);
    }

    fn push_key(&mut self, key: &str) -> usize {
        let saved = self.path.len();
        if !self.path.is_empty() {
            self.path.push('.');
        }
        self.path.push_str(key);
        saved
    }

    fn push_index(&mut self, index: usize) -> usize {
        let saved = self.path.len();
        let _ = write!(self.path, "[{index}]");
        saved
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
    holder: Option<Holder>,
    direct_field: Option<Holder>,
    element_index: Option<u32>,
}

impl<'a> Walk<'a> {
    fn integer(self, value: i128) {
        let claimed = self.holder.is_some();
        let path = self.out.path.clone();
        self.out.push(
            Leaf {
                path,
                holder: self.holder,
                element_index: self.element_index,
                value,
            },
            claimed,
        );
    }

    fn compound(self, saved: usize, record: &'static str, track_len: bool) -> Compound<'a> {
        Compound {
            out: self.out,
            saved,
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
    saved: usize,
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
        holder: Option<Holder>,
        direct_field: Option<Holder>,
        element_index: Option<u32>,
    ) -> Walk<'_> {
        Walk {
            out: self.out,
            holder,
            direct_field,
            element_index,
        }
    }

    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Refused> {
        let index = self.index;
        let saved = self.out.push_index(index);
        self.index += 1;
        let holder = self.holder;
        let result = value.serialize(self.at(holder, None, u32::try_from(index).ok()));
        self.out.path.truncate(saved);
        result
    }

    fn field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Refused> {
        let record = self.record;
        let saved = self.out.push_key(key);
        let holder = Some(Holder { record, field: key });
        let result = value.serialize(self.at(holder, holder, None));
        self.out.path.truncate(saved);
        result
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
        let saved = self.out.push_key(variant);
        let result = value.serialize(Walk {
            out: self.out,
            holder: self.holder,
            direct_field: None,
            element_index: self.element_index,
        });
        self.out.path.truncate(saved);
        result
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>, Refused> {
        let saved = self.out.path.len();
        let track_len = self.direct_field
            == Some(Holder {
                record: "Package",
                field: "messages",
            });
        Ok(self.compound(saved, "", track_len))
    }

    fn serialize_tuple(self, _: usize) -> Result<Compound<'a>, Refused> {
        let saved = self.out.path.len();
        Ok(self.compound(saved, "", false))
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Compound<'a>, Refused> {
        let saved = self.out.path.len();
        Ok(self.compound(saved, "", false))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Refused> {
        let saved = self.out.push_key(variant);
        Ok(self.compound(saved, "", false))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Compound<'a>, Refused> {
        let saved = self.out.path.len();
        Ok(self.compound(saved, "", false))
    }

    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Compound<'a>, Refused> {
        let saved = self.out.path.len();
        Ok(self.compound(saved, name, false))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Refused> {
        let saved = self.out.push_key(variant);
        Ok(self.compound(saved, variant, false))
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
            self.out
                .message_lists
                .push((self.out.path[..self.saved].to_owned(), self.index));
        }
        self.out.path.truncate(self.saved);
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
        self.out.path.truncate(self.saved);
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
        self.out.path.truncate(self.saved);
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
        self.out.path.truncate(self.saved);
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
        let saved = self.out.push_key(&key);
        if let Some(class) = &self.map_class {
            let holder = xfs_holder(class, &key);
            let start = self.out.leaves.len();
            let result = value.serialize(self.at(holder, holder, None));
            self.out.path.truncate(saved);
            result?;
            let end = self.out.leaves.len();
            for claimed in &mut self.out.claimed[start..end] {
                *claimed = true;
            }
            return Ok(());
        }
        let start = self.out.leaves.len();
        let result = value.serialize(self.at(None, None, None));
        self.out.path.truncate(saved);
        result?;
        let end = self.out.leaves.len();
        if start < end {
            self.unresolved.push((start..end, key));
        }
        Ok(())
    }

    fn end(self) -> Result<(), Refused> {
        self.out.path.truncate(self.saved);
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
    super::rules::all_rules()
        .find(|rule| rule.record == class && rule.field == field)
        .map(|rule| Holder {
            record: rule.record,
            field: rule.field,
        })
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
