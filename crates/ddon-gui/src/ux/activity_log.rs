//! Bounded session activity log recording background jobs, I/O notices, cache warnings,
//! and stage/map diagnostics, with a collapsible bottom panel.

use super::{Message, State};
use eframe::egui::{Color32, RichText, ScrollArea, Ui};
use std::collections::VecDeque;

/// Maximum number of entries retained in [`ActivityLog`].
pub const MAX_ACTIVITY_ENTRIES: usize = 256;

/// Severity level of an [`ActivityEntry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivitySeverity {
    /// Informational job completion or status event.
    Info,
    /// Non-fatal warning (missing part, unreadable optional table, cache warning).
    Warning,
    /// Failure that prevented an action or load from succeeding.
    Error,
}

impl ActivitySeverity {
    /// Short badge label shown in the activity log.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Error => "ERR",
        }
    }
}

/// One event recorded in [`ActivityLog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEntry {
    /// Monotonic 1-based sequence number.
    pub seq: u64,
    /// Entry severity.
    pub severity: ActivitySeverity,
    /// Subsystem source tag (`"index"`, `"stage"`, `"edit"`, etc.).
    pub source: &'static str,
    /// Human-readable event description.
    pub message: String,
}

/// Bounded FIFO activity log with unread warning/error tracking.
#[derive(Debug, Clone)]
pub struct ActivityLog {
    entries: VecDeque<ActivityEntry>,
    next_seq: u64,
    seen_seq: u64,
    last_io_notice: Option<(bool, String)>,
    /// Whether the collapsible bottom Activity Log panel is expanded.
    pub open: bool,
    limit: usize,
}

impl Default for ActivityLog {
    fn default() -> Self {
        Self::with_limit(MAX_ACTIVITY_ENTRIES)
    }
}

impl ActivityLog {
    /// Creates a new log retaining at most `limit` entries (at least one).
    #[must_use]
    pub fn with_limit(limit: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            next_seq: 0,
            seen_seq: 0,
            last_io_notice: None,
            open: false,
            limit: limit.max(1),
        }
    }

    /// Appends a new entry, evicting the oldest if at capacity.
    pub fn push(
        &mut self,
        severity: ActivitySeverity,
        source: &'static str,
        message: impl Into<String>,
    ) {
        self.next_seq += 1;
        let seq = self.next_seq;
        if self.open {
            self.seen_seq = seq;
        }
        if self.entries.len() >= self.limit {
            self.entries.pop_front();
        }
        self.entries.push_back(ActivityEntry {
            seq,
            severity,
            source,
            message: message.into(),
        });
    }

    /// Entries in chronological order.
    #[must_use]
    pub const fn entries(&self) -> &VecDeque<ActivityEntry> {
        &self.entries
    }

    /// Number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no entries are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes all stored entries and resets unread alert counts.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.seen_seq = self.next_seq;
    }

    /// Marks all existing entries as seen.
    pub const fn mark_seen(&mut self) {
        self.seen_seq = self.next_seq;
    }

    /// Toggles panel visibility, marking entries seen when opened.
    pub const fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.mark_seen();
        }
    }

    /// Returns `(unread_errors, unread_warnings)` since the panel was last open or marked seen.
    #[must_use]
    pub fn unread_counts(&self) -> (usize, usize) {
        let mut errors = 0usize;
        let mut warnings = 0usize;
        for entry in &self.entries {
            if entry.seq <= self.seen_seq {
                continue;
            }
            match entry.severity {
                ActivitySeverity::Error => errors += 1,
                ActivitySeverity::Warning => warnings += 1,
                ActivitySeverity::Info => {}
            }
        }
        (errors, warnings)
    }

    /// Total unread errors plus warnings.
    #[must_use]
    pub fn total_unread_alerts(&self) -> usize {
        let (errors, warnings) = self.unread_counts();
        errors + warnings
    }

    /// Resets tracked I/O notice dedup state when opening a new client.
    pub fn reset_client(&mut self) {
        self.last_io_notice = None;
    }
}

impl State {
    /// Appends a diagnostic entry to [`Self::activity`].
    pub fn log_activity(
        &mut self,
        severity: ActivitySeverity,
        source: &'static str,
        message: impl Into<String>,
    ) {
        self.activity.push(severity, source, message);
    }

