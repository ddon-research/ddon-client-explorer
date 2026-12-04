//! The track table and the data after it, read into [`Track`]s and written back from them.
//!
//! The data is what `rScheduler::load` points into: the keys' `KEY` words at `key_frame`, their
//! values at `key_value`, and the meta data's entries (a name or a string to its NUL, a
//! resource's DTI id and then its path to its NUL) at their offsets in `meta_data`. The writer
//! starts from zeros and places each of them at the offset the model holds, so a file read and
//! written gives its bytes back. A byte two places write differently is refused naming both.
//! An entry of the meta data with no offset, or one that runs into an entry placed after it (a
//! text that grew), is placed at the end of the data instead; two entries at one offset that
//! differ are refused.

use super::tracks::{Key, MetaText, Name, Resource, Track, TrackType, Value};
use super::{Record, bounds, data_start};
use crate::core::{ReadContext, RelOffset, Rest, derived, position, refused};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite};
use std::collections::BTreeMap;

/// The table's `track_num` records and the data after them, as tracks.
#[binrw::parser(reader, endian)]
pub(super) fn read(ctx: ReadContext, track_num: u16, meta: RelOffset) -> BinResult<Vec<Track>> {
    let count = usize::from(track_num);
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        records.push(Record::read_options(
            reader,
            endian,
            bounds(ctx, count, None),
        )?);
    }
    let pos = position(reader)?;
    let Rest(data) = Rest::read_options(reader, endian, ())?;
    let block = Block {
        data: &data,
        start: data_start(count),
        meta: meta.0.map(to_usize),
    };
    records
        .iter()
        .map(|record| block.track(record).map_err(|error| refused(pos, error)))
        .collect()
}

/// The tracks' records, then the data they point into.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
pub(super) fn write(tracks: &Vec<Track>, ctx: ReadContext, meta: RelOffset) -> BinResult<()> {
    let pos = position(writer)?;
    let laid = lay_out(tracks, meta.0).map_err(|error| refused(pos, error))?;
    let bounds = bounds(ctx, tracks.len(), Some(laid.data.len()));
    for record in &laid.records {
        record.write_options(writer, endian, bounds)?;
    }
    Rest(laid.data).write_options(writer, endian, ())
}

fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// The data after the track table, where it starts in the file and where `meta_data` lies in
/// it.
struct Block<'a> {
    data: &'a [u8],
    start: usize,
    meta: Option<usize>,
}

