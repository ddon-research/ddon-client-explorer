//! The entry point's arguments and result: each declared input copied to its register when the
//! program starts, and the outputs gathered into the result when it returns.

use super::scan::Semantic;
use super::translator::Translator;
use super::{ShaderError, location};
use ddon_client::shader_package::program::Stage;
use ddon_client::shader_package::sm3::{Register, register_type};
use naga::{
    Binding, BuiltIn, EntryPoint, Expression, FunctionArgument, FunctionResult, Handle,
    Interpolation, Literal, Sampling, ShaderStage, Span, Statement, StructMember, Type, TypeInner,
};

/// The result's members: each output register and whether it is the depth, a scalar.
#[derive(Default)]
pub(super) struct Outputs {
    members: Vec<(Register, bool)>,
    ty: Option<Handle<Type>>,
}

/// A location binding, interpolated where `semantic` says.
const fn at_location(location: u32, semantic: Option<Semantic>) -> Binding {
    let (interpolation, sampling) = match semantic {
        Some(semantic) if semantic.centroid => {
            (Some(Interpolation::Perspective), Some(Sampling::Centroid))
        }
        Some(_) => (Some(Interpolation::Perspective), Some(Sampling::Center)),
        None => (None, None),
    };
    Binding::Location {
        location,
        interpolation,
        sampling,
        blend_src: None,
        per_primitive: false,
    }
}

/// A refusal of the `dcl` of `semantic`.
fn refuse_dcl(semantic: Semantic, what: String) -> ShaderError {
    ShaderError::Unsupported {
        at: semantic.at,
        instruction: "dcl".to_owned(),
        what,
    }
}

