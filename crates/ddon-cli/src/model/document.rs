//! A model's vertex attributes as accessors of the glTF document it is written as.

use super::attributes::{Attribute, Values};
use crate::gltf_builder::{Builder, Stored, Use, vector};
use gltf::json::accessor::ComponentType;
use gltf::json::{Accessor, Index};

impl Builder {
    /// An accessor over an attribute's values.
    pub(super) fn attribute(&mut self, attribute: &Attribute, count: usize) -> Index<Accessor> {
        let width = attribute.values.width();
        let kind = vector(width);
        let positions = attribute.semantic == gltf::json::mesh::Semantic::Positions;
        let stored = match &attribute.values {
            Values::F32 { values, .. } => Stored {
                bytes: values
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect(),
                count,
                component: ComponentType::F32,
                kind,
                normalised: false,
                bounds: positions.then_some((values.as_slice(), width)),
            },
            Values::U8Normalised { values, .. } | Values::U8 { values, .. } => Stored {
                bytes: values.clone(),
                count,
                component: ComponentType::U8,
                kind,
                normalised: matches!(attribute.values, Values::U8Normalised { .. }),
                bounds: None,
            },
            Values::U16 { values, .. } => Stored {
                bytes: values
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect(),
                count,
                component: ComponentType::U16,
                kind,
                normalised: false,
                bounds: None,
            },
        };
        self.accessor(&stored, Use::Vertices)
    }
}
