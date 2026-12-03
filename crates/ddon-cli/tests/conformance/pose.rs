//! Poses: the player body's skeleton posed by every frame of a motion list whose limbs the
//! client solves by IK. Every limb's end that can reach its target lies on it, every weighted
//! joint keeps its segment's rest length, the feet of the standing motions keep their rest
//! height, and the solve gives the reference rows of `uModel::calcIk`.

use crate::support::{FamilyInfo, run_cli};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::{Joint, ModelFile};
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::pose::{self, Pose, PoseOptions, Reach, RootMode, Skeleton};
use ddon_client_fs::{ClientDirs, ClientFolder};
use rstest::rstest;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Poses add no class to the whole folder's checks.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// The player body's model under `rom`.
const BODY: &str = "Human/obj/pl/pl000000/model/pl000000_00.mod";
/// A motion list whose arms and legs are solved by IK, under `rom`.
const MOTIONS: &str = "npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt";
/// The effect file's path under a client's native folder.
const EFFECT: &str = "usershader/DDOShaderPackage.mfx";

/// The client folder, or `None` (reported `unavailable`) without it.
fn client() -> Option<ClientDirs> {
    match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => Some(dirs),
        ClientFolder::Unavailable(_) => {
            eprintln!("conformance: pose: unavailable (DDON_CLIENT_DIR names no folder)");
            None
        }
    }
}

/// The body's joints.
fn body(rom: &std::path::Path) -> Vec<Joint> {
    let bytes = std::fs::read(rom.join(BODY)).expect("the body reads");
    match ModelFile::read(&bytes, Layout::Pc).expect("the body is a model") {
        ModelFile::V210(model) => Some(model.joints),
        ModelFile::Unknown { .. } => None,
    }
    .expect("the body's model version has a layout")
}

/// The motion list.
fn motions(rom: &std::path::Path) -> Motions {
    let bytes = std::fs::read(rom.join(MOTIONS)).expect("the motion list reads");
    match MotionList::read(&bytes, Layout::Pc).expect("the motion list reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    }
    .expect("the motion list's version has a layout")
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|at| (a[at] - b[at]).powi(2)).sum::<f32>().sqrt()
}

fn length(a: [f32; 3]) -> f32 {
    distance(a, [0.0; 3])
}

/// A world transform's position.
fn position(pose: &Pose, index: usize) -> [f32; 3] {
    pose.worlds[index].w_axis.truncate().to_array()
}

/// Each joint's rest position in the model, its offsets summed up its parents.
fn rest_positions(joints: &[Joint]) -> Vec<[f32; 3]> {
    joints
        .iter()
        .map(|joint| {
            let mut at = joint.offset;
            let mut parent = usize::from(joint.parent);
            let mut steps = 0;
            while let Some(above) = joints.get(parent).filter(|_| steps < joints.len()) {
                (0..3).for_each(|axis| at[axis] += above.offset[axis]);
                parent = usize::from(above.parent);
                steps += 1;
            }
            at
        })
        .collect()
}

/// The joint indices the body's vertices weight, read from its glTF export.
fn weighted(rom: &std::path::Path, native: &std::path::Path) -> BTreeSet<usize> {
    let out = tempfile::tempdir().expect("a temporary folder");
    let document = out.path().join("body.glb");
    let model = rom.join(BODY);
    let effect = native.join(EFFECT);
    let text = |path: &PathBuf| path.to_string_lossy().into_owned();
    let (result, report) = run_cli(&[
        "model",
        "export",
        &text(&model),
        "--effect",
        &text(&effect),
        "--out",
        &text(&document),
    ]);
    eprintln!("conformance: pose: body export: {result:?}: {}", report.trim());
    let bytes = std::fs::read(&document).expect("the export writes the document");
    let gltf = gltf::Gltf::from_slice(&bytes).expect("the document validates");
    let blob = gltf.blob.as_deref();
    let data = |buffer: gltf::Buffer<'_>| match buffer.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    };
    let mut joints = BTreeSet::new();
    for mesh in gltf.document.meshes() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(data);
            let (Some(indices), Some(weights)) = (reader.read_joints(0), reader.read_weights(0))
            else {
                continue;
            };
            for (indices, weights) in indices.into_u16().zip(weights.into_f32()) {
                for (index, weight) in indices.into_iter().zip(weights) {
                    if weight != 0.0 {
                        joints.insert(usize::from(index));
                    }
                }
            }
        }
    }
    joints
}

