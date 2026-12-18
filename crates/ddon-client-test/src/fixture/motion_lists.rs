//! What the motion tests build their lists and documents from: a synthetic PC motion list of
//! given tracks, a leg's model document, and the export and import of both.

use ddon_client::Layout;
use ddon_client::motion_list::codec::{self, ParamEx, TrackType};
use ddon_export::gltf_builder::BufferError;
use ddon_export::motion::{
    Container, ExportOptions, Exported, ImportSource, Imported, ListSource, ModelDocument,
    RigSource, RootChoice, export, import,
};
use glam::Quat;
use gltf::json::{Index, Node, Root, Scene, Skin};

/// One track: its `MOTION_PARAM` header bytes, value, range and bottom, and keys.
#[derive(Clone, Debug)]
pub struct TrackSpec {
    /// The track's buffer type.
    pub kind: u8,
    /// What the track drives (rotation, translation, scale).
    pub usage: u8,
    /// The joint's type.
    pub jnt_type: u8,
    /// The joint's number.
    pub jnt_no: u8,
    /// The track's value with no key.
    pub value: [f32; 4],
    /// The range and bottom the keys are quantized in, for a quantized type.
    pub ex: Option<ParamEx>,
    /// The keys' bytes.
    pub keys: Vec<u8>,
}

/// One motion: its frame count, `info` (`attr:16 kf_num:5 seq_num:3 duplicate:3`) and tracks.
#[derive(Clone, Debug)]
pub struct MotionSpec {
    /// The motion's frame count.
    pub frame_num: u32,
    /// The motion's `info` word.
    pub info: u32,
    /// The motion's tracks.
    pub tracks: Vec<TrackSpec>,
}

/// `value` as a `u32`, for a count the tests keep small.
pub fn small(value: usize) -> u32 {
    u32::try_from(value).expect("a small value")
}

/// The little-endian bytes of four floats.
pub fn floats(values: [f32; 4]) -> impl Iterator<Item = u8> {
    values.into_iter().flat_map(f32::to_le_bytes)
}

/// A PC motion list whose table entry `k` is `table[k]`'s motion, `None` for a null entry,
/// laid out as the game's are: each motion's `MOTION_INFO` from a multiple of 16, its
/// `MOTION_PARAM`s straight after, their `MOTION_PARAM_EX` records each from a multiple of 16 and
/// each track's keys from a multiple of 4, every offset from the file's start.
pub fn lmt(specs: &[MotionSpec], table: &[Option<usize>]) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend(*b"LMT\0");
    file.extend(67u16.to_le_bytes());
    file.extend(
        u16::try_from(table.len())
            .expect("a short table")
            .to_le_bytes(),
    );
    file.resize(8 + 4 * table.len(), 0);
    let mut at = Vec::new();
    for spec in specs {
        file.resize(file.len().next_multiple_of(16), 0);
        at.push(file.len());
        let params = file.len() + 0x3c;
        let mut cursor = params + 0x24 * spec.tracks.len();
        let mut ex_at = Vec::new();
        for track in &spec.tracks {
            ex_at.push(track.ex.map(|_| {
                cursor = cursor.next_multiple_of(16);
                cursor += 0x20;
                cursor - 0x20
            }));
        }
        let mut key_at = Vec::new();
        for track in &spec.tracks {
            cursor = cursor.next_multiple_of(4);
            key_at.push(cursor);
            cursor += track.keys.len();
        }
        file.extend(small(params).to_le_bytes());
        file.extend(small(spec.tracks.len()).to_le_bytes());
        file.extend(spec.frame_num.to_le_bytes());
        file.extend((-1i32).to_le_bytes());
        file.extend(floats([0.0; 4]));
        file.extend(floats([0.0, 0.0, 0.0, 1.0]));
        file.extend(spec.info.to_le_bytes());
        file.extend([0; 8]);
        for (track, (&key, ex)) in spec.tracks.iter().zip(key_at.iter().zip(&ex_at)) {
            file.extend([track.kind, track.usage, track.jnt_type, track.jnt_no]);
            file.extend(1.0f32.to_le_bytes());
            file.extend(small(track.keys.len()).to_le_bytes());
            file.extend(small(key).to_le_bytes());
            file.extend(floats(track.value));
            file.extend(ex.map_or(0, small).to_le_bytes());
        }
        for (track, ex) in spec.tracks.iter().zip(&ex_at) {
            if let (Some(values), Some(ex)) = (track.ex, ex) {
                file.resize(*ex, 0);
                file.extend(floats(values.range));
                file.extend(floats(values.bottom));
            }
        }
        for (track, &key) in spec.tracks.iter().zip(&key_at) {
            file.resize(key, 0);
            file.extend(&track.keys);
        }
    }
    for (slot, entry) in table.iter().enumerate() {
        let offset = entry
            .and_then(|index| at.get(index).copied())
            .map_or(0, small);
        file[8 + 4 * slot..12 + 4 * slot].copy_from_slice(&offset.to_le_bytes());
    }
    file
}

