//! rShader2's functions (`nDraw::FUNCTION`) read and write field by field in the PC layout
//! with their statements, expressions, locals, immediates, object/dependency lists and
//! annotations; editing a function relays out all objects and pointers; fields past their bit
//! width are refused; and malformed bytes fall back to `Kept`.

use ddon_client::core::Resource;
use ddon_client::shader::{
    self, Attribute, Dialect, Effect, Expression, FUNCTION, FUNCTION_LIST_LENGTH, Function,
    FunctionBody, FunctionObject, Object, ObjectBody, Pass, Sequence, Shader, Statement, Technique,
    TechniquePass, ValueType, Variable,
};
use ddon_client::{Layout, Text};
use rstest::rstest;

fn variable(name: Option<&str>, initial_values: Option<Vec<u32>>) -> Variable {
    Variable {
        name: name.map(Text::from),
        attr: 0,
        ctype: 2,
        size: u16::try_from(initial_values.as_ref().map_or(1, Vec::len)).unwrap_or(1),
        type_info: 0x0010_0111,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values,
    }
}

fn float_type() -> ValueType {
    ValueType {
        class: 2,
        data: 1,
        cols: 1,
        rows: 1,
    }
}

fn empty_function() -> FunctionObject {
    FunctionObject {
        direct_call: false,
        attribute: Attribute::default(),
        tessellation: 0,
        body: FunctionBody {
            arguments: 0,
            ret: variable(None, None),
            locals: Vec::new(),
            immediates: Vec::new(),
            statement: None,
        },
        objects: Vec::new(),
        depends: Vec::new(),
        annotations: Vec::new(),
    }
}

fn all_sequences_expression() -> Expression {
    Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 1,
            },
            Sequence::Subscript {
                count: 4,
                components: [0, 1, 2, 3],
                cols: 4,
                rows: 1,
            },
            Sequence::Immediate {
                value: float_type(),
                offset: 0,
            },
            Sequence::Function {
                arguments: 1,
                function: 2,
            },
            Sequence::Method {
                arguments: 2,
                function: 3,
            },
            Sequence::Intrinsic {
                arguments: 1,
                intrinsic: 4,
            },
            Sequence::Cast(float_type()),
            Sequence::StructCast {
                class: 5,
                hstruct: 7,
            },
            Sequence::Construct {
                arguments: 3,
                value: ValueType {
                    class: 3,
                    data: 1,
                    cols: 3,
                    rows: 1,
                },
            },
            Sequence::Member {
                member: 1,
                hstruct: 7,
            },
            Sequence::System {
                kind: 11,
                object: 12,
                texture: 13,
            },
            Sequence::DefaultArgument {
                function: 2,
                argument: 1,
            },
            Sequence::ImmediateConstruct {
                arguments: 2,
                array: 1,
                value: float_type(),
            },
        ],
    }
}

fn full_statement_tree(expr: Expression) -> Statement {
    Statement::Block {
        attribute: Attribute { kind: 1, count: 2 },
        statements: vec![
            Statement::Declaration {
                variable: 1,
                initializer: Some(all_sequences_expression()),
            },
            Statement::Declaration {
                variable: 1,
                initializer: None,
            },
            Statement::Expression(expr.clone()),
            Statement::If {
                attribute: Attribute { kind: 3, count: 0 },
                condition: expr.clone(),
                then: Box::new(Statement::Empty),
                otherwise: Some(Box::new(Statement::Return(Some(expr.clone())))),
            },
            Statement::If {
                attribute: Attribute::default(),
                condition: expr.clone(),
                then: Box::new(Statement::Discard),
                otherwise: None,
            },
            Statement::While {
                attribute: Attribute { kind: 2, count: 0 },
                condition: expr.clone(),
                body: Box::new(Statement::Continue),
            },
            Statement::Do {
                attribute: Attribute::default(),
                condition: expr.clone(),
                body: Box::new(Statement::Break),
            },
            Statement::For {
                attribute: Attribute { kind: 1, count: 4 },
                initializers: vec![Statement::Expression(expr.clone()), Statement::Empty],
                condition: Some(expr.clone()),
                iterators: vec![Statement::Expression(expr)],
                body: Box::new(Statement::Empty),
            },
            Statement::Switch {
                attribute: Attribute { kind: 6, count: 0 },
                selector: Expression {
                    sequences: vec![Sequence::Variable {
                        cbuffer: 0,
                        variable: 1,
                    }],
                },
                body: Box::new(Statement::Block {
                    attribute: Attribute::default(),
                    statements: vec![
                        Statement::Case(Some(-1)),
                        Statement::Break,
                        Statement::Case(None),
                        Statement::Return(None),
                    ],
                }),
            },
        ],
    }
}

