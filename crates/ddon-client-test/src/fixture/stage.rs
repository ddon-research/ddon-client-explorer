//! A synthetic client of one stage: a stage list and its names, a
//! stage archive whose stage info names a scheduler of two scenery models (one absent) and,
//! where asked, a scroll collision mesh; a layout archive beside it whose layout places an
//! object with a model at two places, an object with none, an object with no record and a
//! non-player character; and the object parameter table.

use crate::fixture::collision::{PartSpec, sbc};
use crate::fixture::model::{effect, element, extra, model};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::stage_layout::set_info::{Coord, Npc, Om};
use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout};
use ddon_client::stage_list::{self, StageList, Stages};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Layout, Text};

/// The scroll collision mesh's path.
pub const COLLISION: &str = "scr\\st0007\\col\\st0007_h00";

/// Whether the stage info names a collision mesh.
#[derive(Clone, Copy, Debug)]
pub enum Collision {
    /// None.
    None,
    /// `mprScrSbc[0]` names [`COLLISION`].
    Scroll,
}

/// A place a layout record puts an object at: its name, `mPosition`, `mAngle` (radians) and
/// `mScale`.
pub struct Place {
    /// `mName`.
    pub name: &'static str,
    /// `mPosition`.
    pub position: [f32; 3],
    /// `mAngle`, in radians.
    pub angle: [f32; 3],
    /// `mScale`.
    pub scale: [f32; 3],
}

/// The two places unit 1 is drawn at: records 10 and 14.
pub const PLACES: [Place; 2] = [
    Place {
        name: "turned",
        position: [100.0, 0.0, 0.0],
        angle: [0.0, std::f32::consts::FRAC_PI_2, 0.0],
        scale: [1.0; 3],
    },
    Place {
        name: "tilted",
        position: [0.0, 0.0, 50.0],
        angle: [
            std::f32::consts::FRAC_PI_2,
            0.0,
            std::f32::consts::FRAC_PI_2,
        ],
        scale: [2.0; 3],
    },
];

/// A collision mesh of one part of one triangle.
fn collision_mesh() -> Vec<u8> {
    sbc(&[PartSpec {
        vertices: 3,
        triangles: &[([0, 1, 2], 0, 0)],
    }])
}

/// The model class's type id.
pub const MODEL: u32 = 0x58a1_5856;
/// The stage's name in the stage names.
pub const STAGE_NAME: &str = "The Test Stage";
/// The stage's number in the stage list.
pub const STAGE: u32 = 7;
/// The scenery model's path.
pub const SCENERY: &str = "scr\\md01";
/// The placed object's model's path.
pub const OBJECT_MODEL: &str = "obj\\om\\om000001\\model\\om000001";

/// The type id of the class `name`.
pub fn class(name: &str) -> u32 {
    ddon_client::dti::type_id_of_class(name).expect("a class the DTI table holds")
}

/// A resource archive of `entries`, each a path, a class and its content.
fn archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes")
}

