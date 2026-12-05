//! The key curves `nGUI::playProperty` evaluates between two keys: the ease weights, the
//! four-key Hermite of `MODE_HERMITE`, and `MtHermiteCurve::getValue`'s eight-point curve that a
//! `MODE_HERMITE2` key names in the extend data.

use std::f32::consts::FRAC_PI_2;

/// `MODE_EASEIN`'s weight at `t`: `sin(t·π/2 + 3π/2) + 1`.
pub(super) fn ease_in(t: f32) -> f32 {
    t.mul_add(FRAC_PI_2, 3.0 * FRAC_PI_2).sin() + 1.0
}

/// `MODE_EASEOUT`'s weight at `t`: `sin(t·π/2)`.
pub(super) fn ease_out(t: f32) -> f32 {
    (t * FRAC_PI_2).sin()
}

/// `MODE_HERMITE`'s value at `t` between `from` and `to`: a cubic Hermite whose tangents are
/// half the differences of the keys around them (`before` the key before `from`, or `from`'s
/// own at the first key; `after` the key after `to`, or `to` at the last).
pub(super) fn hermite(before: f32, from: f32, to: f32, after: f32, t: f32) -> f32 {
    let start = (to - before) * 0.5;
    let end = (after - from) * 0.5;
    let square = t * t;
    let cube = t * square;
    let cubic = (from + from) - (to + to) + start + end;
    let quadratic = from.mul_add(-3.0, to * 3.0) - (start + start) - end;
    from + t.mul_add(start, cube.mul_add(cubic, square * quadratic))
}

/// An `MtHermiteCurve`: eight `x`, then eight `y`, as the extend data holds it.
pub(super) struct HermiteCurve(pub(super) [f32; 16]);

impl HermiteCurve {
    /// The curve from the 64 bytes at `bytes`' start; `None` where it is shorter.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let mut points = [0.0; 16];
        for (point, chunk) in points
            .iter_mut()
            .zip(bytes.get(..64)?.as_chunks::<4>().0)
        {
            *point = f32::from_le_bytes(*chunk);
        }
        Some(Self(points))
    }

    /// The point at `at` of the sixteen, `x[0..8]` then `y[0..8]`; 0 past them.
    fn at(&self, at: usize) -> f32 {
        self.0.get(at).copied().unwrap_or(0.0)
    }

    fn x(&self, at: usize) -> f32 {
        self.at(at)
    }

    fn y(&self, at: usize) -> f32 {
        self.at(at + 8)
    }

    /// `MtHermiteCurve::getValue`: `y` at `xx`, clamped to 0..1. Before the first point, its
    /// `y`; from 1 on, the `y` of the first point whose `x` is 1; between two points a cubic
    /// Hermite whose tangents come from the points around them, each scaled to the span.
    #[expect(clippy::float_cmp, reason = "the curve tests its points against 1 exactly")]
    pub(super) fn value(&self, xx: f32) -> f32 {
        if self.x(0) >= xx {
            return self.y(0);
        }
        if xx >= 1.0
            && let Some(at) = (0..8).find(|at| self.x(*at) == 1.0)
        {
            return self.y(at);
        }
        let mut next = 1;
        let mut start = self.x(0);
        let mut low = 0;
        loop {
            if self.x(next) >= xx {
                low = next - 1;
                start = self.x(low);
                break;
            }
            next += 1;
            if next > 7 {
                break;
            }
        }
        let (from, to) = (self.y(low), self.y(low + 1));
        let end_x = self.x(low + 1);
        let span = end_x - start;
        let start_tangent = if low == 0 {
            to - from
        } else {
            let before = self.y(low - 1);
            let ratio = span / (start - self.x(low - 1));
            (to - (from - before).mul_add(1.0 - ratio, before)) * 0.5
        };
        let end_tangent = if end_x == 1.0 {
            to - from
        } else {
            let ratio = span / (self.x(low + 2) - end_x);
            ((self.y(low + 2) - to).mul_add(ratio, to) - from) * 0.5
        };
        let t = (xx - start) / span;
        let quadratic = from.mul_add(-3.0, to * 3.0) + start_tangent * -2.0 - end_tangent;
        let cubic = (from + from) + to * -2.0 + start_tangent + end_tangent;
        let value = from
            + start_tangent.mul_add(
                t,
                quadratic.mul_add(t * t, cubic * (t * (t * t))),
            );
        value.clamp(0.0, 1.0)
    }
}
