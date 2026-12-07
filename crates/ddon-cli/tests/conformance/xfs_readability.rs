//! The standalone XFS classes' graphs as their readable documents hold them: per class, the
//! graphs each rule set refuses to the model's form, by why, and the values with no reading,
//! by type.

use crate::support::rom;
use ddon_client::Layout;
use ddon_client::catalog::by_extension;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Family;
use ddon_client::dti::{extension_of, name_of};
use ddon_client::core::Resource as _;
use ddon_client::xfs::{Class, QuestList, Values, Xfs, XfsFile, readability};
use ddon_client_fs::archive_paths;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// One class's graphs.
#[derive(Default)]
struct Tally {
    graphs: usize,
    /// The graphs the rules before forward references and escaped names refuse, by why.
    before: BTreeMap<&'static str, usize>,
    /// The graphs the rules now refuse, by why.
    after: BTreeMap<&'static str, usize>,
    /// The values with no reading, by `MtProperty::TYPE`.
    raw: BTreeMap<u8, usize>,
}

#[test]
#[ignore = "milestone: every XFS entry of every archive"]
fn every_xfs_graph_s_refusals_and_raw_values_by_class() {
    let Some(rom) = rom() else {
        return;
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let archives = archive_paths(&rom).expect("the folder lists");
    let graphs: Vec<(&'static str, Xfs)> = archives
        .par_iter()
        .flat_map_iter(|relative| {
            let bytes = std::fs::read(rom.join(relative)).expect("the archive reads");
            let Ok(Archive::Resources(archive)) = Archive::read(&bytes, &cipher) else {
                return Vec::new();
            };
            archive
                .entries
                .iter()
                .filter_map(|entry| {
                    let format = by_extension(&extension_of(entry.info().type_id))?;
                    if format.family != Family::Xfs {
                        return None;
                    }
                    let data = entry.inflate().ok()?.data;
                    match QuestList::read(&data, Layout::Pc).ok()?.0 {
                        XfsFile::V15(graph) => Some((format.class, graph)),
                        XfsFile::Unknown { .. } => None,
                    }
                })
                .collect()
        })
        .collect();
    let mut classes: BTreeMap<&str, Tally> = BTreeMap::new();
    for (class, graph) in &graphs {
        let tally = classes.entry(class).or_default();
        tally.graphs += 1;
        if let Some(why) = refusal_before(graph) {
            *tally.before.entry(why).or_insert(0) += 1;
        }
        let now = readability(graph);
        if let Some(why) = now.refused {
            *tally.after.entry(why.name()).or_insert(0) += 1;
        }
        for (kind, values) in now.raw {
            *tally.raw.entry(kind).or_insert(0) += values;
        }
    }
    for (class, tally) in &classes {
        eprintln!(
            "conformance: XFS readability {class}: graphs {} refused before {:?} after {:?} raw by type {:?}",
            tally.graphs, tally.before, tally.after, tally.raw
        );
    }
    assert!(classes.len() >= 21, "{} XFS classes", classes.len());
}

/// Why the readable form refused `graph` before references could name a later object and a
/// name that is not UTF-8 or starts with `$` had a key: the first rule it breaks, in the order
/// the export tried them.
fn refusal_before(graph: &Xfs) -> Option<&'static str> {
    let classes: Vec<String> = graph
        .objects
        .iter()
        .map(|object| name_of(object.dti).map_or_else(|| format!("{:#010x}", object.dti), str::to_owned))
        .collect();
    if classes.iter().collect::<BTreeSet<_>>().len() != classes.len() {
        return Some("shared class");
    }
    for object in &graph.objects {
        let mut seen = BTreeSet::new();
        for property in &object.properties {
            match std::str::from_utf8(property.name.as_bytes()) {
                Ok(name) if name.starts_with('$') => return Some("name starts with $"),
                Ok(name) => {
                    if !seen.insert(name) {
                        return Some("shared key");
                    }
                }
                Err(_) => return Some("name not UTF-8"),
            }
        }
    }
    let mut seen = BTreeMap::new();
    let mut ids = BTreeSet::new();
    let mut why = None;
    walk(&graph.root, &mut |class| match class {
        Class::Instance { object, id, .. } => {
            if !ids.insert(*id) {
                why.get_or_insert("shared id");
            }
            seen.insert(*id, *object);
        }
        Class::Reference { object, id } => match seen.get(id) {
            None => _ = why.get_or_insert("reference before its target"),
            Some(target) if target != object => _ = why.get_or_insert("target type"),
            Some(_) => {}
        },
        Class::Null { .. } => {}
    });
    if why.is_some() {
        return why;
    }
    let mut count = None;
    walk(&graph.root, &mut |class| {
        if let Class::Instance {
            object, properties, ..
        } = class
        {
            match graph.objects.get(usize::from(*object)) {
                None => _ = count.get_or_insert("no type"),
                Some(record) if record.properties.len() != properties.len() => {
                    _ = count.get_or_insert("property count");
                }
                Some(_) => {}
            }
        }
    });
    count
}

fn walk(class: &Class, visit: &mut impl FnMut(&Class)) {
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