    pub(super) fn record_message_activity(&mut self, message: &Message) {
        if !self.record_client_and_record_activity(message) {
            self.record_stage_and_object_activity(message);
        }
    }

    fn record_client_and_record_activity(&mut self, message: &Message) -> bool {
        match message {
            Message::Open(client) => self.activity.push(
                ActivitySeverity::Info,
                "client",
                format!("Opening {}", client.name),
            ),
            Message::OpenFailed(why) => {
                self.activity
                    .push(ActivitySeverity::Error, "client", why.clone());
            }
            Message::Indexed(generation, res) | Message::Rescanned(generation, res)
                if *generation == self.generation =>
            {
                self.record_indexed_activity(res);
            }
            Message::Filtered(laid, Err(why)) if *laid == self.laid => {
                self.activity
                    .push(ActivitySeverity::Warning, "tree", why.clone());
            }
            Message::Read(sel, selected) if *sel == self.selection => {
                if let Err(why) = &selected.bytes {
                    self.activity.push(
                        ActivitySeverity::Error,
                        "record",
                        format!("{}: {why}", selected.entry.slashed()),
                    );
                }
            }
            Message::Text(ask, Err(why)) if *ask == self.text_ask => {
                self.activity
                    .push(ActivitySeverity::Warning, "text", why.clone());
            }
            Message::Picture(sel, Some(Err(why))) if *sel == self.selection => {
                self.activity
                    .push(ActivitySeverity::Warning, "2d", why.clone());
            }
            Message::Mesh(sel, Some(Err(why))) if *sel == self.selection => {
                self.activity
                    .push(ActivitySeverity::Warning, "3d", why.clone());
            }
            Message::Sounds(sel, Some(Err(why))) if *sel == self.selection => {
                self.activity
                    .push(ActivitySeverity::Warning, "sound", why.clone());
            }
            Message::ContentIndexed(generation, _) if *generation == self.generation => {
                self.activity.push(
                    ActivitySeverity::Info,
                    "search",
                    "Content search index ready",
                );
            }
            _ => return false,
        }
        true
    }

    fn record_indexed_activity(&mut self, res: &std::io::Result<crate::client::Indexed>) {
        match res {
            Ok(indexed) => {
                self.activity.push(
                    ActivitySeverity::Info,
                    "index",
                    format!(
                        "Indexed {} records in {} archives",
                        indexed.index.records(),
                        indexed.index.archive_count()
                    ),
                );
                if let Some(warn) = &indexed.unwritten {
                    self.activity.push(
                        ActivitySeverity::Warning,
                        "cache",
                        format!("Cache not written: {warn}"),
                    );
                }
            }
            Err(why) => {
                self.activity
                    .push(ActivitySeverity::Error, "index", why.to_string());
            }
        }
    }

    fn record_stage_and_object_activity(&mut self, message: &Message) {
        match message {
            Message::Catalogue(generation, catalogue) if *generation == self.generation => {
                self.activity.push(
                    ActivitySeverity::Info,
                    "objects",
                    format!("Loaded {} game objects", catalogue.objects.len()),
                );
                for (kind, why) in &catalogue.unread {
                    self.activity.push(
                        ActivitySeverity::Warning,
                        "objects",
                        format!("{}: {why}", kind.title()),
                    );
                }
            }
            Message::ObjectFiles(choice, Err(why)) if *choice == self.game.choice => {
                self.activity
                    .push(ActivitySeverity::Warning, "objects", why.clone());
            }
            Message::StageTreePlanned(choice, res) if *choice == self.game.choice => {
                self.record_stage_tree_activity(res);
            }
            Message::StagePlanned(choice, Err(why)) if *choice == self.game.choice => {
                self.activity
                    .push(ActivitySeverity::Error, "stage", why.clone());
            }
            Message::StageLayoutsLoaded(choice, res) if *choice == self.game.choice => match res {
                Ok(bundle) => self.activity.push(
                    ActivitySeverity::Info,
                    "stage",
                    format!(
                        "Stage {} loaded {} layouts",
                        bundle.plan.number,
                        bundle.plan.layouts.len()
                    ),
                ),
                Err(why) => {
                    self.activity
                        .push(ActivitySeverity::Error, "stage", why.clone());
                }
            },
            Message::StageInstanced(choice, Err(why)) if *choice == self.game.choice => {
                self.activity
                    .push(ActivitySeverity::Warning, "stage", why.clone());
            }
            Message::StageMesh(choice, Err(why)) if *choice == self.game.choice => {
                self.activity
                    .push(ActivitySeverity::Warning, "3d", why.clone());
            }
            Message::MapPlanned(choice, res) if *choice == self.game.choice => match res {
                Ok(plan) => self.activity.push(
                    ActivitySeverity::Info,
                    "map",
                    format!(
                        "Map {} planned ({} floors, {} marks)",
                        plan.name,
                        plan.floors.len(),
                        plan.marks.len()
                    ),
                ),
                Err(why) => {
                    self.activity
                        .push(ActivitySeverity::Error, "map", why.clone());
                }
            },
            _ => {}
        }
    }

