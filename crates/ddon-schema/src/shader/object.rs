//! An object's `nDraw::OBJECT` (`nDrawShader.h`) read and written, with the body its kind
//! gives it.

use super::records::{self, Variable};
use super::{
    BLEND, CBUFFER, ConstantBuffer, DEPTHSTENCIL, FUNCTION, INPUTLAYOUT, InputLayout, KEPT_MOVED,
    Kept, Object, ObjectBody, PC_ALONE_IN_PS4, RASTERIZER, SAMPLER, SAMPLERCMP, STRUCT, TECHNIQUE,
    TEXTURE, expect_at, flat, pool, read_bytes, seek, states,
};
use crate::core::{Bits, ReadContext, Word, at, bit_field, count, pack_bits, position, refused};
use crate::{Error, Layout, wide};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::{Read, Seek, Write};

/// `nDraw::OBJECT` as the file holds it: names and annotations as offsets, the bit fields as
/// words.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct ObjectRecord {
    #[brw(args_raw = ctx)]
    name: Word,
    #[brw(args_raw = ctx)]
    sname: Word,
    /// `type:6`, `attr:16`, `annotation_num:10`.
    bits: u32,
    /// `sindex:16`, `index:16`.
    slots: u32,
    hash: u32,
    /// `padding1`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4))]
    padding: u32,
    #[brw(args_raw = ctx)]
    annotations: Word,
}

pub(super) fn read_object<R: Read + Seek>(
    reader: &mut R,
    end: u64,
    place: records::Place<'_, '_>,
) -> BinResult<Object> {
    let ctx = place.ctx;
    let at_object = position(reader)?;
    let record = ObjectRecord::read_le_args(reader, ctx)?;
    let width = wide(ctx.pointer_width());
    let name = place.name(record.name.0, at_object, "an object's name")?;
    let sname = place.name(record.sname.0, at_object + width, "an object's sname")?;
    if ctx.layout() == Layout::Ps4 {
        expect_at(
            "an object's padding",
            at_object + 2 * width + 12,
            record.padding.into(),
            place.fill.into(),
        )?;
    }
    let annotation_num: u16 = bit_field(record.bits, 22, 10);
    let plain = annotation_num == 0 && record.annotations.0 == 0;
    let kind: u8 = bit_field(record.bits, 0, 6);
    let body = match kind {
        INPUTLAYOUT if plain => ObjectBody::InputLayout(InputLayout::read(reader, place)?),
        CBUFFER if plain => ObjectBody::ConstantBuffer(ConstantBuffer::read(reader, place)?),
        _ => {
            let annotations = flat::Annotations {
                num: annotation_num,
                pointer: record.annotations.0,
            };
            match flat::read_flat(reader, kind, annotations, end, place)? {
                Some(body) => body,
                None => read_kept(reader, kind, at_object, annotations, end, ctx.layout())?,
            }
        }
    };
    if position(reader)? != end {
        return Err(refused(
            at_object,
            Error::Invalid {
                what: "an object",
                why: "it ends before the next object starts",
            },
        ));
    }
    Ok(Object {
        name,
        sname,
        kind,
        attr: bit_field(record.bits, 6, 16),
        sindex: bit_field(record.slots, 0, 16),
        index: bit_field(record.slots, 16, 16),
        hash: record.hash,
        body,
    })
}

/// The bytes from the reader's position to `end`: a blend or depth and stencil state where its
/// desc holds them whole and it has no annotations, otherwise the object kept as bytes.
fn read_kept<R: Read + Seek>(
    reader: &mut R,
    kind: u8,
    at_object: u64,
    annotations: flat::Annotations,
    end: u64,
    layout: Layout,
) -> BinResult<ObjectBody> {
    let here = position(reader)?;
    if end < here {
        return Err(refused(
            at_object,
            Error::Truncated {
                what: "an object",
                at: at(at_object),
            },
        ));
    }
    let bytes = read_bytes(reader, end - here, "an object")?;
    let plain = annotations.num == 0 && annotations.pointer == 0;
    Ok(
        match states::read_state(kind, &bytes, layout).filter(|_| plain) {
            Some(state) => state,
            None => ObjectBody::Kept(Kept {
                layout,
                at: at_object,
                annotation_num: annotations.num,
                annotations: annotations.pointer,
                bytes,
            }),
        },
    )
}

