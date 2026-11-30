//! rModel's records: the joints, parts, material names, primitives with their bit fields and
//! boundaries, and the recalculated-normal data, each read and written in a layout.

use super::{Boundary, JOINT_TABLE, Joint, NAME, Part, Primitive, Rcn, primitive_size};
use crate::stream::{Reader, Writer};
use crate::{Error, Layout, Text};

/// A field's bits of a packed word, `width` bits from `shift`.
const fn bits(word: u32, shift: u32, width: u32) -> u32 {
    (word >> shift) & ((1 << width) - 1)
}

/// `value` packed in `width` bits at `shift`, refused when it does not fit.
fn pack(value: u32, shift: u32, width: u32, what: &'static str) -> Result<u32, Error> {
    if value >> width == 0 {
        Ok(value << shift)
    } else {
        Err(Error::Overflow { what })
    }
}

fn narrow<T: TryFrom<u32> + Default>(value: u32) -> T {
    T::try_from(value).unwrap_or_default()
}

pub(super) fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

pub(super) fn read_joints(
    reader: &mut Reader<'_>,
    count: u16,
) -> Result<(Vec<Joint>, Vec<u8>), Error> {
    if count == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut joints = Vec::new();
    for _ in 0..count {
        let packed = reader.u32("JOINT_INFO")?;
        joints.push(Joint {
            no: narrow(bits(packed, 0, 8)),
            parent: narrow(bits(packed, 8, 8)),
            symmetry: narrow(bits(packed, 16, 8)),
            reserved: narrow(bits(packed, 24, 8)),
            radius: reader.f32("radius")?,
            length: reader.f32("length")?,
            offset: reader.f32s("offset")?,
            local: [0.0; 16],
            inverse: [0.0; 16],
        });
    }
    for joint in &mut joints {
        joint.local = reader.f32s("mLmat")?;
    }
    for joint in &mut joints {
        joint.inverse = reader.f32s("mImat")?;
    }
    let table = reader.take(JOINT_TABLE, "mJointTable")?.to_vec();
    Ok((joints, table))
}

pub(super) fn write_joints(writer: &mut Writer, joints: &[Joint]) {
    for joint in joints {
        writer
            .bytes
            .extend_from_slice(&[joint.no, joint.parent, joint.symmetry, joint.reserved]);
        writer.f32(joint.radius);
        writer.f32(joint.length);
        writer.f32s(&joint.offset);
    }
    for joint in joints {
        writer.f32s(&joint.local);
    }
    for joint in joints {
        writer.f32s(&joint.inverse);
    }
}

pub(super) fn read_part(reader: &mut Reader<'_>) -> Result<Part, Error> {
    Ok(Part {
        no: reader.u32("PARTS_INFO::no")?,
        reserved: [
            reader.u32("PARTS_INFO::reserved")?,
            reader.u32("PARTS_INFO::reserved")?,
            reader.u32("PARTS_INFO::reserved")?,
        ],
        boundary: reader.f32s("PARTS_INFO::boundary")?,
    })
}

pub(super) fn read_name(reader: &mut Reader<'_>) -> Result<Text, Error> {
    let at = reader.at();
    let bytes = reader.take(NAME, "MATERIAL_NAME")?;
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(Error::Invalid {
            what: "MATERIAL_NAME",
            why: "it has no NUL in its 128 bytes",
        })?;
    if let Some(index) = bytes[length..].iter().position(|byte| *byte != 0) {
        return Err(Error::NonZero {
            what: "MATERIAL_NAME after its NUL",
            at: at + length + index,
        });
    }
    Ok(Text::from(&bytes[..length]))
}

pub(super) fn write_name(writer: &mut Writer, name: &Text) -> Result<(), Error> {
    let bytes = name.as_bytes();
    if bytes.len() >= NAME {
        return Err(Error::Overflow {
            what: "MATERIAL_NAME",
        });
    }
    writer.cstring(bytes, "MATERIAL_NAME")?;
    writer.zeros(NAME - bytes.len() - 1);
    Ok(())
}