    fn record_stage_tree_activity(&mut self, res: &Result<super::StageTreeBundle, String>) {
        match res {
            Ok(bundle) => {
                let missing = bundle.plan.lines.len();
                let aux = bundle.meta.auxiliary_count;
                let (severity, msg) = if missing > 0 {
                    (
                        ActivitySeverity::Warning,
                        format!(
                            "Stage {} planned: {missing} missing parts ({aux} auxiliary)",
                            bundle.plan.number
                        ),
                    )
                } else {
                    (
                        ActivitySeverity::Info,
                        format!(
                            "Stage {} planned ({} places, {aux} auxiliary)",
                            bundle.plan.number,
                            bundle.plan.placed.len()
                        ),
                    )
                };
                self.activity.push(severity, "stage", msg);
            }
            Err(why) => {
                self.activity
                    .push(ActivitySeverity::Error, "stage", why.clone());
            }
        }
    }

    pub(super) fn sync_io_notice_activity(&mut self) {
        let current = self
            .edits
            .last_io_notice
            .as_ref()
            .map(|n| (n.is_error, n.message.clone()));
        if current == self.activity.last_io_notice {
            return;
        }
        if let Some((is_error, message)) = &current {
            let severity = if *is_error {
                ActivitySeverity::Error
            } else {
                ActivitySeverity::Info
            };
            self.activity.push(severity, "edit", message.clone());
        }
        self.activity.last_io_notice = current;
    }
}

/// Renders the collapsible bottom Activity Log panel.
pub(crate) fn panel(state: &mut State, ui: &mut Ui) {
    state.activity.mark_seen();
    ui.horizontal(|ui| {
        ui.strong("Activity Log");
        ui.label(format!("({} entries)", state.activity.len()));
        if ui.small_button("Clear").clicked() {
            state.activity.clear();
        }
        if ui.small_button("Hide").clicked() {
            state.activity.open = false;
        }
    });
    ui.separator();
    if state.activity.is_empty() {
        ui.weak("No activity recorded yet.");
        return;
    }
    let dark = ui.visuals().dark_mode;
    ScrollArea::vertical()
        .id_salt("activity_log_scroll")
        .max_height(130.0)
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for entry in state.activity.entries() {
                let color = severity_color(dark, entry.severity);
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(format!("#{:03}", entry.seq));
                    ui.label(RichText::new(entry.severity.label()).color(color).strong());
                    ui.weak(format!("[{}]", entry.source));
                    ui.label(&entry.message);
                });
            }
        });
}

const fn severity_color(dark: bool, severity: ActivitySeverity) -> Color32 {
    match (dark, severity) {
        (true, ActivitySeverity::Error) => Color32::from_rgb(255, 130, 130),
        (false, ActivitySeverity::Error) => Color32::from_rgb(180, 30, 30),
        (true, ActivitySeverity::Warning) => Color32::from_rgb(245, 200, 90),
        (false, ActivitySeverity::Warning) => Color32::from_rgb(165, 105, 10),
        (true, ActivitySeverity::Info) => Color32::from_rgb(150, 200, 255),
        (false, ActivitySeverity::Info) => Color32::from_rgb(30, 95, 175),
    }
}
