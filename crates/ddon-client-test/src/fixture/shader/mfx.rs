//! Builders for synthetic `.mfx` (`Effect`) objects and helper handles.

use ddon_client::core::Resource;
use ddon_client::shader::{
    Effect, FUNCTION, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody, Pass, Shader, TECHNIQUE,
    TEXTURE, Technique, TechniquePass, Texture as ShaderTexture, Variable, object_id,
};
use ddon_client::{Layout, Text};

/// Compute the 32-bit packed effect-object handle for `name` at slot `index`.
pub fn object_handle(name: &str, index: usize) -> u32 {
    (object_id(name.as_bytes()) << HANDLE_ID_SHIFT)
        | u32::try_from(index).expect("object index fits u32")
}

/// Build a synthetic constant-buffer [`Variable`] entry.
pub fn make_variable(name: &str, offset: u16, size: u16, packed: bool) -> Variable {
    Variable {
        name: Some(Text::from(name.as_bytes())),
        attr: if packed { 0x8000 } else { 0 },
        ctype: if size == 1 { 2 } else { 3 },
        size,
        type_info: if size == 1 {
            0
        } else {
            (u32::from(size) << 4) | (1 << 20)
        },
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

/// Build a synthetic texture [`Object`] entry.
pub fn texture_object(name: &str, index: u16, ttype: u8) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        hash: object_id(name.as_bytes()),
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index,
        body: ObjectBody::Texture(ShaderTexture {
            ttype,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

/// Build an empty placeholder [`FunctionObject`].
pub fn empty_function_body() -> FunctionObject {
    serde_json::from_str(
        r#"{"direct_call":false,"attribute":{"kind":0,"count":0},"tessellation":0,"body":{"arguments":0,"ret":{"name":null,"attr":0,"ctype":0,"size":0,"type_info":0,"sname":null,"sindex":0,"offset":0,"svalue":0,"annotations":[],"initial_values":null},"locals":[],"immediates":[],"statement":null},"objects":[],"depends":[],"annotations":[]}"#,
    )
    .expect("empty FunctionObject deserializes")
}

/// Append empty placeholder function objects for each name in `names` to `fx`.
pub fn append_dummy_functions(fx: &mut Effect, names: &[&str]) {
    let dummy = empty_function_body();
    for &name in names {
        let index = u16::try_from(fx.objects.len()).expect("object index fits u16");
        fx.objects.push(Some(Object {
            name: Some(Text::from(name)),
            sname: None,
            kind: FUNCTION,
            attr: 0,
            sindex: 0,
            index,
            hash: object_id(name.as_bytes()),
            body: ObjectBody::Function(Box::new(dummy.clone())),
        }));
    }
}

/// Build a synthetic technique [`Object`] containing the named `passes`.
pub fn technique_object(name: &str, index: u16, passes: Vec<(&str, Pass)>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        hash: object_id(name.as_bytes()),
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            annotations: Vec::new(),
            passes: passes
                .into_iter()
                .map(|(pass_name, pass)| TechniquePass {
                    name: Some(Text::from(pass_name)),
                    pass,
                    annotations: Vec::new(),
                })
                .collect(),
        }),
    }
}

/// Serialize a v33 [`Effect`] in PC layout.
pub fn write_effect(fx: Effect) -> Vec<u8> {
    Shader::V33(fx).write(Layout::Pc).expect("effect writes")
}
