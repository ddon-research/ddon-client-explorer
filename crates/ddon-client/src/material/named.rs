//! A material's states named by the effect file: its class, the function each switch chooses,
//! the texture and sampler state each slot holds, and each constant buffer's members with their
//! values.
//!
//! A STATE's handle indexes the effect-file object it sets (`sShader2::remapObjectHandle`, the
//! handle's low 12 bits), and `rMaterial::loadEnd` reads its value by its type
//! (`nDrawMaterial.h`):
//!
//! - `STATE_FUNCTION`: the handle is a function switch, the value the handle of the function
//!   it chooses;
//! - `STATE_CBUFFER`: the handle is a constant buffer, the value the byte offset of the
//!   buffer's words from the state block's start; each member (`nDraw::VARIABLE`) is `size`
//!   words at its `offset` in words;
//! - `STATE_SAMPLER`: the handle is a sampler slot, the value the handle of the sampler state;
//! - `STATE_TEXTURE`: the handle is a texture slot, the value the texture's place in the
//!   texture table counting from 1, 0 for the shader's default.
//!
//! A material's `dti` is its class's DTI id, the hash of its class name `nDraw::<class>`
//! (`MtCRC::getCRC(name, 0xffffffff) & 0x7fffffff`). The effect file's technique `T<name>`
//! draws the class `nDraw::<name>`, whose class names shorten `DDMaterial` to `DDMrl`
//! (`TDDMaterialStdEstObj` draws `nDraw::DDMrlStdEstObj`); a class is named only where the hash
//! of one of those names is the material's `dti`.
//!
//! A class whose `MyDTI::newInstance` sets its technique (the inlined
//! `nDraw::Material::setTechnique`) names its technique by handle: the handle's bits above its
//! object index are the low 20 bits of the technique name's hash. Such a class is named where
//! its name's hash is the material's `dti` and exactly one technique's name hash has the
//! handle's bits; where both rules name one id and disagree, the id stays unnamed.

use super::{Materials, State, StateKind, TextureData, name_hash};
use crate::core::model;
use crate::shader::{CBUFFER, Effect, FUNCTION, Object, SAMPLER, TECHNIQUE, TEXTURE};
use crate::{Error, Text};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// The refusal of a constant buffer whose words lie past its material's state block.
pub const BUFFER_PAST_THE_BLOCK: Error = Error::Invalid {
    what: "a material's constant buffer",
    why: "its words lie past the material's state block",
};

/// The refusal of a constant buffer's member whose words lie past the buffer's.
pub const MEMBER_PAST_THE_BUFFER: Error = Error::Invalid {
    what: "a constant buffer's member",
    why: "its words lie past the buffer's",
};

/// The refusal of a state block of `state_bufsize` bytes that lies past the material data.
pub const BLOCK_PAST_THE_DATA: Error = Error::Invalid {
    what: "a material's state block",
    why: "its state_bufsize bytes lie past the material data",
};

/// The bits of a material's `dti` that a class name's hash fills.
const DTI_BITS: u32 = 0x7fff_ffff;
/// The bits of a handle that index the effect file's objects.
const HANDLE_INDEX: u32 = 0xfff;
/// A 32-bit word's size in bytes.
const WORD: usize = 4;
/// The shift that brings a technique handle's name bits down: the bits above its object index.
const HANDLE_NAME_SHIFT: u32 = 12;
/// The bits of a technique name's hash that a technique handle holds above its object index.
const HANDLE_NAME: u32 = 0xf_ffff;

/// A material class whose `MyDTI::newInstance` sets its technique (the inlined
/// `nDraw::Material::setTechnique`): the class's name and the technique handle it stores.
struct TechniqueLink {
    class: &'static str,
    handle: u32,
}

