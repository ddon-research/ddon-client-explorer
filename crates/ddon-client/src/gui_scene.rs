//! A screen (`rGUI`) as the draw list the game submits for one state: each drawn quad's
//! corners on the screen, its colours, its texture rectangle and its blend, and the stencil
//! masks around the nodes they clip, in the order `cGUIInstance::msgDraw` and
//! `cGUIObjRoot::msgDraw` draw them.
//!
//! - **Order:** each sibling list, instances and objects alike, sorted by `Priority` ascending
//!   and stable (`cGUIInstance::setPriority`, `cGUIObjRoot::msgPlay`'s bubble sort swaps only
//!   when the next is lower); walked depth first, a node before its children; later in front.
//! - **State:** a node's init parameters, then its sequence's, then each keyed parameter at the
//!   frame ([`state`]); an instance takes its init parameters.
//! - **Place:** [`place`]'s frames, the quad's corners from `Size` and `ControlPoint`.
//! - **Masks:** a polygon or texture whose `Mask` is 1, 2, 4 or 5 writes the stencil and is not
//!   drawn visibly; its children draw inside (1, 4) or outside (2, 5) it. At the top level 4
//!   is 1 and 5 is 2. Types 3 and 6 are alpha-map masks: the children's alpha is multiplied by
//!   the mask's (3), and 6 adds to the enclosing one (inferred: `applyAlphaMask`'s blend
//!   states are not read).
//! - **Texture sets:** `cGUIObjTextureSet`'s quads, the screen's vertices its extend data names
//!   (`cGUIObjTextureSet::setExtendData`, `draw`).
//! - **Text:** a `cGUIObjMessage`'s or `cGUIObjText`'s string, which code sets at run time, as
//!   the caller gives it, laid out in its font's glyphs (inferred, the rules on [`FontFace`]).
//! - **Colour adjusts:** a `cGUIObjColorAdjust` changes the colour of every quad under it, as
//!   [`ColorAdjust`] says.
//! - **Blend:** [`blend`]'s states, by `BlendState`.
//!
//! What the draw list leaves out is in the [`Report`]: each node skipped with its reason, and
//! each feature not read (font filters, included screens, a blend drawn in another's place, the
//! inferred rules) with its count.

pub mod blend;
mod curve;
pub mod place;
pub mod state;
mod walk;

use crate::gui::Screen;
use crate::gui_font::Font;
use crate::gui_message::Package;
use blend::{Blend, BlendStates};
use serde::Serialize;
use std::collections::BTreeMap;

/// The state a screen is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The sequence each animation plays, by name; an animation without it plays its first.
    pub sequence: String,
    /// The frame of the sequence.
    pub frame: f32,
    /// The target's width and height; `None` for the screen's `viewSize`.
    pub size: Option<[u32; 2]>,
    /// The instances set invisible at run time, by name, as the caller gives them.
    pub hidden: Vec<String>,
    /// The strings code sets on text objects, by the object's name or node path, as the caller
    /// gives them. A string given here is drawn in place of the object's message.
    pub texts: BTreeMap<String, String>,
    /// The messages code names on text objects (`cGUIObjMessage::setMessageId` and
    /// `setMessageIndexName`), by the object's name or node path, as the caller gives them; in
    /// place of the object's own `MessageId` and `MessageIndex`.
    pub messages: BTreeMap<String, MessageRef>,
}

/// A message of a screen's message package: the `MESSAGE` record's id (`MessageId`) and the
/// key in its rGUIMessage (`MessageIndex`).
///
/// `cGUIObjMessage::setMessageIndexName` (0x108B530) finds the record by id
/// (`rGUI::getMessageFromId`), the key in its package by name (`rGUIMessage::getIndex_0`, the
/// hash table's search by the name's hashes), and shows the message the key's `index` names
/// (`rGUIMessage::getMessage`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageRef {
    /// The `MESSAGE` record's id.
    pub id: u32,
    /// The key's name.
    pub key: String,
}

/// Why looking up a message in an `rGUIMessage` package failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GuiMessageError {
    /// No index entry matched the requested key name.
    #[error("no key {0}")]
    MissingKey(String),
    /// The matched index entry pointed past the package's message list.
    #[error("key {key} names message {index}, past the package's")]
    IndexOutOfBounds {
        /// Key name looked up.
        key: String,
        /// Out-of-range message index.
        index: u32,
    },
    /// The message bytes were not valid UTF-8.
    #[error("key {0}'s message is not UTF-8")]
    InvalidUtf8(String),
}

