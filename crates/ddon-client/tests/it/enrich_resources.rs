//! Enrichment of `cResPath` ids through its public entries: each id an archive entry has named by
//! its class, its path and its document; an id no entry has, one of a class the table lacks, and
//! every id of an enricher given no resources left unnamed; and an id of 0, which names no
//! resource, left out.

use ddon_client::Text;
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enrich::{Enricher, NameKind, Named, ResourceFile, Resources, Unnamed};
use rstest::rstest;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

/// A record of struct `shape` holding `values` in `field`, one value as itself and several as
/// a list.
struct Record {
    shape: &'static str,
    field: &'static str,
    values: Vec<u64>,
}

impl Serialize for Record {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut record = serializer.serialize_struct(self.shape, 1)?;
        match self.values.as_slice() {
            [value] => record.serialize_field(self.field, value)?,
            values => record.serialize_field(self.field, values)?,
        }
        record.end()
    }
}

/// The id of the resource of class `class` at `path`; class 0x7fff_fff0 where the table lacks
/// the class.
fn id(class: &str, path: &str) -> ResPathId {
    ResPathId::of(
        type_id_of_class(class).unwrap_or(0x7fff_fff0),
        path.as_bytes(),
    )
}

const MODEL: &str = r"om\om0001\model\om0001";
const ZONE: &str = r"scr\st0100\etc\st0100_zone";
const COLLISION: &str = r"om\om0001\collision\om0001";

/// The archives' resources: a model, a zone and a collision, and one of a class the table
/// lacks.
fn resources() -> Resources {
    let held: BTreeMap<ResPathId, ResourceFile> = [
        ("rModel", MODEL, "obj/om/om0001.arc", "mod"),
        ("rZone", ZONE, "stage/st0100/st0100.arc", "zon"),
        ("rObjCollision", COLLISION, "obj/om/om0001.arc", "col"),
        ("rNoSuchClass", MODEL, "obj/om/om0001.arc", "xyz"),
    ]
    .into_iter()
    .map(|(class, path, archive, extension)| {
        let folder = archive.trim_end_matches(".arc");
        let file = path.replace('\\', "/");
        let document = format!("{folder}/{file}.{extension}.json");
        let path = path.to_owned();
        (id(class, &path), ResourceFile { path, document })
    })
    .collect();
    Box::new(move |id| held.get(&id).cloned())
}

fn resource(class: &str, path: &str, document: &str) -> Named {
    Named {
        kind: NameKind::Resource,
        name: Text::from(path),
        gmd: None,
        message: None,
        enumeration: None,
        class: Some(class.to_owned()),
        document: Some(document.to_owned()),
        key: None,
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    }
}

/// Whether the enricher is given the archives' resources.
#[derive(Clone, Copy)]
enum Given {
    Resources,
    Nothing,
}

#[rstest]
#[case::an_object_s_model(
    "rOmParam", "OmParam", "model", vec![id("rModel", MODEL).0], Given::Resources,
    vec![("data[0].model", resource("rModel", MODEL, "obj/om/om0001/om/om0001/model/om0001.mod.json"))],
    vec![]
)]
#[case::a_stage_joint_s_zone(
    "rStageJoint", "JointInfo", "zone_status", vec![id("rZone", ZONE).0], Given::Resources,
    vec![("data[0].zone_status", resource("rZone", ZONE, "stage/st0100/st0100/scr/st0100/etc/st0100_zone.zon.json"))],
    vec![]
)]
#[case::each_element_of_a_list(
    "rOmParam", "OmParam", "collision",
    vec![0, id("rObjCollision", COLLISION).0, 0, 0], Given::Resources,
    vec![(
        "data[0].collision[1]",
        resource("rObjCollision", COLLISION, "obj/om/om0001/om/om0001/collision/om0001.col.json"),
    )],
    vec![]
)]
#[case::an_id_no_entry_has(
    "rStageCustomParts", "Info", "efc_color_zone", vec![id("rModel", ZONE).0], Given::Resources,
    vec![],
    vec![("data[0].efc_color_zone", id("rModel", ZONE).0)]
)]
#[case::a_class_the_table_lacks(
    "rOmParam", "OmParam", "model", vec![id("rNoSuchClass", MODEL).0], Given::Resources,
    vec![],
    vec![("data[0].model", id("rNoSuchClass", MODEL).0)]
)]
#[case::no_resources_given(
    "rEditStageParam", "Info", "sky_wep", vec![id("rModel", MODEL).0], Given::Nothing,
    vec![],
    vec![("data[0].sky_wep", id("rModel", MODEL).0)]
)]
#[case::an_id_of_zero("rOmParam", "OmParam", "model", vec![0], Given::Resources, vec![], vec![])]
#[case::a_field_no_rule_names(
    "rOmParam", "OmParam", "om_id", vec![id("rModel", MODEL).0], Given::Resources,
    vec![],
    vec![]
)]
fn each_resource_id_is_named(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] values: Vec<u64>,
    #[case] given: Given,
    #[case] named: Vec<(&str, Named)>,
    #[case] unnamed: Vec<(&str, u64)>,
) {
    let enricher = Enricher::new(|_: &str| None, None);
    let enricher = match given {
        Given::Resources => enricher.with_resources(resources()),
        Given::Nothing => enricher,
    };
    let records = vec![Record {
        shape,
        field,
        values,
    }];
    let enrichment = enricher.enrich(class, &records, "data");
    let named: Vec<(String, Named)> = named
        .into_iter()
        .map(|(place, named)| (place.to_owned(), named))
        .collect();
    let unnamed: Vec<Unnamed> = unnamed
        .into_iter()
        .map(|(place, value)| Unnamed {
            kind: NameKind::Resource,
            path: place.to_owned(),
            value: i128::from(value),
        })
        .collect();
    assert_eq!(enrichment.named.into_iter().collect::<Vec<_>>(), named);
    assert_eq!(enrichment.unnamed, unnamed);
}
