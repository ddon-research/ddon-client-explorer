//! A function's statement tree read from the bytes its object is kept as and written as HLSL:
//! each row builds one synthetic function `f(float a, float b, float c)` whose body returns
//! one postfix expression, in the PC and the PS4 layouts, and checks the text.

use ddon_schema::Layout;
use ddon_schema::Text;
use ddon_schema::shader::{
    Attribute, CBUFFER, ConstantBuffer, Dialect, Effect, Expression, FUNCTION, FunctionBody,
    HANDLE_ID_SHIFT, Kept, Object, ObjectBody, PassStage, RESERVED_C0, SAMPLER, STRUCT, Sequence,
    Stage, Statement, TECHNIQUE, TEXTURE, Variable, intrinsic_name, object_id,
};
use ddon_schema::shader_package::key::States;
use rstest::rstest;

/// A local: `cbuffer` 0, `variable` at bit 20.
const fn local(index: u32) -> u32 {
    1 | (index << 20)
}

/// An operator with its `argument_num` left 0.
const fn op(optype: u32) -> u32 {
    2 | (optype << 16)
}

/// An intrinsic call of `arguments` operands.
const fn intrinsic(id: u32, arguments: u32) -> u32 {
    7 | (arguments << 4) | (id << 16)
}

/// A float scalar immediate at `offset`: `SEQUENCE_TYPE` 4, scalar, float, one column, one row.
const fn float_immediate(offset: u32) -> u32 {
    0x0001_1124 | (offset << 20)
}

/// A system sequence of `kind`.
const fn system(kind: u32) -> u32 {
    0xc | (kind << 4)
}

/// A subscript of `components` (each 0..16) of a value of `cols` and `rows`.
fn subscript(components: &[u32], cols: u32, rows: u32) -> u32 {
    let mut word = 3 | (u32::try_from(components.len()).unwrap_or(0) << 4);
    for (slot, component) in (0u32..).zip(components) {
        word |= component << (8 + 4 * slot);
    }
    word | (cols << 24) | (rows << 28)
}

/// A call of the effect's function object `object`.
const fn call(object: u32, arguments: u32) -> u32 {
    5 | (arguments << 4) | (object << 16)
}

/// The string pool: a NUL at 0, then each name once.
const NAMES: [&str; 6] = ["f", "a", "b", "c", "g", "s"];

fn pool() -> Vec<u8> {
    let mut pool = vec![0];
    for name in NAMES {
        pool.extend_from_slice(name.as_bytes());
        pool.push(0);
    }
    pool
}

fn name_offset(name: &str) -> u32 {
    let mut at = 1;
    for each in NAMES {
        if each == name {
            return at;
        }
        at += u32::try_from(each.len()).unwrap_or(0) + 1;
    }
    0
}

/// Writes words and pointers in `layout`.
struct Bytes {
    layout: Layout,
    bytes: Vec<u8>,
}

impl Bytes {
    fn word(&mut self, word: u32) {
        self.bytes.extend_from_slice(&word.to_le_bytes());
    }

    fn pointer(&mut self, pointer: u32) {
        self.word(pointer);
        if self.layout == Layout::Ps4 {
            self.word(0);
        }
    }

    /// A statement's first word and, in the PS4 layout, its padding.
    fn head(&mut self, word: u32) {
        self.word(word);
        if self.layout == Layout::Ps4 {
            self.word(0);
        }
    }

    /// `nDraw::VARIABLE`: a float scalar named `name`.
    fn float_variable(&mut self, name: &str) {
        self.pointer(name_offset(name));
        self.word((2 << 19) | (1 << 22));
        self.word(1 | (1 << 4) | (1 << 8) | (1 << 20));
        self.pointer(0);
        self.word(0);
        if self.layout == Layout::Ps4 {
            self.word(0);
        }
        self.pointer(0);
        self.pointer(0);
    }
}

/// `nDraw::OBJECT`'s width: where the kept bytes start.
const fn object_width(layout: Layout) -> u32 {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x28,
    }
}

