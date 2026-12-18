//! Pure document validation, SHA-256 hashing, and tolerance-based measurement judgment for
//! mod entries.

use super::ModdingError;
use crate::document::{self, DocumentError, TextForm};
use crate::{collision, model, motion};
use ddon_client::Layout;
use ddon_client::catalog;
use sha2::{Digest, Sha256};
use std::io;

/// The SHA-256 digest of `data`, encoded as lowercase hexadecimal.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(data))
}

/// A structured validation error with an optional RFC 6901 JSON Pointer to the offending value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    /// RFC 6901 JSON Pointer (for example `/data/tbl2/adjust_param/V256/records/0/param`),
    /// where the error names a field path.
    pub pointer: Option<String>,
    /// Human-readable reason the document or resource was refused.
    pub message: String,
}

/// The outcome of validating a JSON or YAML resource document in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    /// Whether the document imported cleanly, matched the expected class, round-tripped byte
    /// for byte, and produced no class load findings.
    pub valid: bool,
    /// The class named by the document, once parsed.
    pub class: Option<&'static str>,
    /// The layout the document compiled into, once parsed.
    pub layout: Option<Layout>,
    /// The compiled resource bytes, when import succeeded.
    pub bytes: Option<Vec<u8>>,
    /// Parse, class-mismatch, or serialization errors.
    pub errors: Vec<ValidationError>,
    /// Load-level findings reported by [`ddon_client::catalog::ClassInfo::findings`].
    pub findings: Vec<String>,
}

/// Converts a dot-and-bracket path (such as `data.tbl2.achievement.V2.records[3].id`) into an
/// RFC 6901 JSON Pointer (`/data/tbl2/achievement/V2/records/3/id`).
#[must_use]
pub fn dot_path_to_json_pointer(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "." {
        return "/".to_owned();
    }
    let mut out = String::new();
    let mut segment = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '.' => push_pointer_segment(&mut out, &mut segment),
            '[' => {
                push_pointer_segment(&mut out, &mut segment);
                let mut index = String::new();
                for next in chars.by_ref() {
                    if next == ']' {
                        break;
                    }
                    index.push(next);
                }
                push_pointer_segment(&mut out, &mut index);
            }
            _ => segment.push(ch),
        }
    }
    push_pointer_segment(&mut out, &mut segment);
    if out.is_empty() { "/".to_owned() } else { out }
}

fn push_pointer_segment(out: &mut String, segment: &mut String) {
    if segment.is_empty() {
        return;
    }
    out.push('/');
    for ch in segment.drain(..) {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            other => out.push(other),
        }
    }
}

/// Extracts a structured [`ValidationError`] (with an RFC 6901 JSON Pointer when present) from
/// a [`DocumentError`].
#[must_use]
pub fn error_from_document(error: &DocumentError) -> ValidationError {
    let message = error.to_string();
    match error {
        DocumentError::UnknownClass(_) => ValidationError {
            pointer: Some("/class".to_owned()),
            message,
        },
        DocumentError::Family { .. } => ValidationError {
            pointer: Some("/data".to_owned()),
            message,
        },
        DocumentError::PixelsName(_)
        | DocumentError::PixelsRead { .. }
        | DocumentError::PixelsLength { .. } => ValidationError {
            pointer: Some("/data/texture".to_owned()),
            message,
        },
        DocumentError::Json(_) | DocumentError::Yaml(_) => {
            let pointer = extract_located_pointer(&message);
            ValidationError { pointer, message }
        }
        DocumentError::Schema(_)
        | DocumentError::Collision { .. }
        | DocumentError::Unplaced(_)
        | DocumentError::Enriched => ValidationError {
            pointer: None,
            message,
        },
    }
}