/// A version 81 stage info of stage [`STAGE`] whose `mprModel` names the scheduler `scheduler`,
/// whose `mprScrSbc[0]` names `collision` where there is one, and whose other members name
/// nothing, written member by member in the load's order.
fn stage_info(scheduler: &str, collision: Collision) -> Vec<u8> {
    let mut bytes = Vec::new();
    let none = |bytes: &mut Vec<u8>, count: usize| bytes.extend(std::iter::repeat_n(0u8, count));
    bytes.extend(b"sti\0");
    bytes.extend(81u32.to_le_bytes());
    bytes.extend(i32::try_from(STAGE).expect("fits").to_le_bytes());
    bytes.extend(b"rScheduler\0");
    bytes.extend(scheduler.as_bytes());
    bytes.push(0);
    // mprFilter.
    none(&mut bytes, 1);
    // Three pairs of collision meshes, `mprScrSbc[0]` first.
    match collision {
        Collision::None => none(&mut bytes, 6),
        Collision::Scroll => {
            bytes.extend(b"rCollision\0");
            bytes.extend(COLLISION.as_bytes());
            bytes.push(0);
            none(&mut bytes, 5);
        }
    }
    // The navigation mesh, way points, occluder, start positions and the two camera lists.
    none(&mut bytes, 6);
    // mPos, mAng, mSceLoadFlag, mFlag.
    none(&mut bytes, 12 + 4 + 4 + 4);
    // Four weather files, the light scheduler, the effect provider.
    none(&mut bytes, 6);
    // The effect provider's three indices.
    none(&mut bytes, 12);
    // Four zones, the indoor zones.
    none(&mut bytes, 4 + 2);
    // The two change frames, the sky light group.
    none(&mut bytes, 12);
    // Three unit control zones, the status zone, three sound zones.
    none(&mut bytes, 3 + 1 + 3);
    // mEqLength.
    none(&mut bytes, 16);
    // The sound information, the effect and lantern schedulers.
    none(&mut bytes, 3);
    // mIsCraftStage, the location list.
    none(&mut bytes, 1 + 1);
    // The grass's three values, mPerformanceFlag, mAnotherMapName.
    none(&mut bytes, 12 + 2 + 1);
    bytes
}

/// A PC scheduler whose two units `md01` and `md02` each have an `mpModel` of one key naming
/// the model of their name.
fn scheduler() -> Vec<u8> {
    let names = b"Root\0md01\0mpModel\0md02\0";
    let mut meta = names.to_vec();
    let mut values = Vec::new();
    for path in [SCENERY, "scr\\md02"] {
        let at = u32::try_from(meta.len()).expect("fits");
        meta.extend(MODEL.to_le_bytes());
        meta.extend(path.as_bytes());
        meta.push(0);
        values.extend(at.to_le_bytes());
    }
    // The values at 0 and 4, the meta data at 16.
    let mut data = values;
    data.resize(16, 0);
    data.extend(meta);
    let tracks: [(u8, u32, u32, u32, Option<u32>); 5] = [
        (1, 0, 0, 0, None),
        (2, 0, 5, 0x1ed5_2eb1, None),
        (13, 1, 10, 0, Some(0)),
        (2, 0, 18, 0x1ed5_2eb1, None),
        (13, 3, 10, 0, Some(4)),
    ];
    let start = 0x18 + 0x20 * 5;
    let mut bytes = Vec::new();
    bytes.extend(0x004c_4453_u32.to_le_bytes());
    bytes.extend(22u16.to_le_bytes());
    bytes.extend(5u16.to_le_bytes());
    for word in [0u32, 100, 0, start + 16] {
        bytes.extend(word.to_le_bytes());
    }
    for (track_type, parent, name, prop_index, value) in tracks {
        let keys = u32::from(value.is_some());
        let words = [
            u32::from(track_type) | keys << 16,
            parent,
            name,
            prop_index,
            0,
            0,
            0,
            value.map_or(0, |value| start + value),
        ];
        for word in words {
            bytes.extend(word.to_le_bytes());
        }
    }
    bytes.extend(data);
    bytes
}