/// The message the key `key` names in `package`, as `cGUIObjMessage::setMessageIndexName` finds
/// it: the key by its name, then the message at its `index`.
///
/// # Errors
///
/// Why there is none: no key of that name, an index past the messages, a message not UTF-8.
pub fn message_of<'p>(package: &'p Package, key: &str) -> Result<&'p str, GuiMessageError> {
    let index = package
        .indices
        .iter()
        .find(|index| index.name.as_bytes() == key.as_bytes())
        .ok_or_else(|| GuiMessageError::MissingKey(key.to_owned()))?;
    let text = usize::try_from(index.index)
        .ok()
        .and_then(|at| package.messages.get(at))
        .ok_or_else(|| GuiMessageError::IndexOutOfBounds {
            key: key.to_owned(),
            index: index.index,
        })?;
    std::str::from_utf8(text.as_bytes()).map_err(|_| GuiMessageError::InvalidUtf8(key.to_owned()))
}

/// What a screen's records load that its scene reads, by record id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assets {
    /// Each `FONT` record's font.
    pub fonts: BTreeMap<u32, FontFace>,
    /// Each `MESSAGE` record's message package.
    pub messages: BTreeMap<u32, Package>,
}

/// A font a screen's `FONT` record names, with its pages' sizes in texels.
///
/// Text is laid out by these rules. Along a line they are `cGUIMessageAnalyzer::calcSize`'s
/// (0x107C520): the glyphs scaled by `FontSize`'s width over the font's `mFontSize` across and
/// by its height over it down; each glyph `offset` in and its cell `tw` by `th` wide, both
/// scaled; the next at its advance `w`, scaled, plus `LetterSpace`, the line's last letter space
/// taken off. The rest is inferred (`calcPosition` is not read): lines `maxAscent + maxDescent`
/// apart plus `LineSpace`; a glyph's cell top at the line's ascent less its height above its
/// descent; and the block placed in the object's `Size` by its `Layout`, `H | V << 4` (0 left or
/// top, 1 centre, 2 right or bottom), each line placed on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    /// The font.
    pub font: Font,
    /// Each page's width and height, by its index.
    pub page_sizes: Vec<[u32; 2]>,
}

/// A screen's draw list in one state, and what it leaves out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Scene {
    /// The target's width and height.
    pub size: [u32; 2],
    /// The steps, in submission order.
    pub steps: Vec<Step>,
    /// What was drawn, skipped and not read.
    pub report: Report,
}

/// One step of the draw list.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// A quad drawn.
    Draw(Quad),
    /// A stencil mask written by an invisible quad; the steps until its [`Step::EndMask`] draw
    /// inside or outside it.
    BeginMask {
        /// How the mask clips.
        kind: MaskKind,
        /// The mask's shape: the pixels where its alpha passes the test.
        quad: Quad,
    },
    /// The end of the innermost mask.
    EndMask,
}

/// `nGUI::MASK_TYPE`'s stencil masks, as they clip the nodes under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskKind {
    /// `MASK_TYPE_ON` (1): inside the mask, within the enclosing one.
    On,
    /// `MASK_TYPE_REVERSE` (2): outside the mask, within the enclosing one.
    Reverse,
    /// `MASK_TYPE_ON_ADD` (4) under another mask: its shape added to the enclosing mask's, and
    /// inside the sum.
    OnAdd,
    /// `MASK_TYPE_REVERSE_ADD` (5) under another mask: its shape added to the enclosing mask's,
    /// and outside the sum.
    ReverseAdd,
    /// `MASK_TYPE_ALPHA` (3): the alpha of the nodes under it multiplied by the mask's alpha
    /// there, and by the enclosing alpha masks'.
    Alpha,
    /// `MASK_TYPE_ALPHA_ADD` (6) under another alpha mask: its alpha added to the enclosing
    /// mask's, clamped to 1 (inferred: the write's blend state is not read); at the top level
    /// it is `Alpha`.
    AlphaAdd,
}

/// A quad: four corners, each with its colour and texture coordinate.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quad {
    /// The node, as the path of instance and object names to it.
    pub node: String,
    /// The corners on the screen, in pixels: left-top, right-top, left-bottom, right-bottom.
    pub corners: [[f32; 2]; 4],
    /// Each corner's colour, red, green, blue and alpha from 0 to 1.
    pub colors: [[f32; 4]; 4],
    /// The texture and each corner's coordinate in it; `None` for a polygon.
    pub texture: Option<TextureUv>,
    /// The blend.
    pub blend: Blend,
    /// The colour adjusts of the `cGUIObjColorAdjust` objects above the quad.
    pub adjust: ColorAdjust,
}

