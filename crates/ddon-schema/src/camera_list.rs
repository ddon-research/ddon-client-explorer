//! rCameraList (`.lcm`): an event's camera cuts, each a camera's eye, the point it looks at,
//! the rotation of its up vector and its field of view over the cut's frames.
//!
//! `rCameraList::load` (its types in `rCameraList.h` and `nMotion.h`) reads the whole file as
//! one block, `mpHdr`, checks `magic` (`LCM\0`) and `version` (`DATA_VERSION`, 5), and adds the
//! block's address to each `pcamera` entry that is not 0 and, in each `CAMERA_INFO`, to every
//! `pparam` and `pparamex` that is not 0. `CAMERA_LIST_HDR` is `magic`, `version`,
//! `camera_num` and `camera_num` `pcamera` offsets, 4 bytes each on the PC.
//!
//! `CAMERA_INFO`, 0xac bytes on the PC: `userdata` (`s32[8]`) at 0, `frame_num` at 0x20,
//! `fovtype` at 0x24, `aspect` (f32) at 0x28, then the `nMotion::MOTION_PARAM`s `mot_pos` at
//! 0x2c, `mot_target` at 0x50 and `mot_quat` at 0x74 ([`crate::motion_list::param`]) and the
//! `nMotion::CURVE_PARAM` `mot_fov` at 0x98 ([`crate::motion_list::curve`]).
//!
//! The model holds each camera with its slot in `pcamera`, its tracks' keys as values. A file
//! is laid out so, and its writer lays it out the same way: the records after the `pcamera`
//! table in their slots' order; then, each at the next multiple of 16, every camera's
//! `MOTION_PARAM_EX`s (`mot_pos`, `mot_target`, `mot_quat`), then every camera's keys
//! (`mot_pos`, `mot_target`, `mot_quat`, `mot_fov`), zeros between them; the file ends with the
//! last of them. A reader refuses a file laid out otherwise, naming the first byte that
//! differs.
//!
//! The PS4 layout is the PC image widened by `crate::pc32`'s rCameraList rules (the
//! `pcamera` entries and the records' offsets to 8 bytes, a `padding` member after `aspect` and
//! after each `param_size`, what follows the records at the next multiple of 16), and a PS4 file
//! is read through the PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, ReadContext, Rest, position, refused, resource};
use crate::motion_list::curve::{CURVE_PARAM_SIZE, Curve};
use crate::motion_list::param::{Image, MOTION_PARAM_SIZE, Param, f32_at, four, u32_at};
use crate::pc32::camera_list::CROSSING;
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};

/// `CAMERA_LIST_HDR` before `pcamera`.
const HEADER: usize = 8;
/// `sizeof(rCameraList::CAMERA_INFO)` on the PC.
pub const CAMERA_INFO_SIZE: usize = 0xac;
/// The alignment of each block after the records.
const ALIGN: usize = 16;
/// Where `mot_pos`, `mot_target`, `mot_quat` and `mot_fov` lie in `CAMERA_INFO`.
const MOT_POS: usize = 0x2c;
const MOT_FOV: usize = 0x98;

/// A camera list file: `magic`, then the version that selects its layout.
#[resource(
    class = "rCameraList",
    ext = "lcm",
    magic = 0x004d_434c_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "CAMERA_LIST_HDR", layout = "pc")]
pub enum CameraList {
    /// `rCameraList::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 5u16)]
    V5(#[brw(args_raw = ctx)] Cameras),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

/// Version 5's `pcamera` table and its cameras.
#[derive(FieldTable)]
#[field_table(record = "CAMERA_LIST_HDR", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Cameras {
    /// `camera_num`: the number of `pcamera` slots.
    #[field(member_offset = 6)]
    pub camera_num: u16,
    /// The cameras the slots that are not 0 point to, in the slots' order; the `pcamera` table
    /// and everything after it are written from them.
    #[field(name = "pcamera", kind = "u32[camera_num]", member_offset = 8)]
    #[br(parse_with = read, args(ctx, camera_num))]
    #[bw(write_with = write, args(ctx, *camera_num))]
    pub cameras: Vec<Camera>,
}

/// One camera: `rCameraList::CAMERA_INFO` and the slot of `pcamera` that points to it.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    /// The camera's slot in `pcamera`.
    pub slot: u16,
    /// `userdata`.
    pub userdata: [i32; 8],
    /// `frame_num`: the cut's frames.
    pub frame_num: u32,
    /// `fovtype`.
    pub fovtype: u32,
    /// `aspect`.
    #[serde(with = "crate::float")]
    pub aspect: f32,
    /// `mot_pos`: the eye.
    pub pos: Param,
    /// `mot_target`: the point the camera looks at.
    pub target: Param,
    /// `mot_quat`: the rotation of the camera's up vector.
    pub quat: Param,
    /// `mot_fov`: the field of view, in degrees.
    pub fov: Curve,
}