impl Block<'_> {
    fn bytes(&self, at: usize, len: usize, what: &'static str) -> Result<&[u8], Error> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .ok_or(Error::Truncated {
                what,
                at: self.start.saturating_add(at),
            })
    }

    fn word(&self, at: usize, what: &'static str) -> Result<u32, Error> {
        let bytes = self.bytes(at, 4, what)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn floats<const N: usize>(&self, at: usize, what: &'static str) -> Result<[f32; N], Error> {
        let mut floats = [0.0; N];
        for (index, float) in floats.iter_mut().enumerate() {
            *float = f32::from_bits(self.word(at + 4 * index, what)?);
        }
        Ok(floats)
    }

    fn wide(&self, at: usize, what: &'static str) -> Result<u64, Error> {
        let low = self.word(at, what)?;
        let high = self.word(at + 4, what)?;
        Ok(u64::from(high) << 32 | u64::from(low))
    }

    /// Where `offset` in `meta_data` lies in the data.
    fn in_meta(&self, offset: u32, what: &'static str) -> Result<usize, Error> {
        let meta = self.meta.ok_or(Error::Truncated {
            what: "meta_data",
            at: self.start,
        })?;
        meta.checked_add(to_usize(offset)).ok_or(Error::Truncated {
            what,
            at: self.start,
        })
    }

    /// The bytes at `offset` in `meta_data` to their NUL.
    fn text(&self, offset: u32, what: &'static str) -> Result<Text, Error> {
        let at = self.in_meta(offset, what)?;
        let rest = self.data.get(at..).ok_or(Error::Truncated {
            what,
            at: self.start.saturating_add(at),
        })?;
        let end = rest
            .iter()
            .position(|&byte| byte == 0)
            .ok_or(Error::Invalid {
                what,
                why: "no NUL ends it before the end of the data",
            })?;
        Ok(Text::from(&rest[..end]))
    }

    fn track(&self, record: &Record) -> Result<Track, Error> {
        let kind = TrackType::of(record.track_type);
        let name = if kind.named() {
            Name::Meta(MetaText {
                at: Some(record.name),
                text: self.text(record.name, "a track's name")?,
            })
        } else {
            Name::Word(record.name)
        };
        let (key_num, keys) = match kind.width() {
            Some(width) => {
                let keys = (0..usize::from(record.key_num))
                    .map(|key| self.key(record, kind, width, key))
                    .collect::<Result<_, _>>()?;
                (None, keys)
            }
            None => ((record.key_num != 0).then_some(record.key_num), Vec::new()),
        };
        Ok(Track {
            track_type: record.track_type,
            prop_type: record.prop_type,
            key_num,
            parent_index: record.parent_index,
            name,
            prop_index: record.prop_index,
            unit_group: record.unit_group,
            key_frame: record.key_frame,
            key_value: record.key_value,
            keys,
        })
    }

    fn key(
        &self,
        record: &Record,
        kind: TrackType,
        width: usize,
        key: usize,
    ) -> Result<Key, Error> {
        let (frame, mode) = match record.key_frame.0 {
            Some(at) => {
                let word = self.word(to_usize(at) + 4 * key, "a track's key_frame")?;
                let [_, _, _, mode] = word.to_le_bytes();
                (Some(word & FRAME), Some(mode))
            }
            None => (None, None),
        };
        let what = "a track's key_value";
        let at = record
            .key_value
            .0
            .map(|at| to_usize(at) + width * key)
            .ok_or(Error::Truncated {
                what,
                at: self.start,
            })?;
        Ok(Key {
            frame,
            mode,
            value: self.value(kind, at)?,
        })
    }

    fn value(&self, kind: TrackType, at: usize) -> Result<Value, Error> {
        let what = "a track's key_value";
        Ok(match kind {
            TrackType::Int => Value::Int(i32::from_le_bytes(self.word(at, what)?.to_le_bytes())),
            TrackType::Int64 => {
                Value::Int64(i64::from_le_bytes(self.wide(at, what)?.to_le_bytes()))
            }
            TrackType::Vector => Value::Vector(self.floats(at, what)?),
            TrackType::Float => Value::Float(f32::from_bits(self.word(at, what)?)),
            TrackType::Float64 => Value::Float64(f64::from_bits(self.wide(at, what)?)),
            TrackType::Bool => Value::Bool(self.bytes(at, 1, what)?[0] != 0),
            TrackType::Ref => Value::Ref(self.word(at, what)?),
            TrackType::Event => Value::Event(self.word(at, what)?),
            TrackType::Matrix => Value::Matrix(self.floats(at, what)?),
            TrackType::String => Value::String(match self.word(at, what)? {
                0 => None,
                offset => Some(MetaText {
                    at: Some(offset),
                    text: self.text(offset, "a string value")?,
                }),
            }),
            TrackType::Resource => Value::Resource(self.resource(self.word(at, what)?)?),
            TrackType::Root
            | TrackType::Unit
            | TrackType::System
            | TrackType::Scheduler
            | TrackType::Object
            | TrackType::Other(_) => {
                return Err(Error::Truncated {
                    what,
                    at: self.start.saturating_add(at),
                });
            }
        })
    }

    /// The resource at `offset` in `meta_data`: its DTI id, then its path; `None` for 0.
    fn resource(&self, offset: u32) -> Result<Option<Resource>, Error> {
        if offset == 0 {
            return Ok(None);
        }
        let what = "a resource value";
        let at = self.in_meta(offset, what)?;
        let type_id = self.word(at, what)?;
        let path = self.text(offset.saturating_add(4), what)?;
        Ok(Some(Resource::new(Some(offset), type_id, path)))
    }
}