pub(super) fn write_object<W: Write + Seek>(
    writer: &mut W,
    object: &Object,
    out: records::Out,
    pool: &mut pool::Builder,
) -> BinResult<()> {
    let at_object = position(writer)?;
    let head = object_head(at_object, &object.body, out.ctx.layout())?;
    if head.kind.is_some_and(|kind| kind != object.kind) {
        return Err(refused(
            at_object,
            Error::Invalid {
                what: "an object's type",
                why: "it is not the kind its body is",
            },
        ));
    }
    let bits = pack_bits(&[
        Bits {
            name: "an object's type",
            value: object.kind.into(),
            width: 6,
        },
        Bits {
            name: "an object's attr",
            value: object.attr.into(),
            width: 16,
        },
        Bits {
            name: "an object's annotation_num",
            value: head.annotation_num.into(),
            width: 10,
        },
    ])
    .map_err(|error| refused(at_object, error))?;
    let record = ObjectRecord {
        name: Word(
            pool.offset(object.name.as_ref(), "an object's name")
                .map_err(|error| refused(at_object, error))?,
        ),
        sname: Word(
            pool.offset(object.sname.as_ref(), "an object's sname")
                .map_err(|error| refused(at_object, error))?,
        ),
        bits,
        slots: u32::from(object.sindex) | (u32::from(object.index) << 16),
        hash: object.hash,
        padding: out.fill,
        annotations: Word(head.annotations),
    };
    record.write_le_args(writer, out.ctx)?;
    let annotations_slot = position(writer)? - wide(out.ctx.pointer_width());
    let annotations = write_body(writer, at_object, &object.body, out, pool)?;
    if annotations != head.annotations {
        let end = position(writer)?;
        seek(writer, annotations_slot)?;
        Word(annotations).write_le_args(writer, out.ctx)?;
        seek(writer, end)?;
    }
    Ok(())
}

/// Writes an object's body; the offset of the object's annotations.
fn write_body<W: Write + Seek>(
    writer: &mut W,
    at_object: u64,
    body: &ObjectBody,
    out: records::Out,
    pool: &mut pool::Builder,
) -> BinResult<u64> {
    match body {
        ObjectBody::InputLayout(input) => input.write(writer, out, pool).map(|()| 0),
        ObjectBody::ConstantBuffer(buffer) => buffer.write(writer, out, pool).map(|()| 0),
        ObjectBody::Blend(desc) => {
            let bytes = desc
                .bytes(out.ctx.layout())
                .map_err(|error| refused(at_object, error))?;
            writer.write_all(&bytes).map_err(binrw::Error::Io)?;
            Ok(0)
        }
        ObjectBody::DepthStencil(desc) => {
            let bytes = desc.bytes().map_err(|error| refused(at_object, error))?;
            writer.write_all(&bytes).map_err(binrw::Error::Io)?;
            Ok(0)
        }
        ObjectBody::Kept(kept) => {
            writer.write_all(&kept.bytes).map_err(binrw::Error::Io)?;
            Ok(kept.annotations)
        }
        ObjectBody::Structure(structure) => structure.write(writer, out, pool),
        ObjectBody::Technique(technique) => technique.write(writer, out, pool),
        ObjectBody::Function(function) => function.write(writer, out, pool),
        ObjectBody::Texture(_)
        | ObjectBody::Sampler(_)
        | ObjectBody::SamplerCmp(_)
        | ObjectBody::Rasterizer(_) => flat::write_flat(writer, body, out, pool),
    }
}

/// What an object's `nDraw::OBJECT` holds of its body: its `annotation_num`, its annotations'
/// offset as far as the head knows it (a kept object's; the others' are known once their body
/// is written), and the kind the body is.
struct Head {
    annotation_num: u16,
    annotations: u64,
    kind: Option<u8>,
}

/// The head of `body` at `at_object`; refused for a kept object moved or in another layout, and
/// for a body read field by field in the PC layout alone written in the PS4 layout.
fn object_head(at_object: u64, body: &ObjectBody, layout: Layout) -> BinResult<Head> {
    let plain = |kind| Head {
        annotation_num: 0,
        annotations: 0,
        kind: Some(kind),
    };
    let annotated = |kind, list: &[Variable]| -> BinResult<Head> {
        if layout != Layout::Pc {
            return Err(refused(at_object, PC_ALONE_IN_PS4));
        }
        Ok(Head {
            annotation_num: count(list.len(), "an object's annotation_num")
                .map_err(|error| refused(at_object, error))?,
            annotations: 0,
            kind: Some(kind),
        })
    };
    match body {
        ObjectBody::Kept(kept) => {
            if kept.at != at_object || kept.layout != layout {
                return Err(refused(at_object, KEPT_MOVED));
            }
            Ok(Head {
                annotation_num: kept.annotation_num,
                annotations: kept.annotations,
                kind: None,
            })
        }
        ObjectBody::InputLayout(_) => Ok(plain(INPUTLAYOUT)),
        ObjectBody::ConstantBuffer(_) => Ok(plain(CBUFFER)),
        ObjectBody::Blend(_) => Ok(plain(BLEND)),
        ObjectBody::DepthStencil(_) => Ok(plain(DEPTHSTENCIL)),
        ObjectBody::Structure(structure) => annotated(STRUCT, &structure.annotations),
        ObjectBody::Technique(technique) => annotated(TECHNIQUE, &technique.annotations),
        ObjectBody::Function(function) => annotated(FUNCTION, &function.annotations),
        ObjectBody::Texture(texture) => annotated(TEXTURE, &texture.annotations),
        ObjectBody::Sampler(sampler) => annotated(SAMPLER, &sampler.annotations),
        ObjectBody::SamplerCmp(sampler) => annotated(SAMPLERCMP, &sampler.annotations),
        ObjectBody::Rasterizer(state) => annotated(RASTERIZER, &state.annotations),
    }
}
