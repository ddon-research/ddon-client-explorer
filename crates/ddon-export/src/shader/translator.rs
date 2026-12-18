//! The translator: the module, its registers and constants as naga globals, and each
//! instruction's sources read and destination written.

use super::ShaderError;
use super::body::Body;
use super::io::Outputs;
use super::scan::Declarations;
use ddon_client::shader_package::program::Stage;
use ddon_client::shader_package::sm3::{Instruction, Param, Register, name, opcode, register_type};
use naga::{
    AddressSpace, ArraySize, BinaryOperator, Expression, GlobalVariable, Handle, Literal,
    MathFunction, MemoryDecorations, Module, ResourceBinding, Scalar, ScalarKind, Span, Statement,
    Type, TypeInner, UnaryOperator, VectorSize,
};
use std::collections::BTreeMap;
use std::num::NonZeroU32;

/// The types the translator uses.
#[derive(Clone, Copy)]
pub(super) struct Types {
    pub(super) f32: Handle<Type>,
    pub(super) vec4: Handle<Type>,
    pub(super) i32: Handle<Type>,
    pub(super) ivec4: Handle<Type>,
    pub(super) uvec4: Handle<Type>,
    pub(super) bool: Handle<Type>,
    pub(super) bvec4: Handle<Type>,
}

impl Types {
    fn new(module: &mut Module) -> Self {
        let mut add = |inner: TypeInner| {
            module
                .types
                .insert(Type { name: None, inner }, Span::UNDEFINED)
        };
        let vector = |size: VectorSize, scalar: Scalar| TypeInner::Vector { size, scalar };
        Self {
            f32: add(TypeInner::Scalar(Scalar::F32)),
            vec4: add(vector(VectorSize::Quad, Scalar::F32)),
            i32: add(TypeInner::Scalar(Scalar::I32)),
            ivec4: add(vector(VectorSize::Quad, Scalar::I32)),
            uvec4: add(vector(VectorSize::Quad, Scalar::U32)),
            bool: add(TypeInner::Scalar(Scalar::BOOL)),
            bvec4: add(vector(VectorSize::Quad, Scalar::BOOL)),
        }
    }
}

/// A program being translated.
pub(super) struct Translator<'d> {
    pub(super) stage: Stage,
    pub(super) module: Module,
    pub(super) types: Types,
    pub(super) declared: &'d Declarations,
    pub(super) body: Body,
    pub(super) outputs: Outputs,
    registers: BTreeMap<Register, Handle<GlobalVariable>>,
    uniforms: BTreeMap<u32, Handle<GlobalVariable>>,
    pub(super) samplers: BTreeMap<u32, [Handle<GlobalVariable>; 2]>,
    /// The instruction being translated: its byte offset and opcode.
    pub(super) at: usize,
    opcode: u16,
}

/// The module of a `vs_3_0` or `ps_3_0` program's instructions.
pub(super) fn module(stage: Stage, instructions: &[Instruction]) -> Result<Module, ShaderError> {
    let declared = Declarations::of(instructions)?;
    let mut module = Module::default();
    let types = Types::new(&mut module);
    let mut translator = Translator {
        stage,
        module,
        types,
        declared: &declared,
        body: Body::new("main"),
        outputs: Outputs::default(),
        registers: BTreeMap::new(),
        uniforms: BTreeMap::new(),
        samplers: BTreeMap::new(),
        at: 0,
        opcode: opcode::NOP,
    };
    translator.prologue()?;
    for instruction in instructions {
        translator.instruction(instruction)?;
    }
    translator.epilogue(instructions.last().map_or(0, |last| last.at))?;
    Ok(translator.module)
}