/// `KEY::frame`'s 24 bits.
const FRAME: u32 = 0x00ff_ffff;

/// The table's records and the data, as the writer lays them out.
struct Laid {
    records: Vec<Record>,
    data: Vec<u8>,
}

/// Who writes a byte of the data: a track's field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owner {
    track: usize,
    what: &'static str,
}

impl Owner {
    fn refusal(self, why: String) -> Error {
        Error::Field {
            record: format!("track {}", self.track),
            field: self.what,
            why,
        }
    }
}

/// The data as it is written: its bytes and each one's writer.
#[derive(Default)]
struct Canvas {
    bytes: Vec<u8>,
    owners: Vec<Option<Owner>>,
}

impl Canvas {
    /// The first byte of `bytes` at `at` that another writer wrote otherwise.
    fn clash(&self, at: usize, bytes: &[u8]) -> Option<(usize, Owner)> {
        bytes.iter().enumerate().find_map(|(index, byte)| {
            let here = at + index;
            let owner = self.owners.get(here).copied().flatten()?;
            (self.bytes[here] != *byte).then_some((here, owner))
        })
    }

    /// `bytes` written at `at`, refused where another writer wrote a byte otherwise.
    fn put(&mut self, at: usize, bytes: &[u8], owner: Owner) -> Result<(), Error> {
        if let Some((here, other)) = self.clash(at, bytes) {
            return Err(owner.refusal(format!(
                "writes byte 0x{here:x} of the data, which track {}'s {} writes otherwise",
                other.track, other.what
            )));
        }
        let end = at + bytes.len();
        if self.bytes.len() < end {
            self.bytes.resize(end, 0);
            self.owners.resize(end, None);
        }
        self.bytes[at..end].copy_from_slice(bytes);
        self.owners[at..end].fill(Some(owner));
        Ok(())
    }

    /// The data reaching at least to `len`.
    fn reach(&mut self, len: usize) {
        if self.bytes.len() < len {
            self.bytes.resize(len, 0);
            self.owners.resize(len, None);
        }
    }
}

/// Where an entry of the meta data's offset goes: a track's name, or a key's value word.
#[derive(Clone, Copy)]
enum Slot {
    Name,
    Value(usize),
}

/// An entry of the meta data: its writer, its offset if it has one, its bytes and the field
/// that holds its offset.
struct Entry {
    owner: Owner,
    at: Option<u32>,
    bytes: Vec<u8>,
    slot: Slot,
}

/// The records and the data the tracks give, `meta` the offset of `meta_data`.
fn lay_out(tracks: &[Track], meta: Option<u32>) -> Result<Laid, Error> {
    let mut canvas = Canvas::default();
    let mut entries = Vec::new();
    for (index, track) in tracks.iter().enumerate() {
        keys(&mut canvas, index, track)?;
        entries.extend(track_entries(index, track)?);
    }
    let offsets = place(&mut canvas, &entries, meta)?;
    let mut names = vec![None; tracks.len()];
    for (entry, offset) in entries.iter().zip(&offsets) {
        match entry.slot {
            Slot::Name => names[entry.owner.track] = Some(*offset),
            Slot::Value(key) => {
                let track = &tracks[entry.owner.track];
                let at = value_at(track, entry.owner.track, 4, key)?;
                canvas.put(at, &offset.to_le_bytes(), entry.owner)?;
            }
        }
    }
    for (index, track) in tracks.iter().enumerate() {
        for (key, value) in track.keys.iter().enumerate() {
            if matches!(value.value, Value::Resource(None) | Value::String(None)) {
                let owner = key_value(index);
                canvas.put(value_at(track, index, 4, key)?, &[0; 4], owner)?;
            }
        }
    }
    canvas.reach(meta.map_or(0, to_usize));
    let records = tracks
        .iter()
        .zip(names)
        .enumerate()
        .map(|(index, (track, name))| record(index, track, name))
        .collect::<Result<_, _>>()?;
    Ok(Laid {
        records,
        data: canvas.bytes,
    })
}