fn read_primitive(reader: &mut Reader<'_>, layout: Layout) -> Result<(Primitive, u8), Error> {
    let modes = reader.u32("draw_mode")?;
    let parts = reader.u32("parts_no")?;
    let flags = reader.u32("PRIMITIVE_INFO's flags")?;
    let vertex_ofs = reader.u32("vertex_ofs")?;
    let vertex_base = reader.u32("vertex_base")?;
    let inputlayout = reader.u32("inputlayout")?;
    let index_ofs = reader.u32("index_ofs")?;
    let index_num = reader.u32("index_num")?;
    let index_base = reader.u32("index_base")?;
    let envelope = reader.u32("envelope")?;
    let range = reader.u32("min_index")?;
    // The PS4's padding before the pointer, then `boundary`, which the load sets.
    reader.zeros(primitive_size(layout) - 0x2c, "PRIMITIVE_INFO::boundary")?;
    let primitive = Primitive {
        draw_mode: narrow(bits(modes, 0, 16)),
        vertex_num: narrow(bits(modes, 16, 16)),
        parts_no: narrow(bits(parts, 0, 12)),
        material_no: narrow(bits(parts, 12, 12)),
        lod: narrow(bits(parts, 24, 8)),
        disp: bits(flags, 0, 1) == 1,
        shape: bits(flags, 1, 1) == 1,
        sort: bits(flags, 2, 1) == 1,
        weight_num: narrow(bits(flags, 3, 5)),
        alphapri: narrow(bits(flags, 8, 8)),
        vertex_stride: narrow(bits(flags, 16, 8)),
        topology: narrow(bits(flags, 24, 6)),
        binormal_flip: bits(flags, 30, 1) == 1,
        bridge: bits(flags, 31, 1) == 1,
        vertex_ofs,
        vertex_base,
        inputlayout,
        index_ofs,
        index_num,
        index_base,
        envelope: narrow(bits(envelope, 0, 8)),
        connect_id: narrow(bits(envelope, 16, 16)),
        min_index: narrow(bits(range, 0, 16)),
        max_index: narrow(bits(range, 16, 16)),
        boundaries: Vec::new(),
    };
    Ok((primitive, narrow(bits(envelope, 8, 8))))
}

pub(super) fn write_primitive(
    writer: &mut Writer,
    p: &Primitive,
    layout: Layout,
) -> Result<(), Error> {
    let boundary_num = u32::try_from(p.boundaries.len()).unwrap_or(u32::MAX);
    writer.u32(u32::from(p.draw_mode) | u32::from(p.vertex_num) << 16);
    writer.u32(
        pack(p.parts_no.into(), 0, 12, "parts_no")?
            | pack(p.material_no.into(), 12, 12, "material_no")?
            | u32::from(p.lod) << 24,
    );
    writer.u32(
        u32::from(p.disp)
            | u32::from(p.shape) << 1
            | u32::from(p.sort) << 2
            | pack(p.weight_num.into(), 3, 5, "weight_num")?
            | u32::from(p.alphapri) << 8
            | u32::from(p.vertex_stride) << 16
            | pack(p.topology.into(), 24, 6, "topology")?
            | u32::from(p.binormal_flip) << 30
            | u32::from(p.bridge) << 31,
    );
    for word in [
        p.vertex_ofs,
        p.vertex_base,
        p.inputlayout,
        p.index_ofs,
        p.index_num,
        p.index_base,
    ] {
        writer.u32(word);
    }
    writer.u32(
        u32::from(p.envelope)
            | pack(boundary_num, 8, 8, "boundary_num")?
            | u32::from(p.connect_id) << 16,
    );
    writer.u32(u32::from(p.min_index) | u32::from(p.max_index) << 16);
    writer.zeros(primitive_size(layout) - 0x2c);
    Ok(())
}

