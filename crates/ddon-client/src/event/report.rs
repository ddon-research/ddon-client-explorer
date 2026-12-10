//! Structured completeness reporting for resolved event timelines.

use super::TimelineResolution;
use super::classify::{ResourceCategory, ResourceScope, classify_resource};
use crate::deps::ResourceKey;
use crate::dti::class_of;
use crate::resolve::{Completeness, Node, Origin, Status};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Where a resolved resource was located.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionSource {
    /// Inside the event's own archive.
    OwnArchive,
    /// Inside another archive in the client `ArchiveIndex`.
    Indexed,
    /// As a loose file under the client's native folder or loose roots.
    Loose,
}

/// One resolved resource entry in the event completeness report.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ResolvedEntry {
    /// The resource key.
    pub key: ResourceKey,
    /// The resource's class name, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain category.
    pub category: ResourceCategory,
    /// Export scope classification.
    pub scope: ResourceScope,
    /// How it was found.
    pub source: ResolutionSource,
    /// The archive path (under `rom`) or loose file path where it was found.
    pub location: String,
    /// Entry record index when held in an archive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<usize>,
}

/// One missing, run-time-only, or unreadable resource entry in the event completeness report.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct MissingEntry {
    /// The resource key.
    pub key: ResourceKey,
    /// The resource's class name, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain category.
    pub category: ResourceCategory,
    /// Export scope classification.
    pub scope: ResourceScope,
    /// Node status (`absent`, `run_time_only`, `unreadable`).
    pub status: Status,
    /// Why it is missing or unreadable.
    pub reason: String,
    /// Other classes the archives hold this path as, when absent under the expected class.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_as: Vec<String>,
    /// Sorted list of timeline/edge paths that reference this resource.
    pub referenced_by: Vec<String>,
}

/// One resource found in the client whose class has no schema reader or is not applied.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct NotAppliedEntry {
    /// The resource key.
    pub key: ResourceKey,
    /// The resource's class name, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Domain category.
    pub category: ResourceCategory,
    /// Reasons it was not applied.
    pub reasons: Vec<String>,
    /// Where its file was found.
    pub location: String,
}

/// A timeline unit whose DTI id has no known class name in the DTI table.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct UnrecognizedUnit {
    /// The timeline `.sdl` key string.
    pub timeline: String,
    /// The unit's track name.
    pub name: String,
    /// The unknown DTI id.
    pub dti_id: u32,
}

/// A referenced resource whose DTI id has no known class in the DTI tables.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct UnrecognizedResource {
    /// The resource key.
    pub key: ResourceKey,
    /// The unknown DTI id.
    pub type_id: u32,
    /// Sorted list of timeline/edge paths that reference this resource.
    pub referenced_by: Vec<String>,
}

/// Structured completeness report over an event's timelines and transitive dependencies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct EventCompleteness {
    /// Node-level completeness counts summed across all walked timeline trees.
    pub counts: Completeness,
    /// Unique resolved resources, sorted by key.
    pub resolved: Vec<ResolvedEntry>,
    /// Unique missing, run-time-only, or unreadable resources, sorted by key.
    pub missing: Vec<MissingEntry>,
    /// Unique found resources whose reader is absent or not applied, sorted by key.
    pub not_applied: Vec<NotAppliedEntry>,
    /// Non-exported and out-of-scope resource keys grouped by category.
    pub non_exported: BTreeMap<ResourceCategory, Vec<ResourceKey>>,
    /// Unique referenced resources counted by category.
    pub by_category: BTreeMap<ResourceCategory, usize>,
    /// Unit counts across all timelines, keyed by `Unit::class()` (or `unknown(0x...)`).
    pub unit_classes: BTreeMap<String, usize>,
    /// Units whose DTI id has no known class name.
    pub unrecognized_units: Vec<UnrecognizedUnit>,
    /// Resources whose DTI id has no known class in the DTI tables.
    pub unrecognized_resources: Vec<UnrecognizedResource>,
}

/// Origin location details for resolved and not-applied entries.
pub(super) fn origin_location(
    origin: &Origin,
) -> Option<(ResolutionSource, String, Option<usize>)> {
    match origin {
        Origin::OwnArchive {
            archive, record, ..
        } => Some((ResolutionSource::OwnArchive, archive.clone(), Some(*record))),
        Origin::Indexed {
            archive, record, ..
        } => Some((ResolutionSource::Indexed, archive.clone(), Some(*record))),
        Origin::Loose { file } => Some((ResolutionSource::Loose, file.clone(), None)),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => None,
    }
}

/// Accumulator used while folding timeline trees into [`EventCompleteness`].
#[derive(Default)]
struct Collector {
    resolved: BTreeMap<ResourceKey, ResolvedEntry>,
    missing: BTreeMap<ResourceKey, MissingBuilder>,
    not_applied: BTreeMap<ResourceKey, NotAppliedEntry>,
    non_exported: BTreeMap<ResourceCategory, BTreeSet<ResourceKey>>,
    categories: BTreeMap<ResourceCategory, BTreeSet<ResourceKey>>,
    unit_classes: BTreeMap<String, usize>,
    unrecognized_units: BTreeSet<UnrecognizedUnit>,
    unrecognized_resources: BTreeMap<ResourceKey, (u32, BTreeSet<String>)>,
}

struct MissingBuilder {
    entry: MissingEntry,
    refs: BTreeSet<String>,
}

