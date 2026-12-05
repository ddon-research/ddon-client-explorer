//! The document's text form as the arguments name it, and as a file's extension does.

use crate::document::TextForm;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use std::path::Path;

/// The parser of a `--to` argument: `json` or `yaml`.
pub(crate) fn parser() -> impl TypedValueParser<Value = TextForm> {
    PossibleValuesParser::new([TextForm::Json.extension(), TextForm::Yaml.extension()]).map(
        |form: String| {
            if form == TextForm::Yaml.extension() {
                TextForm::Yaml
            } else {
                TextForm::Json
            }
        },
    )
}

/// The form a document's extension names (`json`, `yaml` or `yml`, without case).
pub(crate) fn form_of(path: &Path) -> Option<TextForm> {
    TextForm::of_extension(path.extension()?.to_str()?)
}
