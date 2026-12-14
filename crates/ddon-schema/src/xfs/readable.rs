//! What a graph's readable document can hold: each type's class name and each property's key,
//! the objects' ids where they do not follow the write order, and the values with no reading
//! that stay raw; or why the graph keeps the form of its model.
//!
//! A property's key is its name, or `$bytes:` and the name's bytes in hex where the name is
//! not UTF-8 or starts with `$`. Properties of one type that give one key, all of one
//! `MtProperty::TYPE`, are held under it as a list of their values in the file's order. A
//! type's class is its DTI id's name, or the id in hex. A reference names an object of the
//! graph by its id, before or after it in the write order.

use super::scalar::Element;
use super::{Class, ObjectType, Values, Xfs, XfsFile};
use crate::core::Resource as _;
use crate::dti::name_of;
use crate::{Error, Layout, Text};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Why a graph keeps the form of its model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refusal {
    /// Two types of the database give one class name.
    SharedClass,
    /// Two properties of one type give one key but are of two `MtProperty::TYPE`s.
    SharedKey,
    /// Two objects have one id.
    SharedId,
    /// An object's type is not in the database.
    NoType,
    /// An object holds another count of values than its type has properties.
    PropertyCount,
    /// A reference names an id no object of the graph has.
    NoTarget,
    /// A reference's type is not its target's.
    TargetType,
}

impl Refusal {
    /// The refusal's name in a report.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SharedClass => "shared class",
            Self::SharedKey => "shared key of two types",
            Self::SharedId => "shared id",
            Self::NoType => "no type",
            Self::PropertyCount => "property count",
            Self::NoTarget => "no target",
            Self::TargetType => "target type",
        }
    }
}

/// What a graph's readable document holds as raw values, and whether it is refused.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Readability {
    /// The values with no reading, by `MtProperty::TYPE`; every raw value of a refused graph.
    pub raw: BTreeMap<u8, usize>,
    /// Why the graph keeps its model's form, when it does.
    pub refused: Option<Refusal>,
}

/// The readability of a standalone XFS file's graph; `None` for a major version with no
/// layout.
///
/// # Errors
///
/// [`Error`] where the file does not read as a graph.
pub fn readability_of(bytes: &[u8], layout: Layout) -> Result<Option<Readability>, Error> {
    // Each standalone class reads the same graph.
    match super::QuestList::read(bytes, layout)?.0 {
        XfsFile::V15(graph) => Ok(Some(readability(&graph))),
        XfsFile::Unknown { .. } => Ok(None),
    }
}

/// The readability of `graph`.
#[must_use]
pub fn readability(graph: &Xfs) -> Readability {
    let plan = Plan::of(graph);
    let mut raw = BTreeMap::new();
    walk(&graph.root, &mut |class| {
        let Class::Instance {
            object, properties, ..
        } = class
        else {
            return;
        };
        let records = graph
            .objects
            .get(usize::from(*object))
            .map_or(&[][..], |object| object.properties.as_slice());
        for (index, values) in properties.iter().enumerate() {
            let Values::Raw { count, bytes } = values else {
                continue;
            };
            let record = records.get(index);
            let read = plan.is_ok()
                && record
                    .and_then(Element::of)
                    .and_then(|element| element.read(*count, bytes))
                    .is_some();
            if !read {
                *raw.entry(record.map_or(0, |record| record.kind))
                    .or_insert(0) += 1;
            }
        }
    });
    Readability {
        raw,
        refused: plan.err(),
    }
}

/// How a graph's readable document names its types, properties and objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// Each type's class name, by its index.
    #[cfg(feature = "document")]
    pub(crate) classes: Vec<String>,
    /// Each type's property keys, by its index.
    #[cfg(feature = "document")]
    pub(crate) keys: Vec<Vec<String>>,
    /// The ids follow the write order and `max_object_id` is the number of objects.
    #[cfg(feature = "document")]
    pub(crate) implicit: bool,
    /// The ids references name.
    #[cfg(feature = "document")]
    pub(crate) referenced: BTreeSet<u16>,
}

