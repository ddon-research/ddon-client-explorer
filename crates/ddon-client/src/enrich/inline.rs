//! A name as the fields a readable document writes beside the field it explains: one row per
//! kind, the field's key with the row's suffix, and the name's value.
//!
//! | Kind | Field | Value |
//! |---|---|---|
//! | an enum value | `<key>_name` | its enumerator |
//! | a flag set | `<key>_names` | each set flag's enumerator, a list |
//! | a message index or key | `<key>_text` | the message's text |
//! | a stage, quest, item, NPC, enemy, enemy group, named enemy, job, area, field area, spot or land id | `<key>_name` | its name |
//! | a stage number's area | `<key>_area_name` | the area's name, beside the stage number |
//! | a `cResPath` | `<key>_path` | the resource's path |
//!
//! A name with a description (an item's, an achievement's, a skill's) also writes
//! `<key>_description`, and one with a translation writes `<field>_japanese` and
//! `<field>_english` after its own field (`<key>_description_japanese` and
//! `<key>_description_english` after `<key>_description`, and `<key>_japanese` / `<key>_english`
//! beside a direct message list).

use super::{DerivedValue, NameKind, Named};
use crate::Text;
use crate::document::Inline;
use serde_json::Value;

/// The suffix of the field a name of `kind` writes, and whether its value is a list.
const fn suffix(kind: NameKind) -> (&'static str, Shape) {
    match kind {
        NameKind::Enum
        | NameKind::Stage
        | NameKind::StageId
        | NameKind::Quest
        | NameKind::Item
        | NameKind::Npc
        | NameKind::Enemy
        | NameKind::EnemyGroup
        | NameKind::NamedEnemy
        | NameKind::Job
        | NameKind::Area
        | NameKind::FieldArea
        | NameKind::Spot
        | NameKind::Land
        | NameKind::Parameter
        | NameKind::Skill
        | NameKind::Event => ("name", Shape::One),
        NameKind::Flags => ("names", Shape::List),
        NameKind::Message => ("text", Shape::One),
        NameKind::StageArea => ("area_name", Shape::One),
        NameKind::Resource => ("path", Shape::One),
        NameKind::Command => ("command", Shape::One),
        NameKind::Translation | NameKind::Derived => ("", Shape::One),
    }
}

/// Whether a name's field holds one value or a list.
#[derive(Clone, Copy)]
enum Shape {
    One,
    List,
}

/// The separator between the enumerators of a flag set's name.
const FLAGS: &str = " / ";

/// `text` as a document writes it.
fn value(text: &Text) -> Value {
    serde_json::to_value(text).unwrap_or(Value::Null)
}

impl Inline for Named {
    /// A stage number's area is named at `<stage>.area`; it is written beside the stage number.
    fn anchor<'p>(&self, place: &'p str) -> &'p str {
        match self.kind {
            NameKind::StageArea => place.strip_suffix(".area").unwrap_or(place),
            NameKind::Command => place.strip_suffix(".command").unwrap_or(place),
            NameKind::Derived => place.rsplit_once('#').map_or(place, |(base, _)| base),
            _ => place,
        }
    }

    fn fields(&self, key: &str) -> Vec<(String, Value)> {
        if self.kind == NameKind::Derived {
            let field = match &self.name {
                Text::Utf8(name) => name.clone(),
                Text::Bytes(_) => return Vec::new(),
            };
            let value = match &self.derived {
                Some(DerivedValue::Int(n)) => Value::from(*n),
                Some(DerivedValue::Bool(b)) => Value::from(*b),
                Some(DerivedValue::Text(s)) => Value::from(s.as_str()),
                None => return Vec::new(),
            };
            return vec![(field, value)];
        }
        if self.kind == NameKind::Translation {
            let mut fields = Vec::new();
            if let Some(japanese) = &self.japanese {
                fields.push((format!("{key}_japanese"), Value::from(japanese.as_str())));
            }
            if let Some(english) = &self.english {
                fields.push((format!("{key}_english"), Value::from(english.as_str())));
            }
            return fields;
        }
        let (suffix, shape) = suffix(self.kind);
        let field = format!("{key}_{suffix}");
        let name = match (shape, &self.name) {
            (Shape::List, Text::Utf8(names)) => {
                Value::Array(names.split(FLAGS).map(Value::from).collect())
            }
            (_, name) => value(name),
        };
        let mut fields = vec![(field.clone(), name)];
        if let Some(japanese) = &self.japanese {
            fields.push((format!("{field}_japanese"), Value::from(japanese.as_str())));
        }
        if let Some(english) = &self.english {
            fields.push((format!("{field}_english"), Value::from(english.as_str())));
        }
        if let Some(description) = &self.description {
            let desc_field = format!("{key}_description");
            fields.push((desc_field.clone(), value(description)));
            if let Some(japanese) = &self.description_japanese {
                fields.push((
                    format!("{desc_field}_japanese"),
                    Value::from(japanese.as_str()),
                ));
            }
            if let Some(english) = &self.description_english {
                fields.push((
                    format!("{desc_field}_english"),
                    Value::from(english.as_str()),
                ));
            }
        }
        fields
    }
}