/// The classes whose `MyDTI::newInstance` sets a technique handle.
const TECHNIQUE_LINKS: [TechniqueLink; 3] = [
    // nDraw::DDMrlStdEstScrVtxAlpBld::MyDTI::newInstance
    TechniqueLink {
        class: "nDraw::DDMrlStdEstScrVtxAlpBld",
        handle: 0xf5c0_bb53,
    },
    // nDraw::DDMrlStdEstScr::MyDTI::newInstance
    TechniqueLink {
        class: "nDraw::DDMrlStdEstScr",
        handle: 0x6702_6b52,
    },
    // nDraw::DDMrlStdEstObj::MyDTI::newInstance
    TechniqueLink {
        class: "nDraw::DDMrlStdEstObj",
        handle: 0xd832_5b56,
    },
];

/// The effect file's names for materials: its objects, and the material classes its techniques
/// draw by their DTI ids.
#[derive(Clone, Debug)]
pub struct EffectNames<'e> {
    effect: &'e Effect,
    classes: BTreeMap<u32, ClassName>,
}

impl<'e> EffectNames<'e> {
    /// The names `effect` gives.
    pub fn new(effect: &'e Effect) -> Self {
        let techniques: Vec<String> = effect
            .objects
            .iter()
            .flatten()
            .filter(|object| object.kind == TECHNIQUE)
            .filter_map(|object| object.name.as_ref().map(text))
            .collect();
        let mut classes = BTreeMap::new();
        for technique in &techniques {
            let Some(drawn) = technique.strip_prefix('T') else {
                continue;
            };
            for class in [drawn.to_owned(), drawn.replace("DDMaterial", "DDMrl")] {
                let class = format!("nDraw::{class}");
                let id = name_hash(class.as_bytes()) & DTI_BITS;
                classes.entry(id).or_insert_with(|| ClassName {
                    class,
                    technique: technique.clone(),
                });
            }
        }
        for link in &TECHNIQUE_LINKS {
            let id = name_hash(link.class.as_bytes()) & DTI_BITS;
            let mut set = techniques.iter().filter(|technique| {
                name_hash(technique.as_bytes()) & HANDLE_NAME == link.handle >> HANDLE_NAME_SHIFT
            });
            let (Some(technique), None) = (set.next(), set.next()) else {
                continue;
            };
            let linked = ClassName {
                class: link.class.to_owned(),
                technique: technique.clone(),
            };
            match classes.entry(id) {
                Entry::Vacant(entry) => {
                    entry.insert(linked);
                }
                Entry::Occupied(entry) if *entry.get() != linked => {
                    entry.remove();
                }
                Entry::Occupied(_) => {}
            }
        }
        Self { effect, classes }
    }

    /// The class a material's `dti` names, [`MaterialClass::Unnamed`] where no technique's
    /// class has that id.
    pub fn class(&self, dti: u32) -> MaterialClass {
        self.classes
            .get(&dti)
            .map_or(MaterialClass::Unnamed(dti), |name| {
                MaterialClass::Named(name.clone())
            })
    }

    /// The object a handle's low 12 bits index.
    fn object(&self, handle: u32) -> Option<&'e Object> {
        self.effect
            .object(usize::try_from(handle & HANDLE_INDEX).unwrap_or(usize::MAX))
    }
}

/// A material class and the technique that draws it.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassName {
    /// The class, `nDraw::DDMrlStdEstObj`.
    pub class: String,
    /// The effect file's technique, `TDDMaterialStdEstObj`.
    pub technique: String,
}

/// A material's class.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MaterialClass {
    Named(ClassName),
    /// A `dti` no technique's class has, as the file holds it.
    Unnamed(u32),
}

/// What a texture slot holds.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextureRef {
    /// A texture by its path.
    Path(Text),
    /// A lookup table, by its index in the texture table.
    Lookup(usize),
    /// The shader's default (a value of 0).
    ShaderDefault,
    /// A value past the texture table, as the state holds it.
    PastTheTable(u32),
}

