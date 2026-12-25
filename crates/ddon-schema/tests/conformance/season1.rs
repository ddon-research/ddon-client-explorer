//! Fast conformance checks over named loose files in the season 1 `01010004` client folder
//! named by `DDON_CLIENT_S1_DIR`. Without that variable every row reports `unavailable`.

use crate::support::{CLIENT_S1_VAR, FamilyInfo, native_from_env, read};
use ddon_schema::core::{ReadContext, Resource, VersionStatus};
use ddon_schema::material::Material;
use ddon_schema::model::ModelFile;
use ddon_schema::shader::Shader;
use ddon_schema::stream_request::SoundStreamRequest;
use ddon_schema::texture::Texture;
use ddon_schema::{BuildNumber, ClientBuild, Platform};
use std::path::Path;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

fn s1_ctx() -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(1_010_004),
    })
}

fn check_loose<T: Resource>(native: &Path, rel: &str) {
    let path = native.join(rel);
    let bytes = read(&path).expect("loose season 1 file reads");
    let ctx = s1_ctx();
    let model = T::read(&bytes, ctx).expect("season 1 resource parses");
    assert_eq!(
        model.version_status(&ctx),
        VersionStatus::Expected,
        "{rel} version status"
    );
    let written = model.write(ctx).expect("season 1 resource writes");
    assert_eq!(written, bytes, "{rel} round-trip differs");
}

#[test]
fn loose_season1_files_round_trip_byte_for_byte() {
    let Some(native) = native_from_env(CLIENT_S1_VAR) else {
        return;
    };
    check_loose::<ModelFile>(&native, "system/fullbodyik/FBIKHuman.mod");
    check_loose::<Material>(&native, "system/fullbodyik/FBIKHuman.mrl");
    check_loose::<Texture>(&native, "system/texture/DefaultCube_CM.tex");
    check_loose::<Texture>(&native, "system/font/Gothic_AM_NOMIP.tex");
    check_loose::<SoundStreamRequest>(&native, "sound/stream/bgm/bgm_field03/bgm_field03.stqr");
}

#[test]
fn loose_season1_shader_effect_reads_and_round_trips() {
    let Some(native) = native_from_env(CLIENT_S1_VAR) else {
        return;
    };
    let path = native.join("usershader/DDOShaderPackage.mfx");
    let bytes = read(&path).expect("DDOShaderPackage.mfx reads");
    let ctx = s1_ctx();
    let shader = Shader::read(&bytes, ctx).expect("mfx parses");
    assert!(matches!(shader, Shader::V33(_)));
    assert_eq!(shader.version_status(&ctx), VersionStatus::Expected);
    let written = shader.write(ctx).expect("mfx writes");
    assert_eq!(written, bytes, "DDOShaderPackage.mfx round-trip differs");
}
