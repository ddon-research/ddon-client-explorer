//! Window and handler tests for 3D effect particle simulation + `.tex` resolution
//! (`effects_3d`) and live 3D cutscene playback inside the `rScheduler` timeline inspector
//! (`event_3d` + `timeline_ui`).

use crate::common::{BUILD, at_once, client_of, no_repaint, records_of};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::effect_2d::{
    Effect2D, Entry as E2dEntry, Generator as E2dGen, GeneratorRecord, Header as E2dHeader,
    Life as E2dLife, LifeFrame as E2dLifeFrame, Move as E2dMove, MoveRecord as E2dMoveRecord,
    Params as E2dParams, Particle as E2dParticle, Sprite as E2dSprite,
};
use ddon_client::effect_buffer::{Color, Path64, RangeF, RangeU16};
use ddon_client::effect_list::life::LifeFrame;
use ddon_client::effect_list::moves::{MoveAdd, MoveBase, MoveCommon};
use ddon_client::effect_list::particles::billboards::ParticleBillboard;
use ddon_client::effect_list::particles::common::{
    ParticleCommon, ParticleDrawCommon, ParticlePatCommon, ParticlePrimCommon,
};
use ddon_client::effect_list::records::Generator;
use ddon_client::effect_list::{
    EffectList, Header as EflHeader, Index as EflIndex, Params as EflParams, Placed, Record,
};
use ddon_client::effect_provider::EffectProvider;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::motion_list::codec::TrackType as MotionTrackType;
use ddon_client::scheduler::{Key, MetaText, Name, Schedule, Scheduler, Track, Value};
use ddon_client::shader::Shader;
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::fixture::camera_lists::two_cuts;
use ddon_client_test::fixture::model::{effect, element, extra, model};
use ddon_client_test::fixture::motion_lists::{MotionSpec, keyed, lmt};
use ddon_gui::handlers::effects_3d::{EffectPlayer, build_effect_preview};
use ddon_gui::handlers::event_3d::Event3dPlayer;
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;

fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

fn build_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    h.run();
    h
}