/// Why a state's value has no name.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Unnamed {
    /// Its handle, or a function's or sampler's value, indexes no object of the effect file.
    NoObject,
    /// The object has no name.
    NoName,
    /// The handle's object is not of the state's kind: its `nDraw::OBJECT_TYPE`.
    OtherKind(u8),
    /// The constant buffer's object is kept as bytes, its members unread.
    KeptBuffer,
    /// An earlier state of the block set the same slot.
    Repeated,
    /// A procedural state or a type past it, whose value no object names.
    NoRule,
}

/// A state whose value has no name, and why.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnnamedState {
    pub state: State,
    pub why: Unnamed,
}

/// A material's states named by the effect file.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct NamedMaterial {
    pub class: MaterialClass,
    /// Each function switch's name and the function it chooses (`FAlbedo` →
    /// `FAlbedoMapAddColorMask`).
    pub functions: BTreeMap<String, String>,
    /// Each texture slot's name and what it holds (`tAlbedoMap`).
    pub textures: BTreeMap<String, TextureRef>,
    /// Each sampler slot's name and its sampler state's (`SSAlbedoMap`).
    pub samplers: BTreeMap<String, String>,
    /// Each constant buffer member, `<buffer>.<member>`, and its words as `f32`s
    /// (`CBColorMask.fColorMaskRate`).
    #[serde(with = "floats")]
    pub constants: BTreeMap<String, Vec<f32>>,
    /// The states whose values have no name.
    pub unnamed: Vec<UnnamedState>,
    /// The states, as the state block holds them.
    pub raw: Vec<State>,
}

impl Materials {
    /// Material `material`'s states named by `names`; refused where its state block or a
    /// constant buffer lies past the data it reads.
    pub fn named(&self, material: usize, names: &EffectNames<'_>) -> Result<NamedMaterial, Error> {
        let raw = self.states(material)?;
        let info = self.materials.get(material).ok_or(Error::Invalid {
            what: "a material's index",
            why: "the file has no material at it",
        })?;
        let block = match info.states.0 {
            None => &[][..],
            Some(start) => {
                let start = usize::try_from(start).map_err(|_| BLOCK_PAST_THE_DATA)?;
                let size = usize::try_from(info.state_bufsize).map_err(|_| BLOCK_PAST_THE_DATA)?;
                let end = start.checked_add(size).ok_or(BLOCK_PAST_THE_DATA)?;
                self.data.0.get(start..end).ok_or(BLOCK_PAST_THE_DATA)?
            }
        };
        let mut named = NamedMaterial {
            class: names.class(info.dti),
            functions: BTreeMap::new(),
            textures: BTreeMap::new(),
            samplers: BTreeMap::new(),
            constants: BTreeMap::new(),
            unnamed: Vec::new(),
            raw,
        };
        for state in named.raw.clone() {
            if let Err(why) = self.name(&state, block, names, &mut named)? {
                named.unnamed.push(UnnamedState { state, why });
            }
        }
        Ok(named)
    }