/// The function `name`: three float arguments, `immediates`, and a block returning the
/// expression of `sequences`; its kept bytes start at file offset `at`.
fn function(layout: Layout, name: &str, at: u64, sequences: &[u32], immediates: &[u32]) -> Object {
    let base = u32::try_from(at).unwrap_or(0) + object_width(layout);
    let (pointer, variable, head) = match layout {
        Layout::Pc => (4, 0x1c, 4),
        Layout::Ps4 => (8, 0x30, 8),
    };
    let header = if layout == Layout::Ps4 { 0x10 } else { 0xc };
    let ret = header + 5 * pointer;
    let locals = ret + variable;
    let immediates_at = locals + 3 * variable;
    let block = immediates_at + 4 * u32::try_from(immediates.len()).unwrap_or(0);
    let ret_statement = block + head + pointer;
    let expression = ret_statement + head + pointer;
    let mut bytes = Bytes {
        layout,
        bytes: Vec::new(),
    };
    bytes.word(3 | (3 << 8) | (u32::try_from(immediates.len()).unwrap_or(0) << 20));
    bytes.word(0);
    bytes.word(0);
    if layout == Layout::Ps4 {
        bytes.word(0);
    }
    for pointer in [locals, immediates_at, block, 0, 0] {
        bytes.pointer(if pointer == 0 { 0 } else { base + pointer });
    }
    bytes.float_variable("");
    for argument in ["a", "b", "c"] {
        bytes.float_variable(argument);
    }
    for immediate in immediates {
        bytes.word(*immediate);
    }
    bytes.head(1 | (1 << 16));
    bytes.pointer(base + ret_statement);
    bytes.head(11);
    bytes.pointer(base + expression);
    bytes.head(3 | (u32::try_from(sequences.len()).unwrap_or(0) << 4));
    for sequence in sequences {
        bytes.word(*sequence);
    }
    Object {
        name: Some(Text::Utf8(name.to_owned())),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout,
            at,
            annotation_num: 0,
            annotations: 0,
            bytes: bytes.bytes,
        }),
    }
}

/// The structure `s` (`nDraw::STRUCT`: `member_num` from bit 10, then its members pointer)
/// of the float members `a` and `b`, its kept bytes at file offset `at`.
fn structure(layout: Layout, at: u64) -> Object {
    let base = u32::try_from(at).unwrap_or(0) + object_width(layout);
    let mut bytes = Bytes {
        layout,
        bytes: Vec::new(),
    };
    bytes.word(2 << 10);
    if layout == Layout::Ps4 {
        bytes.word(0);
    }
    let members =
        u32::try_from(bytes.bytes.len()).unwrap_or(0) + if layout == Layout::Ps4 { 8 } else { 4 };
    bytes.pointer(base + members);
    bytes.float_variable("a");
    bytes.float_variable("b");
    Object {
        name: Some(Text::Utf8("s".to_owned())),
        sname: None,
        kind: STRUCT,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout,
            at,
            annotation_num: 0,
            annotations: 0,
            bytes: bytes.bytes,
        }),
    }
}

/// A float variable of `cols` components at word `offset` of its buffer, packed
/// (`VARIABLE_ATTRIBUTE` 0x8000).
fn packed(name: &str, offset: u16, cols: u32) -> Variable {
    Variable {
        name: Some(Text::Utf8(name.to_owned())),
        attr: 0x8000,
        ctype: if cols == 1 { 2 } else { 3 },
        size: u16::try_from(cols).unwrap_or(1),
        type_info: 1 | (cols << 4) | (1 << 8) | (1 << 20),
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

/// A `float4x4` at word 0 of its buffer, not packed.
fn matrix(name: &str) -> Variable {
    Variable {
        attr: 0,
        ctype: 4,
        size: 16,
        type_info: 1 | (4 << 4) | (4 << 8) | (1 << 20),
        ..packed(name, 0, 1)
    }
}

/// A constant buffer of `variables`.
fn buffer(name: &str, variables: &[Variable]) -> Object {
    Object {
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables: variables.to_vec(),
            initial_values: vec![0; 16],
        }),
        ..kept_object(name, CBUFFER, Layout::Pc, &[])
    }
}