impl Collector {
    fn record_timeline(&mut self, timeline: &TimelineResolution, counts: &mut Completeness) {
        let tree_counts = timeline.tree.completeness();
        counts.resolved += tree_counts.resolved;
        counts.missing += tree_counts.missing;
        counts.run_time_only += tree_counts.run_time_only;
        counts.not_applied += tree_counts.not_applied;

        let timeline_label = timeline.key.to_string();
        for unit in &timeline.units {
            let class_label = unit
                .class
                .clone()
                .unwrap_or_else(|| format!("unknown(0x{:08x})", unit.dti_id));
            *self.unit_classes.entry(class_label).or_default() += 1;
            if unit.class.is_none() {
                self.unrecognized_units.insert(UnrecognizedUnit {
                    timeline: timeline_label.clone(),
                    name: unit.name.clone(),
                    dti_id: unit.dti_id,
                });
            }
        }

        for placed in timeline.tree.walk() {
            if placed.node.edge.is_none() {
                continue;
            }
            let ref_path = format!("{timeline_label}/{}", placed.path);
            self.record_node(placed.node, ref_path);
        }
    }

    fn record_node(&mut self, node: &Node, ref_path: String) {
        let (class, category, scope) = classify_resource(&node.key, &node.origin);
        self.categories
            .entry(category)
            .or_default()
            .insert(node.key.clone());
        if !matches!(scope, ResourceScope::Exportable) {
            self.non_exported
                .entry(category)
                .or_default()
                .insert(node.key.clone());
        }
        if category == ResourceCategory::Unrecognized
            && let Some(type_id) = node.key.type_id()
            && class_of(type_id).is_none()
        {
            self.unrecognized_resources
                .entry(node.key.clone())
                .or_insert_with(|| (type_id, BTreeSet::new()))
                .1
                .insert(ref_path.clone());
        }
        self.record_status(node, class, category, scope, ref_path);
    }

    fn record_status(
        &mut self,
        node: &Node,
        class: Option<String>,
        category: ResourceCategory,
        scope: ResourceScope,
        ref_path: String,
    ) {
        let status = node.status();
        match status {
            Status::Resolved => {
                if let Some((source, location, record)) = origin_location(&node.origin) {
                    self.resolved
                        .entry(node.key.clone())
                        .or_insert(ResolvedEntry {
                            key: node.key.clone(),
                            class,
                            category,
                            scope,
                            source,
                            location,
                            record,
                        });
                }
            }
            Status::NotApplied => {
                let location = origin_location(&node.origin)
                    .map_or_else(String::new, |(_, location, _)| location);
                self.not_applied
                    .entry(node.key.clone())
                    .or_insert(NotAppliedEntry {
                        key: node.key.clone(),
                        class,
                        category,
                        reasons: node.not_applied.clone(),
                        location,
                    });
            }
            Status::RunTimeOnly | Status::Absent | Status::Unreadable => {
                let held_as = match &node.origin {
                    Origin::Absent { held_as, .. } => held_as.clone(),
                    _ => Vec::new(),
                };
                let reason = node.why().unwrap_or_default();
                let entry =
                    self.missing
                        .entry(node.key.clone())
                        .or_insert_with(|| MissingBuilder {
                            entry: MissingEntry {
                                key: node.key.clone(),
                                class,
                                category,
                                scope,
                                status,
                                reason,
                                held_as,
                                referenced_by: Vec::new(),
                            },
                            refs: BTreeSet::new(),
                        });
                entry.refs.insert(ref_path);
            }
        }
    }

    fn finish(self, counts: Completeness) -> EventCompleteness {
        let mut resolved: Vec<ResolvedEntry> = self.resolved.into_values().collect();
        resolved.sort_by_key(|entry| (entry.key.to_string(), entry.key.clone()));

        let mut missing: Vec<MissingEntry> = self
            .missing
            .into_values()
            .map(|mut builder| {
                builder.entry.referenced_by = builder.refs.into_iter().collect();
                builder.entry
            })
            .collect();
        missing.sort_by_key(|entry| (entry.key.to_string(), entry.key.clone()));

        let mut not_applied: Vec<NotAppliedEntry> = self.not_applied.into_values().collect();
        not_applied.sort_by_key(|entry| (entry.key.to_string(), entry.key.clone()));

        let non_exported = self
            .non_exported
            .into_iter()
            .map(|(cat, keys)| {
                let mut sorted: Vec<ResourceKey> = keys.into_iter().collect();
                sorted.sort_by_key(|key| (key.to_string(), key.clone()));
                (cat, sorted)
            })
            .collect();
        let by_category = self
            .categories
            .into_iter()
            .map(|(cat, keys)| (cat, keys.len()))
            .collect();
        let unrecognized_resources = self
            .unrecognized_resources
            .into_iter()
            .map(|(key, (type_id, refs))| UnrecognizedResource {
                key,
                type_id,
                referenced_by: refs.into_iter().collect(),
            })
            .collect();
        EventCompleteness {
            counts,
            resolved,
            missing,
            not_applied,
            non_exported,
            by_category,
            unit_classes: self.unit_classes,
            unrecognized_units: self.unrecognized_units.into_iter().collect(),
            unrecognized_resources,
        }
    }
}

/// Builds a deduplicated, ordered [`EventCompleteness`] summary across all resolved timelines.
pub(super) fn build_completeness(timelines: &[TimelineResolution]) -> EventCompleteness {
    let mut collector = Collector::default();
    let mut counts = Completeness::default();
    for timeline in timelines {
        collector.record_timeline(timeline, &mut counts);
    }
    collector.finish(counts)
}
