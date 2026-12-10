//! A dependency tree's nodes: each resource, where it was found or why not, the resources it
//! names, and the counts of a tree's statuses.

use super::Origin;
use crate::deps::{Edge, ResourceKey};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A resource of a dependency tree: how its parent names it, its key, where it was found or
/// why not, and the resources it names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// How the parent names it; `None` for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<Edge>,
    /// The resource.
    pub key: ResourceKey,
    /// Where its file was found, or why it was not.
    pub origin: Origin,
    /// Why the file found does not read, where it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// What of the resource a reader read and did not use, each with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_applied: Vec<String>,
    /// The resources it names, sorted by edge and key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// A node's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Found, read where it names others, and wholly used.
    Resolved,
    /// Missing: drawn at run time, no file holds it.
    RunTimeOnly,
    /// Missing: no route found it.
    Absent,
    /// Missing: found, and its file does not read.
    Unreadable,
    /// Found and read, with parts a reader did not use.
    NotApplied,
}

impl Status {
    /// Whether the status is a missing one.
    pub fn missing(self) -> bool {
        matches!(self, Self::RunTimeOnly | Self::Absent | Self::Unreadable)
    }
}

/// A node with the edges from the root to it.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    /// The edges from the root, joined by `/`; empty for the root.
    pub path: String,
    /// The node.
    pub node: &'a Node,
}

/// How many of a tree's nodes have each status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Completeness {
    /// Found, read where they name others, and wholly used.
    pub resolved: usize,
    /// Missing, whatever the reason.
    pub missing: usize,
    /// Of the missing, those drawn at run time.
    pub run_time_only: usize,
    /// Found and read, with parts a reader did not use.
    pub not_applied: usize,
}

impl fmt::Display for Completeness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} resolved, {} missing ({} run-time only), {} not applied",
            self.resolved, self.missing, self.run_time_only, self.not_applied
        )
    }
}

/// How strictly an export judges its tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strictness {
    /// Nothing missing or not applied is a finding.
    Lenient,
    /// Each missing node but one drawn at run time is a finding.
    Missing,
    /// Each missing node but one drawn at run time, and each node not applied, is a finding.
    MissingAndNotApplied,
}

impl Completeness {
    /// How many findings the tree holds as `strictness` judges it.
    pub fn findings(&self, strictness: Strictness) -> usize {
        let missing = self.missing - self.run_time_only;
        match strictness {
            Strictness::Lenient => 0,
            Strictness::Missing => missing,
            Strictness::MissingAndNotApplied => missing + self.not_applied,
        }
    }
}

impl Node {
    /// The node's status: missing first, then not applied.
    pub fn status(&self) -> Status {
        match (&self.origin, &self.unreadable) {
            (Origin::RunTimeOnly { .. }, _) => Status::RunTimeOnly,
            (Origin::Absent { .. }, _) => Status::Absent,
            (_, Some(_)) => Status::Unreadable,
            _ if !self.not_applied.is_empty() => Status::NotApplied,
            _ => Status::Resolved,
        }
    }

    /// Why the node is missing, where it is.
    pub fn why(&self) -> Option<String> {
        match (&self.origin, &self.unreadable) {
            (Origin::RunTimeOnly { holder }, _) => {
                Some(format!("run-time only: a render target in {holder}"))
            }
            (Origin::Absent { tried, held_as }, _) => {
                let routes = if tried.is_empty() {
                    "no route".to_owned()
                } else {
                    tried.join(", ")
                };
                let held = if held_as.is_empty() {
                    String::new()
                } else {
                    format!("; the archives hold it as {}", held_as.join(", "))
                };
                Some(format!("absent from {routes}{held}"))
            }
            (_, Some(why)) => Some(format!("unreadable: {why}")),
            _ => None,
        }
    }

    /// The nodes of the tree, the root first and each before its children.
    pub fn walk(&self) -> Vec<Placed<'_>> {
        let mut nodes = vec![Placed {
            path: String::new(),
            node: self,
        }];
        self.collect("", &mut nodes);
        nodes
    }

    fn collect<'a>(&'a self, path: &str, nodes: &mut Vec<Placed<'a>>) {
        for child in &self.children {
            let edge = child
                .edge
                .as_ref()
                .map_or_else(String::new, ToString::to_string);
            let child_path = if path.is_empty() {
                edge
            } else {
                format!("{path}/{edge}")
            };
            nodes.push(Placed {
                path: child_path.clone(),
                node: child,
            });
            child.collect(&child_path, nodes);
        }
    }

    /// Calls `visit` on every node of the tree, the root first and each before its children.
    pub fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Self)) {
        visit(self);
        for child in &mut self.children {
            child.visit_mut(visit);
        }
    }

    /// How many of the tree's nodes have each status.
    pub fn completeness(&self) -> Completeness {
        let mut completeness = Completeness::default();
        for placed in self.walk() {
            match placed.node.status() {
                Status::Resolved => completeness.resolved += 1,
                Status::NotApplied => completeness.not_applied += 1,
                Status::RunTimeOnly => {
                    completeness.missing += 1;
                    completeness.run_time_only += 1;
                }
                Status::Absent | Status::Unreadable => completeness.missing += 1,
            }
        }
        completeness
    }
}