/// Parses a `serde_path_to_error` prefix embedded in a JSON/YAML error message into an RFC 6901
/// JSON Pointer.
fn extract_located_pointer(message: &str) -> Option<String> {
    let body = message
        .strip_prefix("the JSON: ")
        .or_else(|| message.strip_prefix("the YAML: "))
        .unwrap_or(message);
    let (candidate, _) = body.split_once(": ")?;
    if candidate.is_empty()
        || candidate.contains(' ')
        || !candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '[' | ']' | '-' | '$'))
    {
        return None;
    }
    Some(dot_path_to_json_pointer(candidate))
}

/// What a compiled file of `class` has that its game load would not accept as written
/// ([`ddon_client::catalog::ClassInfo::findings`]).
///
/// # Errors
///
/// The bytes do not read under `class` in `layout`.
pub fn document_findings(
    class: &str,
    bytes: &[u8],
    layout: Layout,
) -> Result<Vec<String>, ModdingError> {
    catalog::by_class(class).map_or(Ok(Vec::new()), |info| {
        info.findings(bytes, layout).map_err(ModdingError::from)
    })
}

/// Validates a JSON or YAML resource document in memory: imports it, checks `expected_class` if
/// given, runs [`ddon_client::catalog::ClassInfo::findings`], and verifies byte-for-byte
/// round-trip serialization.
pub fn validate_document(
    document: &[u8],
    form: TextForm,
    expected_class: Option<&str>,
    layout: Option<Layout>,
    pixels: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> ValidationReport {
    let imported = match document::import(document, form, layout, pixels) {
        Ok(imported) => imported,
        Err(error) => {
            return ValidationReport {
                valid: false,
                class: None,
                layout: None,
                bytes: None,
                errors: vec![error_from_document(&error)],
                findings: Vec::new(),
            };
        }
    };
    let mut errors = Vec::new();
    if let Some(expected) = expected_class
        && imported.class != expected
    {
        errors.push(ValidationError {
            pointer: Some("/class".to_owned()),
            message: format!(
                "expected class `{expected}`, but the document declares `{}`",
                imported.class
            ),
        });
    }
    let findings = match document_findings(imported.class, &imported.bytes, imported.layout) {
        Ok(found) => found,
        Err(error) => {
            errors.push(ValidationError {
                pointer: None,
                message: error.to_string(),
            });
            Vec::new()
        }
    };
    if let Some(info) = catalog::by_class(imported.class) {
        match info.round_trip(&imported.bytes, imported.layout) {
            Ok(written) if written == imported.bytes => {}
            Ok(_) => errors.push(ValidationError {
                pointer: None,
                message: "the compiled entry does not write back to its own bytes".to_owned(),
            }),
            Err(error) => errors.push(ValidationError {
                pointer: None,
                message: error.to_string(),
            }),
        }
    }
    let valid = errors.is_empty() && findings.is_empty();
    ValidationReport {
        valid,
        class: Some(imported.class),
        layout: Some(imported.layout),
        bytes: Some(imported.bytes),
        errors,
        findings,
    }
}

/// Round-trip tolerances used to judge built mod entries against their edited sources.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    /// Maximum allowed vertex position drift in centimetres for a model.
    pub position_tolerance: f32,
    /// Maximum allowed rotation drift in degrees for a motion or camera list.
    pub rotation_tolerance: f32,
    /// Maximum allowed translation drift in centimetres for a motion or camera list.
    pub translation_tolerance: f32,
    /// Maximum allowed channel difference (out of 255) for a texture texel.
    pub texel_tolerance: u8,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self {
            position_tolerance: 0.01,
            rotation_tolerance: 0.5,
            translation_tolerance: 0.01,
            texel_tolerance: 32,
        }
    }
}

/// Per-channel texel difference metrics comparing a built texture against its edited image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureDistance {
    /// Total texels compared.
    pub texels: usize,
    /// Number of texels with any differing channel.
    pub differing: usize,
    /// Largest single-channel absolute difference out of 255.
    pub largest: u8,
}