/// The colour change the GUI pixel shader applies to each quad's colour, the texel times the
/// vertex colour (`FGUICalcColor`, objects 2357 to 2360 of `DDOShaderPackage.mfx`): first
/// `col * fGUIColorScale + fGUIAmbientColor` (`FGUICalcColorScalingOn`), then, where a
/// saturation is set, `lerp(col, dot(col, (0.2989, 0.5866, 0.1145, 0)), fGUISaturationParam)`
/// (`FGUICalcColorAttributeOn`).
///
/// `cGUIObjColorAdjust::beginDraw` (0x1081E60) sets it for its children by its `ColorControl`,
/// and `endDraw` (0x1081F50) undoes it after them:
///
/// - **0:** `nGUI::Draw::pushColorConstantBuffer` (0x11BE5E0) with `ColorScale` and the
///   `AmbientColor` bytes over 255. Under another, the scale is the enclosing one's times its
///   own, and the ambient the enclosing ambient plus its own times the enclosing scale; at most
///   16 levels. `endDraw` pops it (0x11BE890).
/// - **1:** `nGUI::Draw::setColorAttribute` (0x11BEAF0) with `ColorScale`'s w, which `Saturation`
///   also sets (`setSaturation` writes `mColorScale.w`); the buffer is `(s, s, s, 0)`, so the
///   alpha keeps its value. `endDraw` turns the saturation off, whatever encloses it.
/// - **Others:** nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ColorAdjust {
    /// `fGUIColorScale`: red, green, blue and alpha multiplied.
    pub scale: [f32; 4],
    /// `fGUIAmbientColor`: red, green, blue and alpha added, from 0 to 1.
    pub ambient: [f32; 4],
    /// `fGUISaturationParam`'s value where the saturation is on: how far toward the luma.
    pub saturation: Option<f32>,
}

impl ColorAdjust {
    /// No change: `nGUI::Draw`'s state outside every colour adjust.
    pub const NONE: Self = Self {
        scale: [1.0; 4],
        ambient: [0.0; 4],
        saturation: None,
    };

    /// `color` as the pixel shader changes it.
    #[must_use]
    pub fn apply(&self, color: [f32; 4]) -> [f32; 4] {
        let scaled: [f32; 4] =
            std::array::from_fn(|at| color[at].mul_add(self.scale[at], self.ambient[at]));
        let Some(saturation) = self.saturation else {
            return scaled;
        };
        let luma = scaled[2].mul_add(0.1145, scaled[0].mul_add(0.2989, scaled[1] * 0.5866));
        let param = [saturation, saturation, saturation, 0.0];
        std::array::from_fn(|at| (luma - scaled[at]).mul_add(param[at], scaled[at]))
    }
}

impl Default for ColorAdjust {
    fn default() -> Self {
        Self::NONE
    }
}

/// A quad's texture and each corner's coordinate in it from 0 to 1 (`mTextureRect` in the
/// texture's pixels times the record's `invSize`; a glyph's cell over its page's size).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TextureUv {
    /// The texture.
    pub source: TextureSource,
    /// Each corner's coordinate, in the corners' order.
    pub uv: [[f32; 2]; 4],
}

/// The image a quad samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureSource {
    /// The screen's `TEXTURE` record of this id.
    Screen {
        /// The record's id.
        id: u32,
    },
    /// A page of the font the screen's `FONT` record of this id names, its glyphs' coverage
    /// in its alpha over white.
    FontPage {
        /// The `FONT` record's id.
        font: u32,
        /// The page's index.
        page: u32,
    },
}

/// What a scene drew, skipped and did not read.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    /// The sequence and frame drawn.
    pub sequence: String,
    /// The frame.
    pub frame: f32,
    /// The instances the caller set invisible, as given.
    pub hidden: Vec<String>,
    /// The strings drawn on text objects, by node, as the caller gave them.
    pub texts: BTreeMap<String, String>,
    /// Each node drawn or masking, in submission order.
    pub drawn: Vec<Drawn>,
    /// Each node not drawn, with its reason.
    pub skipped: Vec<Skipped>,
    /// Each feature met and not read, with its count.
    pub unread: BTreeMap<String, usize>,
}

/// A node drawn.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drawn {
    /// The node's path.
    pub node: String,
    /// `polygon`, `texture`, `texture set`, `text`, or `mask` for an invisible mask quad.
    pub kind: String,
    /// The blend state drawn with.
    pub state: String,
    /// The quad's bounds on the screen: left, top, right, bottom.
    pub bounds: [f32; 4],
}

/// A node not drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// The node's path.
    pub node: String,
    /// Why.
    pub why: String,
}

impl Report {
    /// Counts one more of `feature`.
    pub fn unread(&mut self, feature: impl Into<String>) {
        *self.unread.entry(feature.into()).or_default() += 1;
    }
}

/// `screen`'s draw list in the state `request` names, blended by `blends`, its text in the
/// fonts and message packages of `assets`.
pub fn scene(screen: &Screen, request: &Request, blends: &BlendStates, assets: &Assets) -> Scene {
    walk::Walk::run(screen, request, blends, assets)
}