/// A layout of an object of unit 1 (whose record names a model) at [`PLACES`]' two places, of
/// unit 2 (whose record names none), of unit 3 (with no record) and a non-player character.
fn layout() -> Vec<u8> {
    let om = |unit_id: i32, place: &Place| {
        let floats = |values: [f32; 3]| Array(values.map(F32));
        Info::Om(Om {
            coord: Coord {
                name: Text::from(place.name),
                unit_id,
                position: floats(place.position),
                angle: floats(place.angle),
                scale: floats(place.scale),
                ..Coord::default()
            },
            ..Om::default()
        })
    };
    let [first, second] = &PLACES;
    let unplaced = Place {
        name: "",
        position: [0.0; 3],
        angle: [0.0; 3],
        scale: [1.0; 3],
    };
    let records = vec![
        SetInfo {
            id: 10,
            info: om(1, first),
        },
        SetInfo {
            id: 11,
            info: om(2, &unplaced),
        },
        SetInfo {
            id: 12,
            info: om(3, &unplaced),
        },
        SetInfo {
            id: 13,
            info: Info::Npc(Npc::default()),
        },
        SetInfo {
            id: 14,
            info: om(1, second),
        },
    ];
    // One `cSetInfoNpc` (slot 1) and four `cSetInfoOm` (slot 3), each reserved.
    let mut need_nums = [0; NEED_NUMS];
    need_nums[1] = 1;
    need_nums[3] = 4;
    StageLayout::V117(SetInfos { need_nums, records })
        .write(Layout::Pc)
        .expect("the layout writes")
}

/// An object parameter table of unit 1, whose model is [`OBJECT_MODEL`], and unit 2, with no
/// model: each record 351 bytes, `mOmID` then `mrModel` first.
fn om_params() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(b"TBL\0");
    bytes.extend(56u16.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(2u32.to_le_bytes());
    for (om_id, model) in [
        (1i32, ResPathId::of(MODEL, OBJECT_MODEL.as_bytes())),
        (2, ResPathId(0)),
    ] {
        let mut record = vec![0u8; 351];
        record[..4].copy_from_slice(&om_id.to_le_bytes());
        record[4..12].copy_from_slice(&model.0.to_le_bytes());
        bytes.extend(record);
    }
    bytes
}

/// The synthetic stage client's files: each archive by its path under `rom`, and each loose
/// file by its path under the native folder, `/` between folders.
pub struct StageFiles {
    /// The archives.
    pub archives: Vec<(&'static str, Vec<u8>)>,
    /// The loose files: the effect file.
    pub loose: Vec<(&'static str, Vec<u8>)>,
}

/// The synthetic stage client's files, its stage info naming `collision`.
pub fn files(collision: Collision) -> StageFiles {
    let list = StageList::V34(Stages {
        stages: List(vec![stage_list::Info {
            stage_no: STAGE,
            message_id: 1,
            ..stage_list::Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("the stage list writes");
    let names = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("stage_list"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("First"), Text::from(STAGE_NAME)],
    })
    .write(Layout::Pc)
    .expect("the stage names write");
    let extra = extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    );
    let model = ModelFile::V210(model(&extra, 0))
        .write(Layout::Pc)
        .expect("the model writes");
    // The fixture's texture object holds a constant buffer's body: written as one.
    let mut effect = effect(&extra);
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let shader = Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    let base = archive(&[
        ("scr\\stage_list", class("rStageList"), list),
        ("obj\\om\\pmparam", class("rOmParam"), om_params()),
    ]);
    let messages = archive(&[(
        "ui\\00_message\\common\\stage_list",
        class("rGUIMessage"),
        names,
    )]);
    let stage = archive(&[
        (
            "scr\\st0007\\etc\\st0007",
            class("rStageInfo"),
            stage_info("scr\\sdl\\m00", collision),
        ),
        ("scr\\sdl\\m00", class("rScheduler"), scheduler()),
        (SCENERY, MODEL, model.clone()),
        (COLLISION, class("rCollision"), collision_mesh()),
    ]);
    let lot = archive(&[("scr\\st0007\\etc\\st0007_s00", class("rLayout"), layout())]);
    let om = archive(&[(OBJECT_MODEL, MODEL, model)]);
    StageFiles {
        archives: vec![
            ("base.arc", base),
            ("ui/gui_cmn.arc", messages),
            ("stage/st0007/st0007.arc", stage),
            ("stage/st0007/lot/st0007_00.arc", lot),
            ("om/om000001.arc", om),
        ],
        loose: vec![("usershader/DDOShaderPackage.mfx", shader)],
    }
}
