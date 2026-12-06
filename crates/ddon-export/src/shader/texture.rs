//! `texld` (plain, projected `texldp` and biased `texldb`), `texldl` and `texldd` as naga's
//! image samples: the coordinates the sampler's texture type reads, the level `w` gives, and
//! the result through the sampler's swizzle.

use super::ShaderError;
use super::translator::Translator;
use ddon_client::shader_package::program::Stage;
use ddon_client::shader_package::sm3::{Param, opcode};
use naga::{
    AddressSpace, BinaryOperator, Expression, GlobalVariable, Handle, ImageClass, ImageDimension,
    ResourceBinding, SampleLevel, ScalarKind, Span, Type, TypeInner, VectorSize,
};

impl Translator<'_> {
    /// The value a texture load writes, from its parameters (destination, coordinate, sampler,
    /// then `texldd`'s gradients) and its control (`texld`: 0 plain, 1 projected, 2 biased).
    pub(super) fn texture(
        &mut self,
        params: &[Param],
        control: u32,
    ) -> Result<Handle<Expression>, ShaderError> {
        let coordinate = self.param(params, 1)?;
        let sampler = self.param(params, 2)?;
        let number = sampler.register.number;
        let dimension =
            *self.declared.samplers.get(&number).ok_or_else(|| {
                self.refuse(format!("a load from s{number}, which no dcl declares"))
            })?;
        let [image, filter] = self.sampler(number, dimension);
        let value = self.source(coordinate)?;
        let w = self.component(value, 3);
        let (coordinate, level) = match (self.opcode(), control) {
            (opcode::TEXLD, 0) => (self.coordinates(value, dimension), SampleLevel::Auto),
            (opcode::TEXLD, 1) => {
                let divisor = self.splat(w);
                let projected = self.binary(BinaryOperator::Divide, value, divisor);
                (self.coordinates(projected, dimension), SampleLevel::Auto)
            }
            (opcode::TEXLD, 2) => (self.coordinates(value, dimension), SampleLevel::Bias(w)),
            (opcode::TEXLDL, _) => (self.coordinates(value, dimension), SampleLevel::Exact(w)),
            (opcode::TEXLDD, _) => {
                let dx = self.param(params, 3)?;
                let dy = self.param(params, 4)?;
                let (dx, dy) = (self.source(dx)?, self.source(dy)?);
                let level = SampleLevel::Gradient {
                    x: self.coordinates(dx, dimension),
                    y: self.coordinates(dy, dimension),
                };
                (self.coordinates(value, dimension), level)
            }
            (_, control) => return Err(self.refuse(format!("the control {control}"))),
        };
        if self.stage == Stage::Vertex && matches!(level, SampleLevel::Auto | SampleLevel::Bias(_))
        {
            return Err(self.refuse("a load at an implicit level in a vertex program"));
        }
        let image = self.body.expr(Expression::GlobalVariable(image));
        let filter = self.body.expr(Expression::GlobalVariable(filter));
        let sampled = self.body.expr(Expression::ImageSample {
            image,
            sampler: filter,
            gather: None,
            coordinate,
            array_index: None,
            offset: None,
            level,
            depth_ref: None,
            clamp_to_edge: false,
        });
        Ok(self.swizzle(sampled, sampler.swizzle()))
    }

    /// The components of a `vec4` a texture of `dimension` reads.
    fn coordinates(
        &mut self,
        value: Handle<Expression>,
        dimension: ImageDimension,
    ) -> Handle<Expression> {
        match dimension {
            ImageDimension::D1 => self.component(value, 0),
            ImageDimension::D2 => self.leading(value, VectorSize::Bi),
            ImageDimension::D3 | ImageDimension::Cube => self.leading(value, VectorSize::Tri),
        }
    }

    /// The texture and the sampler of `s#`: group 1, bindings `2 * #` and `2 * # + 1`.
    fn sampler(&mut self, number: u32, dimension: ImageDimension) -> [Handle<GlobalVariable>; 2] {
        if let Some(globals) = self.samplers.get(&number) {
            return *globals;
        }
        let image = TypeInner::Image {
            dim: dimension,
            arrayed: false,
            class: ImageClass::Sampled {
                kind: ScalarKind::Float,
                multi: false,
            },
        };
        let image = self.module.types.insert(
            Type {
                name: None,
                inner: image,
            },
            Span::UNDEFINED,
        );
        let filter = TypeInner::Sampler { comparison: false };
        let filter = self.module.types.insert(
            Type {
                name: None,
                inner: filter,
            },
            Span::UNDEFINED,
        );
        let binding = |slot: u32| {
            Some(ResourceBinding {
                group: 1,
                binding: number.saturating_mul(2).saturating_add(slot),
            })
        };
        let globals = [
            self.global(
                format!("t{number}"),
                AddressSpace::Handle,
                binding(0),
                image,
            ),
            self.global(
                format!("s{number}"),
                AddressSpace::Handle,
                binding(1),
                filter,
            ),
        ];
        self.samplers.insert(number, globals);
        globals
    }
}