/// A keyed track of `kind` and `usage` on joint `no`, `(value, frames)` each key, with `ex`.
pub fn keyed(
    kind: TrackType,
    usage: u8,
    no: u8,
    ex: Option<ParamEx>,
    keys: &[([f32; 4], u32)],
) -> TrackSpec {
    TrackSpec {
        kind: kind.code(),
        usage,
        jnt_type: 0,
        jnt_no: no,
        value: [0.0; 4],
        ex,
        keys: keys
            .iter()
            .flat_map(|&(value, frames)| {
                codec::encode(kind, value, frames, ex.as_ref()).expect("encodes")
            })
            .collect(),
    }
}

/// A constant track of `usage` on joint `no`.
pub fn constant(usage: u8, jnt_type: u8, no: u8, value: [f32; 4]) -> TrackSpec {
    let kind = if usage == 0 || usage == 3 {
        TrackType::Quaternion3Const
    } else {
        TrackType::Vector3Const
    };
    TrackSpec {
        kind: kind.code(),
        usage,
        jnt_type,
        jnt_no: no,
        value,
        ex: None,
        keys: Vec::new(),
    }
}

/// A rotation about x by `angle` radians.
pub fn about_x(angle: f32) -> [f32; 4] {
    Quat::from_rotation_x(angle).to_array()
}

/// The range and bottom of a `T_QUATKEY_48` track that turns about x up to 0.5 radians.
const TURN: ParamEx = ParamEx {
    range: [0.3, 0.0, 0.0, 0.05],
    bottom: [0.0, 0.0, 0.0, 0.95],
};

/// The hip (joint 0) turning about x over 5 frames, keyed at 0 and 4.
pub fn turning() -> TrackSpec {
    keyed(
        TrackType::QuatKey48,
        0,
        0,
        Some(TURN),
        &[(about_x(0.0), 4), (about_x(0.4), 0)],
    )
}

/// The hip's height over 5 frames.
pub fn bobbing() -> TrackSpec {
    keyed(
        TrackType::LinearKey,
        1,
        0,
        None,
        &[([0.0, 100.0, 0.0, 0.0], 4), ([0.0, 98.0, 0.0, 0.0], 0)],
    )
}

/// The root's travel: forward by 10 over 5 frames, and its rotation.
pub fn travelling() -> Vec<TrackSpec> {
    vec![
        keyed(
            TrackType::LinearKey,
            4,
            255,
            None,
            &[([0.0, 0.0, 0.0, 0.0], 4), ([0.0, 0.0, 10.0, 0.0], 0)],
        ),
        constant(3, 0, 255, [0.0, 0.0, 0.0, 1.0]),
    ]
}

/// The leg's limb: the thigh (14) naming joint type 23, the foot's (16) target and rotation.
pub fn limb() -> Vec<TrackSpec> {
    vec![
        constant(0, 23, 14, [0.0, 0.0, 0.0, 1.0]),
        keyed(
            TrackType::LinearKey,
            1,
            16,
            None,
            &[([-9.0, 27.0, 5.0, 0.0], 4), ([-9.0, 30.0, 8.0, 0.0], 0)],
        ),
        constant(0, 0, 16, [0.0, 0.0, 0.0, 1.0]),
    ]
}

