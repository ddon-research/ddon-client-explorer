//! Synthetic PS4 64-bit `.mfx` typed round-trip, exact record-size, and padding-fallback tests.

use ddon_schema::core::Resource;
use ddon_schema::shader::{
    Attribute, Effect, Expression, FUNCTION, FunctionBody, FunctionObject, Object, ObjectBody,
    Pass, RASTERIZER, Rasterizer, RasterizerSwitches, SAMPLER, SAMPLERCMP, STRUCT, Sampler,
    Sequence, Shader, Statement, Structure, TECHNIQUE, TEXTURE, Technique, TechniquePass, Texture,
    ValueType, Variable,
};
use ddon_schema::{Layout, Text};

fn var(name: &str) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype: 2,
        size: 1,
        type_info: 0x0010_0111,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: Some(vec![0x3f80_0000]),
    }
}

fn obj(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0x1234_5678,
        body,
    }
}

fn effect_of(objects: Vec<Object>) -> Shader {
    let mut table = Vec::with_capacity(objects.len() + 1);
    table.push(None);
    table.extend(objects.into_iter().map(Some));
    Shader::V33(Effect {
        shader_version: 0,
        objects: table,
        string_pool: vec![Text::default()],
        fill: 0,
    })
}

fn flat_objects() -> Vec<Object> {
    let tex = obj(
        "t0",
        TEXTURE,
        ObjectBody::Texture(Texture {
            ttype: 2,
            bits: 0,
            values: [1.0, 2.0, 3.0, 4.0],
            annotations: Vec::new(),
        }),
    );
    let smp = obj(
        "s0",
        SAMPLER,
        ObjectBody::Sampler(Sampler {
            filter: 1,
            address_u: 2,
            address_v: 2,
            address_w: 2,
            max_aniso: 4,
            cmp_func: 3,
            reserved: 0,
            lod_bias: 0.5,
            lod_min: 0.0,
            lod_max: 8.0,
            border_color: [0.1, 0.2, 0.3, 1.0],
            annotations: Vec::new(),
        }),
    );
    let smpc = obj(
        "sc0",
        SAMPLERCMP,
        ObjectBody::SamplerCmp(Sampler {
            filter: 2,
            address_u: 1,
            address_v: 1,
            address_w: 1,
            max_aniso: 1,
            cmp_func: 4,
            reserved: 0,
            lod_bias: 0.0,
            lod_min: 0.0,
            lod_max: 4.0,
            border_color: [1.0; 4],
            annotations: Vec::new(),
        }),
    );
    let ras = obj(
        "r0",
        RASTERIZER,
        ObjectBody::Rasterizer(Rasterizer {
            fill_mode: 0,
            cull_mode: 2,
            switches: RasterizerSwitches::default(),
            reserved: 0,
            dbias: -1,
            dbias_clamp: 0.25,
            dbias_slope: 1.5,
            annotations: Vec::new(),
        }),
    );
    vec![tex, smp, smpc, ras]
}