/// A camera at one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// `mot_pos`'s value.
    pub eye: [f32; 3],
    /// `mot_target`'s value.
    pub target: [f32; 3],
    /// `mot_quat`'s rotation applied to (0, 1, 0).
    pub up: [f32; 3],
    /// `mot_fov`'s value.
    pub fov: f32,
}

impl Camera {
    /// The camera at `frame`, clamped to `frame_num − 1`: each track sampled as
    /// `nMotion::calcMotionKey` and `nMotion::calcCurveKey` take it.
    pub fn view(&self, frame: f32) -> Result<View, Error> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a cut's frame count is far below f32's exact integers"
        )]
        let last = self.frame_num.saturating_sub(1) as f32;
        let frame = frame.min(last).max(0.0);
        let [ex, ey, ez, _] = self.pos.sample(frame)?;
        let [tx, ty, tz, _] = self.target.sample(frame)?;
        let rotation = self.quat.sample(frame)?;
        let length = rotation.iter().map(|c| c * c).sum::<f32>().sqrt();
        let [x, y, z, w] = if length > 0.0 {
            rotation.map(|c| c / length)
        } else {
            rotation
        };
        Ok(View {
            eye: [ex, ey, ez],
            target: [tx, ty, tz],
            up: [
                2.0 * (x * y - w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + w * x),
            ],
            fov: self.fov.sample(frame)?,
        })
    }

    /// The camera `record` (a `CAMERA_INFO`) of `slot` holds, its keys read from `image`.
    fn read(slot: u16, record: &[u8], image: Image<'_>) -> Result<Self, Error> {
        let part = |at: usize, len: usize| record.get(at..at + len).unwrap_or_default();
        let param = |index: usize| {
            Param::read(
                part(MOT_POS + MOTION_PARAM_SIZE * index, MOTION_PARAM_SIZE),
                image,
            )
        };
        Ok(Self {
            slot,
            userdata: std::array::from_fn(|at| i32::from_le_bytes(four(record, 4 * at))),
            frame_num: u32_at(record, 0x20),
            fovtype: u32_at(record, 0x24),
            aspect: f32_at(record, 0x28),
            pos: param(0)?,
            target: param(1)?,
            quat: param(2)?,
            fov: Curve::read(part(MOT_FOV, CURVE_PARAM_SIZE), image)?,
        })
    }
}

/// The refusal of a layout other than the PC's; a PS4 file reads through its PC image.
const PC_ONLY: Error = Error::Invalid {
    what: "rCameraList's cameras",
    why: "they are read and written in the PC layout, a PS4 file through its PC image",
};

/// The cameras of the `pcamera` table of `camera_num` slots and the bytes after it.
#[binrw::parser(reader)]
fn read(ctx: ReadContext, camera_num: u16) -> BinResult<Vec<Camera>> {
    let pos = position(reader)?;
    if ctx.layout() != crate::Layout::Pc {
        return Err(refused(pos, PC_ONLY));
    }
    let Rest(data) = Rest::read_options(reader, Endian::Little, ())?;
    let cameras = cameras(&data, camera_num).map_err(|error| refused(pos, error))?;
    let laid = lay_out(&cameras, camera_num).map_err(|error| refused(pos, error))?;
    if let Some(at) = (0..data.len().max(laid.len())).find(|&at| data.get(at) != laid.get(at)) {
        let byte = |bytes: &[u8]| bytes.get(at).copied().map_or(u64::MAX, u64::from);
        let at = usize::try_from(pos)
            .unwrap_or(usize::MAX)
            .saturating_add(at);
        return Err(refused(
            pos,
            Error::Unexpected {
                what: "a byte where rCameraList's writer places its records and blocks",
                at,
                found: byte(&data),
                expected: byte(&laid),
            },
        ));
    }
    Ok(cameras)
}

/// The `pcamera` table and everything after it, laid out from the cameras.
#[binrw::writer(writer)]
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
fn write(cameras: &Vec<Camera>, ctx: ReadContext, camera_num: u16) -> BinResult<()> {
    let pos = position(writer)?;
    if ctx.layout() != crate::Layout::Pc {
        return Err(refused(pos, PC_ONLY));
    }
    let bytes = lay_out(cameras, camera_num).map_err(|error| refused(pos, error))?;
    Rest(bytes).write_options(writer, Endian::Little, ())
}