/// A motion of five frames over `tracks`.
pub fn motion(tracks: Vec<TrackSpec>) -> MotionSpec {
    MotionSpec {
        frame_num: 5,
        info: 0,
        tracks,
    }
}

/// A leg's model document as `model export` writes it: the hip (0) at 100 above the origin,
/// the thigh (14), the knee (15) and the foot (16), each node's matrix its offset, one skin.
pub fn leg_document(hip_matrix: Option<[f32; 16]>) -> Vec<u8> {
    let joints: [(u8, Option<u32>, [f32; 3]); 4] = [
        (0, None, [0.0, 100.0, 0.0]),
        (14, Some(0), [-9.0, -13.0, 0.0]),
        (15, Some(1), [0.0, -44.0, 0.0]),
        (16, Some(2), [0.0, -44.0, 0.0]),
    ];
    let mut root = Root::default();
    for (index, (no, parent, offset)) in joints.iter().enumerate() {
        let mut matrix = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, offset[0], offset[1],
            offset[2], 1.0,
        ];
        if index == 0
            && let Some(hip) = hip_matrix
        {
            matrix = hip;
        }
        let extras = serde_json::json!({
            "no": no, "parent": parent.unwrap_or(255), "symmetry": no,
            "radius": 1.0, "length": 1.0, "offset": offset,
        });
        root.push(Node {
            matrix: Some(matrix),
            name: Some(format!("joint_{index}")),
            extras: Some(
                serde_json::value::RawValue::from_string(extras.to_string()).expect("JSON"),
            ),
            ..Node::default()
        });
    }
    for (index, (_, parent, _)) in joints.iter().enumerate() {
        if let Some(parent) = parent {
            let child = Index::new(u32::try_from(index).expect("small"));
            root.nodes[usize::try_from(*parent).expect("small")]
                .children
                .get_or_insert_with(Vec::new)
                .push(child);
        }
    }
    root.push(Skin {
        extensions: None,
        extras: None,
        inverse_bind_matrices: None,
        joints: (0..4).map(Index::new).collect(),
        name: None,
        skeleton: None,
    });
    let scene = root.push(Scene {
        extensions: None,
        extras: None,
        name: None,
        nodes: vec![Index::new(0)],
    });
    root.scene = Some(scene);
    root.to_vec().expect("the document writes")
}

/// The rig a test exports on.
#[derive(Clone, Copy, Debug)]
pub enum On {
    /// The leg's model document ([`leg_document`]).
    Leg,
    /// No model: the export's own rig.
    NoModel,
}

/// `lists` exported on `on`, `root` as the root choice, as a GLB file.
pub fn exported(lists: &[(&str, &[u8])], on: On, root: RootChoice) -> Result<Exported, String> {
    let document = leg_document(None);
    let no_buffer = |uri: &str| Err(BufferError::Missing(format!("no {uri}")));
    let rig = match on {
        On::Leg => RigSource::Model(ModelDocument {
            document: &document,
            buffer: &no_buffer,
        }),
        On::NoModel => RigSource::None,
    };
    let sources: Vec<ListSource<'_>> = lists
        .iter()
        .map(|(name, bytes)| ListSource {
            path: format!("{name}.lmt"),
            name: (*name).to_owned(),
            bytes,
        })
        .collect();
    let options = ExportOptions {
        motions: None,
        root,
        layout: Layout::Pc,
        container: Container::Glb,
        name: "out".to_owned(),
        uri_prefix: String::new(),
    };
    export(&sources, &rig, &options).map_err(|error| error.to_string())
}

/// The lists of `document` and `exported`'s sidecar.
pub fn imported(document: &[u8], exported: &Exported) -> Imported {
    let no_buffer = |uri: &str| Err(BufferError::Missing(format!("no {uri}")));
    import(&ImportSource {
        document,
        buffer: &no_buffer,
        sidecar: &exported.sidecar,
    })
    .expect("the lists import")
}