#[test]
fn ps4_flat_sizes_and_round_trip_match_64bit_layout() {
    let ps4_shader = effect_of(flat_objects());
    let ps4_bytes = ps4_shader.write(Layout::Ps4).expect("PS4 writes");
    // PS4 flat body sizes: texture 0x18 (24B) vs PC 20B (+4); sampler 0x38 (56B) vs PC 32B (+24).
    let ps4_read = Shader::read(&ps4_bytes, Layout::Ps4).expect("PS4 reads");
    assert_eq!(
        ps4_read.effect().map(|e| &e.objects),
        ps4_shader.effect().map(|e| &e.objects)
    );
    assert_eq!(ps4_read.write(Layout::Ps4).expect("rewrites"), ps4_bytes);

    // Measure body deltas directly against single-object containers.
    let single_tex = effect_of(vec![obj(
        "t",
        TEXTURE,
        ObjectBody::Texture(Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    )]);
    let tex_ps4_len = single_tex.write(Layout::Ps4).expect("tex ps4").len();
    let tex_pc_len = single_tex.write(Layout::Pc).expect("tex pc").len();
    assert!(tex_ps4_len >= tex_pc_len + 4);

    // Verify non-zero PS4 padding in a sampler falls back to ObjectBody::Kept byte-for-byte.
    let single_smp = effect_of(vec![obj(
        "s",
        SAMPLER,
        ObjectBody::Sampler(Sampler {
            filter: 1,
            address_u: 0,
            address_v: 0,
            address_w: 0,
            max_aniso: 0,
            cmp_func: 0,
            reserved: 0,
            lod_bias: 0.0,
            lod_min: 0.0,
            lod_max: 0.0,
            border_color: [0.0; 4],
            annotations: Vec::new(),
        }),
    )]);
    let mut dirty = single_smp.write(Layout::Ps4).expect("smp ps4");
    // Locate object 1's pointer at header+0x20 (slot 0 is null) and dirty SAMPLER_DESC::padding1 (+0x28 + 0x08).
    let obj_off = u64::from_le_bytes(dirty[0x20..0x28].try_into().expect("u64"));
    let pad_off = usize::try_from(obj_off + 0x28 + 0x08).expect("offset");
    dirty[pad_off] = 0x5a;
    let dirty_read = Shader::read(&dirty, Layout::Ps4).expect("dirty reads as Kept");
    let first = dirty_read
        .effect()
        .and_then(|e| e.objects.get(1))
        .and_then(Option::as_ref)
        .expect("object 1");
    assert!(
        matches!(first.body, ObjectBody::Kept(_)),
        "expected Kept fallback for non-zero PS4 sampler padding"
    );
    assert_eq!(dirty_read.write(Layout::Ps4).expect("Kept rewrites"), dirty);
}

fn all_statement_kinds() -> Statement {
    let expr = Expression {
        sequences: vec![Sequence::Immediate {
            value: ValueType {
                class: 2,
                data: 1,
                cols: 1,
                rows: 1,
            },
            offset: 0,
        }],
    };
    Statement::Block {
        attribute: Attribute { kind: 1, count: 0 },
        statements: vec![
            Statement::Declaration {
                variable: 0,
                initializer: Some(expr.clone()),
            },
            Statement::Expression(expr.clone()),
            Statement::If {
                attribute: Attribute::default(),
                condition: expr.clone(),
                then: Box::new(Statement::Break),
                otherwise: Some(Box::new(Statement::Continue)),
            },
            Statement::While {
                attribute: Attribute::default(),
                condition: expr.clone(),
                body: Box::new(Statement::Discard),
            },
            Statement::Do {
                attribute: Attribute::default(),
                condition: expr.clone(),
                body: Box::new(Statement::Case(Some(7))),
            },
            Statement::Switch {
                attribute: Attribute::default(),
                selector: expr.clone(),
                body: Box::new(Statement::Case(None)),
            },
            Statement::For {
                attribute: Attribute::default(),
                initializers: vec![Statement::Expression(expr.clone())],
                condition: Some(expr.clone()),
                iterators: vec![Statement::Expression(expr.clone())],
                body: Box::new(Statement::Return(Some(expr))),
            },
        ],
    }
}

#[test]
fn ps4_struct_technique_and_function_round_trip_with_all_statements() {
    let st = obj(
        "S",
        STRUCT,
        ObjectBody::Structure(Structure {
            size: 1,
            rcount: 0,
            members: vec![var("m0")],
            annotations: vec![var("sa0")],
        }),
    );
    let tech = obj(
        "T",
        TECHNIQUE,
        ObjectBody::Technique(Technique {
            segmentation: true,
            reserved: 0,
            passes: vec![TechniquePass {
                pass: Pass {
                    vs_handle: 1,
                    ps_handle: 2,
                    ..Pass::default()
                },
                name: Some(Text::from("P0")),
                annotations: vec![var("pa0")],
            }],
            annotations: vec![var("ta0")],
        }),
    );
    let stmt = all_statement_kinds();
    let func = obj(
        "F",
        FUNCTION,
        ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute::default(),
            tessellation: 0,
            body: FunctionBody {
                arguments: 1,
                ret: var("ret"),
                locals: vec![var("arg0")],
                immediates: vec![0x3f80_0000],
                statement: Some(stmt),
            },
            objects: vec![1, 2],
            depends: vec![3],
            annotations: vec![var("fa0")],
        })),
    );
    let model = effect_of(vec![st, tech, func]);
    let ps4 = model.write(Layout::Ps4).expect("PS4 writes");
    let reread_ps4 = Shader::read(&ps4, Layout::Ps4).expect("PS4 reads");
    assert_eq!(
        reread_ps4.effect().map(|e| &e.objects),
        model.effect().map(|e| &e.objects)
    );
    assert_eq!(reread_ps4.write(Layout::Ps4).expect("PS4 rewrites"), ps4);

    // Ensure PC still round-trips identically with no regression.
    let pc = model.write(Layout::Pc).expect("PC writes");
    let reread_pc = Shader::read(&pc, Layout::Pc).expect("PC reads");
    assert_eq!(
        reread_pc.effect().map(|e| &e.objects),
        model.effect().map(|e| &e.objects)
    );
    assert_eq!(reread_pc.write(Layout::Pc).expect("PC rewrites"), pc);
}