/// An object of `kind` kept as `bytes`.
fn kept_object(name: &str, kind: u8, layout: Layout, bytes: &[u8]) -> Object {
    Object {
        name: Some(Text::Utf8(name.to_owned())),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout,
            at: 0x4000,
            annotation_num: 0,
            annotations: 0,
            bytes: bytes.to_vec(),
        }),
    }
}

/// An effect object's variable: `cbuffer` the object, `variable` its variable.
const fn global(object: u32, variable: u32) -> u32 {
    1 | (object << 4) | (variable << 20)
}

/// A method call of `arguments` operands after its object.
const fn method(id: u32, arguments: u32) -> u32 {
    6 | (arguments << 4) | (id << 16)
}

/// An effect whose object 1 is `f` returning `sequences`, object 2 the function `g`, object 3
/// the structure `s`, objects 4, 5 and 8 the constant buffers `CBFog`, `$Globals` and
/// `CBView`, object 6 the 2D texture `tBase` and object 7 the sampler `SSPoint`.
fn effect(layout: Layout, sequences: &[u32], immediates: &[u32]) -> Effect {
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(function(layout, "f", 0x1000, sequences, immediates)),
            Some(function(layout, "g", 0x2000, &[local(0)], &[])),
            Some(structure(layout, 0x3000)),
            Some(buffer(
                "CBFog",
                &[packed("fFogDensity", 3, 1), packed("fFogHUV", 5, 2)],
            )),
            Some(buffer("$Globals", &[packed("fScale", 0, 1)])),
            Some(kept_object("tBase", TEXTURE, layout, &[2, 0, 0, 0])),
            Some(kept_object("SSPoint", SAMPLER, layout, &[0, 0, 0, 0])),
            Some(buffer("CBView", &[matrix("fViewProj")])),
        ],
        string_pool: ddon_schema::shader::pool_texts(&pool()).unwrap_or_default(),
        fill: 0,
    }
}

fn returned(text: &str) -> String {
    format!("float f(float a, float b, float c)\n{{\n    return {text};\n}}\n")
}

#[rstest]
#[case::looser_operand_parenthesized(&[local(0), local(1), op(43), local(2), op(42)], &[], "(a + b) * c")]
#[case::tighter_operand_bare(&[local(0), local(1), local(2), op(42), op(43)], &[], "a + b * c")]
#[case::left_to_left_bare(&[local(0), local(1), op(45), local(2), op(45)], &[], "a - b - c")]
#[case::right_operand_of_a_tie(&[local(0), local(1), local(2), op(45), op(45)], &[], "a - (b - c)")]
#[case::assignment_groups_right(&[local(0), local(1), local(2), op(61), op(61)], &[], "a = b = c")]
#[case::prefix_minus(&[local(0), local(1), op(43), op(152)], &[], "-(a + b)")]
#[case::postfix_increment(&[local(0), op(143)], &[], "a++")]
#[case::conditional(&[local(0), local(1), local(2), op(58), op(63)], &[], "a ? b : c")]
#[case::intrinsic_of_two(&[local(0), local(1), intrinsic(45, 2)], &[], "max(a, b)")]
#[case::intrinsic_of_one(&[local(0), intrinsic(2, 1)], &[], "abs(a)")]
#[case::float_one(&[system(11), local(0), op(43)], &[], "1.0 + a")]
#[case::float_zero(&[system(12)], &[], "0.0")]
#[case::immediate(&[float_immediate(0), local(0), op(42)], &[0x4000_0000], "2.0 * a")]
#[case::negative_immediate(&[local(0), float_immediate(0), op(42)], &[0xbf80_0000], "a * -1.0")]
#[case::vector_swizzle(&[local(0), subscript(&[0, 0, 1], 1, 1)], &[], "a.xxy")]
#[case::matrix_element(&[local(0), subscript(&[1, 6], 4, 4)], &[], "a._m01_m12")]
#[case::call(&[local(1), call(2, 1)], &[], "g(b)")]
#[case::structure_cast(&[local(0), 9 | (3 << 8)], &[], "(s)a")]
#[case::member(&[local(0), 0xb | (1 << 4) | (3 << 16)], &[], "a.b")]
fn a_return_expression_is_written_as_hlsl(
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
    #[case] sequences: &[u32],
    #[case] immediates: &[u32],
    #[case] text: &str,
) {
    let sources = effect(layout, sequences, immediates).function_sources(Dialect::Tree);
    let source = sources[&1].as_ref().expect("the function writes");
    assert_eq!(source.text, returned(text));
    assert_eq!(source.unresolved, Vec::<String>::new());
}

