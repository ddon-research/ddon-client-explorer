//! The shader a pass's request picks in the PC client's `root.spkg`: with every state at its
//! default, the request's words walked from the effect file's techniques hash to an id that the
//! package's table finds, at the shader the table names; and the makeup model's material, its
//! function states set as its material file sets them, walked through the same request; and
//! every function's lists and technique's passes written back in place.

use crate::shader::packages;
use crate::support::FamilyInfo;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::StateKind;
use ddon_client::material::{Material, Materials};
use ddon_client::model::ModelFile;
use ddon_client::shader::{Effect, FUNCTION, Object, Pass, Shader, TECHNIQUE, object_id};
use ddon_client::shader_package::Package;
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client_fs::{ClientDirs, ClientFolder};
use rstest::rstest;
use std::path::PathBuf;
use std::sync::OnceLock;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";
/// The makeup layer drawn over the face, under `rom`.
const MAKEUP: &str = "character_edit_common/obj/mk/mk120000/model/mk120000";
/// The technique the makeup's material class draws with.
const MAKEUP_TECHNIQUE: &str = "TDDMaterialStdEstObj";

/// The PC client's effect file and `root.spkg`, with its `rom`.
struct Inputs {
    rom: PathBuf,
    effect: Effect,
    package: Package,
}

static INPUTS: OnceLock<Option<Inputs>> = OnceLock::new();

/// The inputs, read once, or `None` (reported `unavailable`) without the client folder.
fn inputs() -> Option<&'static Inputs> {
    INPUTS
        .get_or_init(|| {
            let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
                eprintln!("conformance: shader pick unavailable (DDON_CLIENT_DIR names no folder)");
                return None;
            };
            let native = rom.parent()?.to_path_buf();
            let bytes = std::fs::read(native.join(EFFECT)).ok()?;
            let shader = Shader::read(&bytes, Layout::Pc).expect("the effect file reads");
            let effect = shader.effect().expect("version 33").clone();
            let root = packages(&native.join("sa/DX9/root.arc"), Layout::Pc)
                .into_iter()
                .find(|file| file.name.contains("root"))
                .expect("root.arc holds root.spkg");
            let package = root.package.package().expect("version 36").clone();
            Some(Inputs {
                rom,
                effect,
                package,
            })
        })
        .as_ref()
}

/// The technique named `name`, found by its handle's id.
fn technique<'e>(effect: &'e Effect, name: &str) -> &'e Object {
    effect
        .object_by_handle(object_id(name.as_bytes()) << 12)
        .expect("the technique")
}

/// The index of the shader the request for `pass` with `states` and `head` finds.
fn picked(inputs: &Inputs, pass: &Pass, states: &States, head: &RequestHead) -> Option<usize> {
    let words = request_words(&inputs.effect, pass, states, head).expect("the walk");
    let shader = inputs.package.shader(shader_id(&words)).ok()?;
    inputs
        .package
        .shaders
        .iter()
        .position(|candidate| std::ptr::eq(candidate, shader))
}

/// Each pass's request with default states, one input layout and its `encode_targets`, and the
/// shader the package's table holds for it.
#[rstest]
#[case::t_system_pass_1("TSystem", 1, 0, 0x7fa7_5000, 5362)]
#[case::t_system_pass_14("TSystem", 14, 0, 0x7fa7_5000, 4751)]
#[case::t_system_pass_24("TSystem", 24, 0, 0xabee_5000, 354)]
#[case::t_dummy_pass_0("TDummy", 0, 5, 0xccc7_4000, 3042)]
#[case::t_deferred_lighting_pass_0("TDeferredLighting", 0, 0, 0xa097_8000, 4404)]
#[case::t_grass_pass_6("TGrass", 6, 0, 0xa645_1000, 1791)]
#[case::t_grass_pass_7("TGrass", 7, 0, 0xa645_1000, 1791)]
#[case::t_sky_pass_5("TSky", 5, 0, 0xabee_5000, 1484)]
#[case::t_occlusion_query_pass_0("TOcclusionQuery", 0, 0, 0x7fa7_5000, 2947)]
fn a_pass_with_default_states_picks_its_shader(
    #[case] name: &str,
    #[case] pass: usize,
    #[case] encode_targets: u32,
    #[case] layout: u32,
    #[case] shader: usize,
) {
    let Some(inputs) = inputs() else {
        return;
    };
    let passes = technique(&inputs.effect, name)
        .passes()
        .expect("the passes");
    let head = RequestHead {
        layouts: [layout, 0, 0, 0],
        encode_targets,
    };
    let states = States::defaults(&inputs.effect);
    assert_eq!(picked(inputs, &passes[pass], &states, &head), Some(shader));
}