/// The cameras `data` (the file from the `pcamera` table on) holds.
fn cameras(data: &[u8], camera_num: u16) -> Result<Vec<Camera>, Error> {
    let image = Image::new(data, HEADER);
    let mut cameras = Vec::new();
    for slot in 0..camera_num {
        let entry = image.slice(4 * usize::from(slot), 4, "pcamera")?;
        let offset = u32_at(entry, 0);
        if offset == 0 {
            continue;
        }
        let record = image.at(offset, CAMERA_INFO_SIZE, "pcamera")?;
        cameras.push(Camera::read(slot, record, image)?);
    }
    Ok(cameras)
}

/// A file offset as the u32 the PC layout holds.
fn offset(at: usize, what: &'static str) -> Result<u32, Error> {
    u32::try_from(at).map_err(|_| Error::Overflow { what })
}

/// The bytes of a block after the records, and where it goes.
struct Block {
    at: usize,
    bytes: Vec<u8>,
}

/// Where the blocks after the records go: each at the next multiple of 16 after the last.
struct Placer {
    end: usize,
    blocks: Vec<Block>,
}

impl Placer {
    /// `bytes` placed, and their file offset; 0 for no bytes.
    fn place(&mut self, bytes: Vec<u8>, what: &'static str) -> Result<u32, Error> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let at = self.end.next_multiple_of(ALIGN);
        self.end = at + bytes.len();
        self.blocks.push(Block { at, bytes });
        offset(at, what)
    }
}

/// The file from the `pcamera` table on, laid out from `cameras` (see the module's text).
/// Cameras whose slots are not in increasing order within `camera_num` are refused by name.
fn lay_out(cameras: &[Camera], camera_num: u16) -> Result<Vec<u8>, Error> {
    let slots = usize::from(camera_num);
    let records = HEADER + 4 * slots;
    let mut previous = None;
    for (index, camera) in cameras.iter().enumerate() {
        if camera.slot >= camera_num || previous.is_some_and(|slot| camera.slot <= slot) {
            return Err(Error::Field {
                record: format!("camera {index}"),
                field: "slot",
                why: format!(
                    "is {}, not after the slot before it within the {camera_num} slots",
                    camera.slot
                ),
            });
        }
        previous = Some(camera.slot);
    }
    let mut placer = Placer {
        end: records + CAMERA_INFO_SIZE * cameras.len(),
        blocks: Vec::new(),
    };
    let mut ex = Vec::with_capacity(cameras.len());
    for camera in cameras {
        let mut at = [0; 3];
        for (slot, param) in at
            .iter_mut()
            .zip([&camera.pos, &camera.target, &camera.quat])
        {
            if let Some(param_ex) = &param.ex {
                *slot = placer.place(param_ex.bytes(), "pparamex")?;
            }
        }
        ex.push(at);
    }
    let mut out = vec![0; placer.end - HEADER];
    for (index, (camera, ex)) in cameras.iter().zip(&ex).enumerate() {
        let at = records + CAMERA_INFO_SIZE * index;
        let entry = 4 * usize::from(camera.slot);
        out[entry..entry + 4].copy_from_slice(&offset(at, "pcamera")?.to_le_bytes());
        let mut record = Vec::with_capacity(CAMERA_INFO_SIZE);
        record.extend(camera.userdata.iter().flat_map(|value| value.to_le_bytes()));
        record.extend(camera.frame_num.to_le_bytes());
        record.extend(camera.fovtype.to_le_bytes());
        record.extend(camera.aspect.to_le_bytes());
        for (param, ex) in [&camera.pos, &camera.target, &camera.quat]
            .into_iter()
            .zip(ex)
        {
            let keys = param.key_bytes()?;
            let size = offset(keys.len(), "param_size")?;
            let pparam = placer.place(keys, "pparam")?;
            record.extend(param.record(size, pparam, *ex));
        }
        let keys = camera.fov.key_bytes()?;
        let size = offset(keys.len(), "param_size")?;
        let pparam = placer.place(keys, "pparam")?;
        record.extend(camera.fov.record(size, pparam));
        let start = at - HEADER;
        out[start..start + CAMERA_INFO_SIZE].copy_from_slice(&record);
    }
    out.resize(placer.end - HEADER, 0);
    for block in placer.blocks {
        let start = block.at - HEADER;
        out[start..start + block.bytes.len()].copy_from_slice(&block.bytes);
    }
    Ok(out)
}