#[rstest]
#[case::too_few_operands(&[local(0), op(43)], "takes 2 operands")]
#[case::no_value(&[], "leaves no value")]
#[case::unknown_operator(&[local(0), local(1), op(7)], "operator 7 is not in OP_INFO")]
#[case::absent_local(&[local(9)], "variable 9 of object 0 is absent")]
#[case::call_of_no_function(&[call(0, 0)], "call 0 names no function")]
fn an_expression_that_does_not_write_is_refused_naming_its_node(
    #[case] sequences: &[u32],
    #[case] why: &str,
) {
    let sources = effect(Layout::Pc, sequences, &[]).function_sources(Dialect::Tree);
    let refusal = sources[&1].as_ref().expect_err("the function is refused");
    assert!(refusal.to_string().contains(why), "{refusal}");
}

#[test]
fn the_tree_reads_as_a_block_returning_the_sequences_in_postfix_order() {
    let sequences = [local(0), local(1), op(43)];
    let bodies = effect(Layout::Pc, &sequences, &[]).function_bodies();
    let body = bodies[&1].as_ref().expect("the body reads");
    assert_eq!(body.arguments, 3);
    assert_eq!(body.locals.len(), 3);
    let returned = Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Variable {
                cbuffer: 0,
                variable: 1,
            },
            Sequence::Operator {
                arguments: 0,
                operator: 43,
            },
        ],
    };
    assert_eq!(
        body.statement,
        Some(Statement::Block {
            attribute: Attribute::default(),
            statements: vec![Statement::Return(Some(returned))],
        })
    );
}

#[rstest]
fn a_structure_is_declared_with_its_members(#[values(Layout::Pc, Layout::Ps4)] layout: Layout) {
    let structures = effect(layout, &[local(0)], &[]).struct_sources(Dialect::Tree);
    assert_eq!(
        structures.get(&3).map(String::as_str),
        Some("struct s\n{\n    float a;\n    float b;\n};\n")
    );
}

#[rstest]
#[case::first_unnamed(1, None)]
#[case::abs(2, Some("abs"))]
#[case::max(45, Some("max"))]
#[case::sample(96, Some("Sample"))]
#[case::last(109, Some("RestartStrip"))]
#[case::zero(0, None)]
#[case::past_the_table(110, None)]
fn intrinsics_are_named_from_function_info(#[case] id: u16, #[case] name: Option<&str>) {
    assert_eq!(intrinsic_name(id), name);
}

/// `tBase.Sample(SSPoint, a)`, its sequences before the method.
const SAMPLE: [u32; 3] = [global(6, 0), global(7, 0), local(0)];

