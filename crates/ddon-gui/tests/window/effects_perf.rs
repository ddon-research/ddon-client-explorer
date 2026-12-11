//! Performance and caching tests for 3D effects (`EffectPlayer`, `Resolver::read_content`,
//! and GPU `UploadedBillboards` reuse).

use crate::common::{BUILD, at_once, client_of, counted, no_repaint};
use crate::effects_events_3d::build_simulated_efl_bytes;
use ddon_client::BuildNumber;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::effect_provider::EffectProvider;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_gui::content::Records;
use ddon_gui::handlers::effects_3d::EffectPlayer;
use ddon_gui::ui::Explorer;
use ddon_render::glam::Vec3;
use ddon_render::{BillboardBatch, Camera, Projection, Renderer};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn effect_client() -> (SyntheticClient, Vec<u8>, Vec<u8>) {
    let tex_path = "effect\\test\\shared_spark";
    let efl = build_simulated_efl_bytes(tex_path);
    let epv_json = r#"{"V20":{"effect_indices":[{"elements":[{"effect_release_ver":0,"effect_lists":["effect\\test\\spark_efl","","","","","","",""],"effect_2d":"","resource_type":0,"effect_type":0,"set_type":0,"end_type":0,"group_flag":0,"material_flag":0,"position":[200.0,50.0,0.0],"cam_ofs":[0.0,0.0,0.0],"direction":[0.0,0.0,1.0],"direction_amp":[0.0,0.0,0.0],"axis_type":0,"order":0,"parent_no":0,"joint_no":0,"pos_type":0,"rot_type":0,"default_color":4294967295,"default_color_rate":1.0,"default_color_mode":0,"alpha_scale":1.0,"light_priority":0,"scale":2.0,"scale_amp":0.0,"delta_time_coef":1.0,"incidence_angle_enable":false,"land_set_enable":false,"land_dir_enable":false,"om_material_enable":false,"zone_correct_type":0,"loop_frame":0,"e2d_type":0,"land_length":0.0,"custom_flag":0,"parent_relation_flag":0,"adhesion_divide_max":0,"weather_on_bit":[0],"zone_on_bit":0,"quake_type":0,"create_cost":0,"finish_fade_out_frame":0.0}]}],"mot_syncs":[],"events":[]}}"#;
    let epv = serde_json::from_str::<EffectProvider>(epv_json)
        .expect("epv json")
        .write(Layout::Pc)
        .expect("epv writes");
    let mut dup_tex = texture();
    if let Some(last) = dup_tex.last_mut() {
        *last ^= 0xff;
    }

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "effect/a.arc",
            &[
                ArchiveEntry {
                    path: tex_path,
                    class: "rTexture",
                    bytes: texture(),
                },
                ArchiveEntry {
                    path: "effect\\test\\spark_efl",
                    class: "rEffectList",
                    bytes: efl.clone(),
                },
                ArchiveEntry {
                    path: "effect\\test\\spark_epv",
                    class: "rEffectProvider",
                    bytes: epv.clone(),
                },
            ],
        )
        .archive(
            "effect/dup.arc",
            &[ArchiveEntry {
                path: tex_path,
                class: "rTexture",
                bytes: dup_tex,
            }],
        );
    let _ = type_id_of_class("rEffectList");
    (client, efl, epv)
}

#[test]
fn effect_player_advance_and_scrub_perform_zero_resolver_reads_after_load() {
    let (client, efl, epv) = effect_client();
    let source = counted(&client);
    let names = source.names().expect("names");
    let cipher = Cipher::pc().expect("cipher");
    let index = ArchiveIndex::build(
        source.as_ref(),
        &names,
        &cipher,
        client_of(source.clone(), VersionList::Absent, None).build,
    );
    let recs = Records::new(Arc::new(index), source.clone(), Arc::new(cipher));

    for (class, bytes) in [("rEffectList", efl), ("rEffectProvider", epv)] {
        let before_load = source.bytes_read();
        let dup_reads_before = source
            .tally(&SourceName::Archive("effect/dup.arc".to_owned()))
            .reads;
        let mut player = EffectPlayer::from_bytes(class, Arc::new(bytes)).expect("player");
        assert_eq!(player.batch.textures.len(), 0);
        assert_eq!(source.bytes_read(), before_load);

        assert!(player.advance(0.0, Some(&recs)));
        assert_eq!(player.batch.textures.len(), 1);
        assert_eq!(
            source
                .tally(&SourceName::Archive("effect/dup.arc".to_owned()))
                .reads,
            dup_reads_before,
            "{class}: read_content must not scan duplicate holders"
        );
        let after_load = source.bytes_read();
        assert!(after_load > before_load);

        let shared_textures = Arc::clone(&player.batch.textures);
        let shared_gen = player.batch.texture_gen;

        player.playing = true;
        for _ in 0..20 {
            assert!(player.advance(0.05, Some(&recs)));
            assert!(Arc::ptr_eq(&player.batch.textures, &shared_textures));
            assert_eq!(player.batch.texture_gen, shared_gen);
        }
        player.playing = false;
        assert!(!player.advance(0.05, Some(&recs)));
        for t in [0.0, 0.25, 0.75, 1.25] {
            player.rebuild_at(Some(&recs), t);
            assert!(Arc::ptr_eq(&player.batch.textures, &shared_textures));
            assert_eq!(player.batch.texture_gen, shared_gen);
        }
        assert_eq!(
            source.bytes_read(),
            after_load,
            "{class}: playback and scrubbing must perform zero archive reads"
        );
    }
}

#[test]
fn paused_effect_player_in_window_does_not_churn_reads_or_gpu_uploads() {
    let (client, efl, _) = effect_client();
    let source = counted(&client);
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.state.open(client_of(
        source.clone(),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run();

    let idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rEffectList")
        .expect("efl entry");
    harness.state_mut().state.select(idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run();

    let after_open = source.bytes_read();
    for _ in 0..5 {
        harness.run();
    }
    assert_eq!(
        source.bytes_read(),
        after_open,
        "paused 3D effect repaints must perform zero archive reads"
    );

    if let Some(rs) = crate::model3d::render_state()
        && let Ok(renderer) =
            Renderer::on_device(rs.device.clone(), rs.queue.clone(), &rs.adapter.get_info())
    {
        let cam = Camera {
            eye: Vec3::new(0.0, 1.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: Camera::FOV_Y,
            aspect: 1.0,
            near: 0.1,
            far: 100.0,
            projection: Projection::Perspective,
        };
        let mut player = EffectPlayer::from_bytes("rEffectList", Arc::new(efl)).expect("player");
        let mut uploaded = renderer
            .upload_billboards_for_camera(&player.batch, Some(&cam))
            .expect("upload");
        assert_eq!(uploaded.texture_uploads(), 1);
        assert_eq!(uploaded.geometry_uploads(), 1);

        // With <= 1 alpha quad and unchanged batch, sync skips resorting.
        assert!(!uploaded.needs_camera_resort(&cam));

        player.playing = true;
        player.advance(0.1, None);
        let batch_before: Arc<BillboardBatch> = Arc::clone(&player.batch);
        uploaded.update(&renderer, &batch_before, Some(&cam));
        assert_eq!(uploaded.texture_uploads(), 1);
        assert_eq!(uploaded.geometry_uploads(), 2);
    }
}