#[expect(
    clippy::default_trait_access,
    clippy::too_many_lines,
    reason = "explicit synthetic binary test fixture"
)]
pub(super) fn build_simulated_efl_bytes(tex_path: &str) -> Vec<u8> {
    let mut generator = Generator {
        group_flag: 0,
        material_flag: 0,
        generator_option_flag: 0,
        word_0c: Default::default(),
        random_no: Array([0; 8]),
        word_30: Default::default(),
        vib_priority: 0,
        word_38: Default::default(),
        word_3c: Default::default(),
        particle_scale: RangeF {
            s: F32(1.0),
            r: F32(0.0),
        },
        set_num: RangeU16 { s: 3, r: 0 },
        loop_num: RangeU16 { s: 2, r: 0 },
        set_frame: RangeU16 { s: 10, r: 0 },
        interval_frame: RangeU16 { s: 10, r: 0 },
        set_frame_dist: F32(0.0),
        interval_frame_dist: F32(0.0),
        range: Array([
            RangeF {
                s: F32(25.0),
                r: F32(0.0),
            },
            RangeF {
                s: F32(10.0),
                r: F32(0.0),
            },
            RangeF {
                s: F32(25.0),
                r: F32(0.0),
            },
        ]),
        word_78: Default::default(),
        word_7c: Default::default(),
        range_dir_blend_rate: RangeF::default(),
        range_scale_x: RangeF::default(),
        range_scale_y: RangeF::default(),
        range_scale_z: RangeF::default(),
        word_a0: Default::default(),
        range_collision_dist: F32(0.0),
        range_coll_correct_dist: F32(0.0),
        revival_frame: RangeU16::default(),
        set_num_correct_coef: F32(0.0),
        word_b4: Default::default(),
        word_b8: Default::default(),
        word_bc: Default::default(),
    };
    generator.word_0c.particle_num = 16;

    let mut common = ParticleCommon {
        word_00: Default::default(),
        particle_option_flag: 0,
        light_group_flag: 0,
        zofs: 0,
        ot_depth_bias: F32(0.0),
        word_14: Default::default(),
        word_18: Default::default(),
        scale_add_coef: F32(1.0),
        intensity: RangeF {
            s: F32(1.0),
            r: F32(0.0),
        },
        scale: RangeF {
            s: F32(40.0),
            r: F32(0.0),
        },
        scale_add: RangeF {
            s: F32(20.0),
            r: F32(0.0),
        },
        word_38: Default::default(),
        word_3c: Default::default(),
    };
    common.word_00.blend_state = 2;

    let draw_common = ParticleDrawCommon {
        base: common,
        word_40: Default::default(),
        word_44: Default::default(),
        color: Array([
            Color {
                r: 255,
                g: 120,
                b: 40,
                a: 255,
            },
            Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
        ]),
    };
    let pat_common = ParticlePatCommon {
        base: draw_common,
        word_50: Default::default(),
        word_54: Default::default(),
        pat_speed: F32(0.0),
        pat_no_max: F32(0.0),
    };
    let prim_common = ParticlePrimCommon {
        base: pat_common,
        pat_center: Default::default(),
        word_68: Default::default(),
        fresnel_exponent: F32(0.0),
        texture_path: Array([
            Path64(Text::from(tex_path)),
            Path64(Text::from("")),
            Path64(Text::from("")),
        ]),
        anim_path: Path64(Text::from("")),
    };
    let bb = ParticleBillboard {
        base: prim_common,
        angle: RangeF {
            s: F32(15.0),
            r: F32(0.0),
        },
        angle_add: RangeF {
            s: F32(45.0),
            r: F32(0.0),
        },
        aspect_ratio: RangeF {
            s: F32(1.0),
            r: F32(0.0),
        },
        aspect_ratio_add: RangeF::default(),
        angle_add_coef: F32(1.0),
        angle_add_random_reverse: 0,
        keyframe_angle_param_offset: 0,
        shade_light_param_offset: 0,
    };

    let life = LifeFrame {
        appear_frame: RangeU16 { s: 0, r: 0 },
        keep_frame: RangeU16 { s: 30, r: 0 },
        vanish_frame: RangeU16 { s: 10, r: 0 },
        word_0c: Default::default(),
    };
    let mv = MoveAdd {
        base: MoveBase {
            base: MoveCommon {
                move_option_flag: 0,
                word_04: Default::default(),
                force_rate: RangeF::default(),
            },
            rot: Array([RangeF::default(), RangeF::default(), RangeF::default()]),
            speed: RangeF {
                s: F32(120.0),
                r: F32(0.0),
            },
            gravity: RangeF {
                s: F32(0.0),
                r: F32(0.0),
            },
            word_38: Default::default(),
            word_3c: Default::default(),
        },
        acceleration: RangeF {
            s: F32(0.0),
            r: F32(0.0),
        },
        always_correct_release_frame: RangeU16::default(),
        m_add_324c: 0,
    };

    let gen_off = 0x10_u32;
    let part_off = gen_off + u32::try_from(Generator::WIDTH).expect("w");
    let life_off = part_off + u32::try_from(ParticleBillboard::WIDTH).expect("w");
    let move_off = life_off + u32::try_from(LifeFrame::WIDTH).expect("w");

    let mut idx = EflIndex::default();
    idx.generator.offset = gen_off;
    idx.particle.particle_type = 0;
    idx.particle.offset = part_off;
    idx.life.generator_type = 1;
    idx.life.life_type = 1;
    idx.life.offset = life_off;
    idx.moves.move_type = 1;
    idx.moves.offset = move_off;

    EffectList::V20120306(EflHeader {
        base_fps: 60.0,
        unit_generator_type: 0,
        unit_move_type: 0,
        joint_share: 0,
        header_0415: 0,
        header_1616: 0,
        header_3218: 0,
        header_321c: 0,
        offsets: [0; 4],
        params: EflParams {
            index: vec![idx],
            joints: Vec::new(),
            records: vec![
                Placed {
                    offset: gen_off,
                    record: Record::Generator(Box::new(generator)),
                },
                Placed {
                    offset: part_off,
                    record: Record::ParticleBillboard(Box::new(bb)),
                },
                Placed {
                    offset: life_off,
                    record: Record::LifeFrame(Box::new(life)),
                },
                Placed {
                    offset: move_off,
                    record: Record::MoveAdd(Box::new(mv)),
                },
            ],
        },
    })
    .write(Layout::Pc)
    .expect("efl writes")
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end synthetic archive + player effect test"
)]
fn effects_3d_simulates_particles_and_resolves_textures() {
    let tex_path = "effect\\test\\spark";
    let efl = build_simulated_efl_bytes(tex_path);
    let mut e2d_sprite = E2dSprite::default();
    e2d_sprite.fields.texture_path[0] = Path64(Text::from(tex_path));
    e2d_sprite.fields.scale_x = RangeF {
        s: F32(80.0),
        r: F32(0.0),
    };
    e2d_sprite.fields.scale_y = RangeF {
        s: F32(80.0),
        r: F32(0.0),
    };
    e2d_sprite.common.color = Array([
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    ]);
    let e2d = Effect2D::V20120306(E2dHeader {
        base_fps: F32(60.0),
        params: E2dParams {
            entries: vec![E2dEntry {
                generator: GeneratorRecord::Single(E2dGen {
                    set_num: RangeU16 { s: 2, r: 0 },
                    ..Default::default()
                }),
                particle: E2dParticle::Sprite(Box::new(e2d_sprite)),
                life: E2dLife::FrameAlpha(E2dLifeFrame {
                    keep_frame: RangeU16 { s: 30, r: 0 },
                    vanish_frame: RangeU16 { s: 10, r: 0 },
                    ..Default::default()
                }),
                moves: E2dMoveRecord::Add(E2dMove {
                    speed: RangeF {
                        s: F32(50.0),
                        r: F32(0.0),
                    },
                    ..Default::default()
                }),
            }],
            ..Default::default()
        },
        ..Default::default()
    })
    .write(Layout::Pc)
    .expect("e2d writes");

    let epv_json = r#"{"V20":{"effect_indices":[{"elements":[{"effect_release_ver":0,"effect_lists":["effect\\test\\spark_efl","","","","","","",""],"effect_2d":"","resource_type":0,"effect_type":0,"set_type":0,"end_type":0,"group_flag":0,"material_flag":0,"position":[200.0,50.0,0.0],"cam_ofs":[0.0,0.0,0.0],"direction":[0.0,0.0,1.0],"direction_amp":[0.0,0.0,0.0],"axis_type":0,"order":0,"parent_no":0,"joint_no":0,"pos_type":0,"rot_type":0,"default_color":4294967295,"default_color_rate":1.0,"default_color_mode":0,"alpha_scale":1.0,"light_priority":0,"scale":2.0,"scale_amp":0.0,"delta_time_coef":1.0,"incidence_angle_enable":false,"land_set_enable":false,"land_dir_enable":false,"om_material_enable":false,"zone_correct_type":0,"loop_frame":0,"e2d_type":0,"land_length":0.0,"custom_flag":0,"parent_relation_flag":0,"adhesion_divide_max":0,"weather_on_bit":[0],"zone_on_bit":0,"quake_type":0,"create_cost":0,"finish_fade_out_frame":0.0}]}],"mot_syncs":[],"events":[]}}"#;
    let epv = serde_json::from_str::<EffectProvider>(epv_json)
        .expect("epv json")
        .write(Layout::Pc)
        .expect("epv writes");

    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "effect/test.arc",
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
        ],
    );
    let (recs, _) = records_of(&client);

    // rEffectList spawns burst 1 at t=0 (3 particles) and burst 2 by t=0.25 (6 particles), with resolved texture.
    let p0 = build_effect_preview("rEffectList", &efl, Some(&recs), 0.0).expect("efl t=0");
    let p1 = build_effect_preview("rEffectList", &efl, Some(&recs), 0.25).expect("efl t=0.25");
    assert_eq!(p0.billboards.len(), 3);
    assert_eq!(p1.billboards.len(), 6);
    assert_eq!(p0.billboards.textures.len(), 1);
    assert_eq!(p0.billboards.billboards[0].texture, Some(0));
    assert_ne!(
        p0.billboards.billboards[0].position,
        p1.billboards.billboards[0].position
    );

    // EffectPlayer::from_bytes initializes with 0 textures; advance resolves them even while paused.
    let mut player = EffectPlayer::from_bytes("rEffectList", Arc::new(efl)).expect("player");
    assert_eq!(player.batch.textures.len(), 0);
    assert!(player.advance(0.0, Some(&recs)));
    assert_eq!(player.batch.textures.len(), 1);

    // rEffect2D resolves texture and spawns particles.
    let e2d_prev = build_effect_preview("rEffect2D", &e2d, Some(&recs), 0.2).expect("e2d preview");
    assert_eq!(e2d_prev.billboards.len(), 2);
    assert_eq!(e2d_prev.billboards.textures.len(), 1);

    // rEffectProvider loads the linked .efl with offset/scale applied.
    let epv_prev =
        build_effect_preview("rEffectProvider", &epv, Some(&recs), 0.2).expect("epv preview");
    assert_eq!(epv_prev.billboards.len(), 6);
    assert_eq!(epv_prev.billboards.textures.len(), 1);
    assert!(epv_prev.billboards.billboards[0].position.x > 1.0);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end synthetic cutscene archive + window UI test"
)]
fn event_3d_player_and_timeline_ui_preview_work() {
    let tex_extra = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&tex_extra);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let shader_bytes = Shader::V33(eff).write(Layout::Pc).expect("shader writes");
    let model_bytes = ModelFile::V210(model(&tex_extra, 1))
        .write(Layout::Pc)
        .expect("model writes");
    let motion_bytes = lmt(
        &[MotionSpec {
            frame_num: 30,
            info: 0,
            tracks: vec![keyed(
                MotionTrackType::LinearKey,
                1,
                0,
                None,
                &[([0.0, 0.0, 0.0, 0.0], 5), ([1.0, 0.0, 0.0, 0.0], 0)],
            )],
        }],
        &[Some(0)],
    );
    let cam_bytes = two_cuts();
    let gmd_bytes = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("ev_msg"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Cutscene hello")],
    })
    .write(Layout::Pc)
    .expect("gmd writes");

    // Build synthetic rScheduler referencing actor, camera, and subtitle.
    let mut tracks = vec![Track {
        track_type: 1,
        prop_type: 0,
        key_num: None,
        parent_index: 0,
        name: Name::Meta(MetaText {
            at: None,
            text: Text::from("Root"),
        }),
        prop_index: 0,
        unit_group: 0,
        key_frame: RelOffset(None),
        key_value: RelOffset(None),
        keys: Vec::new(),
    }];
    let add_unit = |tracks: &mut Vec<Track>, name: &str, dti: u32| -> u32 {
        let idx = u32::try_from(tracks.len()).expect("small");
        tracks.push(Track {
            track_type: 2,
            prop_type: 2,
            key_num: Some(0),
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: dti,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        idx
    };
    let mut off = 0u32;
    let add_prop = |tracks: &mut Vec<Track>,
                    off: &mut u32,
                    parent: u32,
                    tt: u8,
                    name: &str,
                    keys: Vec<(u32, Value)>| {
        let count = u32::try_from(keys.len()).expect("small");
        let kf = RelOffset(Some(*off));
        *off += count * 4 + 4;
        let kv = RelOffset(Some(*off));
        *off += count * 16 + 16;
        tracks.push(Track {
            track_type: tt,
            prop_type: tt,
            key_num: Some(u16::try_from(count).expect("small")),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: kf,
            key_value: kv,
            keys: keys
                .into_iter()
                .map(|(f, v)| Key {
                    frame: Some(f),
                    mode: Some(1),
                    value: v,
                })
                .collect(),
        });
    };
    let res = |cls: &str, path: &str| {
        Value::Resource(Some(ddon_client::scheduler::Resource::new(
            None,
            type_id_of_class(cls).expect("dti"),
            Text::from(path),
        )))
    };

    let cam = add_unit(&mut tracks, "cam01", class_id("uOfsMotionCamera"));
    add_prop(
        &mut tracks,
        &mut off,
        cam,
        13,
        "mpCameraList",
        vec![(0, res("rCameraList", "event\\ev01\\cam"))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        cam,
        6,
        "mCut",
        vec![(0, Value::Int(0)), (5, Value::Int(2))],
    );
    let actor = add_unit(&mut tracks, "actor01", class_id("uDDOActorModel"));
    add_prop(
        &mut tracks,
        &mut off,
        actor,
        13,
        "mpModel",
        vec![(0, res("rModel", "event\\ev01\\pl"))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        actor,
        13,
        "mpMotionList",
        vec![(0, res("rMotionList", "event\\ev01\\pl_mot"))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        actor,
        8,
        "mOffsetPos",
        vec![(0, Value::Vector([20.0, 0.0, -10.0, 0.0]))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        actor,
        6,
        "mMotionNo",
        vec![(0, Value::Int(0))],
    );
    let telop = add_unit(&mut tracks, "telop01", class_id("uGUITelop"));
    add_prop(
        &mut tracks,
        &mut off,
        telop,
        13,
        "MessageResource",
        vec![(0, res("rGUIMessage", "event\\ev01\\msg"))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        telop,
        6,
        "MessageIndex",
        vec![(0, Value::Int(0))],
    );
    add_prop(
        &mut tracks,
        &mut off,
        telop,
        11,
        "Draw",
        vec![(0, Value::Bool(true)), (20, Value::Bool(false))],
    );

    let sdl_bytes = Scheduler::V22(Schedule {
        crc: 0,
        frame_max: 30,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(off)),
        tracks,
    })
    .write(Layout::Pc)
    .expect("sdl writes");

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", shader_bytes)
        .archive(
            "event/st0120ev045.arc",
            &[
                ArchiveEntry {
                    path: "event\\ev01\\ev01",
                    class: "rScheduler",
                    bytes: sdl_bytes,
                },
                ArchiveEntry {
                    path: "event\\ev01\\cam",
                    class: "rCameraList",
                    bytes: cam_bytes,
                },
                ArchiveEntry {
                    path: "event\\ev01\\pl",
                    class: "rModel",
                    bytes: model_bytes,
                },
                ArchiveEntry {
                    path: "event\\ev01\\pl_mot",
                    class: "rMotionList",
                    bytes: motion_bytes,
                },
                ArchiveEntry {
                    path: "event\\ev01\\msg",
                    class: "rGUIMessage",
                    bytes: gmd_bytes,
                },
            ],
        );

    let mut state = open_state(&client);
    let sdl_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rScheduler")
        .expect("sdl");
    state.select(sdl_idx);
    state.receive();

    let mut player = Event3dPlayer::default();
    player.load_sync(
        state.selected.as_ref().expect("selected"),
        state.records.as_ref(),
        Layout::Pc,
    );
    let f0 = player.evaluate_frame(0).expect("frame 0");
    let f6 = player.evaluate_frame(6).expect("frame 6");
    assert_eq!(f0.actors.len(), 1);
    assert_eq!(f0.actors[0].translation, [20.0, 0.0, -10.0]);
    assert_ne!(f0.actors[0].joint_worlds.len(), 0);
    assert_eq!(f0.camera.as_ref().expect("cam0").cut_slot, 0);
    assert_eq!(f6.camera.as_ref().expect("cam6").cut_slot, 2);
    assert_eq!(f0.subtitles, vec!["Cutscene hello".to_owned()]);
    assert_ne!(player.build_frame_scene(&f0).draws.len(), 0);

    let cam0 = player.camera_for_frame(Some(&f0), 1.5);
    let cam6 = player.camera_for_frame(Some(&f6), 1.5);
    assert_ne!(cam0.eye, cam6.eye);
    player.use_cutscene_camera = false;
    let orbit_cam = player.camera_for_frame(Some(&f0), 1.5);
    assert_ne!(orbit_cam.eye, cam0.eye);

    let mut h = build_harness(&client);
    h.state_mut().state.select(sdl_idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, "Inspector").click();
    h.run();
    h.get_by_label("3D Cutscene Preview");
    h.get_by_label("Cutscene Cam");
    h.get_by_label("Orbit Cam");
}