/// The primitives, then their boundaries, each primitive's `boundary_num` in turn; their sum
/// must be the count the file gives.
pub(super) fn read_primitives(
    reader: &mut Reader<'_>,
    count: u16,
    boundary_num: u32,
    layout: Layout,
) -> Result<Vec<Primitive>, Error> {
    let mut primitives = Vec::new();
    let mut counts = Vec::new();
    for _ in 0..count {
        let (primitive, count) = read_primitive(reader, layout)?;
        primitives.push(primitive);
        counts.push(count);
    }
    let sum: usize = counts.iter().map(|count| usize::from(*count)).sum();
    if sum != to_usize(boundary_num) {
        return Err(Error::Invalid {
            what: "the boundaries' count",
            why: "it is not the sum of the primitives' boundary_num",
        });
    }
    for (primitive, count) in primitives.iter_mut().zip(counts) {
        for _ in 0..count {
            primitive.boundaries.push(read_boundary(reader)?);
        }
    }
    Ok(primitives)
}

fn read_boundary(reader: &mut Reader<'_>) -> Result<Boundary, Error> {
    Ok(Boundary {
        joint: reader.u32("BOUNDARY_INFO::joint")?,
        reserved: [
            reader.u32("BOUNDARY_INFO::reserved")?,
            reader.u32("BOUNDARY_INFO::reserved")?,
            reader.u32("BOUNDARY_INFO::reserved")?,
        ],
        sphere: reader.f32s("BOUNDARY_INFO::sphere")?,
        aabb: reader.f32s("BOUNDARY_INFO::aabb")?,
        obb: reader.f32s("BOUNDARY_INFO::obb")?,
    })
}

pub(super) fn read_rcn(reader: &mut Reader<'_>, primitives: usize) -> Result<Option<Rcn>, Error> {
    let triangle_num = reader.u32("RECALCNORMAL_INFO::triangle_num")?;
    if triangle_num == 0 {
        return Ok(None);
    }
    let width = reader.u16("RECALCNORMAL_INFO::width")?;
    let height = reader.u16("RECALCNORMAL_INFO::height")?;
    let map_vertex_base = (0..primitives)
        .map(|_| reader.u32("map_vertex_base"))
        .collect::<Result<_, _>>()?;
    let mut buffer = |what| -> Result<Vec<u8>, Error> {
        let size = reader.u32(what)?;
        Ok(reader.take(to_usize(size), what)?.to_vec())
    };
    let triangles = buffer("RECALCNORMAL_INFO::triangle")?;
    let vertex_to_index = buffer("RECALCNORMAL_INFO::vertex_to_index")?;
    Ok(Some(Rcn {
        triangle_num,
        width,
        height,
        map_vertex_base,
        triangles,
        vertex_to_index,
    }))
}

pub(super) fn write_rcn(
    writer: &mut Writer,
    rcn: Option<&Rcn>,
    primitives: usize,
) -> Result<(), Error> {
    let Some(rcn) = rcn else {
        writer.u32(0);
        return Ok(());
    };
    if rcn.triangle_num == 0 {
        return Err(Error::Invalid {
            what: "RECALCNORMAL_INFO::triangle_num",
            why: "0 reads back as no data",
        });
    }
    if rcn.map_vertex_base.len() != primitives {
        return Err(Error::Invalid {
            what: "map_vertex_base",
            why: "there is not one per primitive",
        });
    }
    writer.u32(rcn.triangle_num);
    writer.u16(rcn.width);
    writer.u16(rcn.height);
    rcn.map_vertex_base
        .iter()
        .for_each(|base| writer.u32(*base));
    for buffer in [&rcn.triangles, &rcn.vertex_to_index] {
        writer.u32(Writer::len32(buffer.len(), "a RECALCNORMAL_INFO buffer")?);
        writer.bytes.extend_from_slice(buffer);
    }
    Ok(())
}
