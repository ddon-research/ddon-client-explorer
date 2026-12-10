//! Stage-import staging confirmation and GUI-document fallback for [`super::EditBuffer`].

use super::{EditKey, EditValidation, IoNotice};
use crate::export_io::{self, StageImportOutcome};
use crate::state::{Message, Opener, State};
use ddon_export::modding::buffer::InterchangeMetadata;
use ddon_export::modding::validate::ValidationError;

impl Opener {
    /// Delivers a validated stage-import outcome for user confirmation before staging.
    pub fn stage_import_ready(&self, outcome: StageImportOutcome) {
        let _ = self
            .sender
            .send(Message::Edit(super::EditMessage::StageImportReady(outcome)));
        (self.repaint)();
    }
}

impl State {
    pub(super) fn on_stage_import_ready(&mut self, outcome: StageImportOutcome) {
        if outcome.staged.is_empty() {
            self.edits.last_io_notice = Some(IoNotice {
                is_error: false,
                message: format!(
                    "Stage st{:04} import ({}): all {} file(s) unchanged",
                    outcome.stage, outcome.scene_name, outcome.unchanged_count
                ),
            });
            return;
        }
        self.edits.pending_stage_import = Some(outcome);
    }

    /// Commits every staged edit from the open stage-import confirmation modal into the edit
    /// buffer.
    pub fn confirm_stage_import(&mut self) -> Result<String, String> {
        let outcome = self
            .edits
            .pending_stage_import
            .take()
            .ok_or_else(|| "no stage import confirmation is open".to_owned())?;
        let count = outcome.staged.len();
        for item in outcome.staged {
            let meta = InterchangeMetadata {
                document_name: item.label,
                sidecar: None,
                notes: outcome.summary_lines.clone(),
            };
            self.stage_raw_edit(item.key, item.class, item.bytes, Some(meta))?;
        }
        let message = format!(
            "Staged {count} edit(s) from stage st{:04}: {}",
            outcome.stage,
            outcome.summary_lines.join("; ")
        );
        self.edits.last_io_notice = Some(IoNotice {
            is_error: false,
            message: message.clone(),
        });
        Ok(message)
    }

    /// Dismisses the open stage-import confirmation modal without staging edits.
    pub fn cancel_stage_import(&mut self) {
        self.edits.pending_stage_import = None;
    }

    pub(super) fn try_stage_gui_document(
        &mut self,
        key: &EditKey,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let base = self.resolve_base_bytes(key)?;
        let staged = export_io::import_gui_document_bytes(
            key.clone(),
            self.client_build().layout(),
            &base,
            file_name,
            bytes,
        )?;
        let meta = InterchangeMetadata {
            document_name: staged.label.clone(),
            sidecar: None,
            notes: Vec::new(),
        };
        self.stage_raw_edit(staged.key, staged.class, staged.bytes, Some(meta))?;
        Ok(format!(
            "Staged GUI document `{file_name}` for {}",
            key.entry
        ))
    }
}

/// Returns the first blocking failure reason from `validation`: an error message, then a
/// class load finding, then a round-trip tolerance failure, falling back to `"validation failed"`.
#[must_use]
pub(crate) fn first_validation_failure(validation: &EditValidation) -> &str {
    validation
        .errors
        .first()
        .map(|e| e.message.as_str())
        .or_else(|| validation.findings.first().map(String::as_str))
        .or(validation.round_trip_exceeded.as_deref())
        .unwrap_or("validation failed")
}

pub(super) fn error_validation(message: String) -> EditValidation {
    EditValidation {
        errors: vec![ValidationError {
            pointer: None,
            message,
        }],
        ..EditValidation::default()
    }
}
