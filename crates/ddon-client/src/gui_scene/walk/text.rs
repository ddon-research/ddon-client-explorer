//! `cGUIObjMessage` and `cGUIObjText`: the string the caller gives, or else the message its
//! message id and key name in the screen's message package ([`MessageRef`]), laid out in the
//! font the object's `Font` names by [`FontFace`]'s rules, one textured quad per visible glyph.

use super::error::WalkSkipError;
use super::{Walk, control_fraction};
use crate::gui_font::{Font, FontChar};
use crate::gui_scene::place::Frame;
use crate::gui_scene::state::Prop;
use crate::gui_scene::state::Props;
use crate::gui_scene::{FontFace, MessageRef, Quad, Step, TextureSource, TextureUv, message_of};
use std::collections::BTreeMap;

/// A glyph placed in the object's frame: its cell and its page.
struct Placed {
    rect: [f32; 4],
    page: u32,
    texels: [f32; 4],
}

/// What a layout needs of an object's properties.
struct Style {
    scale: [f32; 2],
    letter_space: f32,
    line_space: f32,
    layout: i64,
}

impl Walk<'_> {
    /// A text object: its string's glyphs, or skipped where no string or font is given.
    pub(super) fn text(&mut self, props: &Props, frame: &Frame, node: &str) {
        let text = match self.string(props, node) {
            Ok(Some(text)) => text,
            Ok(None) => {
                self.report.unread("text set at run time, none given");
                self.skip(node, "its text is set at run time; none given");
                return;
            }
            Err(why) => {
                self.skip(node, &why.to_string());
                return;
            }
        };
        if text.contains('<') {
            self.report
                .unread("message tags (cGUIMessageAnalyzer::analyzeTag), drawn as characters");
        }
        self.report.texts.insert(node.to_owned(), text.clone());
        let text = &text;
        let font_id = props.int("Font", -1);
        let Some((id, face)) = u32::try_from(font_id)
            .ok()
            .and_then(|id| self.assets.fonts.get(&id).map(|face| (id, face)))
        else {
            self.skip(node, &format!("its Font {font_id} has no font read"));
            return;
        };
        for filter in ["FontFilter0", "FontFilter1"] {
            let value = props.int(filter, -1);
            if value != -1 {
                self.report
                    .unread(format!("font filter ({filter} {value})"));
            }
        }
        self.report
            .unread("text layout (inferred: lines and their placement, calcPosition not read)");
        let blend = match self.blend(props.int("BlendState", 1)) {
            Ok(blend) => blend,
            Err(why) => {
                self.skip(node, &why.to_string());
                return;
            }
        };
        let color = props
            .get("Color")
            .and_then(crate::gui_scene::state::Prop::vector)
            .unwrap_or([255.0; 4])
            .map(|channel| channel / 255.0);
        let (glyphs, missing) = layout(face, &style(props, &face.font), text, box_of(props));
        if missing > 0 {
            self.report
                .unread(format!("{node}: {missing} characters not in its font"));
        }
        for (at, glyph) in glyphs.into_iter().enumerate() {
            let [l, t, r, b] = glyph.rect;
            let corners = [[l, t], [r, t], [l, b], [r, b]].map(|corner| frame.point(corner));
            let [width, height] = face
                .page_sizes
                .get(usize::try_from(glyph.page).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or([1, 1])
                .map(to_f32);
            let [u0, v0, u1, v1] = glyph.texels;
            let (u0, u1, v0, v1) = (u0 / width, u1 / width, v0 / height, v1 / height);
            let quad = Quad {
                node: format!("{node}#{at}"),
                corners,
                colors: [color; 4],
                texture: Some(TextureUv {
                    source: TextureSource::FontPage {
                        font: id,
                        page: glyph.page,
                    },
                    uv: [[u0, v0], [u1, v0], [u0, v1], [u1, v1]],
                }),
                blend: blend.clone(),
                adjust: self.color,
            };
            self.drawn(&quad, "text");
            self.steps.push(Step::Draw(quad));
        }
    }
}

impl Walk<'_> {
    /// The string a text object shows: the caller's, by its node path or name; else the message
    /// the caller's or its own `MessageId` and `MessageIndex` name; `None` where neither is.
    fn string(&self, props: &Props, node: &str) -> Result<Option<String>, WalkSkipError> {
        if let Some(text) = by_node(&self.request.texts, node) {
            return Ok(Some(text.clone()));
        }
        let message = by_node(&self.request.messages, node)
            .cloned()
            .or_else(|| self.own_message(props));
        message.map(|message| self.message(&message)).transpose()
    }

    /// The object's own `MessageId` and `MessageIndex`, where both are set.
    fn own_message(&self, props: &Props) -> Option<MessageRef> {
        let id = u32::try_from(props.int("MessageId", -1)).ok()?;
        let offset = props.get("MessageIndex").and_then(Prop::int)?;
        let key = self.sections.string(u32::try_from(offset).ok()?)?;
        Some(MessageRef {
            id,
            key: String::from_utf8_lossy(key).into_owned(),
        })
    }

    /// The message `message` names in the screen's message packages.
    fn message(&self, message: &MessageRef) -> Result<String, WalkSkipError> {
        let MessageRef { id, key } = message;
        let package = self
            .assets
            .messages
            .get(id)
            .ok_or(WalkSkipError::MissingMessagePackage(*id))?;
        message_of(package, key)
            .map(str::to_owned)
            .map_err(|source| WalkSkipError::MessageLookup { id: *id, source })
    }
}

