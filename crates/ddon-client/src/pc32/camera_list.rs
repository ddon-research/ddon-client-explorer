//! rCameraList (`.lcm`). The layouts are `rCameraList.h`'s and `nMotion.h`'s;
//! `rCameraList::load` adds the header's address to each `pcamera` entry that is not 0, and in
//! each `CAMERA_INFO` to every `pparam` and `pparamex` that is not 0:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `CAMERA_LIST_HDR` | magic, version, camera_num, `pcamera[camera_num]` u32 +8 | `pcamera[camera_num]` +8 |
//! | `CAMERA_INFO` | 0xac: userdata, frame_num, fovtype, aspect, `mot_pos` +0x2c, `mot_target` +0x50, `mot_quat` +0x74, `mot_fov` +0x98 | 0xd8: `padding` +0x2c, `mot_pos` +0x30, `mot_target` +0x60, `mot_quat` +0x90, `mot_fov` +0xc0 |
//! | `MOTION_PARAM` | 0x24: three u32, pparam u32 +0xc, value +0x10, pparamex u32 +0x20 | 0x30: `padding` +0xc, pparam +0x10, value +0x18, pparamex +0x28 |
//! | `CURVE_PARAM` | 0x14: header, param_size, fbottom, frange, pparam u32 +0x10 | 0x18: pparam +0x10 |
//!
//! The records follow the header, one for each `pcamera` entry that is not 0 in the entries'
//! order. What follows them (the keys and each `MOTION_PARAM_EX`) starts at the next multiple of
//! 16 on each side and is carried as it is; every offset into it moves by the records' growth.

use super::{
    Field, MOTION_PARAM, Moves, PC, PS4, Refused, Side, fields, put, size, u32_at, wide_at, zeros,
};

/// The class's two translations.
pub(crate) const CROSSING: super::Crossing = super::Crossing { to_ps4, to_pc };

/// `'LCM\0'` and `rCameraList::DATA_VERSION`.
const MAGIC: u32 = 0x004d_434c;
const VERSION: u32 = 5;
/// `CAMERA_LIST_HDR` before `pcamera`.
const HEADER: usize = 8;
/// The alignment of what follows the records.
const ALIGN: usize = 16;

/// `CAMERA_INFO` from `userdata` to `aspect`, the PS4's `padding`, then `mot_pos`, `mot_target`
/// and `mot_quat` (each a `MOTION_PARAM` and its `pparamex`), then `mot_fov`'s `CURVE_PARAM`.
fn camera_info() -> Vec<Field> {
    let mut plan = vec![Field::Bytes(0x2c), Field::Ps4Pad(4)];
    for _ in 0..3 {
        plan.extend_from_slice(MOTION_PARAM);
        plan.push(Field::Offset);
    }
    plan.extend([Field::Bytes(0x10), Field::Offset]);
    plan
}

/// A PC `.lcm` in the PS4 layout.
fn to_ps4(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PC, PS4)
}

/// A PS4 `.lcm` image back in the PC layout.
fn to_pc(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PS4, PC)
}

/// Where a file's records and the bytes after them lie on both sides.
struct Places {
    from: Side,
    to: Side,
    /// The first record on each side.
    records: (usize, usize),
    /// The bytes after the records, from their start on each side to the image's end.
    rest: (usize, usize),
    len: usize,
}

impl Moves for Places {
    fn sides(&self) -> (Side, Side) {
        (self.from, self.to)
    }

    fn offset(&self, value: u64) -> Result<u64, Refused> {
        if value == 0 {
            return Ok(0);
        }
        let offset = usize::try_from(value).map_err(|_| Refused::Overflow("an offset"))?;
        if (self.rest.0..=self.len).contains(&offset) {
            Ok((offset - self.rest.0 + self.rest.1) as u64)
        } else {
            Err(Refused::Layout(
                "an offset outside the bytes after the camera records",
            ))
        }
    }
}

fn translate(image: &[u8], from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    let word = u32_at(image, 4, "the header")?;
    if u32_at(image, 0, "the header")? != MAGIC || word & 0xffff != VERSION {
        return Err(Refused::NotFormat("no LCM magic of version 5"));
    }
    let slots = (word >> 16) as usize;
    let plan = camera_info();
    let record = (size(&plan, from), size(&plan, to));
    let records = (HEADER + from.width * slots, HEADER + to.width * slots);
    let mut out = Vec::with_capacity(image.len() + image.len() / 4);
    out.extend_from_slice(&image[..HEADER]);
    let mut found = 0;
    for slot in 0..slots {
        let value = wide_at(image, HEADER + from.width * slot, from.width, "pcamera")?;
        let moved = if value == 0 {
            0
        } else if value == (records.0 + found * record.0) as u64 {
            found += 1;
            records.1 + (found - 1) * record.1
        } else {
            return Err(Refused::Layout("a pcamera entry that skips a record"));
        };
        put(&mut out, moved as u64, to.width, "pcamera")?;
    }
    let ends = (records.0 + found * record.0, records.1 + found * record.1);
    let places = Places {
        from,
        to,
        records,
        rest: (
            ends.0.next_multiple_of(ALIGN),
            ends.1.next_multiple_of(ALIGN),
        ),
        len: image.len(),
    };
    if places.rest.0 > image.len() {
        // A file that ends with its records has no padding after them.
        if ends.0 != image.len() {
            return Err(Refused::Truncated("the camera records"));
        }
    }
    for index in 0..found {
        fields(
            image,
            places.records.0 + index * record.0,
            &plan,
            &places,
            &mut out,
        )?;
    }
    if places.rest.0 <= image.len() {
        zeros(
            image,
            ends.0,
            places.rest.0 - ends.0,
            "the padding after the records",
        )?;
        out.resize(places.rest.1, 0);
        out.extend_from_slice(&image[places.rest.0..]);
    }
    Ok(out)
}
