//! Multi-skin glTF rest evaluation and posed deformation across body, armor, and attached
//! rigid/skinned weapons.

use ddon_render::glam::{Mat4, Vec3};
use ddon_render::plan::{BatchLimits, ScenePlan, VERTEX_BYTES};
use ddon_render::{Image, Input, Scene, SceneError};

fn decode_unused(_bytes: &[u8]) -> Result<Image, SceneError> {
    Err(SceneError::ImageDecode(
        "no images in synthetic scene".to_owned(),
    ))
}

fn push_vec3(bin: &mut Vec<u8>, v: [f32; 3]) {
    for f in v {
        bin.extend_from_slice(&f.to_le_bytes());
    }
}

fn push_vec4(bin: &mut Vec<u8>, v: [f32; 4]) {
    for f in v {
        bin.extend_from_slice(&f.to_le_bytes());
    }
}

fn push_u16x4(bin: &mut Vec<u8>, v: [u16; 4]) {
    for u in v {
        bin.extend_from_slice(&u.to_le_bytes());
    }
}

fn push_mat4(bin: &mut Vec<u8>, m: Mat4) {
    for f in m.to_cols_array() {
        bin.extend_from_slice(&f.to_le_bytes());
    }
}

struct BinLayout {
    views: Vec<String>,
    accessors: Vec<String>,
}

impl BinLayout {
    fn push_view(
        &mut self,
        offset: usize,
        len: usize,
        component: u32,
        kind: &str,
        count: usize,
        extra: &str,
    ) {
        let view_idx = self.views.len();
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{len}}}"#
        ));
        self.accessors.push(format!(
            r#"{{"bufferView":{view_idx},"componentType":{component},"count":{count},"type":"{kind}"{extra}}}"#
        ));
    }
}

fn multi_skin_npc_bin() -> (Vec<u8>, BinLayout) {
    let mut bin = Vec::new();
    let mut layout = BinLayout {
        views: Vec::new(),
        accessors: Vec::new(),
    };

    let pos_ofs = bin.len();
    for p in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        push_vec3(&mut bin, p);
    }
    layout.push_view(
        pos_ofs,
        36,
        5126,
        "VEC3",
        3,
        r#","min":[0,0,0],"max":[1,1,0]"#,
    );

    let idx_ofs = bin.len();
    for i in [0u16, 1, 2] {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    bin.extend_from_slice(&[0u8; 2]);
    layout.push_view(idx_ofs, 6, 5123, "SCALAR", 3, "");

    let s0_j_ofs = bin.len();
    for _ in 0..3 {
        push_u16x4(&mut bin, [1, 0, 0, 0]);
    }
    layout.push_view(s0_j_ofs, 24, 5123, "VEC4", 3, "");

    let w_ofs = bin.len();
    for _ in 0..3 {
        push_vec4(&mut bin, [1.0, 0.0, 0.0, 0.0]);
    }
    layout.push_view(w_ofs, 48, 5126, "VEC4", 3, "");

    let s1_j_ofs = bin.len();
    for j in [[1, 0, 0, 0], [2, 0, 0, 0], [0, 0, 0, 0]] {
        push_u16x4(&mut bin, j);
    }
    layout.push_view(s1_j_ofs, 24, 5123, "VEC4", 3, "");

    let s2_j_ofs = bin.len();
    for _ in 0..3 {
        push_u16x4(&mut bin, [0, 0, 0, 0]);
    }
    layout.push_view(s2_j_ofs, 24, 5123, "VEC4", 3, "");

    let ibm0_ofs = bin.len();
    push_mat4(&mut bin, Mat4::IDENTITY);
    push_mat4(&mut bin, Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)));
    layout.push_view(ibm0_ofs, 128, 5126, "MAT4", 2, "");

    let ibm1_ofs = bin.len();
    push_mat4(&mut bin, Mat4::IDENTITY);
    push_mat4(&mut bin, Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)));
    push_mat4(&mut bin, Mat4::from_translation(Vec3::new(0.0, 0.0, -1.0)));
    layout.push_view(ibm1_ofs, 192, 5126, "MAT4", 3, "");

    let ibm2_ofs = bin.len();
    push_mat4(&mut bin, Mat4::IDENTITY);
    layout.push_view(ibm2_ofs, 64, 5126, "MAT4", 1, "");

    (bin, layout)
}

