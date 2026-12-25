//! Synthetic tests for `EffectProvider::V16`, `EventParam::V9` (`EventList`), and `Unknown`
//! canonical projection fallbacks.

use ddon_schema::Text;
use ddon_schema::core::Rest;
use ddon_schema::effect_provider::{EffectElementV16, EffectIndexV16, EffectProvider, InfoV16};
use ddon_schema::event_list::{EventList, EventName, EventType};
use ddon_schema::map::FieldMapData;
use ddon_schema::om_param::OmParamTable;
use ddon_schema::stage_info::StageInfo;
use ddon_schema::stage_layout::StageLayout;
use ddon_schema::tbl2::season1::{CEventParamS1, EventParamHeadS1};
use ddon_schema::tbl2::types::{Array, Bool32, F32, List, Words};
use ddon_schema::tbl2::{EventParam, Tbl2Body};

fn sample_element_v16() -> EffectElementV16 {
    EffectElementV16 {
        effect_release_ver: 1,
        effect_lists: Array(std::array::from_fn(|_| Text::from(""))),
        effect_2d: Text::from(""),
        projection_texture: Text::from(""),
        resource_type: 2,
        effect_type: 3,
        set_type: 0,
        end_type: 0,
        group_flag: 0,
        material_flag: 0,
        position: Array([F32(1.0), F32(2.0), F32(3.0)]),
        cam_ofs: Array([F32(0.0); 3]),
        direction: Array([F32(0.0); 3]),
        direction_amp: Array([F32(0.0); 3]),
        axis_type: 0,
        order: 0,
        parent_no: 0,
        joint_no: 4,
        pos_type: 0,
        rot_type: 0,
        default_color: 0,
        default_color_rate: F32(1.0),
        default_color_mode: 0,
        alpha_scale: F32(0.5),
        light_priority: 0,
        scale: F32(1.0),
        scale_amp: F32(0.0),
        delta_time_coef: F32(1.0),
        incidence_angle_enable: Bool32(false),
        land_set_enable: Bool32(false),
        land_dir_enable: Bool32(false),
        om_material_enable: Bool32(false),
        bit4_enable: Bool32(false),
        zone_correct_type: 0,
        loop_frame: 0,
        e2d_type: 0,
        land_length: F32(0.0),
        custom_flag: 0,
        parent_relation_flag: 0,
        adhesion_divide_max: 0,
        weather_on_bit: Words(Vec::new()),
        zone_on_bit: 0,
        quake_type: 0,
        create_cost: 0,
        bit_words: Array([0; 24]),
    }
}

#[test]
fn season1_effect_provider_v16_projects_to_info() {
    let epv = EffectProvider::V16(InfoV16 {
        effect_indices: List(vec![EffectIndexV16 {
            elements: List(vec![sample_element_v16()]),
        }]),
        mot_syncs: List(Vec::new()),
        events: List(Vec::new()),
    });
    let info = epv.to_info().expect("V16 projects to Info");
    assert_eq!(info.effect_indices.0.len(), 1);
    let elem = &info.effect_indices.0[0].elements.0[0];
    assert_eq!(elem.resource_type, 2);
    assert_eq!(elem.effect_type, 3);
    assert_eq!(elem.position.0, [F32(1.0), F32(2.0), F32(3.0)]);
    assert_eq!(elem.joint_no, 4);
    assert_eq!(elem.alpha_scale, F32(0.5));
    assert_eq!(elem.finish_fade_out_frame, F32(0.0));
    assert!(
        EffectProvider::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        }
        .to_info()
        .is_none()
    );
}

#[test]
fn season1_event_param_v9_and_unknown_projections() {
    let evp = EventParam::V9(Tbl2Body {
        head: EventParamHeadS1 { format_version: 0 },
        records: vec![CEventParamS1 {
            type_: 2,
            stage: 202,
            ev_no: 10,
            flag: 3,
            fname: Text::from("ev010"),
            quest_id: 42,
            light_ctrl: 0,
            start_fade_type: 0,
            end_fade_type: 0,
            om_list: List(Vec::new()),
        }],
    });
    let list = EventList::new(&evp).expect("V9 builds EventList");
    assert_eq!(list.events.len(), 1);
    assert_eq!(list.events[0].id, 0);
    assert_eq!(
        list.events[0].name,
        EventName {
            stage: 202,
            number: 10,
        }
    );
    assert_eq!(list.events[0].kind, EventType::Fsm);
    assert_eq!(list.events[0].flags.0, 3);
    assert_eq!(list.events[0].fname, Text::from("ev010"));
    assert!(
        EventList::new(&EventParam::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        })
        .is_err()
    );

    assert!(
        OmParamTable::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        }
        .to_table()
        .is_none()
    );
    assert!(
        StageLayout::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        }
        .to_records()
        .is_none()
    );
    assert!(
        StageInfo::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        }
        .to_info()
        .is_none()
    );
    assert!(
        FieldMapData::Unknown {
            version: 99,
            bytes: Rest(Vec::new()),
        }
        .to_points()
        .is_none()
    );
}