    /// `state` named into `named`; `Ok(Err(why))` for a state with no name.
    fn name(
        &self,
        state: &State,
        block: &[u8],
        names: &EffectNames<'_>,
        named: &mut NamedMaterial,
    ) -> Result<Result<(), Unnamed>, Error> {
        let expected = match state.kind {
            StateKind::Function => FUNCTION,
            StateKind::ConstantBuffer => CBUFFER,
            StateKind::Sampler => SAMPLER,
            StateKind::Texture => TEXTURE,
            StateKind::Procedural | StateKind::Other(_) => return Ok(Err(Unnamed::NoRule)),
        };
        let Some(object) = names.object(state.handle) else {
            return Ok(Err(Unnamed::NoObject));
        };
        if object.kind != expected {
            return Ok(Err(Unnamed::OtherKind(object.kind)));
        }
        let Some(slot) = object.name.as_ref().map(text) else {
            return Ok(Err(Unnamed::NoName));
        };
        let chosen = || match names.object(state.value) {
            None => Err(Unnamed::NoObject),
            Some(chosen) => chosen.name.as_ref().map(text).ok_or(Unnamed::NoName),
        };
        Ok(match state.kind {
            StateKind::Function => chosen().and_then(|name| set(&mut named.functions, slot, name)),
            StateKind::Sampler => chosen().and_then(|name| set(&mut named.samplers, slot, name)),
            StateKind::Texture => set(&mut named.textures, slot, self.texture_ref(state)),
            StateKind::ConstantBuffer => {
                let Some(buffer) = object.constant_buffer() else {
                    return Ok(Err(Unnamed::KeptBuffer));
                };
                let start = usize::try_from(state.value).map_err(|_| BUFFER_PAST_THE_BLOCK)?;
                let words = buffer.initial_values.len().saturating_mul(WORD);
                let end = start.checked_add(words).ok_or(BUFFER_PAST_THE_BLOCK)?;
                let words = block.get(start..end).ok_or(BUFFER_PAST_THE_BLOCK)?;
                let words: Vec<f32> = words
                    .as_chunks::<WORD>()
                    .0
                    .iter()
                    .map(|word| f32::from_le_bytes(*word))
                    .collect();
                let mut members = BTreeMap::new();
                for variable in &buffer.variables {
                    let Some(member) = variable.name.as_ref().map(text) else {
                        continue;
                    };
                    let first = usize::from(variable.offset);
                    let values = words
                        .get(first..first.saturating_add(usize::from(variable.size)))
                        .ok_or(MEMBER_PAST_THE_BUFFER)?;
                    members.insert(format!("{slot}.{member}"), values.to_vec());
                }
                if members.keys().any(|key| named.constants.contains_key(key)) {
                    Err(Unnamed::Repeated)
                } else {
                    named.constants.extend(members);
                    Ok(())
                }
            }
            StateKind::Procedural | StateKind::Other(_) => Err(Unnamed::NoRule),
        })
    }

    /// What a texture state's slot holds.
    fn texture_ref(&self, state: &State) -> TextureRef {
        let Some(index) = state.texture() else {
            return TextureRef::ShaderDefault;
        };
        match self.textures.get(index).map(|texture| &texture.data) {
            Some(TextureData::Path { path, .. }) => TextureRef::Path(path.clone()),
            Some(TextureData::Lut(_)) => TextureRef::Lookup(index),
            None => TextureRef::PastTheTable(state.value),
        }
    }
}

/// `value` set at `slot` in `map`, [`Unnamed::Repeated`] where an earlier state set it.
fn set<T>(map: &mut BTreeMap<String, T>, slot: String, value: T) -> Result<(), Unnamed> {
    if map.contains_key(&slot) {
        return Err(Unnamed::Repeated);
    }
    map.insert(slot, value);
    Ok(())
}

/// A name as text, its bytes that are not UTF-8 replaced.
fn text(name: &Text) -> String {
    String::from_utf8_lossy(name.as_bytes()).into_owned()
}

/// The constants' serde form: each value in [`crate::float`]'s form, which keeps its bits.
mod floats {
    use schemars::{Schema, SchemaGenerator, json_schema};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    /// The form's JSON Schema: an object of arrays of [`crate::float::json_schema`]'s values.
    pub(super) fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "additionalProperties": { "type": "array", "items": crate::float::json_schema(generator) }
        })
    }

    pub(super) fn serialize<S: Serializer>(
        constants: &BTreeMap<String, Vec<f32>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(constants.iter().map(|(name, values)| {
            let values: Vec<Element> = values.iter().copied().map(Element).collect();
            (name, values)
        }))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, Vec<f32>>, D::Error> {
        let constants = BTreeMap::<String, Vec<Element>>::deserialize(deserializer)?;
        Ok(constants
            .into_iter()
            .map(|(name, values)| (name, values.into_iter().map(|value| value.0).collect()))
            .collect())
    }

    /// An `f32` in [`crate::float`]'s form.
    struct Element(f32);

    impl Serialize for Element {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            crate::float::serialize(&self.0, serializer)
        }
    }

    impl<'de> Deserialize<'de> for Element {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            crate::float::deserialize(deserializer).map(Self)
        }
    }
}