#[rstest]
#[case::packed_scalar(&[global(4, 0)], "CBFog__packed0.w", &["float4 CBFog__packed0;"])]
#[case::packed_vector(&[global(4, 1)], "CBFog__packed1.yz", &["float4 CBFog__packed1;"])]
#[case::globals_without_its_dollar(&[global(5, 0)], "Globals__packed0.x", &["float4 Globals__packed0;"])]
#[case::not_packed(&[global(8, 0)], "fViewProj", &["float4x4 fViewProj;"])]
#[case::sample(
    &[SAMPLE[0], SAMPLE[1], SAMPLE[2], method(96, 2)],
    "tex2D(SSPoint__tBase, a)",
    &["sampler2D SSPoint__tBase;"]
)]
#[case::sample_with_an_offset(
    &[SAMPLE[0], SAMPLE[1], SAMPLE[2], local(1), method(96, 3)],
    "tex2D(SSPoint__tBase, a + b * __tBase__invsize.xy)",
    &["float4 __tBase__invsize;", "sampler2D SSPoint__tBase;"]
)]
#[case::sample_level(
    &[SAMPLE[0], SAMPLE[1], SAMPLE[2], local(1), method(101, 3)],
    "tex2Dlod(SSPoint__tBase, float4(a, 0, b))",
    &["sampler2D SSPoint__tBase;"]
)]
#[case::sample_cmp_level_zero(
    &[SAMPLE[0], SAMPLE[1], SAMPLE[2], local(1), method(99, 3)],
    "tex2Dlod(SSPoint__tBase, float4(a, b, 0)).x",
    &["sampler2D SSPoint__tBase;"]
)]
#[case::load(
    &[global(6, 0), local(0), method(102, 1)],
    "tex2Dlod(__load__tBase, float4((a.xy + 0.5) * __tBase__invsize.xy, 0, a.z))",
    &["float4 __tBase__invsize;", "sampler2D __load__tBase;"]
)]
#[case::buffers_before_textures_each_in_first_read_order_by_offset(
    &[
        SAMPLE[0], SAMPLE[1], SAMPLE[2], method(96, 2),
        global(8, 0), op(42), global(4, 1), op(42), global(4, 0), op(42),
    ],
    "tex2D(SSPoint__tBase, a) * fViewProj * CBFog__packed1.yz * CBFog__packed0.w",
    &[
        "float4x4 fViewProj;",
        "float4 CBFog__packed0;",
        "float4 CBFog__packed1;",
        "sampler2D SSPoint__tBase;",
    ]
)]
fn globals_are_written_and_declared_for_direct3d9(
    #[case] sequences: &[u32],
    #[case] text: &str,
    #[case] declarations: &[&str],
) {
    let sources = effect(Layout::Pc, sequences, &[]).function_sources(Dialect::Direct3D9);
    let source = sources[&1].as_ref().expect("the function writes");
    assert_eq!(source.text, returned(text));
    let declared: Vec<&str> = source
        .globals
        .iter()
        .map(|global| global.declaration.as_str())
        .collect();
    assert_eq!(declared, declarations);
}

#[rstest]
#[case::tree(Dialect::Tree, "tBase.Sample(SSPoint, a)", 0)]
#[case::direct3d9(Dialect::Direct3D9, "tex2D(SSPoint__tBase, a)", 1)]
fn a_texture_is_sampled_in_each_dialect(
    #[case] dialect: Dialect,
    #[case] text: &str,
    #[case] globals: usize,
) {
    let sequences = [SAMPLE[0], SAMPLE[1], SAMPLE[2], method(96, 2)];
    let sources = effect(Layout::Pc, &sequences, &[]).function_sources(dialect);
    let source = sources[&1].as_ref().expect("the function writes");
    assert_eq!(source.text, returned(text));
    assert_eq!(source.globals.len(), globals);
}

#[test]
fn a_texture_method_without_a_direct3d9_form_is_refused() {
    let sequences = [SAMPLE[0], SAMPLE[1], SAMPLE[2], local(1), method(98, 3)];
    let sources = effect(Layout::Pc, &sequences, &[]).function_sources(Dialect::Direct3D9);
    let refusal = sources[&1].as_ref().expect_err("the function is refused");
    assert!(
        refusal
            .to_string()
            .contains("method SampleCmp of tBase has no Direct3D 9 form"),
        "{refusal}"
    );
}

#[test]
fn a_global_prints_as_its_owner_object_offset_and_declaration() {
    let sequences = [
        SAMPLE[0],
        SAMPLE[1],
        SAMPLE[2],
        method(96, 2),
        global(4, 0),
        op(42),
    ];
    let sources = effect(Layout::Pc, &sequences, &[]).function_sources(Dialect::Direct3D9);
    let source = sources[&1].as_ref().expect("the function writes");
    let lines: Vec<String> = source.globals.iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        [
            "buffer 4 0 float4 CBFog__packed0;",
            "texture 6 0 sampler2D SSPoint__tBase;"
        ]
    );
}

