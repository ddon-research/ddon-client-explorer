//! A function's body as it is built: its expressions, each emitted where it is made, and the
//! blocks an `if` or a loop opens, innermost last.

use ddon_client::shader_package::sm3::Param;
use naga::{Block, Expression, Function, Handle, LocalVariable, Span, Statement, Type};

/// A block being filled, and what it becomes when it closes.
pub(super) enum Frame {
    /// The function's body.
    Root(Block),
    /// A block whose statements go to the block around it when it closes.
    Plain(Block),
    /// An `if`, `ifc`: its condition, the accepted block once `else` closes it, and the block
    /// being filled.
    If {
        condition: Handle<Expression>,
        accept: Option<Block>,
        block: Block,
    },
    /// A `rep` or `loop`: its iteration counter, `aL` for a `loop`, and the integer constant
    /// that holds its count, start and step.
    Loop {
        block: Block,
        counter: Handle<LocalVariable>,
        address: Option<Handle<LocalVariable>>,
        count: Param,
    },
}

impl Frame {
    fn block(&mut self) -> &mut Block {
        match self {
            Self::Root(block)
            | Self::Plain(block)
            | Self::If { block, .. }
            | Self::Loop { block, .. } => block,
        }
    }
}

/// A function being built.
pub(super) struct Body {
    pub(super) function: Function,
    frames: Vec<Frame>,
    /// The span each expression and statement takes: the instruction's bytes.
    pub(super) span: Span,
}

impl Body {
    pub(super) fn new(name: &str) -> Self {
        Self {
            function: Function {
                name: Some(name.to_owned()),
                ..Function::default()
            },
            frames: vec![Frame::Root(Block::new())],
            span: Span::UNDEFINED,
        }
    }

    /// Appends `expression`, emitted in the current block unless it needs no emitting.
    pub(super) fn expr(&mut self, expression: Expression) -> Handle<Expression> {
        let emitted = !expression.needs_pre_emit();
        let start = self.function.expressions.len();
        let handle = self.function.expressions.append(expression, self.span);
        if emitted {
            let extended = self.frames.last_mut().is_some_and(|frame| {
                if let Some(Statement::Emit(prev)) = frame.block().last_mut()
                    && usize::try_from(prev.index_range().end).ok() == Some(start)
                    && let Some((first, _)) = prev.first_and_last()
                {
                    *prev = naga::Range::new_from_bounds(first, handle);
                    true
                } else {
                    false
                }
            });
            if !extended {
                let range = self.function.expressions.range_from(start);
                self.push(Statement::Emit(range));
            }
        }
        handle
    }

    /// Appends `statement` to the current block.
    pub(super) fn push(&mut self, statement: Statement) {
        let span = self.span;
        if let Some(frame) = self.frames.last_mut() {
            frame.block().push(statement, span);
        }
    }

    /// A new local variable of type `ty`.
    pub(super) fn local(&mut self, name: String, ty: Handle<Type>) -> Handle<LocalVariable> {
        self.function.local_variables.append(
            LocalVariable {
                name: Some(name),
                ty,
                init: None,
            },
            self.span,
        )
    }

    /// Opens `frame`: what follows goes to its block.
    pub(super) fn open(&mut self, frame: Frame) {
        self.frames.push(frame);
    }

    /// The innermost frame, if it is not the body itself.
    pub(super) fn innermost(&mut self) -> Option<&mut Frame> {
        match self.frames.as_mut_slice() {
            [_, .., last] => Some(last),
            _ => None,
        }
    }

    /// Closes the innermost frame, if it is not the body itself.
    pub(super) fn close(&mut self) -> Option<Frame> {
        if self.frames.len() > 1 {
            self.frames.pop()
        } else {
            None
        }
    }

    /// `aL` of the innermost `loop`.
    pub(super) fn loop_address(&self) -> Option<Handle<LocalVariable>> {
        self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Loop { address, .. } => *address,
            _ => None,
        })
    }

    /// Whether the current block's last statement is a `return`.
    pub(super) fn returned(&self) -> bool {
        self.frames.last().is_some_and(|frame| match frame {
            Frame::Root(block)
            | Frame::Plain(block)
            | Frame::If { block, .. }
            | Frame::Loop { block, .. } => {
                matches!(block.last(), Some(Statement::Return { .. }))
            }
        })
    }

    /// Whether a block other than the body is open.
    pub(super) fn nested(&self) -> bool {
        self.frames.len() > 1
    }

    /// The function, with its body; `None` while a block other than the body is open.
    pub(super) fn finish(mut self) -> Option<Function> {
        match self.frames.pop() {
            Some(Frame::Root(block)) if self.frames.is_empty() => {
                self.function.body = block;
                Some(self.function)
            }
            _ => None,
        }
    }
}
