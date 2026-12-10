use super::fixtures::{
    expect_folder, gui_screen_client, open_explorer, open_state, select_slashed,
    shader_package_client,
};
use crate::common::ROM;
use ddon_export::document::TextForm;
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{self, ExportPayload, ImportRequest};
use ddon_gui::objects::Kind;
use ddon_gui::palette::{
    Action, ClientShown, ExportAction, FileShown, ImportAction, Selection, StageShown,
};
use ddon_gui::ui::{Pane, Request};
use egui_kittest::kittest::Queryable;
use rstest::rstest;

#[rstest]
#[case::motion_gltf(Action::Export(ExportAction::MotionGltf), Some(ClientShown { rom: Some(ROM) }), Some("rMotionList"), None, StageShown::None, false)]
#[case::motion_gltf_refused(Action::Export(ExportAction::MotionGltf), Some(ClientShown { rom: Some(ROM) }), Some("rModel"), None, StageShown::None, true)]
#[case::motion_glb(Action::Export(ExportAction::MotionGlb), Some(ClientShown { rom: Some(ROM) }), Some("rMotionList"), None, StageShown::None, false)]
#[case::motion_import(Action::Import(ImportAction::MotionGltf), Some(ClientShown { rom: Some(ROM) }), Some("rMotionList"), None, StageShown::None, false)]
#[case::motion_import_refused(Action::Import(ImportAction::MotionGltf), Some(ClientShown { rom: Some(ROM) }), Some("rCameraList"), None, StageShown::None, true)]
#[case::camera_gltf(Action::Export(ExportAction::CameraGltf), Some(ClientShown { rom: Some(ROM) }), Some("rCameraList"), None, StageShown::None, false)]
#[case::camera_glb(Action::Export(ExportAction::CameraGlb), Some(ClientShown { rom: Some(ROM) }), Some("rCameraList"), None, StageShown::None, false)]
#[case::camera_import(Action::Import(ImportAction::CameraGltf), Some(ClientShown { rom: Some(ROM) }), Some("rCameraList"), None, StageShown::None, false)]
#[case::camera_import_refused(Action::Import(ImportAction::CameraGltf), Some(ClientShown { rom: Some(ROM) }), Some("rMotionList"), None, StageShown::None, true)]
#[case::gui_sprites(Action::Export(ExportAction::GuiDocSprites), Some(ClientShown { rom: Some(ROM) }), Some("rGUI"), None, StageShown::None, false)]
#[case::gui_sprites_refused(Action::Export(ExportAction::GuiDocSprites), Some(ClientShown { rom: Some(ROM) }), Some("rTexture"), None, StageShown::None, true)]
#[case::gui_doc_import(Action::Import(ImportAction::GuiDocument), Some(ClientShown { rom: Some(ROM) }), Some("rGUI"), None, StageShown::None, false)]
#[case::gui_doc_import_refused(Action::Import(ImportAction::GuiDocument), Some(ClientShown { rom: Some(ROM) }), Some("rTexture"), None, StageShown::None, true)]
#[case::stage_import_on_stage(Action::Import(ImportAction::StageGltf), Some(ClientShown { rom: Some(ROM) }), None, Some((Kind::Stage, "7")), StageShown::Chosen, false)]
#[case::stage_import_on_lot(Action::Import(ImportAction::StageGltf), Some(ClientShown { rom: Some(ROM) }), Some("rLayout"), None, StageShown::None, false)]
#[case::stage_import_without_client_refused(
    Action::Import(ImportAction::StageGltf),
    None,
    None,
    None,
    StageShown::None,
    true
)]
#[case::event_bundle(Action::Export(ExportAction::EventBundle), Some(ClientShown { rom: Some(ROM) }), None, Some((Kind::Event, "st0007ev001")), StageShown::None, false)]
#[case::event_bundle_refused(Action::Export(ExportAction::EventBundle), Some(ClientShown { rom: Some(ROM) }), None, Some((Kind::Stage, "7")), StageShown::None, true)]
#[case::shader_programs(Action::Export(ExportAction::ShaderPrograms), Some(ClientShown { rom: Some(ROM) }), Some("rShaderPackage"), None, StageShown::None, false)]
#[case::shader_replace(Action::Import(ImportAction::ShaderReplace), Some(ClientShown { rom: Some(ROM) }), Some("rShaderPackage"), None, StageShown::None, false)]
#[case::shader_pack(Action::Import(ImportAction::ShaderPack), Some(ClientShown { rom: Some(ROM) }), Some("rShaderPackage"), None, StageShown::None, false)]
#[case::shader_pack_refused(Action::Import(ImportAction::ShaderPack), Some(ClientShown { rom: Some(ROM) }), Some("rShader2"), None, StageShown::None, true)]
fn parity_2_actions_enable_and_refuse_expected_selections(
    #[case] action: Action,
    #[case] client: Option<ClientShown<'static>>,
    #[case] class: Option<&'static str>,
    #[case] object: Option<(Kind, &'static str)>,
    #[case] stage: StageShown,
    #[case] refused: bool,
) {
    let selection = Selection {
        client,
        file: class.map(|c| FileShown {
            class: c,
            path: "a\\b",
            archive: "a.arc",
        }),
        object,
        stage,
        filtered: false,
        text_read: true,
    };
    assert_eq!(action.refusal(&selection).is_some(), refused);
}

#[test]
fn gui_document_fallback_stages_yaml_and_json_edits() {
    let client = gui_screen_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "ui/custom/panel.gui");
    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let files =
        expect_folder(export_io::export_gui_document(&state, TextForm::Yaml, true).expect("yaml"));
    let yaml = String::from_utf8(files["panel.gui.yaml"].clone()).expect("utf8");
    let edited = yaml.replace("card", "card_staged");
    state.opener().imported_edit(
        key,
        "rGUI",
        "panel.gui.yaml".to_owned(),
        edited.into_bytes(),
    );
    state.receive();
    let notice = state.edits.last_io_notice.as_ref().expect("io notice set");
    assert!(
        !notice.is_error,
        "unexpected error notice: {}",
        notice.message
    );
    assert!(notice.message.contains("Staged"));
    assert_eq!(state.edits.stack.dirty_count(), 1);
}

#[test]
fn shader_inspector_buttons_emit_extract_replace_pack_requests() {
    let client = shader_package_client();
    let mut harness = open_explorer(&client);
    select_slashed(&mut harness.state_mut().state, "usershader/test_pkg.spkg");
    harness.run_steps(3);
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Inspector) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
        harness.run();
    }
    harness.get_by_label("Extract Programs...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { .. }))
    ));

    harness.get_by_label("Replace Program...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::ShaderReplace {
            program_index: 0,
            ..
        }))
    ));

    harness.get_by_label("Pack Folder...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::ShaderPack { .. }))
    ));
}