impl Plan {
    pub(crate) fn of(graph: &Xfs) -> Result<Self, Refusal> {
        #[cfg(feature = "document")]
        let (classes, keys) = names(&graph.objects)?;
        #[cfg(not(feature = "document"))]
        let _ = names(&graph.objects)?;
        let mut order = Vec::new();
        let mut targets = BTreeMap::new();
        let mut references = Vec::new();
        let mut refusal = None;
        walk(&graph.root, &mut |class| match class {
            Class::Instance {
                object,
                id,
                properties,
            } => {
                let count = graph
                    .objects
                    .get(usize::from(*object))
                    .map(|object| object.properties.len());
                match count {
                    None => _ = refusal.get_or_insert(Refusal::NoType),
                    Some(count) if count != properties.len() => {
                        _ = refusal.get_or_insert(Refusal::PropertyCount);
                    }
                    Some(_) => {}
                }
                order.push(*id);
                if targets.insert(*id, *object).is_some() {
                    _ = refusal.get_or_insert(Refusal::SharedId);
                }
            }
            Class::Reference { object, id } => references.push((*id, *object)),
            Class::Null { .. } => {}
        });
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        for (id, object) in &references {
            match targets.get(id) {
                None => return Err(Refusal::NoTarget),
                Some(target) if target != object => return Err(Refusal::TargetType),
                Some(_) => {}
            }
        }
        #[cfg(feature = "document")]
        let in_order = order
            .iter()
            .enumerate()
            .all(|(place, id)| usize::from(*id) == place);
        #[cfg(not(feature = "document"))]
        let _ = (&order, graph.max_object_id);
        Ok(Self {
            #[cfg(feature = "document")]
            classes,
            #[cfg(feature = "document")]
            keys,
            #[cfg(feature = "document")]
            implicit: in_order && u32::try_from(order.len()).ok() == Some(graph.max_object_id),
            #[cfg(feature = "document")]
            referenced: references.into_iter().map(|(id, _)| id).collect(),
        })
    }

    /// Whether an object's id is written: every id where they do not follow the write order,
    /// and a reference's target's.
    #[cfg(feature = "document")]
    pub(crate) fn shown(&self, id: u16) -> bool {
        !self.implicit || self.referenced.contains(&id)
    }
}

/// Each type's class name and property keys.
pub(crate) fn names(objects: &[ObjectType]) -> Result<(Vec<String>, Vec<Vec<String>>), Refusal> {
    let classes: Vec<String> = objects
        .iter()
        .map(|object| {
            name_of(object.dti).map_or_else(|| format!("{:#010x}", object.dti), str::to_owned)
        })
        .collect();
    if classes.iter().collect::<BTreeSet<_>>().len() != classes.len() {
        return Err(Refusal::SharedClass);
    }
    let mut keys = Vec::with_capacity(objects.len());
    for object in objects {
        let named: Vec<String> = object
            .properties
            .iter()
            .map(|property| key(&property.name))
            .collect();
        let mut kinds = BTreeMap::new();
        for (key, property) in named.iter().zip(&object.properties) {
            if *kinds.entry(key).or_insert(property.kind) != property.kind {
                return Err(Refusal::SharedKey);
            }
        }
        keys.push(named);
    }
    Ok((classes, keys))
}

/// The prefix of a property key that spells its name's bytes.
pub(crate) const BYTES_KEY: &str = "$bytes:";

/// A property's key: its name, or [`BYTES_KEY`] and its bytes in hex.
pub(crate) fn key(name: &Text) -> String {
    match std::str::from_utf8(name.as_bytes()) {
        Ok(text) if !text.starts_with('$') => text.to_owned(),
        _ => name
            .as_bytes()
            .iter()
            .fold(BYTES_KEY.to_owned(), |mut key, byte| {
                let _ = write!(key, "{byte:02x}");
                key
            }),
    }
}

/// Each object in the write order.
pub(crate) fn walk(class: &Class, visit: &mut impl FnMut(&Class)) {
    visit(class);
    if let Class::Instance { properties, .. } = class {
        for values in properties {
            if let Values::Classes(classes) = values {
                for class in classes {
                    walk(class, visit);
                }
            }
        }
    }
}
