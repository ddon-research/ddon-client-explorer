//! The naga expressions the instructions are built of.

use super::translator::Translator;
use naga::{
    BinaryOperator, Expression, Handle, Literal, MathFunction, ScalarKind, SwizzleComponent, Type,
    UnaryOperator, VectorSize,
};

impl Translator<'_> {
    pub(super) fn load(&mut self, pointer: Handle<Expression>) -> Handle<Expression> {
        self.body.expr(Expression::Load { pointer })
    }

    pub(super) fn literal(&mut self, literal: Literal) -> Handle<Expression> {
        self.body.expr(Expression::Literal(literal))
    }

    pub(super) fn compose(
        &mut self,
        ty: Handle<Type>,
        components: Vec<Handle<Expression>>,
    ) -> Handle<Expression> {
        self.body.expr(Expression::Compose { ty, components })
    }

    /// Component `index` of a vector.
    pub(super) fn component(&mut self, base: Handle<Expression>, index: u32) -> Handle<Expression> {
        self.body.expr(Expression::AccessIndex { base, index })
    }

    /// A scalar repeated into a `vec4`.
    pub(super) fn splat(&mut self, value: Handle<Expression>) -> Handle<Expression> {
        self.body.expr(Expression::Splat {
            size: VectorSize::Quad,
            value,
        })
    }

    /// `literal` repeated into a `vec4<f32>`.
    pub(super) fn splat_f32(&mut self, value: f32) -> Handle<Expression> {
        let value = self.literal(Literal::F32(value));
        self.splat(value)
    }

    /// The components `pattern` of a `vec4`; the vector itself for `xyzw`.
    pub(super) fn swizzle(
        &mut self,
        vector: Handle<Expression>,
        pattern: [usize; 4],
    ) -> Handle<Expression> {
        if pattern == [0, 1, 2, 3] {
            return vector;
        }
        self.body.expr(Expression::Swizzle {
            size: VectorSize::Quad,
            vector,
            pattern: pattern.map(|component| SwizzleComponent::XYZW[component & 3]),
        })
    }

    /// The first `size` components of a vector.
    pub(super) fn leading(
        &mut self,
        vector: Handle<Expression>,
        size: VectorSize,
    ) -> Handle<Expression> {
        self.body.expr(Expression::Swizzle {
            size,
            vector,
            pattern: SwizzleComponent::XYZW,
        })
    }

    pub(super) fn negate(&mut self, expr: Handle<Expression>) -> Handle<Expression> {
        self.body.expr(Expression::Unary {
            op: UnaryOperator::Negate,
            expr,
        })
    }

    /// `fun` of `arg` and up to three more arguments.
    pub(super) fn math(
        &mut self,
        fun: MathFunction,
        arg: Handle<Expression>,
        more: &[Handle<Expression>],
    ) -> Handle<Expression> {
        let mut args = more.iter().copied();
        self.body.expr(Expression::Math {
            fun,
            arg,
            arg1: args.next(),
            arg2: args.next(),
            arg3: args.next(),
        })
    }

    pub(super) fn binary(
        &mut self,
        op: BinaryOperator,
        left: Handle<Expression>,
        right: Handle<Expression>,
    ) -> Handle<Expression> {
        self.body.expr(Expression::Binary { op, left, right })
    }

    pub(super) fn select(
        &mut self,
        condition: Handle<Expression>,
        accept: Handle<Expression>,
        reject: Handle<Expression>,
    ) -> Handle<Expression> {
        self.body.expr(Expression::Select {
            condition,
            accept,
            reject,
        })
    }

    /// A numeric conversion to 32-bit `kind`.
    pub(super) fn convert(
        &mut self,
        expr: Handle<Expression>,
        kind: ScalarKind,
    ) -> Handle<Expression> {
        self.body.expr(Expression::As {
            expr,
            kind,
            convert: Some(4),
        })
    }
}