#[test]
fn the_body_skeleton_holds_the_limbs() {
    let Some(ClientDirs { rom, .. }) = client() else {
        return;
    };
    let joints = body(&rom);
    let skeleton = Skeleton::new(&joints).expect("the skeleton is whole");
    let limbs = [6u8, 7, 8, 10, 11, 12, 14, 15, 16, 18, 19, 20];
    let missing: Vec<u8> = limbs
        .into_iter()
        .filter(|&no| skeleton.index(no).is_none())
        .collect();
    let rest = rest_positions(&joints);
    let height = |no: u8| skeleton.index(no).map(|index| rest[index][1]);
    eprintln!(
        "conformance: pose: {BODY}: {} joints, limb joints missing {missing:?}, rest heights: \
         16 {:?}, 20 {:?}",
        joints.len(),
        height(16),
        height(20)
    );
    for no in limbs {
        if let Some(index) = skeleton.index(no) {
            let joint = joints[index];
            eprintln!(
                "conformance: pose: joint {no}: index {index}, parent {}, offset {:?}",
                joint.parent, joint.offset
            );
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}

/// What every frame of every motion gave.
#[derive(Default)]
struct Tally {
    motions: usize,
    frames: usize,
    chain_frames: usize,
    /// The greatest distance of a reached end from its target.
    end_off: f32,
    /// The chain-frames out of reach, by motion and chain.
    out_of_reach: BTreeMap<(usize, u8), Vec<u32>>,
    /// The greatest distance of an out-of-reach limb's middle and end joints from the
    /// straight line to the target.
    straight_off: f32,
    /// The greatest change of a weighted joint's segment from its rest length, with where.
    segment_off: (f32, String),
    /// The least and the greatest height of joints 16 and 20 on each motion, by motion.
    feet: BTreeMap<usize, [(f32, f32); 2]>,
    /// Each chain's hinge in its root's space, by its root's number.
    hinges: BTreeMap<u8, [f32; 3]>,
    unmatched: BTreeSet<u8>,
}

impl Tally {
    fn add(&mut self, motion: usize, frame: u32, pose: &Pose, body: &Body<'_>) {
        self.frames += 1;
        self.unmatched.extend(&pose.unmatched);
        for chain in &pose.chains {
            self.chain_frames += 1;
            self.hinges.insert(chain.root_no, chain.hinge.to_array());
            let index = |step: u8| body.skeleton.index(chain.root_no + step).expect("chain joint");
            let (root, mid, end) = (index(0), index(1), index(2));
            let target = chain.target.to_array();
            match chain.reached {
                Reach::Reached => {
                    self.end_off = self.end_off.max(distance(position(pose, end), target));
                }
                Reach::OutOfReach => {
                    self.out_of_reach
                        .entry((motion, chain.root_no))
                        .or_default()
                        .push(frame);
                    let p0 = position(pose, root);
                    let toward = distance(target, p0);
                    let along = |l: f32| {
                        [0, 1, 2].map(|at| p0[at] + (target[at] - p0[at]) * l / toward)
                    };
                    let l1 = length(body.joints[mid].offset);
                    let l2 = length(body.joints[end].offset);
                    let mid_off = distance(position(pose, mid), along(l1));
                    let end_off = distance(position(pose, end), along(l1 + l2));
                    self.straight_off = self.straight_off.max(mid_off).max(end_off);
                }
            }
        }
        for &index in &body.weighted {
            let joint = body.joints[index];
            let parent = usize::from(joint.parent);
            if parent >= body.joints.len() {
                continue;
            }
            let rest = length(joint.offset);
            let now = distance(position(pose, index), position(pose, parent));
            let off = (now - rest).abs();
            if off > self.segment_off.0 {
                self.segment_off = (off, format!("motion {motion} frame {frame} joint {}", joint.no));
            }
        }
        if matches!(motion, 0 | 2 | 161 | 193) {
            let feet = self.feet.entry(motion).or_insert([(f32::MAX, f32::MIN); 2]);
            for (foot, no) in feet.iter_mut().zip([16u8, 20]) {
                let height = position(pose, body.skeleton.index(no).expect("foot"))[1];
                *foot = (foot.0.min(height), foot.1.max(height));
            }
        }
    }
}

/// The body: its joints, skeleton and weighted joints.
struct Body<'a> {
    joints: &'a [Joint],
    skeleton: &'a Skeleton,
    weighted: BTreeSet<usize>,
}

#[test]
#[ignore = "milestone: every frame of every motion of a motion list"]
fn every_frame_of_a_motion_list_holds_the_limbs() {
    let Some(ClientDirs { rom, native }) = client() else {
        return;
    };
    let joints = body(&rom);
    let skeleton = Skeleton::new(&joints).expect("the skeleton is whole");
    let body = Body {
        joints: &joints,
        skeleton: &skeleton,
        weighted: weighted(&rom, &native),
    };
    let unweighted: Vec<u8> = (0..joints.len())
        .filter(|index| !body.weighted.contains(index))
        .map(|index| joints[index].no)
        .collect();
    eprintln!(
        "conformance: pose: {} weighted joints; unweighted joint numbers {unweighted:?}",
        body.weighted.len()
    );
    let motions = motions(&rom);
    let mut tally = Tally::default();
    for index in 0..motions.motions.len() {
        let Some(motion) = motions.motion(index).expect("the motion reads") else {
            continue;
        };
        tally.motions += 1;
        for frame in 0..motion.frame_num {
            #[expect(clippy::cast_precision_loss, reason = "a frame number well under 2^24")]
            let at = frame as f32;
            let pose = pose::evaluate(&skeleton, &motion, at, &PoseOptions::default())
                .map_err(|error| format!("motion {index} frame {frame}: {error}"))
                .expect("the pose");
            tally.add(index, frame, &pose, &body);
        }
    }
    let rest = rest_positions(&joints);
    let rest_height = |no: u8| rest[skeleton.index(no).expect("foot")][1];
    eprintln!(
        "conformance: pose: {MOTIONS}: {} motions, {} frames, {} chain-frames; reached ends \
         within {} of their targets; out of reach {:?}, straight within {}; weighted segments \
         within {} of rest ({}); joint numbers without a joint {:?}; hinges {:?}",
        tally.motions,
        tally.frames,
        tally.chain_frames,
        tally.end_off,
        tally.out_of_reach,
        tally.straight_off,
        tally.segment_off.0,
        tally.segment_off.1,
        tally.unmatched,
        tally.hinges,
    );
    for (motion, feet) in &tally.feet {
        eprintln!(
            "conformance: pose: motion {motion}: joint 16 from {:+} to {:+}, joint 20 from {:+} \
             to {:+} against rest",
            feet[0].0 - rest_height(16),
            feet[0].1 - rest_height(16),
            feet[1].0 - rest_height(20),
            feet[1].1 - rest_height(20),
        );
    }
    assert!(tally.end_off <= 0.01, "{}", tally.end_off);
    assert!(tally.straight_off <= 0.01, "{}", tally.straight_off);
    assert_eq!(
        tally.out_of_reach.get(&(2, 10)).map(Vec::len),
        Some(3),
        "{:?}",
        tally.out_of_reach
    );
    assert!(tally.segment_off.0 <= 0.1, "{:?}", tally.segment_off);
    for motion in [0, 2] {
        let feet = tally.feet[&motion];
        for (foot, no) in feet.iter().zip([16u8, 20]) {
            let rest = rest_height(no);
            assert!(
                (foot.0 - rest).abs() <= 0.5 && (foot.1 - rest).abs() <= 0.5,
                "motion {motion} joint {no}: {foot:?} against {rest}"
            );
        }
    }
    let hinges = [(6, [0.0, 1.0, 0.0]), (10, [0.0, -1.0, 0.0]), (14, [1.0, 0.0, 0.0]), (18, [1.0, 0.0, 0.0])];
    for (no, hinge) in hinges {
        let found = tally.hinges.get(&no).copied().expect("the chain is solved");
        assert!(distance(found, hinge) < 1e-6, "chain {no}: {found:?}");
    }
}

/// The angle between two rotations in degrees, each normalised: `|q − ±r| = 2 sin(θ / 4)`.
fn degrees(q: [f64; 4], r: [f64; 4]) -> f64 {
    let unit = |q: [f64; 4]| {
        let length = q.iter().map(|c| c * c).sum::<f64>().sqrt();
        q.map(|c| c / length)
    };
    let (q, r) = (unit(q), unit(r));
    let chord = |sign: f64| (0..4).map(|at| (q[at] - sign * r[at]).powi(2)).sum::<f64>().sqrt();
    let chord = chord(1.0).min(chord(-1.0));
    (4.0 * (chord / 2.0).min(1.0).asin()).to_degrees()
}

/// `uModel::calcIk`'s solve on a motion's frame: its chain's middle joint's position and its
/// root's world rotation, with the model in place. The rows reached are the solve's reference
/// values; the row out of reach is the limb pointing at its target straight.
#[rstest]
#[case::m0_first_6(0, 0, 6, [-22.848309, 119.141369, -7.021095], [0.113737, 0.08654, 0.629368, 0.763853], Reach::Reached)]
#[case::m0_first_10(0, 0, 10, [22.372227, 119.605948, -4.416676], [0.094641, -0.134755, -0.626566, 0.761774], Reach::Reached)]
#[case::m0_first_14(0, 0, 14, [-10.347531, 53.590688, -0.778859], [-0.010431, -0.067263, -0.014704, 0.997572], Reach::Reached)]
#[case::m0_first_18(0, 0, 18, [10.378746, 53.600004, -0.851179], [-0.010484, 0.07137, 0.014904, 0.997283], Reach::Reached)]
#[case::m0_middle_6(0, 43, 6, [-23.224137, 120.414665, -9.193181], [0.107819, 0.040464, 0.618929, 0.776958], Reach::Reached)]
#[case::m0_middle_10(0, 43, 10, [23.582795, 120.410915, -7.486438], [0.08109, -0.069764, -0.624009, 0.774061], Reach::Reached)]
#[case::m0_middle_14(0, 43, 14, [-10.209683, 53.566087, -0.61528], [-0.017628, -0.064117, -0.01654, 0.99765], Reach::Reached)]
#[case::m0_middle_18(0, 43, 18, [10.634966, 53.564652, -0.593401], [-0.019189, 0.073061, 0.013336, 0.997054], Reach::Reached)]
#[case::m0_last_6(0, 85, 6, [-22.83387, 119.143564, -7.029328], [0.113147, 0.086339, 0.629257, 0.764055], Reach::Reached)]
#[case::m0_last_10(0, 85, 10, [22.372694, 119.586437, -4.371293], [0.094741, -0.135526, -0.626755, 0.761469], Reach::Reached)]
#[case::m0_last_14(0, 85, 14, [-10.354752, 53.583442, -0.726604], [-0.011029, -0.06726, -0.014746, 0.997566], Reach::Reached)]
#[case::m0_last_18(0, 85, 18, [10.386282, 53.592766, -0.799096], [-0.01108, 0.071352, 0.014947, 0.997278], Reach::Reached)]
#[case::m2_first_6(2, 0, 6, [-45.616385, 125.506053, -14.50031], [-0.573528, -0.083967, -0.397622, -0.711275], Reach::Reached)]
#[case::m2_first_10(2, 0, 10, [14.283442, 119.735576, -7.30886], [0.191756, -0.16249, -0.581431, 0.773799], Reach::Reached)]
#[case::m2_first_14(2, 0, 14, [-14.709448, 53.467374, -1.260051], [-0.015825, -0.075826, 0.034152, 0.99641], Reach::Reached)]
#[case::m2_first_18(2, 0, 18, [8.69553, 53.334786, 0.257939], [-0.046318, 0.115995, 0.090218, 0.988059], Reach::Reached)]
#[case::m2_middle_6(2, 63, 6, [-45.772262, 125.598306, -14.261639], [-0.574852, -0.086521, -0.396468, -0.710543], Reach::Reached)]
#[case::m2_middle_10(2, 63, 10, [13.62163, 119.728594, -6.207983], [0.17114, -0.178144, -0.585037, 0.772469], Reach::Reached)]
#[case::m2_middle_14(2, 63, 14, [-14.73086, 53.49574, -1.501045], [-0.011939, -0.067616, 0.036249, 0.996981], Reach::Reached)]
#[case::m2_middle_18(2, 63, 18, [8.467358, 53.271978, 0.464527], [-0.046814, 0.101059, 0.090944, 0.989608], Reach::Reached)]
#[case::m2_last_6(2, 126, 6, [-45.613868, 125.507326, -14.506019], [-0.573513, -0.083873, -0.397683, -0.711264], Reach::Reached)]
#[case::m2_last_10(2, 126, 10, [14.285102, 119.736151, -7.303376], [0.191867, -0.162531, -0.581414, 0.773776], Reach::Reached)]
#[case::m2_last_14(2, 126, 14, [-14.709301, 53.462703, -1.223754], [-0.01628, -0.075566, 0.0341, 0.996425], Reach::Reached)]
#[case::m2_last_18(2, 126, 18, [8.697671, 53.337547, 0.240903], [-0.046167, 0.116226, 0.09016, 0.988044], Reach::Reached)]
#[case::m161_first_6(161, 0, 6, [-4.437642, 115.370113, -25.993269], [-0.236131, -0.567084, 0.515378, 0.597531], Reach::Reached)]
#[case::m161_first_10(161, 0, 10, [4.825087, 114.419351, 31.340604], [0.266781, -0.552055, -0.41751, 0.670633], Reach::Reached)]
#[case::m161_first_14(161, 0, 14, [-22.28067, 48.930708, -16.364562], [-0.023167, -0.487275, -0.227772, 0.842702], Reach::Reached)]
#[case::m161_first_18(161, 0, 18, [-5.750552, 50.267374, 30.010367], [-0.265078, -0.496734, 0.052264, 0.824777], Reach::Reached)]
#[case::m161_middle_6(161, 60, 6, [-11.950051, 140.035581, 46.837352], [0.401842, -0.613388, -0.267479, -0.625087], Reach::Reached)]
#[case::m161_middle_10(161, 60, 10, [10.14153, 122.927212, -24.31923], [0.005714, 0.569887, -0.448409, 0.688568], Reach::Reached)]
#[case::m161_middle_14(161, 60, 14, [-19.401383, 43.459731, -6.955178], [0.059558, -0.090726, -0.137544, 0.984532], Reach::Reached)]
#[case::m161_middle_18(161, 60, 18, [13.969862, 54.230358, 24.218315], [-0.348876, 0.019714, 0.046312, 0.935816], Reach::Reached)]
#[case::m161_last_6(161, 119, 6, [-4.437642, 115.370113, -25.993269], [-0.236131, -0.567084, 0.515378, 0.597531], Reach::Reached)]
#[case::m161_last_10(161, 119, 10, [4.825087, 114.419351, 31.340604], [0.266781, -0.552055, -0.41751, 0.670633], Reach::Reached)]
#[case::m161_last_14(161, 119, 14, [-22.28067, 48.930708, -16.364562], [-0.023167, -0.487275, -0.227772, 0.842702], Reach::Reached)]
#[case::m161_last_18(161, 119, 18, [-5.750552, 50.267374, 30.010367], [-0.265078, -0.496734, 0.052264, 0.824777], Reach::Reached)]
#[case::m193_first_6(193, 0, 6, [-23.567799, 119.643644, -8.925389], [0.013034, -0.155637, 0.602596, 0.782615], Reach::Reached)]
#[case::m193_first_10(193, 0, 10, [25.134886, 121.094845, -2.998187], [0.131666, 0.081821, -0.579186, 0.800321], Reach::Reached)]
#[case::m193_first_14(193, 0, 14, [-15.222704, 52.147317, 1.325883], [-0.044865, -0.174388, -0.068791, 0.981246], Reach::Reached)]
#[case::m193_first_18(193, 0, 18, [13.661173, 53.350522, 11.720466], [-0.116649, 0.017908, 0.049802, 0.991762], Reach::Reached)]
#[case::m193_middle_6(193, 211, 6, [-35.038476, 119.653815, 12.597133], [-0.37782, -0.085565, 0.448276, 0.805592], Reach::Reached)]
#[case::m193_middle_10(193, 211, 10, [24.533399, 123.733134, -0.585069], [0.017834, 0.270955, -0.459484, 0.845659], Reach::Reached)]
#[case::m193_middle_14(193, 211, 14, [-15.3024, 49.898257, 8.577315], [-0.127978, -0.133431, -0.062357, 0.98078], Reach::Reached)]
#[case::m193_middle_18(193, 211, 18, [14.676148, 54.834468, 23.159798], [-0.255825, -0.015501, 0.067411, 0.964245], Reach::Reached)]
#[case::m193_last_6(193, 421, 6, [-34.82949, 4.89713, 48.416164], [0.077208, 0.165662, 0.149293, 0.971754], Reach::Reached)]
#[case::m193_last_10(193, 421, 10, [37.047727, 4.795314, 58.270299], [0.030461, -0.377117, -0.150288, 0.913383], Reach::Reached)]
#[case::m193_last_14(193, 421, 14, [-52.226707, 3.17331, -24.675255], [0.116453, -0.124013, -0.610258, 0.773722], Reach::Reached)]
#[case::m193_last_18(193, 421, 18, [5.17731, 2.6592, -58.440728], [0.612481, 0.256251, 0.223981, 0.713467], Reach::Reached)]
#[case::m2_out_of_reach_10(2, 51, 10, [12.422508, 119.996178, -4.463812], [0.149376, -0.210033, -0.591544, 0.763969], Reach::OutOfReach)]
fn a_limb_solves_as_the_client_solves_it(
    #[case] motion: usize,
    #[case] frame: u32,
    #[case] chain: u8,
    #[case] mid_pos: [f64; 3],
    #[case] root_rot: [f64; 4],
    #[case] reach: Reach,
) {
    let Some(ClientDirs { rom, .. }) = client() else {
        return;
    };
    let joints = body(&rom);
    let skeleton = Skeleton::new(&joints).expect("the skeleton is whole");
    let motions = motions(&rom);
    let motion = motions.motion(motion).expect("reads").expect("the motion");
    let options = PoseOptions {
        root: RootMode::InPlace,
        ..PoseOptions::default()
    };
    #[expect(clippy::cast_precision_loss, reason = "a frame number well under 2^24")]
    let pose = pose::evaluate(&skeleton, &motion, frame as f32, &options).expect("the pose");
    let solved = pose.chains.iter().find(|solved| solved.root_no == chain);
    assert_eq!(solved.map(|solved| solved.reached), Some(reach));
    let index = |no: u8| skeleton.index(no).expect("chain joint");
    let found = position(&pose, index(chain + 1)).map(f64::from);
    let rotation = pose.worlds[index(chain)]
        .to_scale_rotation_translation()
        .1
        .to_array()
        .map(f64::from);
    let off: f64 = (0..3).map(|at| (found[at] - mid_pos[at]).powi(2)).sum::<f64>().sqrt();
    let angle = degrees(rotation, root_rot);
    assert!(off <= 0.001 && angle <= 0.01, "{found:?} {rotation:?}: {off} cm, {angle} degrees");
}
