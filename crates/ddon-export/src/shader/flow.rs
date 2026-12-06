//! The flow instructions: `if`, `ifc`, `else` and `endif` as naga's `if`; `rep` and `loop` as
//! naga's loop that breaks when its counter reaches the count `i#.x` (a `loop`'s `aL` starting
//! at `i#.y` and stepping by `i#.z`); `break`, `breakc` and `breakp`; `texkill` as a discard
//! where a component its mask names is below zero; and `ret`.

use super::ShaderError;
use super::body::Frame;
use super::translator::Translator;
use ddon_client::shader_package::sm3::{Instruction, Param, opcode, register_type};
use naga::{BinaryOperator, Block, Expression, Handle, Literal, Statement};

impl Translator<'_> {
    pub(super) fn flow(&mut self, instruction: &Instruction) -> Result<(), ShaderError> {
        if instruction.predicated {
            return Err(self.refuse("a predicated flow instruction"));
        }
        let params = instruction.params();
        match instruction.opcode {
            opcode::IF => {
                let condition = self.condition(self.param(&params, 0)?)?;
                self.open_if(condition);
            }
            opcode::IFC => {
                let condition = self.compare(&params, instruction.control)?;
                self.open_if(condition);
            }
            opcode::ELSE => self.otherwise()?,
            opcode::ENDIF => self.end_if()?,
            opcode::REP => self.open_loop(self.param(&params, 0)?, false)?,
            opcode::LOOP => self.open_loop(self.param(&params, 1)?, true)?,
            opcode::ENDREP | opcode::ENDLOOP => self.end_loop()?,
            opcode::BREAK => self.body.push(Statement::Break),
            opcode::BREAKC => {
                let condition = self.compare(&params, instruction.control)?;
                self.break_if(condition);
            }
            opcode::BREAKP => {
                let predicate = self.predicate(self.param(&params, 0)?)?;
                let condition = self.component(predicate, 0);
                self.break_if(condition);
            }
            opcode::TEXKILL => self.kill(self.param(&params, 0)?)?,
            _ => self.ret()?,
        }
        Ok(())
    }

    /// `if`'s condition: a boolean constant `b#`, or the predicate's first swizzled component.
    fn condition(&mut self, param: Param) -> Result<Handle<Expression>, ShaderError> {
        if param.register.kind != register_type::CONSTBOOL {
            let predicate = self.predicate(param)?;
            return Ok(self.component(predicate, 0));
        }
        let value = self.bool_constant(param.register.number);
        Ok(match param.source_modifier() {
            13 => self.body.expr(Expression::Unary {
                op: naga::UnaryOperator::LogicalNot,
                expr: value,
            }),
            _ => value,
        })
    }

    /// `ifc` and `breakc`'s comparison of their sources' first swizzled components.
    fn compare(
        &mut self,
        params: &[Param],
        control: u32,
    ) -> Result<Handle<Expression>, ShaderError> {
        let op = self.comparison(control)?;
        let left = self.source(self.param(params, 0)?)?;
        let right = self.source(self.param(params, 1)?)?;
        let (left, right) = (self.component(left, 0), self.component(right, 0));
        Ok(self.binary(op, left, right))
    }

    fn open_if(&mut self, condition: Handle<Expression>) {
        self.body.open(Frame::If {
            condition,
            accept: None,
            block: Block::new(),
        });
    }

    fn otherwise(&mut self) -> Result<(), ShaderError> {
        match self.body.innermost() {
            Some(Frame::If {
                accept: accept @ None,
                block,
                ..
            }) => {
                *accept = Some(std::mem::replace(block, Block::new()));
                Ok(())
            }
            _ => Err(self.refuse("an else outside an if")),
        }
    }

    fn end_if(&mut self) -> Result<(), ShaderError> {
        if !matches!(self.body.innermost(), Some(Frame::If { .. })) {
            return Err(self.refuse("an endif outside an if"));
        }
        if let Some(Frame::If {
            condition,
            accept,
            block,
        }) = self.body.close()
        {
            let (accept, reject) = match accept {
                Some(accept) => (accept, block),
                None => (block, Block::new()),
            };
            self.body.push(Statement::If {
                condition,
                accept,
                reject,
            });
        }
        Ok(())
    }

    /// Opens a `rep` (`address` false) or `loop` over the integer constant `count`.
    fn open_loop(&mut self, count: Param, address: bool) -> Result<(), ShaderError> {
        if count.register.kind != register_type::CONSTINT {
            return Err(self.refuse(format!("a count in register type {}", count.register.kind)));
        }
        let ty = self.types.i32;
        let counter = self.body.local(format!("n{}", self.at_byte()), ty);
        let zero = self.literal(Literal::I32(0));
        let pointer = self.body.expr(Expression::LocalVariable(counter));
        self.body.push(Statement::Store {
            pointer,
            value: zero,
        });
        let address = if address {
            let local = self.body.local(format!("aL{}", self.at_byte()), ty);
            let constant = self.int_constant(count.register.number);
            let start = self.component(constant, 1);
            let pointer = self.body.expr(Expression::LocalVariable(local));
            self.body.push(Statement::Store {
                pointer,
                value: start,
            });
            Some(local)
        } else {
            None
        };
        self.body.open(Frame::Loop {
            block: Block::new(),
            counter,
            address,
            count,
        });
        let constant = self.int_constant(count.register.number);
        let total = self.component(constant, 0);
        let pointer = self.body.expr(Expression::LocalVariable(counter));
        let done = self.load(pointer);
        let condition = self.binary(BinaryOperator::GreaterEqual, done, total);
        self.break_if(condition);
        Ok(())
    }

    fn end_loop(&mut self) -> Result<(), ShaderError> {
        if !matches!(self.body.innermost(), Some(Frame::Loop { .. })) {
            return Err(self.refuse("an end of a loop outside a loop"));
        }
        let Some(Frame::Loop {
            block,
            counter,
            address,
            count,
        }) = self.body.close()
        else {
            return Ok(());
        };
        self.body.open(Frame::Plain(Block::new()));
        let one = self.literal(Literal::I32(1));
        self.increment(counter, one);
        if let Some(address) = address {
            let constant = self.int_constant(count.register.number);
            let step = self.component(constant, 2);
            self.increment(address, step);
        }
        if let Some(Frame::Plain(continuing)) = self.body.close() {
            self.body.push(Statement::Loop {
                body: block,
                continuing,
                break_if: None,
            });
        }
        Ok(())
    }

    /// Adds `step` to the local `variable`.
    fn increment(&mut self, variable: Handle<naga::LocalVariable>, step: Handle<Expression>) {
        let pointer = self.body.expr(Expression::LocalVariable(variable));
        let value = self.load(pointer);
        let value = self.binary(BinaryOperator::Add, value, step);
        self.body.push(Statement::Store { pointer, value });
    }

    fn break_if(&mut self, condition: Handle<Expression>) {
        let mut accept = Block::new();
        accept.push(Statement::Break, self.body.span);
        self.body.push(Statement::If {
            condition,
            accept,
            reject: Block::new(),
        });
    }

    /// `texkill`: a discard where a component its mask names is below zero.
    fn kill(&mut self, param: Param) -> Result<(), ShaderError> {
        let global = self.register(param.register)?;
        let pointer = self.body.expr(Expression::GlobalVariable(global));
        let value = self.load(pointer);
        let zero = self.literal(Literal::F32(0.0));
        let mut condition = None;
        for component in param.mask() {
            let index = u32::try_from(component).unwrap_or_default();
            let part = self.component(value, index);
            let below = self.binary(BinaryOperator::Less, part, zero);
            condition = Some(match condition {
                Some(before) => self.binary(BinaryOperator::LogicalOr, before, below),
                None => below,
            });
        }
        let Some(condition) = condition else {
            return Err(self.refuse("a texkill of no component"));
        };
        let mut accept = Block::new();
        accept.push(Statement::Kill, self.body.span);
        self.body.push(Statement::If {
            condition,
            accept,
            reject: Block::new(),
        });
        Ok(())
    }
}