/// How far a built entry lies from its edited file, in the file's own unit.
#[derive(Debug, Clone)]
pub enum Measured {
    /// Whether the built entry is byte-identical to what the document writes.
    Document {
        /// `true` when the bytes match exactly.
        identical: bool,
    },
    /// Vertex position distance for a model.
    Model(model::Distance),
    /// Geometry position or shape distance for a collision mesh or object collision.
    Collision(collision::CollisionDistance),
    /// Channel rotation and translation distance for a motion list.
    Motion(motion::Distance),
    /// Eye and target translation distance for a camera list.
    Camera(motion::Distance),
    /// Per-channel texel difference for a texture.
    Texture(TextureDistance),
}

/// The verdict of comparing a [`Measured`] entry against [`Tolerances`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgment {
    /// Short kind label (`document`, `model`, `motion`, `camera`, `texture`).
    pub kind: &'static str,
    /// Tab-separated summary line of the measured metrics and active tolerance.
    pub summary: String,
    /// Failure description when the measurement exceeded its tolerance or compared nothing.
    pub exceeded: Option<String>,
}

/// Judges `measured` against `tolerances`.
#[must_use]
pub fn judge(tolerances: &Tolerances, measured: &Measured) -> Judgment {
    let nothing = |compared: usize| {
        (compared == 0).then(|| "nothing of the edited file is in the built entry".to_owned())
    };
    match measured {
        Measured::Document { identical: true } => Judgment {
            kind: "document",
            summary: "identical".to_owned(),
            exceeded: None,
        },
        Measured::Document { identical: false } => Judgment {
            kind: "document",
            summary: "differs".to_owned(),
            exceeded: Some("the built entry is not the file the document writes".to_owned()),
        },
        Measured::Model(distance) => {
            let tolerance = tolerances.position_tolerance;
            let past = (distance.largest > tolerance).then(|| {
                format!(
                    "a vertex lies {:.4} cm from the edited document's, past the {tolerance} cm \
                     of --position-tolerance",
                    distance.largest
                )
            });
            Judgment {
                kind: "model",
                summary: format!(
                    "primitives {}\tvertices {}\tlargest position distance {:.4} cm\ttolerance \
                     {tolerance} cm",
                    distance.primitives, distance.vertices, distance.largest
                ),
                exceeded: nothing(distance.vertices).or(past),
            }
        }
        Measured::Collision(distance) => judge_collision(tolerances, distance),
        Measured::Motion(distance) | Measured::Camera(distance) => judge_animation(
            tolerances,
            distance,
            matches!(measured, Measured::Camera(_)),
        ),
        Measured::Texture(distance) => {
            let tolerance = tolerances.texel_tolerance;
            let past = (distance.largest > tolerance).then(|| {
                format!(
                    "a texel's channel lies {} levels from the edited image's, past the \
                     {tolerance} of --texel-tolerance",
                    distance.largest
                )
            });
            Judgment {
                kind: "texture",
                summary: format!(
                    "texels {}\tdiffering {}\tlargest channel difference {} of 255\ttolerance \
                     {tolerance}",
                    distance.texels, distance.differing, distance.largest
                ),
                exceeded: nothing(distance.texels).or(past),
            }
        }
    }
}

fn judge_collision(tolerances: &Tolerances, distance: &collision::CollisionDistance) -> Judgment {
    let tolerance = tolerances.position_tolerance;
    let past = (distance.largest > tolerance).then(|| {
        format!(
            "a collision point lies {:.4} cm from the edited document's, past the {tolerance} \
             cm of --position-tolerance",
            distance.largest
        )
    });
    let noun = match distance.kind {
        collision::Kind::Mesh => "parts",
        collision::Kind::Object => "shapes",
    };
    let empty_check = (distance.items > 0 && distance.points == 0)
        .then(|| "nothing of the edited file is in the built entry".to_owned());
    Judgment {
        kind: "collision",
        summary: format!(
            "{noun} {}\tpoints {}\tlargest position distance {:.4} cm\ttolerance {tolerance} cm",
            distance.items, distance.points, distance.largest
        ),
        exceeded: empty_check.or(past),
    }
}