fn multi_skin_npc_doc() -> (Vec<u8>, Vec<u8>) {
    let (bin, layout) = multi_skin_npc_bin();
    let json = format!(
        r#"{{
  "asset": {{"version": "2.0"}},
  "scene": 0,
  "scenes": [{{"nodes": [2, 3, 0, 9]}}],
  "nodes": [
    {{"name": "body/joint_0", "children": [1, 4]}},
    {{"name": "body/joint_1", "translation": [0, 2, 0], "children": [5, 7]}},
    {{"name": "body/primitive_0", "mesh": 0, "skin": 0}},
    {{"name": "armor/primitive_0", "mesh": 1, "skin": 1}},
    {{"name": "armor/extra_joint", "translation": [0, 0, 1]}},
    {{"name": "rigid_wep/attachment", "translation": [1, 0, 0], "children": [6]}},
    {{"name": "rigid_wep/primitive_0", "mesh": 2, "translation": [0, 0.5, 0]}},
    {{"name": "skinned_wep/attachment", "translation": [0, 0, 2], "children": [8]}},
    {{"name": "skinned_wep/joint_0"}},
    {{"name": "skinned_wep/primitive_0", "mesh": 3, "skin": 2}}
  ],
  "skins": [
    {{"joints": [0, 1], "inverseBindMatrices": 6}},
    {{"joints": [0, 1, 4], "inverseBindMatrices": 7}},
    {{"joints": [8], "inverseBindMatrices": 8}}
  ],
  "meshes": [
    {{"primitives": [{{"attributes": {{"POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 3}}, "indices": 1, "mode": 4}}]}},
    {{"primitives": [{{"attributes": {{"POSITION": 0, "JOINTS_0": 4, "WEIGHTS_0": 3}}, "indices": 1, "mode": 4}}]}},
    {{"primitives": [{{"attributes": {{"POSITION": 0}}, "indices": 1, "mode": 4}}]}},
    {{"primitives": [{{"attributes": {{"POSITION": 0, "JOINTS_0": 5, "WEIGHTS_0": 3}}, "indices": 1, "mode": 4}}]}}
  ],
  "buffers": [{{"byteLength": {}, "uri": "npc.bin"}}],
  "bufferViews": [{}],
  "accessors": [{}]
}}"#,
        bin.len(),
        layout.views.join(","),
        layout.accessors.join(","),
    );
    (json.into_bytes(), bin)
}

fn first_position_of_batch_draw(batch_bytes: &[u8], base_vertex: i32) -> [f32; 3] {
    let v_idx = usize::try_from(base_vertex).unwrap_or(0);
    let stride = usize::try_from(VERTEX_BYTES).unwrap_or(72);
    let offset = v_idx * stride;
    let read_f32 = |at: usize| {
        let slice = batch_bytes.get(at..at + 4).unwrap_or(&[0; 4]);
        let bytes = <[u8; 4]>::try_from(slice).unwrap_or([0; 4]);
        f32::from_le_bytes(bytes)
    };
    [read_f32(offset), read_f32(offset + 4), read_f32(offset + 8)]
}

#[test]
fn multi_skin_npc_places_attachments_at_rest_and_deforms_all_skins_and_rigid_children() {
    let (json, bin) = multi_skin_npc_doc();
    let scene = Scene::read(&Input {
        document: &json,
        file: &|uri| match uri {
            "npc.bin" => Ok(bin.clone()),
            other => Err(SceneError::Resource {
                uri: other.to_owned(),
                reason: "no such file".to_owned(),
            }),
        },
        decode: &decode_unused,
    })
    .expect("multi-skin scene reads");

    assert_eq!(scene.skins().len(), 3);
    assert_eq!(scene.draws.len(), 4);

    // At rest:
    // - Body (draw 0, joint 1 at [0,2,0] with ibm T(0,-1,0)) -> [0, 1, 0]
    assert_eq!(scene.draws[0].vertices[0].position, [0.0, 1.0, 0.0]);
    // - Armor (draw 1): v0 on shared joint 1 -> [0, 1, 0]; v1 on extra joint 4 -> [1, 0, 0]
    assert_eq!(scene.draws[1].vertices[0].position, [0.0, 1.0, 0.0]);
    assert_eq!(scene.draws[1].vertices[1].position, [1.0, 0.0, 0.0]);
    // - Rigid weapon (draw 2) under joint 1 [0,2,0] -> attachment [1,0,0] -> local [0,0.5,0]
    assert_eq!(scene.draws[2].vertices[0].position, [1.0, 2.5, 0.0]);
    // - Skinned weapon (draw 3) under joint 1 [0,2,0] -> attachment [0,0,2] -> joint_0
    assert_eq!(scene.draws[3].vertices[0].position, [0.0, 2.0, 2.0]);

    // Pose skin 0: joint 0 -> (10, 0, 0), joint 1 -> (10, 5, 0).
    let jw = [
        Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)),
        Mat4::from_translation(Vec3::new(10.0, 5.0, 0.0)),
    ];
    let posed = scene.posed(&jw);
    // Body moves with joint 1: T(10,5,0) * T(0,-1,0) * (0,0,0) = (10, 4, 0)
    assert_eq!(posed.draws[0].vertices[0].position, [10.0, 4.0, 0.0]);
    // Armor moves across shared joint 1, extra child joint 4 under joint 0, and shared joint 0:
    assert_eq!(posed.draws[1].vertices[0].position, [10.0, 4.0, 0.0]);
    assert_eq!(posed.draws[1].vertices[1].position, [11.0, 0.0, 0.0]);
    assert_eq!(posed.draws[1].vertices[2].position, [10.0, 1.0, 0.0]);
    // Rigid attached weapon moves with joint 1 -> (10,5,0) + (1,0,0) + (0,0.5,0) = (11, 5.5, 0)
    assert_eq!(posed.draws[2].vertices[0].position, [11.0, 5.5, 0.0]);
    // Skinned attached weapon moves with joint 1 -> (10,5,0) + (0,0,2) = (10, 5, 2)
    assert_eq!(posed.draws[3].vertices[0].position, [10.0, 5.0, 2.0]);

    // GPU batch packing matches posed draws and resets cleanly on empty joint_worlds.
    let plan = ScenePlan::build(&scene, BatchLimits::from_max_buffer(1 << 20));
    let packed = plan.pack_posed_batches(&scene, &jw);
    assert_eq!(packed.len(), 1);
    for (draw_idx, mesh) in plan.meshes.iter().enumerate() {
        assert_eq!(
            first_position_of_batch_draw(&packed[0], mesh.base_vertex),
            posed.draws[draw_idx].vertices[0].position
        );
    }

    let reset = plan.pack_posed_batches(&scene, &[]);
    for (draw_idx, mesh) in plan.meshes.iter().enumerate() {
        assert_eq!(
            first_position_of_batch_draw(&reset[0], mesh.base_vertex),
            scene.draws[draw_idx].vertices[0].position
        );
    }
}