fn full_statements_function() -> FunctionObject {
    let mut ret = variable(None, None);
    let mut ret_ann = variable(Some("UI0"), Some(vec![0x3f80_0000]));
    ret_ann.annotations = vec![variable(Some("UIMin"), None)];
    ret.annotations = vec![ret_ann];
    let mut arg0 = variable(Some("x"), None);
    arg0.sname = Some(Text::from("TEXCOORD"));
    let local1 = variable(Some("y"), Some(vec![0x4000_0000]));
    let expr = Expression {
        sequences: vec![
            Sequence::Variable {
                cbuffer: 0,
                variable: 0,
            },
            Sequence::Immediate {
                value: float_type(),
                offset: 0,
            },
            Sequence::Operator {
                arguments: 2,
                operator: 12,
            },
        ],
    };
    FunctionObject {
        direct_call: true,
        attribute: Attribute { kind: 13, count: 3 },
        tessellation: 0x7550_2046,
        body: FunctionBody {
            arguments: 1,
            ret,
            locals: vec![arg0, local1],
            immediates: vec![0x3f80_0000, 0x4000_0000],
            statement: Some(full_statement_tree(expr)),
        },
        objects: vec![0, 3, 5],
        depends: vec![1, 2, 4],
        annotations: vec![variable(Some("Note"), Some(vec![7]))],
    }
}

fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0x1234,
        body,
    }
}

fn effect(function: FunctionObject) -> Shader {
    Shader::V33(Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![
            None,
            Some(object(
                "FFirst",
                FUNCTION,
                ObjectBody::Function(Box::new(function)),
            )),
            Some(object(
                "TFollow",
                shader::TECHNIQUE,
                ObjectBody::Technique(Technique {
                    segmentation: false,
                    reserved: 0,
                    passes: vec![TechniquePass {
                        pass: Pass {
                            vs_handle: 1,
                            ..Pass::default()
                        },
                        name: Some(Text::from("P0")),
                        annotations: Vec::new(),
                    }],
                    annotations: Vec::new(),
                }),
            )),
        ],
        string_pool: vec![Text::default(), Text::from("FFirst")],
        fill: 0,
    })
}

fn with_lists(objects: Vec<u16>, depends: Vec<u16>) -> FunctionObject {
    FunctionObject {
        objects,
        depends,
        ..empty_function()
    }
}

#[rstest]
#[case::empty(empty_function())]
#[case::even_lists(with_lists(vec![1, 2], vec![3, 4]))]
#[case::odd_objects_even_depends(with_lists(vec![1], vec![3, 4]))]
#[case::even_objects_odd_depends(with_lists(vec![1, 2], vec![3]))]
#[case::odd_both_lists(with_lists(vec![1, 2, 3], vec![4]))]
#[case::all_statements_and_sequences(full_statements_function())]
fn a_function_round_trips_in_pc_layout_and_json(#[case] function: FunctionObject) {
    let model = effect(function);
    let bytes = model.write(Layout::Pc).expect("writes");
    let read = Shader::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        read.effect().map(|e| &e.objects),
        model.effect().map(|e| &e.objects)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes.clone()));

    let json = serde_json::to_string(&read).expect("serializes to JSON");
    let from_json: Shader = serde_json::from_str(&json).expect("deserializes from JSON");
    assert_eq!(from_json.write(Layout::Pc), Ok(bytes));
}

#[test]
fn editing_a_function_relays_out_following_objects_without_length_limits() {
    let model = effect(empty_function());
    let original = model.write(Layout::Pc).expect("writes");
    let mut edited = Shader::read(&original, Layout::Pc).expect("reads");
    let effect_mut = edited.effect_mut().expect("version 33");
    let func = effect_mut
        .objects
        .get_mut(1)
        .and_then(Option::as_mut)
        .and_then(|object| match &mut object.body {
            ObjectBody::Function(func) => Some(func),
            _ => None,
        })
        .expect("expected FunctionObject");
    **func = full_statements_function();
    let relocated = edited.write(Layout::Pc).expect("edited writes");
    assert!(relocated.len() > original.len());
    let reread = Shader::read(&relocated, Layout::Pc).expect("edited rereads");
    assert_eq!(
        reread.effect().map(|e| &e.objects),
        edited.effect().map(|e| &e.objects)
    );
}

#[test]
fn the_ps4_layout_round_trips_a_typed_function() {
    let model = effect(full_statements_function());
    let bytes = model.write(Layout::Ps4).expect("writes PS4");
    let read = Shader::read(&bytes, Layout::Ps4).expect("reads PS4");
    assert_eq!(
        read.effect().map(|e| &e.objects),
        model.effect().map(|e| &e.objects)
    );
    assert_eq!(read.write(Layout::Ps4), Ok(bytes));
}

