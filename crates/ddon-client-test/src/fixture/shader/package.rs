//! Builders for synthetic `.spkg` (`ShaderPackage`) resources.

use ddon_client::Layout;
use ddon_client::core::{Resource, Word};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PkgShader, ShaderInput, ShaderPackage, ShaderTable,
    TABLE_SIZE,
};

/// Create an empty v36 [`Package`] with a zeroed hash-bucket table.
pub fn empty_package() -> Package {
    Package {
        buckets: vec![0u64; TABLE_SIZE],
        shaders: Vec::new(),
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: Vec::new(),
    }
}

/// Wrap compiled bytecode into a [`Program`] entry.
pub const fn program(code: Vec<u8>, regcount: u8, crc: u32) -> Program {
    Program {
        reserved: false,
        compiled: true,
        regcount,
        crc,
        code,
    }
}

/// Build a [`PkgShader`] entry referencing the given vertex/pixel program, input layout, and resources.
pub const fn shader_entry(
    pvs: u64,
    pps: u64,
    playout: u64,
    resources: u64,
    resource_num: u32,
) -> PkgShader {
    PkgShader {
        desc: 1,
        desc_padding: 0,
        params: Word(0),
        param_info: [0, 0],
        stage_param_info: [0; 4],
        pvs: Word(pvs),
        pps: Word(pps),
        stage_programs: [Word(0); 4],
        playout: Word(playout),
        resources: Word(resources),
        resource_num,
        padding: 0,
    }
}

/// Serialize a [`ShaderPackage`] in PC layout.
pub fn write_spkg(spkg: &ShaderPackage) -> Vec<u8> {
    spkg.write(Layout::Pc).expect("spkg writes")
}

/// Build and serialize a single-program `.spkg` with the supplied input layouts and resource handles.
pub fn single_program_spkg(
    shader_version: u32,
    vs: Program,
    ps: Program,
    resources: Vec<u32>,
    inputs: Vec<ShaderInput>,
) -> Vec<u8> {
    let resource_num = u32::try_from(resources.len()).expect("resource count fits u32");
    let mut pkg = empty_package();
    pkg.shaders.push(shader_entry(0, 0, 0, 0, resource_num));
    pkg.resources = resources;
    pkg.inputs = inputs;
    pkg.vertex.push(vs);
    pkg.pixel.push(ps);
    write_spkg(&ShaderPackage {
        shader_version,
        data: PackageData::V36(pkg),
    })
}

/// Build and serialize a single-entry `.spkg` registering all supplied request `ids` against shader 0.
pub fn spkg_with_ids(
    shader_version: u32,
    ia_handle: u32,
    vs_code: Vec<u8>,
    ps_code: Vec<u8>,
    ids: &[u64],
) -> Vec<u8> {
    let mut pkg = empty_package();
    pkg.shaders.push(shader_entry(0, 0, 0, 0, 0));
    pkg.inputs.push(ShaderInput {
        layouts: [ia_handle, 0, 0, 0],
        crc: 0,
    });
    pkg.vertex.push(program(vs_code, 0, 0));
    pkg.pixel.push(program(ps_code, 0, 0));
    pkg.tables.push(ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    });
    for &id in ids {
        pkg.upsert_request(id, 0).expect("upsert_request succeeds");
    }
    write_spkg(&ShaderPackage {
        shader_version,
        data: PackageData::V36(pkg),
    })
}

/// Build a baseline [`DrawState`] with standard world/full-lambert/sRGB defaults.
pub const fn base_draw_state(
    scene_pass: u32,
    lighting: Lighting,
    dissolve: Dissolve,
    encode_targets: u32,
) -> DrawState {
    DrawState {
        weights: 0,
        inputlayout: 0,
        placement: Placement::World,
        scene_pass,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve,
        encode_targets,
    }
}
