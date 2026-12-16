//! Expression tree representation built from reverse-Polish shader sequences for liveness.

use crate::shader::Sequence;

pub(super) enum ExprNode {
    Local {
        local: u16,
        member: Option<u16>,
        mask: Option<u8>,
    },
    Assign {
        compound: bool,
        lhs: Box<ExprNode>,
        rhs: Box<ExprNode>,
    },
    Call {
        slot: u16,
        args: Vec<ExprNode>,
    },
    Intrinsic {
        intrinsic: u16,
        args: Vec<ExprNode>,
    },
    Other(Vec<ExprNode>),
}

pub(super) fn step_node(seq: Sequence, stack: &mut Vec<ExprNode>) -> ExprNode {
    match seq {
        Sequence::Variable {
            cbuffer: 0,
            variable,
        } => ExprNode::Local {
            local: variable,
            member: None,
            mask: None,
        },
        Sequence::Variable { .. }
        | Sequence::Immediate { .. }
        | Sequence::System { .. }
        | Sequence::DefaultArgument { .. } => ExprNode::Other(Vec::new()),
        Sequence::Subscript {
            count,
            components,
            rows,
            ..
        } => step_subscript(stack.pop(), count, components, rows),
        Sequence::Member { member, .. } => {
            let base = stack.pop();
            if let Some(ExprNode::Local {
                local,
                member: None,
                mask: None,
            }) = base
            {
                ExprNode::Local {
                    local,
                    member: Some(member),
                    mask: None,
                }
            } else {
                ExprNode::Other(base.into_iter().collect())
            }
        }
        Sequence::Operator {
            arguments,
            operator,
        } => step_operator(stack, operator, arguments),
        Sequence::Function {
            arguments,
            function,
        } => ExprNode::Call {
            slot: function,
            args: pop_nodes(stack, usize::from(arguments)),
        },
        Sequence::Intrinsic {
            arguments,
            intrinsic,
        } => ExprNode::Intrinsic {
            intrinsic,
            args: pop_nodes(stack, usize::from(arguments)),
        },
        Sequence::Method { arguments, .. } => {
            ExprNode::Other(pop_nodes(stack, usize::from(arguments.saturating_add(1))))
        }
        Sequence::Cast(_) | Sequence::StructCast { .. } => {
            ExprNode::Other(stack.pop().into_iter().collect())
        }
        Sequence::Construct { arguments, .. } => {
            ExprNode::Other(pop_nodes(stack, usize::from(arguments)))
        }
        Sequence::ImmediateConstruct { arguments, .. } => {
            ExprNode::Other(pop_nodes(stack, usize::from(arguments)))
        }
    }
}

fn step_subscript(base: Option<ExprNode>, count: u8, components: [u8; 4], rows: u8) -> ExprNode {
    if rows <= 1
        && let Some(ExprNode::Local {
            local,
            member,
            mask: prev_mask,
        }) = base
    {
        let mut m = 0u8;
        for &c in components.iter().take(usize::from(count.min(4))) {
            let bit = prev_mask.map_or(c & 3, |pm| nth_set_bit(pm, c & 3));
            m |= 1u8 << (bit & 3);
        }
        return ExprNode::Local {
            local,
            member,
            mask: Some(m),
        };
    }
    ExprNode::Other(base.into_iter().collect())
}

fn step_operator(stack: &mut Vec<ExprNode>, operator: u16, arguments: u16) -> ExprNode {
    let arity = operator_arity(operator, arguments);
    let ops = pop_nodes(stack, usize::from(arity));
    if (operator == 61 || is_compound_assign(operator)) && ops.len() == 2 {
        let mut it = ops.into_iter();
        if let (Some(lhs), Some(rhs)) = (it.next(), it.next()) {
            return ExprNode::Assign {
                compound: operator != 61,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        return ExprNode::Other(Vec::new());
    }
    ExprNode::Other(ops)
}

fn pop_nodes(stack: &mut Vec<ExprNode>, count: usize) -> Vec<ExprNode> {
    let from = stack.len().saturating_sub(count);
    stack.split_off(from)
}

const fn operator_arity(optype: u16, arguments: u16) -> u16 {
    if arguments != 0 {
        return arguments;
    }
    match optype {
        143 | 142 | 145 | 144 | 126 | 33 | 151 | 152 => 1,
        _ => 2,
    }
}

const fn is_compound_assign(op: u16) -> bool {
    matches!(
        op,
        128 | 129 | 130 | 131 | 132 | 133 | 134 | 135 | 148 | 149
    )
}

fn nth_set_bit(mask: u8, n: u8) -> u8 {
    let mut seen = 0u8;
    for bit in 0..4u8 {
        if (mask >> bit) & 1 != 0 {
            if seen == n {
                return bit;
            }
            seen += 1;
        }
    }
    n
}