/// The makeup's material 0 with its function states set: each of its technique's passes
/// walked with the model's input layout, and the shader each finds, or none.
#[test]
fn the_makeup_material_s_passes_walk_their_requests() {
    let Some(inputs) = inputs() else {
        return;
    };
    let path = inputs.rom.join(MAKEUP);
    let bytes = std::fs::read(path.with_extension("mrl")).expect("the material file reads");
    let materials = match Material::read(&bytes, Layout::Pc) {
        Ok(Material::V34(materials)) => Some(materials),
        _ => None,
    }
    .expect("a version 34 material file");
    let bytes = std::fs::read(path.with_extension("mod")).expect("the model reads");
    let model = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("a version 210 model");
    let layout = model.primitives[0].inputlayout;
    let states = material_states(&inputs.effect, &materials);
    let passes = technique(&inputs.effect, MAKEUP_TECHNIQUE)
        .passes()
        .expect("the passes");
    let vertex = inputs.package.vertex.len();
    for (number, pass) in passes.iter().enumerate() {
        let hits: Vec<String> = (0..64)
            .filter_map(|encode_targets| {
                let head = RequestHead {
                    layouts: [layout, 0, 0, 0],
                    encode_targets,
                };
                let index = picked(inputs, pass, &states, &head)?;
                let shader = &inputs.package.shaders[index];
                Some(format!(
                    "encode_targets {encode_targets}: shader {index} (vertex program {}, pixel \
                     program {}, input set {})",
                    shader.pvs.0,
                    usize::try_from(shader.pps.0).expect("an index") + vertex,
                    shader.playout.0
                ))
            })
            .collect();
        eprintln!(
            "conformance: shader pick {MAKEUP} material 0 ({} states, layout 0x{layout:08x}) \
             {MAKEUP_TECHNIQUE} pass {number}: {}",
            materials.states(0).expect("its states").len(),
            if hits.is_empty() {
                "no table entry for encode_targets 0 to 63".to_owned()
            } else {
                hits.join("; ")
            }
        );
    }
}

/// The defaults with material 0's function states set as `rMaterial::load` sets them.
fn material_states(effect: &Effect, materials: &Materials) -> States {
    let mut states = States::defaults(effect);
    for state in materials.states(0).expect("its states") {
        if state.kind == StateKind::Function {
            states
                .set_function(effect, state.handle, state.value)
                .expect("the slot and the function resolve");
        }
    }
    states
}

/// Every function's lists and every technique's passes of the PC effect file read from their
/// objects' bytes and write back into them byte for byte.
#[test]
fn the_functions_and_techniques_write_back_in_place() {
    let Some(inputs) = inputs() else {
        return;
    };
    let (mut functions, mut depends, mut techniques, mut passes) = (0, 0, 0, 0);
    for object in inputs.effect.objects.iter().flatten() {
        let mut copy = object.clone();
        if object.kind == FUNCTION {
            let function = object.function().expect("a function's lists read");
            copy.set_function(&function).expect("and write back");
            functions += 1;
            depends += function.depends.len();
        } else if object.kind == TECHNIQUE {
            let read = object.passes().expect("a technique's passes read");
            copy.set_passes(&read).expect("and write back");
            techniques += 1;
            passes += read.len();
        }
        assert_eq!(&copy, object);
    }
    eprintln!(
        "conformance: shader pick: {functions} functions ({depends} dependencies) and \
         {techniques} techniques ({passes} passes) written back in place byte for byte"
    );
}
