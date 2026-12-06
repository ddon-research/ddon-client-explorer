//! The arithmetic instructions, each as the `vec4<f32>` it writes, after the instruction
//! reference (`d3d9types.h` names the opcodes): `rsq` and `log` read the source's magnitude,
//! `pow` its base's; a scalar instruction reads the `w` its source's swizzle gives and writes
//! the result to every component.

use super::ShaderError;
use super::translator::Translator;
use ddon_client::shader_package::sm3::{Param, Register, opcode};
use naga::{
    BinaryOperator, DerivativeAxis, DerivativeControl, Expression, Handle, Literal, MathFunction,
    VectorSize,
};

type Value = Result<Handle<Expression>, ShaderError>;

impl Translator<'_> {
    /// The value an arithmetic instruction writes, from its parameters (destination first).
    pub(super) fn arithmetic(&mut self, params: &[Param]) -> Value {
        match self.opcode() {
            opcode::MOV
            | opcode::MOVA
            | opcode::ADD
            | opcode::SUB
            | opcode::MAD
            | opcode::MUL
            | opcode::MIN
            | opcode::MAX
            | opcode::SLT
            | opcode::SGE
            | opcode::FRC
            | opcode::ABS
            | opcode::SGN
            | opcode::LRP
            | opcode::CMP
            | opcode::DSX
            | opcode::DSY => self.componentwise(params),
            opcode::RCP
            | opcode::RSQ
            | opcode::EXP
            | opcode::EXPP
            | opcode::LOG
            | opcode::LOGP
            | opcode::POW => self.scalar(params),
            opcode::DP3
            | opcode::DP4
            | opcode::DP2ADD
            | opcode::M4X4
            | opcode::M4X3
            | opcode::M3X4
            | opcode::M3X3
            | opcode::M3X2 => self.dots(params),
            opcode::LIT | opcode::DST | opcode::NRM | opcode::CRS | opcode::SINCOS => {
                self.special(params)
            }
            _ => Err(self.refuse("an instruction the translator does not write")),
        }
    }

    /// Source `slot` of `params`.
    fn operand(&mut self, params: &[Param], slot: usize) -> Value {
        let param = self.param(params, slot)?;
        self.source(param)
    }

    /// The `w` of source `slot`, the component a scalar instruction reads.
    fn scalar_operand(&mut self, params: &[Param], slot: usize) -> Value {
        let value = self.operand(params, slot)?;
        Ok(self.component(value, 3))
    }

    fn componentwise(&mut self, params: &[Param]) -> Value {
        let a = self.operand(params, 1)?;
        let op = self.opcode();
        if let Some(fun) = match op {
            opcode::FRC => Some(MathFunction::Fract),
            opcode::ABS => Some(MathFunction::Abs),
            opcode::SGN => Some(MathFunction::Sign),
            _ => None,
        } {
            return Ok(self.math(fun, a, &[]));
        }
        if let Some(axis) = match op {
            opcode::DSX => Some(DerivativeAxis::X),
            opcode::DSY => Some(DerivativeAxis::Y),
            _ => None,
        } {
            return Ok(self.body.expr(Expression::Derivative {
                axis,
                ctrl: DerivativeControl::None,
                expr: a,
            }));
        }
        if matches!(op, opcode::MOV | opcode::MOVA) {
            return Ok(a);
        }
        let b = self.operand(params, 2)?;
        self.binary_op(params, a, b)
    }

    /// The component-wise instructions of two sources or more.
    fn binary_op(
        &mut self,
        params: &[Param],
        a: Handle<Expression>,
        b: Handle<Expression>,
    ) -> Value {
        Ok(match self.opcode() {
            opcode::ADD => self.binary(BinaryOperator::Add, a, b),
            opcode::SUB => self.binary(BinaryOperator::Subtract, a, b),
            opcode::MUL => self.binary(BinaryOperator::Multiply, a, b),
            opcode::MIN => self.math(MathFunction::Min, a, &[b]),
            opcode::MAX => self.math(MathFunction::Max, a, &[b]),
            opcode::SLT | opcode::SGE => {
                let op = if self.opcode() == opcode::SLT {
                    BinaryOperator::Less
                } else {
                    BinaryOperator::GreaterEqual
                };
                let condition = self.binary(op, a, b);
                let (one, zero) = (self.splat_f32(1.0), self.splat_f32(0.0));
                self.select(condition, one, zero)
            }
            opcode::MAD => {
                let c = self.operand(params, 3)?;
                let product = self.binary(BinaryOperator::Multiply, a, b);
                self.binary(BinaryOperator::Add, product, c)
            }
            // lrp: a * (b - c) + c.
            opcode::LRP => {
                let c = self.operand(params, 3)?;
                self.math(MathFunction::Mix, c, &[b, a])
            }
            // cmp: a >= 0 ? b : c, per component.
            _ => {
                let c = self.operand(params, 3)?;
                let zero = self.splat_f32(0.0);
                let condition = self.binary(BinaryOperator::GreaterEqual, a, zero);
                self.select(condition, b, c)
            }
        })
    }

    fn scalar(&mut self, params: &[Param]) -> Value {
        let x = self.scalar_operand(params, 1)?;
        let value = match self.opcode() {
            opcode::RCP => {
                let one = self.literal(Literal::F32(1.0));
                self.binary(BinaryOperator::Divide, one, x)
            }
            opcode::RSQ => {
                let magnitude = self.math(MathFunction::Abs, x, &[]);
                self.math(MathFunction::InverseSqrt, magnitude, &[])
            }
            opcode::EXP | opcode::EXPP => self.math(MathFunction::Exp2, x, &[]),
            opcode::LOG | opcode::LOGP => {
                let magnitude = self.math(MathFunction::Abs, x, &[]);
                self.math(MathFunction::Log2, magnitude, &[])
            }
            _ => {
                let y = self.scalar_operand(params, 2)?;
                let magnitude = self.math(MathFunction::Abs, x, &[]);
                self.math(MathFunction::Pow, magnitude, &[y])
            }
        };
        Ok(self.splat(value))
    }

    /// The dot products: `dp3`, `dp4`, `dp2add` and the matrix products, whose second source
    /// is the first of the matrix's consecutive registers.
    fn dots(&mut self, params: &[Param]) -> Value {
        let (width, rows) = match self.opcode() {
            opcode::DP3 => (VectorSize::Tri, 0),
            opcode::DP4 => (VectorSize::Quad, 0),
            opcode::DP2ADD => (VectorSize::Bi, 0),
            opcode::M4X4 => (VectorSize::Quad, 4),
            opcode::M4X3 => (VectorSize::Quad, 3),
            opcode::M3X4 => (VectorSize::Tri, 4),
            opcode::M3X3 => (VectorSize::Tri, 3),
            _ => (VectorSize::Tri, 2),
        };
        let a = self.operand(params, 1)?;
        if rows == 0 {
            let b = self.operand(params, 2)?;
            let dot = self.dot(a, b, width);
            if self.opcode() != opcode::DP2ADD {
                return Ok(self.splat(dot));
            }
            let c = self.scalar_operand(params, 3)?;
            let sum = self.binary(BinaryOperator::Add, dot, c);
            return Ok(self.splat(sum));
        }
        let matrix = self.param(params, 2)?;
        let mut components = Vec::with_capacity(4);
        for row in 0..4 {
            components.push(if row < rows {
                let register = Register {
                    number: matrix.register.number + row,
                    ..matrix.register
                };
                let b = self.source(Param { register, ..matrix })?;
                self.dot(a, b, width)
            } else {
                self.literal(Literal::F32(0.0))
            });
        }
        Ok(self.compose(self.types.vec4, components))
    }

    /// The dot product of the first `width` components of two `vec4`s.
    fn dot(
        &mut self,
        a: Handle<Expression>,
        b: Handle<Expression>,
        width: VectorSize,
    ) -> Handle<Expression> {
        let (a, b) = if width == VectorSize::Quad {
            (a, b)
        } else {
            (self.leading(a, width), self.leading(b, width))
        };
        self.math(MathFunction::Dot, a, &[b])
    }

    /// `lit`, `dst`, `nrm`, `crs` and `sincos`.
    fn special(&mut self, params: &[Param]) -> Value {
        let first = self.operand(params, 1)?;
        let [x, y, z, w] = [0, 1, 2, 3].map(|index| self.component(first, index));
        let (one, zero) = (
            self.literal(Literal::F32(1.0)),
            self.literal(Literal::F32(0.0)),
        );
        let components = match self.opcode() {
            opcode::LIT => {
                let diffuse = self.math(MathFunction::Max, x, &[zero]);
                let specular = self.lit_specular(x, y, w, zero);
                vec![one, diffuse, specular, one]
            }
            // dst: (1, a.y * b.y, a.z, b.w).
            opcode::DST => {
                let second = self.operand(params, 2)?;
                let (by, bw) = (self.component(second, 1), self.component(second, 3));
                let product = self.binary(BinaryOperator::Multiply, y, by);
                vec![one, product, z, bw]
            }
            opcode::NRM => {
                let xyz = self.leading(first, VectorSize::Tri);
                let squared = self.math(MathFunction::Dot, xyz, &[xyz]);
                let scale = self.math(MathFunction::InverseSqrt, squared, &[]);
                let scale = self.splat(scale);
                return Ok(self.binary(BinaryOperator::Multiply, first, scale));
            }
            opcode::CRS => {
                let second = self.operand(params, 2)?;
                let (left, right) = (
                    self.leading(first, VectorSize::Tri),
                    self.leading(second, VectorSize::Tri),
                );
                let cross = self.math(MathFunction::Cross, left, &[right]);
                vec![cross, zero]
            }
            // sincos: x the cosine and y the sine of the source's w.
            _ => {
                let cosine = self.math(MathFunction::Cos, w, &[]);
                let sine = self.math(MathFunction::Sin, w, &[]);
                vec![cosine, sine, zero, zero]
            }
        };
        Ok(self.compose(self.types.vec4, components))
    }

    /// `lit`'s `z`: `y` to the power `w` (clamped to ±128) where `x` and `y` are above zero,
    /// else zero.
    fn lit_specular(
        &mut self,
        x: Handle<Expression>,
        y: Handle<Expression>,
        w: Handle<Expression>,
        zero: Handle<Expression>,
    ) -> Handle<Expression> {
        let (low, high) = (
            self.literal(Literal::F32(-128.0)),
            self.literal(Literal::F32(128.0)),
        );
        let power = self.math(MathFunction::Clamp, w, &[low, high]);
        let raised = self.math(MathFunction::Pow, y, &[power]);
        let lit = self.binary(BinaryOperator::Greater, x, zero);
        let facing = self.binary(BinaryOperator::Greater, y, zero);
        let both = self.binary(BinaryOperator::LogicalAnd, lit, facing);
        self.select(both, raised, zero)
    }
}
