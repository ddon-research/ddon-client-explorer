//! Where a node sits on the screen: its frame (origin, rotation and scale), composed from its
//! parent's as `cGUIInstNull::calcMatrix` composes an instance's (GUI-ELF-EVIDENCE-1 §4).
//!
//! The screen's origin is the view rectangle's top-left, y down (`uGUI::draw2D`). The parent
//! frame a node takes is none, unless `ReferencePosition` (the parent's origin, replaced by the
//! `Alignment` point of the view rectangle where an instance's `Alignment` is not 0) and
//! `ReferenceRotation` (the parent's rotation). `ReferenceScaleX` and `Y` are two bits each: bit
//! 1 inherits the parent's scale, bit 0 scales the translation by it. An instance's
//! `ResolutionAdjust` picks one of `uGUI::updateResolutionAdjustScale`'s 11 scale pairs (0,
//! FOLLOW, takes its parent's); the translation and the size are multiplied by it, and the
//! inherited scale divided by the parent's.

/// The rendering's view: the target's size and the screen's `viewSize`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The target's width and height.
    pub size: [f32; 2],
    /// The screen's `viewSize`.
    pub reference: [f32; 2],
}

impl View {
    /// `uGUI::mAlignmentPosition[alignment]`: the point of the view rectangle `nGUI::ALIGNMENT`
    /// `alignment` names (1 LT to 9 RB, row by row), `None` for 0 or a value past 9.
    pub fn alignment_point(&self, alignment: i64) -> Option<[f32; 2]> {
        let index = usize::try_from(alignment.checked_sub(1)?).ok()?;
        if index > 8 {
            return None;
        }
        let [w, h] = self.size;
        let column = [0.0, w / 2.0, w];
        let row = [0.0, h / 2.0, h];
        Some([*column.get(index % 3)?, *row.get(index / 3)?])
    }

    /// `uGUI::mResolutionAdjustScale[mode]`, from sx = width / `viewSize`'s width and sy the
    /// same for the height; (1, 1) for FOLLOW, NONE and a value past 10.
    pub fn adjust_scale(&self, mode: i64) -> [f32; 2] {
        let sx = self.size[0] / self.reference[0];
        let sy = self.size[1] / self.reference[1];
        let small = sx.min(sy);
        let big = sx.max(sy);
        match mode {
            2 => [sx, sy],
            3 => [sx.max(1.0), sy.max(1.0)],
            4 => [sx.min(1.0), sy.min(1.0)],
            5 => [small; 2],
            6 => [small.max(1.0); 2],
            7 => [small.min(1.0); 2],
            8 => [big; 2],
            9 => [big.max(1.0); 2],
            10 => [big.min(1.0); 2],
            _ => [1.0; 2],
        }
    }
}

/// A node's frame: a point of its own space `p` is at `origin + R(rotation) · (scale ∘ p)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Its origin on the screen, in pixels.
    pub origin: [f32; 2],
    /// Its rotation, in radians, clockwise on the screen.
    pub rotation: f32,
    /// Its scale on each axis.
    pub scale: [f32; 2],
    /// The `ResolutionAdjust` mode in force: its own, or the parent's for FOLLOW.
    pub adjust: i64,
}

impl Frame {
    /// The screen's frame: the top-left origin, no rotation, scale 1, `NONE`.
    pub const SCREEN: Self = Self {
        origin: [0.0, 0.0],
        rotation: 0.0,
        scale: [1.0, 1.0],
        adjust: 1,
    };

    /// The point `local` of the frame's space, on the screen.
    pub fn point(&self, local: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.rotation.sin_cos();
        let x = local[0] * self.scale[0];
        let y = local[1] * self.scale[1];
        [
            cos.mul_add(x, -sin * y) + self.origin[0],
            sin.mul_add(x, cos * y) + self.origin[1],
        ]
    }
}

/// A node's own placement: its properties that place it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    /// `PosX`, `PosY`.
    pub position: [f32; 2],
    /// `Rotation`, in degrees (`cGUIObj2D::setRotationZ` keeps radians).
    pub rotation: f32,
    /// `SclX`, `SclY`.
    pub scale: [f32; 2],
    /// `ReferencePosition`.
    pub reference_position: bool,
    /// `ReferenceRotation`.
    pub reference_rotation: bool,
    /// `ReferenceScaleX`, `ReferenceScaleY`.
    pub reference_scale: [i64; 2],
    /// An instance's `Alignment` and `ResolutionAdjust`; `None` for an object.
    pub instance: Option<InstanceAnchor>,
}

/// An instance's anchoring properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceAnchor {
    /// `Alignment`: `nGUI::ALIGNMENT`.
    pub alignment: i64,
    /// `ResolutionAdjust`: `nGUI::RESOLUTION_ADJUST`.
    pub resolution_adjust: i64,
}

/// The frame of a node placed by `local` in `parent`'s.
pub fn child(parent: &Frame, local: &Local, view: &View) -> Frame {
    let (adjust, factor, parent_factor) = match local.instance {
        Some(anchor) => {
            let adjust = if anchor.resolution_adjust == 0 {
                parent.adjust
            } else {
                anchor.resolution_adjust
            };
            (
                adjust,
                view.adjust_scale(adjust),
                view.adjust_scale(parent.adjust),
            )
        }
        None => (parent.adjust, [1.0; 2], [1.0; 2]),
    };
    let inherited = [
        parent.scale[0] / parent_factor[0],
        parent.scale[1] / parent_factor[1],
    ];
    let mut origin = [0.0; 2];
    if local.reference_position {
        origin = parent.origin;
        if let Some(point) = local
            .instance
            .and_then(|anchor| view.alignment_point(anchor.alignment))
        {
            origin = point;
        }
    }
    let base_rotation = if local.reference_rotation {
        parent.rotation
    } else {
        0.0
    };
    let mut translation = local.position;
    let mut scale = local.scale;
    for axis in 0..2 {
        let reference = local.reference_scale[axis];
        if reference & 1 != 0 {
            translation[axis] *= inherited[axis];
        }
        if reference & 2 != 0 {
            scale[axis] *= inherited[axis];
        }
        translation[axis] *= factor[axis];
        scale[axis] *= factor[axis];
    }
    let base = Frame {
        origin,
        rotation: base_rotation,
        scale: [1.0; 2],
        adjust,
    };
    Frame {
        origin: base.point(translation),
        rotation: base_rotation + local.rotation.to_radians(),
        scale,
        adjust,
    }
}