fn judge_animation(tolerances: &Tolerances, distance: &motion::Distance, camera: bool) -> Judgment {
    let (turn, shift) = (
        tolerances.rotation_tolerance,
        tolerances.translation_tolerance,
    );
    let past = if distance.rotation > turn {
        Some(format!(
            "a rotation lies {:.4} degrees from the edited document's, past the {turn} \
             degrees of --rotation-tolerance",
            distance.rotation
        ))
    } else if distance.translation > shift {
        Some(format!(
            "a translation lies {:.4} cm from the edited document's, past the {shift} \
             cm of --translation-tolerance",
            distance.translation
        ))
    } else {
        None
    };
    let turned = if camera {
        String::new()
    } else {
        format!(
            "\tlargest rotation {:.4} degrees\ttolerance {turn} degrees",
            distance.rotation
        )
    };
    let nothing = (distance.channels == 0)
        .then(|| "nothing of the edited file is in the built entry".to_owned());
    Judgment {
        kind: if camera { "camera" } else { "motion" },
        summary: format!(
            "animations {}\tchannels {}{turned}\tlargest translation {:.4} cm\ttolerance \
             {shift} cm",
            distance.animations, distance.channels, distance.translation
        ),
        exceeded: nothing.or(past),
    }
}

/// Checks whether a compiled document of `class` round-trips byte for byte in `layout`.
///
/// # Errors
///
/// The bytes do not read under `class` in `layout`.
pub fn measure_document_round_trip(
    class: &str,
    bytes: &[u8],
    layout: Layout,
) -> Result<Measured, ModdingError> {
    let Some(info) = catalog::by_class(class) else {
        return Ok(Measured::Document { identical: true });
    };
    let written = info.round_trip(bytes, layout)?;
    Ok(Measured::Document {
        identical: written == bytes,
    })
}

/// Combined validation, reference-integrity, and round-trip judgment for an edited entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditValidation {
    /// Parse, class-mismatch, or serialization errors with optional RFC 6901 JSON Pointers.
    pub errors: Vec<ValidationError>,
    /// Class load findings from [`ddon_client::catalog::ClassInfo::findings`].
    pub findings: Vec<String>,
    /// Missing resource references introduced by the edit.
    pub reference_warnings: Vec<String>,
    /// Summary line from round-trip tolerance judgment.
    pub round_trip_summary: Option<String>,
    /// Failure description when the round-trip check exceeded its tolerance.
    pub round_trip_exceeded: Option<String>,
}

impl EditValidation {
    /// Whether validation passed with no errors, load findings, or tolerance failures.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty() && self.findings.is_empty() && self.round_trip_exceeded.is_none()
    }

    /// Number of non-blocking reference warnings.
    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.reference_warnings.len()
    }
}

/// Context identifying an entry under validation against its base client bytes.
#[derive(Debug, Clone, Copy)]
pub struct EntryValidationContext<'a> {
    /// Class name (for example `rAdjustParam`).
    pub class: &'static str,
    /// Class DTI type id.
    pub type_id: u32,
    /// Entry path with `/` separators and extension.
    pub entry: &'a str,
    /// Base client bytes before editing.
    pub base_bytes: &'a [u8],
    /// Target platform layout.
    pub layout: Layout,
}