#[rstest]
#[case::locals_overflow(|f: &mut FunctionObject| f.body.locals = vec![variable(None, None); 4096])]
#[case::immediates_overflow(|f: &mut FunctionObject| f.body.immediates = vec![0; 4096])]
#[case::objects_overflow(|f: &mut FunctionObject| f.objects = vec![0; 1024])]
#[case::depends_overflow(|f: &mut FunctionObject| f.depends = vec![0; 512])]
#[case::attrtype_overflow(|f: &mut FunctionObject| f.attribute.kind = 16)]
#[case::declaration_variable_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Declaration { variable: 16384, initializer: None });
})]
#[case::sequence_variable_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::Variable { cbuffer: 0, variable: 4096 }],
    }));
})]
#[case::sequence_operator_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::Operator { arguments: 4096, operator: 0 }],
    }));
})]
#[case::sequence_subscript_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::Subscript { count: 16, components: [0; 4], cols: 1, rows: 1 }],
    }));
})]
#[case::sequence_immediate_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::Immediate { value: float_type(), offset: 4096 }],
    }));
})]
#[case::sequence_struct_cast_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::StructCast { class: 16, hstruct: 0 }],
    }));
})]
#[case::sequence_system_object_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::System { kind: 1, object: 1024, texture: 0 }],
    }));
})]
#[case::sequence_system_texture_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::System { kind: 1, object: 0, texture: 1024 }],
    }));
})]
#[case::sequence_default_arg_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::DefaultArgument { function: 0, argument: 4096 }],
    }));
})]
#[case::sequence_imm_construct_overflow(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Expression(Expression {
        sequences: vec![Sequence::ImmediateConstruct { arguments: 16, array: 0, value: float_type() }],
    }));
})]
#[case::root_statement_empty(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::Empty);
})]
#[case::if_otherwise_empty(|f: &mut FunctionObject| {
    f.body.statement = Some(Statement::If {
        attribute: Attribute::default(),
        condition: Expression::default(),
        then: Box::new(Statement::Break),
        otherwise: Some(Box::new(Statement::Empty)),
    });
})]
fn a_function_field_past_its_bounds_or_empty_root_is_refused(
    #[case] mutate: fn(&mut FunctionObject),
) {
    let mut func = empty_function();
    mutate(&mut func);
    assert!(effect(func).write(Layout::Pc).is_err());
}

#[test]
fn object_function_and_effect_function_bodies_work_on_typed_functions() {
    let mut model = effect(with_lists(vec![1, 2], vec![3]));
    let eff = model.effect_mut().expect("version 33");
    let obj = eff.objects[1].as_mut().expect("object");
    let read = obj.function().expect("reads function lists");
    assert_eq!(
        read,
        Function {
            objects: vec![1, 2],
            depends: vec![3],
        }
    );
    let updated = Function {
        objects: vec![7, 8],
        depends: vec![9],
    };
    obj.set_function(&updated).expect("updates in place");
    assert_eq!(obj.function(), Ok(updated));
    assert_eq!(
        obj.set_function(&Function {
            objects: Vec::new(),
            depends: vec![9],
        }),
        Err(FUNCTION_LIST_LENGTH)
    );

    let mut fn_with_body = empty_function();
    fn_with_body.body.arguments = 1;
    fn_with_body.body.locals = vec![variable(Some("x"), None)];
    fn_with_body.body.statement = Some(Statement::Return(Some(Expression {
        sequences: vec![Sequence::Variable {
            cbuffer: 0,
            variable: 0,
        }],
    })));
    *obj = object(
        "FFirst",
        FUNCTION,
        ObjectBody::Function(Box::new(fn_with_body)),
    );
    let bodies = eff.function_bodies();
    assert!(matches!(bodies.get(&1), Some(Ok(_))));
    let body = bodies[&1].as_ref().expect("body");
    let source = eff
        .function_source(1, body, Dialect::Tree)
        .expect("writes HLSL");
    assert!(source.text.contains("return x;"), "{}", source.text);
}

#[test]
fn a_pc_function_with_nonzero_unused_statement_bits_falls_back_to_kept() {
    let mut func = empty_function();
    func.body.statement = Some(Statement::Return(None));
    let mut bytes = effect(func).write(Layout::Pc).expect("writes");
    // Corrupt the top unused bits of the ST_RETURN header word (just before the string pool
    // and following TFollow technique: find ST_RETURN 0x0000000b followed by 0x00000000).
    let return_at = bytes
        .windows(8)
        .position(|w| w == [0x0b, 0, 0, 0, 0, 0, 0, 0])
        .expect("ST_RETURN word");
    bytes[return_at + 3] = 0x10;
    let reread = Shader::read(&bytes, Layout::Pc).expect("falls back to Kept");
    let obj = reread.effect().expect("v33").object(1).expect("fn");
    assert!(matches!(obj.body, ObjectBody::Kept(_)));
    assert_eq!(reread.write(Layout::Pc), Ok(bytes));
}