#[rstest]
#[case::tree(Dialect::Tree, 0, "// object 1\nfloat f(")]
#[case::direct3d9(
    Dialect::Direct3D9,
    1,
    "// object 2\n// global buffer 4 0 float4 CBFog__packed0;\nfloat g("
)]
fn the_effect_is_written_whole_with_its_counts(
    #[case] dialect: Dialect,
    #[case] refused: usize,
    #[case] holds: &str,
) {
    // `f` compares with a texture, which Direct3D 9 refuses; `g` returns its argument.
    let sequences = [SAMPLE[0], SAMPLE[1], SAMPLE[2], local(1), method(98, 3)];
    let mut effect = effect(Layout::Pc, &sequences, &[]);
    effect.objects[2] = Some(function(Layout::Pc, "g", 0x2000, &[global(4, 0)], &[]));
    let source = effect.effect_source(dialect);
    assert_eq!(source.functions, 2);
    assert_eq!(source.unresolved, 0);
    assert_eq!(source.refusals.len(), refused);
    assert!(
        source.text.starts_with("// structure 3\nstruct s\n"),
        "{}",
        source.text
    );
    assert!(source.text.contains(holds), "{}", source.text);
}

/// A program of `f`, which calls the function slot `g` (object 2), with the slot's state set
/// to `crc`; the effect's object 9 is the function `h`. The functions written, callee first,
/// and the call in `f`'s text.
#[rstest]
#[case::slot_at_its_default(None, &[2, 1], "g(b)")]
#[case::slot_set_to_another_function(Some(9), &[9, 1], "h(b)")]
#[case::slot_set_with_id_bits(Some(0x1234_5009), &[9, 1], "h(b)")]
#[case::slot_naming_no_function(Some(3), &[2, 1], "g(b)")]
fn a_program_writes_each_callee_first_through_its_slot(
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
    #[case] crc: Option<u32>,
    #[case] functions: &[usize],
    #[case] call_text: &str,
) {
    let mut effect = effect(layout, &[local(1), call(2, 1)], &[]);
    effect
        .objects
        .push(Some(function(layout, "h", 0x4000, &[local(0)], &[])));
    let mut states = States::defaults(&effect);
    if let Some(crc) = crc {
        states.set(2, crc).expect("slot 2 is in the table");
    }
    let program = effect
        .program_writer()
        .program(1, &states)
        .expect("the program writes");
    assert_eq!(program.functions, functions);
    assert!(program.text.starts_with(RESERVED_C0), "{}", program.text);
    assert!(!program.text.contains("struct s\n"), "{}", program.text);
    let entry = program
        .text
        .rfind("float f(")
        .expect("the entry is written");
    assert!(
        program.text[entry..].contains(call_text),
        "{}",
        program.text
    );
}

/// Functions that call each other are each written once, the first callee reached first.
#[test]
fn functions_calling_each_other_are_written_once() {
    let mut effect = effect(Layout::Pc, &[local(1), call(2, 1)], &[]);
    effect.objects[2] = Some(function(
        Layout::Pc,
        "g",
        0x2000,
        &[local(1), call(1, 1)],
        &[],
    ));
    let states = States::defaults(&effect);
    let program = effect
        .program_writer()
        .program(1, &states)
        .expect("the program writes");
    assert_eq!(program.functions, [2, 1]);
}

/// The handle of the object named `name`.
fn handle(name: &str) -> u32 {
    object_id(name.as_bytes()) << HANDLE_ID_SHIFT
}

/// A PC technique of one pass whose vertex and pixel stages are `vs` and `ps`.
fn technique(vs: u32, ps: u32) -> Object {
    let mut bytes = vec![1, 0, 0, 0];
    bytes.extend_from_slice(&vs.to_le_bytes());
    bytes.extend_from_slice(&ps.to_le_bytes());
    bytes.resize(4 + 40, 0);
    kept_object("t", TECHNIQUE, Layout::Pc, &bytes)
}