/// The caller's value for the node `node`, by its path or else its name.
fn by_node<'m, T>(map: &'m BTreeMap<String, T>, node: &str) -> Option<&'m T> {
    let name = node.rsplit('/').next().unwrap_or(node);
    map.get(node).or_else(|| map.get(name))
}

/// The object's `Size` box in its frame, placed by its `ControlPoint`: left, top, width, height.
fn box_of(props: &Props) -> [f32; 4] {
    let size = props
        .get("Size")
        .and_then(crate::gui_scene::state::Prop::vector)
        .unwrap_or_default();
    let point = props.int("ControlPoint", 0);
    let (w, h) = (size[0], size[1]);
    [
        -w * control_fraction(point & 3),
        -h * control_fraction((point >> 2) & 3),
        w,
        h,
    ]
}

fn style(props: &Props, font: &Font) -> Style {
    let base = to_f32(font.font_size.max(1));
    let size = props
        .get("FontSize")
        .and_then(crate::gui_scene::state::Prop::vector)
        .unwrap_or([base, base, 0.0, 0.0]);
    Style {
        scale: [size[0] / base, size[1] / base],
        letter_space: props.float("LetterSpace", 0.0),
        line_space: props.float("LineSpace", 0.0),
        layout: props.int("Layout", 0),
    }
}

/// `text`'s glyphs in `face`, placed in `bounds` (left, top, width, height) by `style`; and how
/// many characters the font lacks.
fn layout(face: &FontFace, style: &Style, text: &str, bounds: [f32; 4]) -> (Vec<Placed>, usize) {
    let font = &face.font;
    let [sx, sy] = style.scale;
    let line_height = (font.max_ascent + font.max_descent) * sy;
    let lines: Vec<Vec<Option<&FontChar>>> = text
        .split('\n')
        .map(|line| line.chars().map(|c| glyph(font, c)).collect())
        .collect();
    let missing = lines.iter().flatten().filter(|c| c.is_none()).count();
    let count = to_f32(u32::try_from(lines.len()).unwrap_or(1));
    let block = count.mul_add(line_height + style.line_space, -style.line_space);
    let [left, top, width, height] = bounds;
    let fraction = |value: i64| match value {
        1 => 0.5,
        2 => 1.0,
        _ => 0.0,
    };
    let mut line_top = (height - block).mul_add(fraction((style.layout >> 4) & 0xf), top);
    let mut placed = Vec::new();
    for line in &lines {
        let advance = |c: &FontChar| f32::from(c.w).mul_add(sx, style.letter_space);
        let found: Vec<&FontChar> = line.iter().flatten().copied().collect();
        let line_width = found.iter().map(|c| advance(c)).sum::<f32>()
            - if found.is_empty() {
                0.0
            } else {
                style.letter_space
            };
        let mut pen = (width - line_width).mul_add(fraction(style.layout & 0xf), left);
        for c in found {
            if !c.invisible && c.tw > 0 && c.th > 0 {
                let descent = font
                    .descents
                    .get(usize::from(c.descent_index))
                    .map_or(0.0, |descent| descent.0);
                let x = f32::from(c.offset).mul_add(sx, pen);
                let y = (font.max_ascent - (f32::from(c.th) - descent)).mul_add(sy, line_top);
                let (u, v) = (f32::from(c.u), f32::from(c.v));
                placed.push(Placed {
                    rect: [
                        x,
                        y,
                        f32::from(c.tw).mul_add(sx, x),
                        f32::from(c.th).mul_add(sy, y),
                    ],
                    page: u32::from(c.texture_index),
                    texels: [u, v, u + f32::from(c.tw), v + f32::from(c.th)],
                });
            }
            pen += advance(c);
        }
        line_top += line_height + style.line_space;
    }
    (placed, missing)
}

/// The glyph of `c` in `font`, whose characters are sorted by code.
fn glyph(font: &Font, c: char) -> Option<&FontChar> {
    let code = u32::from(c);
    font.chars
        .binary_search_by_key(&code, |glyph| glyph.code)
        .ok()
        .and_then(|at| font.chars.get(at))
}

#[expect(clippy::cast_precision_loss, reason = "a size or count far under 2^24")]
const fn to_f32(value: u32) -> f32 {
    value as f32
}