fn key_value(track: usize) -> Owner {
    Owner {
        track,
        what: "key_value",
    }
}

/// Where key `key`'s value lies in the data, `width` bytes wide.
fn value_at(track: &Track, index: usize, width: usize, key: usize) -> Result<usize, Error> {
    let at = track.key_value.0.ok_or_else(|| {
        key_value(index).refusal("is null, where the track holds keys".to_owned())
    })?;
    Ok(to_usize(at).saturating_add(width.saturating_mul(key)))
}

/// A track's `KEY` words and its values that lie in the data itself.
fn keys(canvas: &mut Canvas, index: usize, track: &Track) -> Result<(), Error> {
    let kind = track.kind();
    let Some(width) = kind.width() else {
        return if track.keys.is_empty() {
            Ok(())
        } else {
            Err(Owner {
                track: index,
                what: "keys",
            }
            .refusal(format!(
                "are given on a track of type {kind:?}, which holds none"
            )))
        };
    };
    let frames = Owner {
        track: index,
        what: "key_frame",
    };
    for (key, value) in track.keys.iter().enumerate() {
        match (track.key_frame.0, value.frame, value.mode) {
            (Some(at), Some(frame), Some(mode)) if frame <= FRAME => {
                let word = frame | u32::from(mode) << 24;
                let at = to_usize(at).saturating_add(4 * key);
                canvas.put(at, &word.to_le_bytes(), frames)?;
            }
            (None, None, None) => {}
            _ => {
                return Err(frames.refusal(format!(
                    "and key {key}'s frame and mode are not given together, or its frame passes \
                     24 bits"
                )));
            }
        }
        if !value.value.fits(kind) {
            return Err(key_value(index).refusal(format!(
                "holds {:?} at key {key}, which a track of type {kind:?} does not",
                value.value
            )));
        }
        if let Some(bytes) = inline(&value.value) {
            canvas.put(
                value_at(track, index, width, key)?,
                &bytes,
                key_value(index),
            )?;
        }
    }
    Ok(())
}

/// A value's bytes in the data, `None` for one whose word is an offset in `meta_data`.
fn inline(value: &Value) -> Option<Vec<u8>> {
    let floats = |values: &[f32]| {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    };
    Some(match value {
        Value::Int(value) => value.to_le_bytes().to_vec(),
        Value::Int64(value) => value.to_le_bytes().to_vec(),
        Value::Vector(values) => floats(values),
        Value::Float(value) => value.to_le_bytes().to_vec(),
        Value::Float64(value) => value.to_le_bytes().to_vec(),
        Value::Bool(value) => vec![u8::from(*value)],
        Value::Ref(value) | Value::Event(value) => value.to_le_bytes().to_vec(),
        Value::Matrix(values) => floats(values),
        Value::Resource(_) | Value::String(_) => return None,
    })
}

/// A text's bytes and its NUL.
fn ended(text: &Text) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    bytes
}

/// The entries of the meta data a track names: its name, then its values'.
fn track_entries(index: usize, track: &Track) -> Result<Vec<Entry>, Error> {
    let kind = track.kind();
    let name = Owner {
        track: index,
        what: "name",
    };
    let mut entries = Vec::new();
    match (&track.name, kind.named()) {
        (Name::Meta(text), true) => entries.push(Entry {
            owner: name,
            at: text.at,
            bytes: ended(&text.text),
            slot: Slot::Name,
        }),
        (Name::Word(_), false) => {}
        (_, named) => {
            return Err(name.refusal(format!(
                "is {}, where a track of type {kind:?} has {}",
                if named { "a word" } else { "a text" },
                if named { "a text" } else { "a word" },
            )));
        }
    }
    for (key, value) in track.keys.iter().enumerate() {
        let (at, bytes) = match &value.value {
            Value::Resource(Some(resource)) => (resource.at, resource_entry(index, resource)?),
            Value::String(Some(text)) => (text.at, ended(&text.text)),
            _ => continue,
        };
        entries.push(Entry {
            owner: key_value(index),
            at,
            bytes,
            slot: Slot::Value(key),
        });
    }
    Ok(entries)
}

