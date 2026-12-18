//! Pure `Effect` object inspection, lookup, patching, and input-layout resolution helpers.

use super::{Effect, HANDLE_ID_SHIFT, INPUTLAYOUT, Object, ObjectBody, object_id};
use thiserror::Error;

/// Why looking up, patching, or resolving objects on an [`Effect`] failed.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EffectEditError {
    /// Numeric object index is out of bounds or refers to an empty (`None`) slot.
    #[error("no object at index {index} (count {count})")]
    IndexOutOfBounds { index: usize, count: usize },
    /// No object matched the requested name.
    #[error("no object named `{selector}`")]
    NotFound { selector: String },
    /// Multiple objects matched the case-insensitive name lookup.
    #[error(
        "object `{selector}` is ambiguous ({count} matches: {details}); pass a numeric object index instead"
    )]
    AmbiguousLookup {
        selector: String,
        count: usize,
        details: String,
    },
    /// No slot in the effect matched the imported object to patch.
    #[error("no matching object `{name}` (kind {kind}) in base .mfx")]
    NoMatchingObject { name: String, kind: &'static str },
    /// Multiple slots matched the imported object even after disambiguating by `index`.
    #[error("object `{name}` (kind {kind}) is ambiguous ({count} matching slots: {slots})")]
    AmbiguousPatch {
        name: String,
        kind: &'static str,
        count: usize,
        slots: String,
    },
    /// More than four vertex streams were given for `SHADER_INPUT::layouts`.
    #[error("at most 4 input layout stream names are allowed, got {count}")]
    TooManyInputStreams { count: usize },
    /// A named `INPUTLAYOUT` object is missing from the effect.
    #[error("no INPUTLAYOUT object named `{name}`")]
    MissingInputLayout { name: String },
}

impl Effect {
    /// Returns the first table slot whose object body is [`ObjectBody::Kept`], if any.
    #[must_use]
    pub fn first_kept_object(&self) -> Option<(usize, &Object)> {
        self.objects.iter().enumerate().find_map(|(index, slot)| {
            let object = slot.as_ref()?;
            matches!(object.body, ObjectBody::Kept(_)).then_some((index, object))
        })
    }

    /// Returns whether any object in the effect is kept as opaque bytes ([`ObjectBody::Kept`]).
    #[must_use]
    pub fn has_kept_objects(&self) -> bool {
        self.first_kept_object().is_some()
    }

    /// Looks up a non-null object by decimal table index or case-insensitive name, refusing
    /// ambiguous names.
    pub fn object_by_index_or_name(
        &self,
        selector: &str,
    ) -> Result<(usize, &Object), EffectEditError> {
        if let Ok(index) = selector.parse::<usize>() {
            let obj = self
                .object(index)
                .ok_or(EffectEditError::IndexOutOfBounds {
                    index,
                    count: self.objects.len(),
                })?;
            return Ok((index, obj));
        }
        let matches: Vec<(usize, &Object)> = self
            .objects
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let obj = slot.as_ref()?;
                let name = obj.name.as_ref()?;
                String::from_utf8_lossy(name.as_bytes())
                    .eq_ignore_ascii_case(selector)
                    .then_some((index, obj))
            })
            .collect();
        match matches.as_slice() {
            [] => Err(EffectEditError::NotFound {
                selector: selector.to_owned(),
            }),
            &[only] => Ok(only),
            _ => {
                let details: Vec<String> = matches
                    .iter()
                    .map(|(index, obj)| {
                        let kind = obj.kind_name().unwrap_or("other");
                        let name = obj.name.as_ref().map_or_else(
                            || "-".to_owned(),
                            |n| String::from_utf8_lossy(n.as_bytes()).into_owned(),
                        );
                        format!("{index} ({kind} `{name}`)")
                    })
                    .collect();
                Err(EffectEditError::AmbiguousLookup {
                    selector: selector.to_owned(),
                    count: matches.len(),
                    details: details.join(", "),
                })
            }
        }
    }

    /// Patches the matching object slot in `self.objects` with `imported`, disambiguating
    /// named collisions by `Object::index`.
    pub fn patch_object(&mut self, imported: Object) -> Result<usize, EffectEditError> {
        let display_name = imported.name.as_ref().map_or_else(
            || "<unnamed>".to_owned(),
            |n| String::from_utf8_lossy(n.as_bytes()).into_owned(),
        );
        let kind_name = imported.kind_name().unwrap_or("other");
        let candidates = self.matching_object_slots(&imported);

        let idx = match candidates.as_slice() {
            [] => {
                return Err(EffectEditError::NoMatchingObject {
                    name: display_name,
                    kind: kind_name,
                });
            }
            &[only] => only,
            many => {
                let by_index: Vec<usize> = if imported.name.is_some() {
                    many.iter()
                        .copied()
                        .filter(|&i| {
                            self.objects[i]
                                .as_ref()
                                .is_some_and(|existing| existing.index == imported.index)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                if let &[only] = by_index.as_slice() {
                    only
                } else {
                    let slots: Vec<String> = many.iter().map(ToString::to_string).collect();
                    return Err(EffectEditError::AmbiguousPatch {
                        name: display_name,
                        kind: kind_name,
                        count: many.len(),
                        slots: slots.join(", "),
                    });
                }
            }
        };

        self.objects[idx] = Some(imported);
        Ok(idx)
    }

    /// Resolves up to 4 `INPUTLAYOUT` object names into `SHADER_INPUT::layouts` handles.
    pub fn resolve_input_layout_handles(
        &self,
        streams: &[&str],
    ) -> Result<[u32; 4], EffectEditError> {
        if streams.len() > 4 {
            return Err(EffectEditError::TooManyInputStreams {
                count: streams.len(),
            });
        }
        let mut layouts = [0_u32; 4];
        for (slot, &name) in streams.iter().enumerate() {
            let found = self.objects.iter().flatten().any(|obj| {
                obj.kind == INPUTLAYOUT
                    && obj
                        .name
                        .as_ref()
                        .is_some_and(|obj_name| obj_name.as_bytes() == name.as_bytes())
            });
            if !found {
                return Err(EffectEditError::MissingInputLayout {
                    name: name.to_owned(),
                });
            }
            layouts[slot] = object_id(name.as_bytes()) << HANDLE_ID_SHIFT;
        }
        Ok(layouts)
    }

    fn matching_object_slots(&self, imported: &Object) -> Vec<usize> {
        if let Some(ref name) = imported.name {
            let exact: Vec<usize> = self
                .objects
                .iter()
                .enumerate()
                .filter_map(|(idx, slot)| {
                    let existing = slot.as_ref()?;
                    (existing.name.as_ref() == Some(name) && existing.kind == imported.kind)
                        .then_some(idx)
                })
                .collect();
            if !exact.is_empty() {
                return exact;
            }
            let target_id = object_id(name.as_bytes());
            self.objects
                .iter()
                .enumerate()
                .filter_map(|(idx, slot)| {
                    let existing = slot.as_ref()?;
                    (existing.kind == imported.kind
                        && existing
                            .name
                            .as_ref()
                            .is_some_and(|n| object_id(n.as_bytes()) == target_id))
                    .then_some(idx)
                })
                .collect()
        } else {
            self.objects
                .iter()
                .enumerate()
                .filter_map(|(idx, slot)| {
                    let existing = slot.as_ref()?;
                    (existing.name.is_none()
                        && existing.kind == imported.kind
                        && existing.hash == imported.hash
                        && existing.index == imported.index)
                        .then_some(idx)
                })
                .collect()
        }
    }
}
