//! Each instruction as an HLSL statement: `dst.mask = expression;`, the expression reading
//! each source through its swizzle for the components the destination writes.

use super::decode::{Instruction, Param, name};
use super::{HlslError, Program, Value, kind};

/// The component letters.
const LETTERS: [char; 4] = ['x', 'y', 'z', 'w'];

/// `ifc` and `breakc`'s comparisons, by control value.
const COMPARISONS: [&str; 7] = ["", ">", "==", ">=", "<", "!=", "<="];

/// The components the texture functions read: the texture type's coordinates.
pub(super) const fn coordinates(texture: u32) -> (&'static str, usize) {
    match texture {
        1 => ("tex1D", 1),
        3 => ("texCUBE", 3),
        4 => ("tex3D", 3),
        _ => ("tex2D", 2),
    }
}

fn letters(components: &[usize]) -> String {
    components
        .iter()
        .map(|component| LETTERS.get(*component).copied().unwrap_or('x'))
        .collect()
}

/// A destination: its name, the components it writes and its width.
struct Target {
    name: String,
    mask: Vec<usize>,
    width: usize,
}

/// An instruction's parameters, read as HLSL through the program's registers.
struct Operands<'p, 'a> {
    program: &'p Program<'a>,
    params: Vec<Param>,
    at: usize,
}

impl Operands<'_, '_> {
    fn param(&self, slot: usize) -> Result<Param, HlslError> {
        self.params
            .get(slot)
            .copied()
            .ok_or_else(|| HlslError::Unsupported {
                at: self.at,
                what: "an instruction with too few parameters".into(),
            })
    }

    /// Source `slot` read for the components `k`.
    fn source(&self, slot: usize, k: &[usize]) -> Result<String, HlslError> {
        self.program.source(self.param(slot)?, k, self.at)
    }

    /// Source `slot` read as a scalar: the component its swizzle gives `w`.
    fn scalar(&self, slot: usize) -> Result<String, HlslError> {
        self.source(slot, &[3])
    }
}

/// The parameters of an instruction, each with its relative-address token.
fn params(instruction: &Instruction) -> Vec<Param> {
    let mut params = Vec::new();
    if matches!(instruction.opcode, 31 | 81 | 48 | 47) {
        return params;
    }
    let mut tokens = instruction.tokens.iter();
    while let Some(&token) = tokens.next() {
        let relative = if token & 0x8000_2000 == 0x8000_2000 {
            tokens.next().copied()
        } else {
            None
        };
        params.push(Param::read(token, relative));
    }
    params
}

/// `ifc` or `breakc`'s comparison.
fn comparison(instruction: &Instruction) -> Result<&'static str, HlslError> {
    usize::try_from(instruction.control & 7)
        .ok()
        .and_then(|control| COMPARISONS.get(control))
        .filter(|comparison| !comparison.is_empty())
        .copied()
        .ok_or_else(|| HlslError::Unsupported {
            at: instruction.at,
            what: format!("the comparison {}", instruction.control & 7),
        })
}

fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

/// `expression` under the destination's saturate.
fn saturated(target: Param, expression: String, at: usize) -> Result<String, HlslError> {
    match target.result_modifier() & 1 {
        0 => Ok(expression),
        _ if target.result_modifier() & !7 != 0 => Err(HlslError::Unsupported {
            at,
            what: format!("the result modifier {}", target.result_modifier()),
        }),
        _ => Ok(format!("saturate({expression})")),
    }
}

/// The components `k` as letters, each within a result of `width` components.
fn within(k: &[usize], width: usize, at: usize) -> Result<String, HlslError> {
    if k.iter().any(|component| *component >= width) {
        return Err(HlslError::Unsupported {
            at,
            what: format!("a write past a {width}-component result"),
        });
    }
    Ok(letters(k))
}