/// Validates an edited JSON or YAML document against `ctx`, checking schema import, class
/// findings, round-trip tolerances, and (when `resolver` is given) newly added references.
/// Returns the [`EditValidation`] and the compiled bytes when import succeeded.
pub fn validate_edited_document(
    ctx: &EntryValidationContext<'_>,
    text: &str,
    form: TextForm,
    resolver: Option<&ddon_client::resolve::Resolver<'_>>,
) -> (EditValidation, Option<Vec<u8>>) {
    let report = validate_document(text.as_bytes(), form, Some(ctx.class), None, |_| {
        extract_texture_pixels(ctx.class, ctx.base_bytes, ctx.layout)
    });
    let mut validation = EditValidation {
        errors: report.errors,
        findings: report.findings,
        reference_warnings: Vec::new(),
        round_trip_summary: None,
        round_trip_exceeded: None,
    };
    let Some(bytes) = report.bytes else {
        return (validation, None);
    };
    let effective = EntryValidationContext {
        layout: report.layout.unwrap_or(ctx.layout),
        ..*ctx
    };
    populate_reference_and_tolerance(&effective, &bytes, resolver, &mut validation);
    (validation, Some(bytes))
}

/// Validates compiled replacement bytes against `ctx`, checking class findings, round-trip
/// tolerances, and (when `resolver` is given) newly added references.
#[must_use]
pub fn validate_edited_bytes(
    ctx: &EntryValidationContext<'_>,
    edited_bytes: &[u8],
    resolver: Option<&ddon_client::resolve::Resolver<'_>>,
) -> EditValidation {
    let mut validation = EditValidation::default();
    match document_findings(ctx.class, edited_bytes, ctx.layout) {
        Ok(findings) => validation.findings = findings,
        Err(error) => validation.errors.push(ValidationError {
            pointer: None,
            message: error.to_string(),
        }),
    }
    populate_reference_and_tolerance(ctx, edited_bytes, resolver, &mut validation);
    validation
}

fn populate_reference_and_tolerance(
    ctx: &EntryValidationContext<'_>,
    edited_bytes: &[u8],
    resolver: Option<&ddon_client::resolve::Resolver<'_>>,
    validation: &mut EditValidation,
) {
    if let Some(resolver) = resolver {
        let reading = ddon_client::deps::Reading {
            layout: ctx.layout,
            effect: None,
            objects: None,
        };
        let path = ctx
            .entry
            .rsplit_once('.')
            .map_or(ctx.entry, |(stem, _)| stem)
            .replace('/', "\\");
        let compared = super::references::ComparedEntry {
            type_id: ctx.type_id,
            path: &path,
            client: ctx.base_bytes,
            built: edited_bytes,
        };
        match super::references::missing_references(&compared, resolver, &reading) {
            Ok(missing) => {
                validation.reference_warnings = missing
                    .into_iter()
                    .map(|item| item.format_message())
                    .collect();
            }
            Err(error) => validation.reference_warnings.push(error.to_string()),
        }
    }
    match measure_document_round_trip(ctx.class, edited_bytes, ctx.layout) {
        Ok(measured) => {
            let judgment = judge(&Tolerances::default(), &measured);
            validation.round_trip_summary = Some(format!("{} {}", judgment.kind, judgment.summary));
            validation.round_trip_exceeded = judgment.exceeded;
        }
        Err(error) => validation.round_trip_exceeded = Some(error.to_string()),
    }
}

/// Concatenates the raw pixel subresources of an `rTexture` file in `layout`.
///
/// # Errors
///
/// `class` is not `rTexture`, the texture does not read, or its version is opaque.
pub fn extract_texture_pixels(class: &str, bytes: &[u8], layout: Layout) -> io::Result<Vec<u8>> {
    use ddon_client::core::Resource;
    use ddon_client::texture::Texture;
    if class != Texture::CLASS {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    let texture =
        Texture::read(bytes, layout).map_err(|error| io::Error::other(error.to_string()))?;
    let subresources = match texture {
        Texture::V209d(image) | Texture::Va09d(image) => image.subresources,
        Texture::Unknown { .. } => return Err(io::Error::from(io::ErrorKind::NotFound)),
    };
    let mut out = Vec::new();
    for slice in subresources {
        out.extend_from_slice(&slice);
    }
    Ok(out)
}