/// A resource's entry: its class's DTI id, then its path and NUL; a class name that is not the
/// one the id names is refused.
fn resource_entry(index: usize, resource: &Resource) -> Result<Vec<u8>, Error> {
    let computed = Resource::new(None, resource.type_id, Text::default()).class;
    derived(
        || format!("track {index}'s resource"),
        "class",
        resource.class.as_ref().map(|class| Some(class.clone())),
        computed,
    )?;
    let mut bytes = resource.type_id.to_le_bytes().to_vec();
    bytes.extend(ended(&resource.path));
    Ok(bytes)
}

/// Each entry's offset in `meta_data`: its own where it fits, the end of the data where it
/// has none or runs into an entry placed after it. Two entries at one offset that differ are
/// refused.
fn place(canvas: &mut Canvas, entries: &[Entry], meta: Option<u32>) -> Result<Vec<u32>, Error> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let meta = meta.map(to_usize).ok_or(Error::Invalid {
        what: "meta_data",
        why: "is null, where the tracks name entries in it",
    })?;
    let mut offsets: Vec<Option<u32>> = vec![None; entries.len()];
    let mut by_offset = BTreeMap::<u32, Vec<usize>>::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(at) = entry.at {
            by_offset.entry(at).or_default().push(index);
        }
    }
    for (&at, sharing) in by_offset.iter().rev() {
        let first = &entries[sharing[0]];
        if let Some(other) = sharing
            .iter()
            .map(|&index| &entries[index])
            .find(|entry| entry.bytes != first.bytes)
        {
            return Err(other.owner.refusal(format!(
                "is at meta offset 0x{at:x} with track {}'s {}, which differs",
                first.owner.track, first.owner.what
            )));
        }
        let here = meta.saturating_add(to_usize(at));
        if canvas.clash(here, &first.bytes).is_none() {
            canvas.put(here, &first.bytes, first.owner)?;
            for &index in sharing {
                offsets[index] = Some(at);
            }
        }
    }
    canvas.reach(meta);
    let mut appended = BTreeMap::<&[u8], u32>::new();
    entries
        .iter()
        .zip(offsets)
        .map(|(entry, offset)| match offset {
            Some(offset) => Ok(offset),
            None => append(canvas, &mut appended, entry, meta),
        })
        .collect()
}

/// `entry` at the end of the data, or where an equal entry was appended.
fn append<'a>(
    canvas: &mut Canvas,
    appended: &mut BTreeMap<&'a [u8], u32>,
    entry: &'a Entry,
    meta: usize,
) -> Result<u32, Error> {
    if let Some(&offset) = appended.get(entry.bytes.as_slice()) {
        return Ok(offset);
    }
    let at = canvas.bytes.len();
    let offset = u32::try_from(at - meta).map_err(|_| Error::Overflow {
        what: "an offset in meta_data",
    })?;
    canvas.put(at, &entry.bytes, entry.owner)?;
    appended.insert(&entry.bytes, offset);
    Ok(offset)
}

/// A track's record, `name` its name's offset in `meta_data` when it has one.
fn record(index: usize, track: &Track, name: Option<u32>) -> Result<Record, Error> {
    let key_num = match track.kind().width() {
        Some(_) => {
            let count =
                u16::try_from(track.keys.len()).map_err(|_| Error::Overflow { what: "key_num" })?;
            derived(|| format!("track {index}"), "key_num", track.key_num, count)?
        }
        None => track.key_num.unwrap_or(0),
    };
    let name = match (&track.name, name) {
        (Name::Word(word), _) => *word,
        (Name::Meta(_), Some(offset)) => offset,
        (Name::Meta(_), None) => 0,
    };
    Ok(Record {
        track_type: track.track_type,
        prop_type: track.prop_type,
        key_num,
        parent_index: track.parent_index,
        name,
        prop_index: track.prop_index,
        unit_group: track.unit_group,
        key_frame: track.key_frame,
        key_value: track.key_value,
    })
}