impl Translator<'_> {
    /// A refusal of the instruction being translated.
    pub(super) fn refuse(&self, what: impl Into<String>) -> ShaderError {
        ShaderError::Unsupported {
            at: self.at,
            instruction: name(self.opcode),
            what: what.into(),
        }
    }

    /// The opcode being translated.
    pub(super) const fn opcode(&self) -> u16 {
        self.opcode
    }

    fn instruction(&mut self, instruction: &Instruction) -> Result<(), ShaderError> {
        self.at = instruction.at;
        self.opcode = instruction.opcode;
        let length = instruction.tokens.len().saturating_add(1).saturating_mul(4);
        let start = u32::try_from(instruction.at).unwrap_or(u32::MAX);
        let end = u32::try_from(instruction.at.saturating_add(length)).unwrap_or(u32::MAX);
        self.body.span = Span::new(start, end);
        match instruction.opcode {
            opcode::NOP | opcode::DCL | opcode::DEF | opcode::DEFI | opcode::DEFB => Ok(()),
            opcode::IF
            | opcode::IFC
            | opcode::ELSE
            | opcode::ENDIF
            | opcode::REP
            | opcode::ENDREP
            | opcode::LOOP
            | opcode::ENDLOOP
            | opcode::BREAK
            | opcode::BREAKC
            | opcode::BREAKP
            | opcode::TEXKILL
            | opcode::RET => self.flow(instruction),
            opcode::CALL | opcode::CALLNZ | opcode::LABEL => Err(self.refuse("a subroutine")),
            _ => self.compute(instruction),
        }
    }

    /// An instruction that writes its destination: arithmetic, `setp` and the texture loads.
    fn compute(&mut self, instruction: &Instruction) -> Result<(), ShaderError> {
        let mut params = instruction.params();
        let predicate = if instruction.predicated {
            if params.len() < 2 {
                return Err(self.refuse("a predicated instruction with no predicate"));
            }
            Some(params.remove(1))
        } else {
            None
        };
        let Some(&destination) = params.first() else {
            return Err(self.refuse("an instruction with no destination"));
        };
        match instruction.opcode {
            opcode::SETP => {
                let left = self.source(self.param(&params, 1)?)?;
                let right = self.source(self.param(&params, 2)?)?;
                let op = self.comparison(instruction.control)?;
                let value = self.binary(op, left, right);
                if destination.register.kind != register_type::PREDICATE {
                    return Err(self.refuse("a setp to another register than p0"));
                }
                self.store(destination, value, &destination.mask(), predicate)
            }
            opcode::TEXLD | opcode::TEXLDL | opcode::TEXLDD => {
                let value = self.texture(&params, instruction.control)?;
                self.write(destination, value, predicate)
            }
            _ => {
                let value = self.arithmetic(&params)?;
                self.write(destination, value, predicate)
            }
        }
    }

    /// Parameter `slot` of `params`.
    pub(super) fn param(&self, params: &[Param], slot: usize) -> Result<Param, ShaderError> {
        params
            .get(slot)
            .copied()
            .ok_or_else(|| self.refuse("an instruction with too few parameters"))
    }

    /// The comparison of `ifc`, `breakc` and `setp` (`D3DSHADER_COMPARISON`).
    pub(super) fn comparison(&self, control: u32) -> Result<BinaryOperator, ShaderError> {
        Ok(match control & 7 {
            1 => BinaryOperator::Greater,
            2 => BinaryOperator::Equal,
            3 => BinaryOperator::GreaterEqual,
            4 => BinaryOperator::Less,
            5 => BinaryOperator::NotEqual,
            6 => BinaryOperator::LessEqual,
            other => return Err(self.refuse(format!("the comparison {other}"))),
        })
    }

    /// The private global that holds `register`.
    pub(super) fn register(
        &mut self,
        register: Register,
    ) -> Result<Handle<GlobalVariable>, ShaderError> {
        if let Some(global) = self.registers.get(&register) {
            return Ok(*global);
        }
        let n = register.number;
        let (name, ty) = match register.kind {
            register_type::TEMP => (format!("r{n}"), self.types.vec4),
            register_type::INPUT => (format!("v{n}"), self.types.vec4),
            register_type::OUTPUT => (format!("o{n}"), self.types.vec4),
            register_type::COLOROUT => (format!("oC{n}"), self.types.vec4),
            register_type::DEPTHOUT => ("oDepth".to_owned(), self.types.vec4),
            register_type::MISCTYPE if n == 0 => ("vPos".to_owned(), self.types.vec4),
            register_type::MISCTYPE => ("vFace".to_owned(), self.types.vec4),
            register_type::ADDR => (format!("a{n}"), self.types.ivec4),
            register_type::PREDICATE => (format!("p{n}"), self.types.bvec4),
            other => return Err(self.refuse(format!("a register of type {other}"))),
        };
        let global = self.global(name, AddressSpace::Private, None, ty);
        self.registers.insert(register, global);
        Ok(global)
    }

    /// A new global variable.
    pub(super) fn global(
        &mut self,
        name: String,
        space: AddressSpace,
        binding: Option<ResourceBinding>,
        ty: Handle<Type>,
    ) -> Handle<GlobalVariable> {
        self.module.global_variables.append(
            GlobalVariable {
                name: Some(name),
                space,
                binding,
                ty,
                init: None,
                memory_decorations: MemoryDecorations::empty(),
            },
            Span::UNDEFINED,
        )
    }

    /// The uniform array of the constants of register type `kind`: `c`, `i` or `b`.
    fn uniform(&mut self, kind: u32) -> Handle<GlobalVariable> {
        if let Some(global) = self.uniforms.get(&kind) {
            return *global;
        }
        let stage_base = match self.stage {
            Stage::Pixel => 3,
            _ => 0,
        };
        let (name, base, count, offset) = match kind {
            register_type::CONSTINT => ("i", self.types.ivec4, 16, 1),
            register_type::CONSTBOOL => ("b", self.types.uvec4, 16, 2),
            _ => ("c", self.types.vec4, 256, 0),
        };
        let binding = stage_base + offset;
        let array = TypeInner::Array {
            base,
            size: ArraySize::Constant(NonZeroU32::MIN.saturating_add(count - 1)),
            stride: 16,
        };
        let ty = self.module.types.insert(
            Type {
                name: None,
                inner: array,
            },
            Span::UNDEFINED,
        );
        let global = self.global(
            name.to_owned(),
            AddressSpace::Uniform,
            Some(ResourceBinding { group: 0, binding }),
            ty,
        );
        self.uniforms.insert(kind, global);
        global
    }

    /// Element `number` of the uniform array of register type `kind`.
    fn uniform_element(&mut self, kind: u32, number: u32) -> Handle<Expression> {
        let base = self.uniform(kind);
        let base = self.body.expr(Expression::GlobalVariable(base));
        let pointer = self.body.expr(Expression::AccessIndex {
            base,
            index: number,
        });
        self.load(pointer)
    }

    /// The value of a register as a `vec4<f32>`, before its swizzle and modifier.
    fn raw(&mut self, param: Param) -> Result<Handle<Expression>, ShaderError> {
        let register = param.register;
        match register.kind {
            register_type::TEMP
            | register_type::INPUT
            | register_type::OUTPUT
            | register_type::COLOROUT
            | register_type::DEPTHOUT
            | register_type::MISCTYPE => {
                let global = self.register(register)?;
                let pointer = self.body.expr(Expression::GlobalVariable(global));
                Ok(self.load(pointer))
            }
            register_type::ADDR => {
                let global = self.register(register)?;
                let pointer = self.body.expr(Expression::GlobalVariable(global));
                let value = self.load(pointer);
                Ok(self.convert(value, ScalarKind::Float))
            }
            register_type::CONST => self.float_constant(param),
            register_type::CONSTINT => {
                let value = self.int_constant(register.number);
                Ok(self.convert(value, ScalarKind::Float))
            }
            other => Err(self.refuse(format!("a read of register type {other}"))),
        }
    }

    /// `c#`: its `def`, or the uniform, read through the address register if relative.
    fn float_constant(&mut self, param: Param) -> Result<Handle<Expression>, ShaderError> {
        let number = param.register.number;
        if let Some(relative) = param.relative {
            let index = self.relative_index(relative, number)?;
            let base = self.uniform(register_type::CONST);
            let base = self.body.expr(Expression::GlobalVariable(base));
            let pointer = self.body.expr(Expression::Access { base, index });
            return Ok(self.load(pointer));
        }
        if let Some(value) = self.declared.floats.get(&number).copied() {
            let components = value
                .map(|value| self.literal(Literal::F32(value)))
                .to_vec();
            return Ok(self.compose(self.types.vec4, components));
        }
        Ok(self.uniform_element(register_type::CONST, number))
    }

    /// `i#`: its `defi`, or the uniform.
    pub(super) fn int_constant(&mut self, number: u32) -> Handle<Expression> {
        if let Some(value) = self.declared.ints.get(&number).copied() {
            let components = value
                .map(|value| self.literal(Literal::I32(value)))
                .to_vec();
            return self.compose(self.types.ivec4, components);
        }
        self.uniform_element(register_type::CONSTINT, number)
    }

    /// `b#` as a `bool`: its `defb`, or the uniform's `x` not zero.
    pub(super) fn bool_constant(&mut self, number: u32) -> Handle<Expression> {
        if let Some(value) = self.declared.bools.get(&number).copied() {
            return self.literal(Literal::Bool(value));
        }
        let element = self.uniform_element(register_type::CONSTBOOL, number);
        let x = self.component(element, 0);
        let zero = self.literal(Literal::U32(0));
        self.binary(BinaryOperator::NotEqual, x, zero)
    }

    /// The index a relative read takes: the address register's component, or `aL`, plus
    /// `offset`.
    fn relative_index(
        &mut self,
        relative: u32,
        offset: u32,
    ) -> Result<Handle<Expression>, ShaderError> {
        let address = Param::read(relative, None);
        let base = match address.register.kind {
            register_type::ADDR => {
                let global = self.register(address.register)?;
                let pointer = self.body.expr(Expression::GlobalVariable(global));
                let value = self.load(pointer);
                let component = u32::try_from(address.swizzle()[0]).unwrap_or_default();
                self.body.expr(Expression::AccessIndex {
                    base: value,
                    index: component,
                })
            }
            register_type::LOOP => {
                let local = self
                    .body
                    .loop_address()
                    .ok_or_else(|| self.refuse("a read through aL outside a loop"))?;
                let pointer = self.body.expr(Expression::LocalVariable(local));
                self.load(pointer)
            }
            other => {
                return Err(self.refuse(format!("a relative read through register type {other}")));
            }
        };
        if offset == 0 {
            return Ok(base);
        }
        let offset = i32::try_from(offset).map_err(|_| self.refuse("a register past i32"))?;
        let offset = self.literal(Literal::I32(offset));
        Ok(self.binary(BinaryOperator::Add, base, offset))
    }

    /// A source as a `vec4<f32>`, through its swizzle and modifier.
    pub(super) fn source(&mut self, param: Param) -> Result<Handle<Expression>, ShaderError> {
        let value = self.raw(param)?;
        let value = self.swizzle(value, param.swizzle());
        match param.source_modifier() {
            0 => Ok(value),
            1 => Ok(self.negate(value)),
            11 => Ok(self.math(MathFunction::Abs, value, &[])),
            12 => {
                let magnitude = self.math(MathFunction::Abs, value, &[]);
                Ok(self.negate(magnitude))
            }
            other => Err(self.refuse(format!("the source modifier {other}"))),
        }
    }

    /// The predicate register `p0` as a `vec4<bool>`, through its swizzle and `!`.
    pub(super) fn predicate(&mut self, param: Param) -> Result<Handle<Expression>, ShaderError> {
        if param.register.kind != register_type::PREDICATE {
            return Err(self.refuse(format!(
                "a predicate of register type {}",
                param.register.kind
            )));
        }
        let global = self.register(param.register)?;
        let pointer = self.body.expr(Expression::GlobalVariable(global));
        let value = self.load(pointer);
        let value = self.swizzle(value, param.swizzle());
        match param.source_modifier() {
            0 => Ok(value),
            13 => Ok(self.body.expr(Expression::Unary {
                op: UnaryOperator::LogicalNot,
                expr: value,
            })),
            other => Err(self.refuse(format!("the predicate modifier {other}"))),
        }
    }

    /// Writes `value`, a `vec4<f32>`, to `destination` under its mask, result modifier and
    /// `predicate`.
    fn write(
        &mut self,
        destination: Param,
        value: Handle<Expression>,
        predicate: Option<Param>,
    ) -> Result<(), ShaderError> {
        if destination.shift() != 0 || destination.relative.is_some() {
            return Err(self.refuse("a destination shift or relative address"));
        }
        let modifier = destination.result_modifier();
        if modifier & !7 != 0 {
            return Err(self.refuse(format!("the result modifier {modifier}")));
        }
        let value = if modifier & 1 == 0 {
            value
        } else {
            self.math(MathFunction::Saturate, value, &[])
        };
        match destination.register.kind {
            register_type::TEMP | register_type::OUTPUT | register_type::COLOROUT => {
                self.store(destination, value, &destination.mask(), predicate)
            }
            register_type::DEPTHOUT => self.store(destination, value, &[0], predicate),
            register_type::ADDR => {
                let rounded = self.math(MathFunction::Round, value, &[]);
                let value = self.convert(rounded, ScalarKind::Sint);
                self.store(destination, value, &destination.mask(), predicate)
            }
            other => Err(self.refuse(format!("a write to register type {other}"))),
        }
    }

    /// Stores `value` to the components `mask` of `destination`'s register, where `predicate`
    /// allows.
    fn store(
        &mut self,
        destination: Param,
        value: Handle<Expression>,
        mask: &[usize],
        predicate: Option<Param>,
    ) -> Result<(), ShaderError> {
        let global = self.register(destination.register)?;
        let pointer = self.body.expr(Expression::GlobalVariable(global));
        let value = match predicate {
            Some(predicate) => {
                let condition = self.predicate(predicate)?;
                let old = self.load(pointer);
                self.select(condition, value, old)
            }
            None => value,
        };
        if mask == [0, 1, 2, 3] {
            self.body.push(Statement::Store { pointer, value });
            return Ok(());
        }
        for &component in mask {
            let index = u32::try_from(component).unwrap_or_default();
            let target = self.body.expr(Expression::AccessIndex {
                base: pointer,
                index,
            });
            let part = self
                .body
                .expr(Expression::AccessIndex { base: value, index });
            self.body.push(Statement::Store {
                pointer: target,
                value: part,
            });
        }
        Ok(())
    }
}