/// A technique's pass stages: each present stage with its entry found by its handle's id, or
/// the technique refused for a handle that names no object.
#[rstest]
#[case::both_stages(handle("f"), handle("g"), Some(vec![(Stage::Vertex, 1), (Stage::Pixel, 2)]))]
#[case::vertex_only(handle("g"), 0, Some(vec![(Stage::Vertex, 2)]))]
#[case::no_stage(0, 0, Some(vec![]))]
#[case::unknown_handle(handle("nothing"), 0, None)]
fn a_technique_s_pass_stages_name_their_entries(
    #[case] vs: u32,
    #[case] ps: u32,
    #[case] expected: Option<Vec<(Stage, usize)>>,
) {
    let mut effect = effect(Layout::Pc, &[local(0)], &[]);
    effect.objects.push(Some(technique(vs, ps)));
    let stages = effect.pass_stages().ok().map(|stages| {
        stages
            .into_iter()
            .map(
                |PassStage {
                     technique,
                     pass,
                     stage,
                     entry,
                 }| {
                    assert_eq!((technique, pass), (9, 0));
                    (stage, entry)
                },
            )
            .collect::<Vec<_>>()
    });
    assert_eq!(stages, expected);
    assert_eq!(effect.name_of(9), "t");
    assert_eq!(effect.name_of(0), "object0");
    assert_eq!(
        (Stage::Vertex.short(), Stage::Pixel.target()),
        ("vs", "ps_3_0")
    );
}

/// `f`'s signature in Direct3D 9 with its body edited by `edit`: a return value's semantic
/// left out of a `void` function, an argument's `pinitvalues` as its default, `SV_IsFrontFace`
/// as `VFACE`; a structure's default left out, and a default short of its type refused.
#[rstest]
#[case::void_function_without_its_semantic(
    |body: &mut FunctionBody| {
        body.ret.ctype = 1;
        body.ret.sname = Some(Text::Utf8("SV_Target".to_owned()));
    },
    Ok("void f(float a, float b, float c)")
)]
#[case::default_argument(
    |body: &mut FunctionBody| body.locals[2].initial_values = Some(vec![0x3f80_0000]),
    Ok("float f(float a, float b, float c = 1.0)")
)]
#[case::is_front_face(
    |body: &mut FunctionBody| body.locals[0].sname = Some(Text::Utf8("SV_IsFrontFace".to_owned())),
    Ok("float f(float a : VFACE, float b, float c)")
)]
#[case::default_of_a_structure_left_out(
    |body: &mut FunctionBody| {
        body.locals[2].ctype = 5;
        body.locals[2].type_info = 3;
        body.locals[2].initial_values = Some(vec![0, 0]);
    },
    Ok("float f(float a, float b, s c)")
)]
#[case::default_short_of_its_type(
    |body: &mut FunctionBody| body.locals[2].initial_values = Some(Vec::new()),
    Err("the default of argument c does not write")
)]
fn a_signature_is_written_for_direct3d9(
    #[case] edit: fn(&mut FunctionBody),
    #[case] expected: Result<&str, &str>,
) {
    let effect = effect(Layout::Pc, &[local(0)], &[]);
    let mut bodies = effect.function_bodies();
    let mut body = bodies.remove(&1).expect("f").expect("f's body reads");
    edit(&mut body);
    let written = effect.function_source(1, &body, Dialect::Direct3D9);
    match expected {
        Ok(signature) => {
            let source = written.expect("the function writes");
            assert_eq!(source.text.lines().next(), Some(signature));
        }
        Err(why) => {
            let refusal = written.expect_err("the function is refused");
            assert!(refusal.to_string().contains(why), "{refusal}");
        }
    }
}

/// A program's entry `f` whose first argument is a `bool` without a semantic (its
/// `type_info`'s data type 3): read as the face, `VFACE`; the callee `g` keeps it bare.
#[test]
fn an_entry_s_bool_input_without_a_semantic_is_the_face() {
    let mut effect = effect(Layout::Pc, &[local(0), call(2, 1)], &[]);
    // `f`'s first argument's `type_info`, after the header, the five pointers, `ret` and its
    // own name and first word.
    for index in [1, 2] {
        if let Some(Some(Object {
            body: ObjectBody::Kept(kept),
            ..
        })) = effect.objects.get_mut(index)
        {
            kept.bytes[0x44] = 3;
        }
    }
    let program = effect
        .program_writer()
        .program(1, &States::defaults(&effect))
        .expect("the program writes");
    assert!(
        program
            .text
            .contains("float f(bool a : VFACE, float b, float c)"),
        "{}",
        program.text
    );
    assert!(
        program.text.contains("float g(bool a, float b, float c)"),
        "{}",
        program.text
    );
}