impl Translator<'_> {
    /// The byte offset of the instruction being translated.
    pub(super) const fn at_byte(&self) -> usize {
        self.at
    }

    /// Declares the arguments and the result, and copies each input to its register.
    pub(super) fn prologue(&mut self) -> Result<(), ShaderError> {
        let inputs: Vec<(u32, Semantic)> =
            self.declared.inputs.iter().map(|(n, s)| (*n, *s)).collect();
        for (number, semantic) in inputs {
            let binding = match self.stage {
                Stage::Pixel => {
                    let location = location(semantic.usage, semantic.index).ok_or_else(|| {
                        refuse_dcl(
                            semantic,
                            format!("the input {}, which has no location", semantic.spelled()),
                        )
                    })?;
                    at_location(location, Some(semantic))
                }
                _ => at_location(number, None),
            };
            let register = Register {
                kind: register_type::INPUT,
                number,
            };
            let argument = self.argument(format!("in_v{number}"), self.types.vec4, binding);
            self.copy(register, argument)?;
        }
        if self.declared.misc.contains(&0) {
            let argument = self.argument(
                "position".to_owned(),
                self.types.vec4,
                Binding::BuiltIn(BuiltIn::Position { invariant: false }),
            );
            let half = [0.5, 0.5, 0.0, 0.0].map(|value| self.literal(Literal::F32(value)));
            let half = self.compose(self.types.vec4, half.to_vec());
            let pixel = self.binary(naga::BinaryOperator::Subtract, argument, half);
            self.copy(
                Register {
                    kind: register_type::MISCTYPE,
                    number: 0,
                },
                pixel,
            )?;
        }
        if self.declared.misc.contains(&1) {
            let ty = self.types.bool;
            let front = self.argument(
                "front".to_owned(),
                ty,
                Binding::BuiltIn(BuiltIn::FrontFacing),
            );
            let (one, minus) = (self.splat_f32(1.0), self.splat_f32(-1.0));
            let face = self.select(front, one, minus);
            self.copy(
                Register {
                    kind: register_type::MISCTYPE,
                    number: 1,
                },
                face,
            )?;
        }
        self.result()
    }

    /// A new argument of `main`, as the expression that reads it.
    fn argument(&mut self, name: String, ty: Handle<Type>, binding: Binding) -> Handle<Expression> {
        let index = u32::try_from(self.body.function.arguments.len()).unwrap_or(u32::MAX);
        self.body.function.arguments.push(FunctionArgument {
            name: Some(name),
            ty,
            binding: Some(binding),
        });
        self.body.expr(Expression::FunctionArgument(index))
    }

    /// Stores `value` to `register`.
    fn copy(&mut self, register: Register, value: Handle<Expression>) -> Result<(), ShaderError> {
        let global = self.register(register)?;
        let pointer = self.body.expr(Expression::GlobalVariable(global));
        self.body.push(Statement::Store { pointer, value });
        Ok(())
    }

    /// The result's members and their bindings, and the result's type.
    fn result(&mut self) -> Result<(), ShaderError> {
        let mut members = Vec::new();
        match self.stage {
            Stage::Pixel => {
                for number in &self.declared.colors {
                    let register = Register {
                        kind: register_type::COLOROUT,
                        number: *number,
                    };
                    members.push((register, false, at_location(*number, None)));
                }
                if self.declared.depth {
                    let register = Register {
                        kind: register_type::DEPTHOUT,
                        number: 0,
                    };
                    members.push((register, true, Binding::BuiltIn(BuiltIn::FragDepth)));
                }
            }
            _ => {
                for (number, semantic) in &self.declared.outputs {
                    let register = Register {
                        kind: register_type::OUTPUT,
                        number: *number,
                    };
                    let binding = if (semantic.usage, semantic.index) == (0, 0) {
                        Binding::BuiltIn(BuiltIn::Position { invariant: false })
                    } else {
                        let location =
                            location(semantic.usage, semantic.index).ok_or_else(|| {
                                refuse_dcl(
                                    *semantic,
                                    format!(
                                        "the output {}, which has no location",
                                        semantic.spelled()
                                    ),
                                )
                            })?;
                        at_location(location, Some(*semantic))
                    };
                    members.push((register, false, binding));
                }
            }
        }
        if members.is_empty() {
            return Ok(());
        }
        let mut offset = 0;
        let mut fields = Vec::new();
        for (register, depth, binding) in &members {
            let (ty, size) = if *depth {
                (self.types.f32, 4)
            } else {
                (self.types.vec4, 16)
            };
            fields.push(StructMember {
                name: Some(format!("out_{}_{}", register.kind, register.number)),
                ty,
                binding: Some(binding.clone()),
                offset,
            });
            offset += size;
        }
        let span = offset.div_ceil(16) * 16;
        let inner = TypeInner::Struct {
            members: fields,
            span,
        };
        let ty = self.module.types.insert(
            Type {
                name: Some("Output".to_owned()),
                inner,
            },
            Span::UNDEFINED,
        );
        self.body.function.result = Some(FunctionResult { ty, binding: None });
        self.outputs = Outputs {
            members: members
                .into_iter()
                .map(|(register, depth, _)| (register, depth))
                .collect(),
            ty: Some(ty),
        };
        Ok(())
    }

    /// `ret`: returns the outputs.
    pub(super) fn ret(&mut self) -> Result<(), ShaderError> {
        let Some(ty) = self.outputs.ty else {
            self.body.push(Statement::Return { value: None });
            return Ok(());
        };
        let members = self.outputs.members.clone();
        let mut components = Vec::with_capacity(members.len());
        for (register, depth) in members {
            let global = self.register(register)?;
            let pointer = self.body.expr(Expression::GlobalVariable(global));
            let value = self.load(pointer);
            components.push(if depth {
                self.component(value, 0)
            } else {
                value
            });
        }
        let value = self.compose(ty, components);
        self.body.push(Statement::Return { value: Some(value) });
        Ok(())
    }

    /// Closes `main` and adds it as the entry point; `last` is the last instruction's offset.
    pub(super) fn epilogue(&mut self, last: usize) -> Result<(), ShaderError> {
        self.body.span = Span::UNDEFINED;
        if self.body.nested() {
            return Err(ShaderError::Unsupported {
                at: last,
                instruction: "the end".to_owned(),
                what: "an if or loop still open".to_owned(),
            });
        }
        if !self.body.returned() {
            self.ret()?;
        }
        let body = std::mem::replace(&mut self.body, super::body::Body::new("main"));
        let function = body.finish().unwrap_or_default();
        self.module.entry_points.push(EntryPoint {
            name: "main".to_owned(),
            stage: match self.stage {
                Stage::Pixel => ShaderStage::Fragment,
                _ => ShaderStage::Vertex,
            },
            early_depth_test: None,
            workgroup_size: [0; 3],
            workgroup_size_overrides: None,
            function,
            mesh_info: None,
            task_payload: None,
            incoming_ray_payload: None,
        });
        Ok(())
    }
}