impl Program<'_> {
    /// The statements of one instruction, at the nesting `depth`, which `if`, `else`, `rep`
    /// and their ends change.
    pub(super) fn statement(
        &self,
        instruction: &Instruction,
        depth: &mut usize,
    ) -> Result<Vec<String>, HlslError> {
        let at = instruction.at;
        if instruction.predicated {
            return Err(HlslError::Unsupported {
                at,
                what: format!("a predicated {}", name(instruction.opcode)),
            });
        }
        let operands = Operands {
            program: self,
            params: params(instruction),
            at,
        };
        if let Some(lines) = self.flow(instruction, &operands, depth)? {
            return Ok(lines);
        }
        let destination = operands.param(0)?;
        let target = self.target(destination, at)?;
        let k = target.mask.as_slice();
        if instruction.opcode == 37 {
            // sincos: x the cosine, y the sine.
            let value = operands.scalar(1)?;
            let mut lines = Vec::new();
            for (component, function) in [(0, "cos"), (1, "sin")] {
                if k.contains(&component) {
                    lines.push(format!(
                        "{}{}.{} = {};",
                        indent(*depth),
                        target.name,
                        LETTERS[component],
                        saturated(destination, format!("{function}({value})"), at)?
                    ));
                }
            }
            return Ok(lines);
        }
        let expression = self.expression(instruction, &operands, k)?;
        let expression = saturated(destination, expression, at)?;
        let mut text = target.name.clone();
        if !(k.len() == target.width && k.iter().copied().eq(0..k.len())) {
            text.push('.');
            text.push_str(&letters(k));
        }
        Ok(vec![format!("{}{text} = {expression};", indent(*depth))])
    }

    /// The statement of a declaration or a flow instruction (`texkill`, `if`, `ifc`, `else`,
    /// `endif`, `rep`, `endrep`, `break`, `breakc`), `None` for any other.
    fn flow(
        &self,
        instruction: &Instruction,
        operands: &Operands<'_, '_>,
        depth: &mut usize,
    ) -> Result<Option<Vec<String>>, HlslError> {
        let at = instruction.at;
        let (text, change): (String, isize) = match instruction.opcode {
            // nop, dcl, def, defi, defb
            0 | 31 | 81 | 48 | 47 => return Ok(Some(Vec::new())),
            65 => {
                let target = operands.param(0)?;
                let name = self.target(target, at)?.name;
                (format!("clip({name}.{});", letters(&target.mask())), 0)
            }
            40 => (format!("[branch] if ({}) {{", operands.source(0, &[0])?), 1),
            41 => (
                format!(
                    "[branch] if ({} {} {}) {{",
                    operands.source(0, &[0])?,
                    comparison(instruction)?,
                    operands.source(1, &[0])?
                ),
                1,
            ),
            42 => {
                let line = format!("{}}} else {{", indent(depth.saturating_sub(1)));
                return Ok(Some(vec![line]));
            }
            43 | 39 => ("}".to_owned(), -1),
            38 => {
                let counter = format!("i{depth}");
                (
                    format!(
                        "[loop] for (int {counter} = 0; {counter} < {}; {counter}++) {{",
                        operands.source(0, &[0])?
                    ),
                    1,
                )
            }
            44 => ("break;".to_owned(), 0),
            45 => (
                format!(
                    "if ({} {} {}) break;",
                    operands.source(0, &[0])?,
                    comparison(instruction)?,
                    operands.source(1, &[0])?
                ),
                0,
            ),
            _ => return Ok(None),
        };
        if change < 0 {
            *depth = depth.saturating_sub(1);
        }
        let line = format!("{}{text}", indent(*depth));
        if change > 0 {
            *depth += 1;
        }
        Ok(Some(vec![line]))
    }

    /// The expression an arithmetic or texture instruction writes, for the components `k`.
    fn expression(
        &self,
        instruction: &Instruction,
        operands: &Operands<'_, '_>,
        k: &[usize],
    ) -> Result<String, HlslError> {
        let at = instruction.at;
        let source = |slot: usize, components: &[usize]| operands.source(slot, components);
        let scalar = |slot: usize| operands.scalar(slot);
        let n = super::vector(k.len());
        Ok(match instruction.opcode {
            1 | 46 => source(1, k)?,
            2 => format!("{} + {}", source(1, k)?, source(2, k)?),
            3 => format!("{} - {}", source(1, k)?, source(2, k)?),
            4 => format!("{} * {} + {}", source(1, k)?, source(2, k)?, source(3, k)?),
            5 => format!("{} * {}", source(1, k)?, source(2, k)?),
            6 => format!("1.0 / {}", scalar(1)?),
            7 => format!("rsqrt({})", scalar(1)?),
            8 => format!(
                "dot({}, {})",
                source(1, &[0, 1, 2])?,
                source(2, &[0, 1, 2])?
            ),
            9 => format!(
                "dot({}, {})",
                source(1, &[0, 1, 2, 3])?,
                source(2, &[0, 1, 2, 3])?
            ),
            10 => format!("min({}, {})", source(1, k)?, source(2, k)?),
            11 => format!("max({}, {})", source(1, k)?, source(2, k)?),
            12 => format!("({n})({} < {})", source(1, k)?, source(2, k)?),
            13 => format!("({n})({} >= {})", source(1, k)?, source(2, k)?),
            14 => format!("exp2({})", scalar(1)?),
            15 => format!("log2({})", scalar(1)?),
            18 => format!(
                "lerp({}, {}, {})",
                source(3, k)?,
                source(2, k)?,
                source(1, k)?
            ),
            19 => format!("frac({})", source(1, k)?),
            32 => format!("pow({}, {})", scalar(1)?, scalar(2)?),
            33 => format!(
                "cross({}, {}).{}",
                source(1, &[0, 1, 2])?,
                source(2, &[0, 1, 2])?,
                within(k, 3, at)?
            ),
            34 => format!("sign({})", source(1, k)?),
            35 => format!("abs({})", source(1, k)?),
            36 => format!(
                "normalize({}).{}",
                source(1, &[0, 1, 2])?,
                within(k, 3, at)?
            ),
            88 => format!(
                "({} >= 0 ? {} : {})",
                source(1, k)?,
                source(2, k)?,
                source(3, k)?
            ),
            90 => format!(
                "dot({}, {}) + {}",
                source(1, &[0, 1])?,
                source(2, &[0, 1])?,
                scalar(3)?
            ),
            91 => format!("ddx({})", source(1, k)?),
            92 => format!("ddy({})", source(1, k)?),
            66 | 95 | 93 => self.texture(instruction, &operands.params, k)?,
            other => {
                return Err(HlslError::Unsupported {
                    at,
                    what: name(other),
                });
            }
        })
    }

    /// A destination: its name, the components it writes and its width.
    fn target(&self, param: Param, at: usize) -> Result<Target, HlslError> {
        if param.shift() != 0 || param.relative.is_some() {
            return Err(HlslError::Unsupported {
                at,
                what: "a destination shift or relative address".into(),
            });
        }
        match self.value(param.register, at)? {
            Value::Named { name, width } => {
                let mask = if param.register.kind == kind::DEPTHOUT {
                    vec![0]
                } else {
                    param.mask()
                };
                if mask.iter().any(|component| *component >= width) {
                    return Err(HlslError::Unsupported {
                        at,
                        what: format!("a write to {name} past its width {width}"),
                    });
                }
                Ok(Target { name, mask, width })
            }
            Value::Literal(_) => Err(HlslError::Unsupported {
                at,
                what: "a write to a def constant".into(),
            }),
        }
    }

    /// A source read for the destination's components `k`, through its swizzle and modifier.
    pub(super) fn source(&self, param: Param, k: &[usize], at: usize) -> Result<String, HlslError> {
        let swizzle = param.swizzle();
        // `vFace` is one value, which every component reads.
        let face = param.register.kind == kind::MISCTYPE && param.register.number == 1;
        let selected: Vec<usize> = k
            .iter()
            .map(|component| {
                if face {
                    0
                } else {
                    swizzle.get(*component).copied().unwrap_or(0)
                }
            })
            .collect();
        let modifier = param.source_modifier();
        let value = match param.relative {
            Some(relative) => self.relative(param, relative, at)?,
            None => self.value(param.register, at)?,
        };
        let base = match value {
            Value::Literal(values) => {
                let picked: Vec<String> = selected
                    .iter()
                    .map(|component| {
                        let value = values.get(*component).map_or("0", String::as_str);
                        let magnitude = value.strip_prefix('-').unwrap_or(value);
                        match modifier {
                            1 => value
                                .strip_prefix('-')
                                .map_or_else(|| format!("-{value}"), str::to_owned),
                            11 => magnitude.to_owned(),
                            12 => format!("-{magnitude}"),
                            _ => value.to_owned(),
                        }
                    })
                    .collect();
                if matches!(modifier, 0 | 1 | 11 | 12) {
                    return Ok(match picked.as_slice() {
                        [one] => one.clone(),
                        _ => format!("{}({})", super::vector(picked.len()), picked.join(", ")),
                    });
                }
                format!("{}({})", super::vector(picked.len()), picked.join(", "))
            }
            Value::Named { name, width } => {
                if param.register.kind != kind::SAMPLER
                    && selected.iter().any(|component| *component >= width)
                {
                    return Err(HlslError::Unsupported {
                        at,
                        what: format!("a read of {name} past its width {width}"),
                    });
                }
                if selected.len() == width && selected == (0..width).collect::<Vec<_>>()
                    || param.register.kind == kind::SAMPLER
                {
                    name
                } else {
                    format!("{name}.{}", letters(&selected))
                }
            }
        };
        match modifier {
            0 => Ok(base),
            1 => Ok(format!("-{base}")),
            11 => Ok(format!("abs({base})")),
            12 => Ok(format!("-abs({base})")),
            13 => Ok(format!("!{base}")),
            other => Err(HlslError::Unsupported {
                at,
                what: format!("the source modifier {other}"),
            }),
        }
    }

    /// `texld`, `texldl` or `texldd` as the texture function its sampler's type and the
    /// control name.
    fn texture(
        &self,
        instruction: &Instruction,
        params: &[Param],
        k: &[usize],
    ) -> Result<String, HlslError> {
        let at = instruction.at;
        let [_, coordinate, sampler, rest @ ..] = params else {
            return Err(HlslError::Unsupported {
                at,
                what: "a texture load with too few parameters".into(),
            });
        };
        let texture = self
            .samplers
            .get(&sampler.register.number)
            .copied()
            .unwrap_or(2);
        let (function, width) = coordinates(texture);
        let all = [0, 1, 2, 3];
        let dims = &all[..width];
        let sampled = self.source(*sampler, &all, at)?;
        let call = match (instruction.opcode, instruction.control) {
            (66, 0) => format!(
                "{function}({sampled}, {})",
                self.source(*coordinate, dims, at)?
            ),
            (66, 1) => format!(
                "{function}proj({sampled}, {})",
                self.source(*coordinate, &all, at)?
            ),
            (66, 2) => format!(
                "{function}bias({sampled}, {})",
                self.source(*coordinate, &all, at)?
            ),
            (95, _) => format!(
                "{function}lod({sampled}, {})",
                self.source(*coordinate, &all, at)?
            ),
            (93, _) => {
                let [dx, dy, ..] = rest else {
                    return Err(HlslError::Unsupported {
                        at,
                        what: "a texldd with too few parameters".into(),
                    });
                };
                format!(
                    "{function}grad({sampled}, {}, {}, {})",
                    self.source(*coordinate, dims, at)?,
                    self.source(*dx, dims, at)?,
                    self.source(*dy, dims, at)?
                )
            }
            (_, control) => {
                return Err(HlslError::Unsupported {
                    at,
                    what: format!("texld with control {control}"),
                });
            }
        };
        let swizzle = sampler.swizzle();
        let selected: Vec<usize> = k.iter().map(|component| swizzle[*component]).collect();
        Ok(if selected == [0, 1, 2, 3] {
            call
        } else {
            format!("{call}.{}", letters(&selected))
        })
    }
}
