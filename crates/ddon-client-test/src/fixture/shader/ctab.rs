//! Binary `CTAB` (`D3DXSHADER_CONSTANTTABLE`) comment-block builder for synthetic SM3 streams.

use super::sm3::{VS_3_0, encode_words};

/// One entry in a synthetic `D3DXSHADER_CONSTANTTABLE` (`CTAB`) block.
#[derive(Clone, Copy, Debug)]
pub struct CtabEntry<'a> {
    /// Constant or sampler symbol name.
    pub name: &'a str,
    /// `D3DXREGISTER_SET` value (`0` = bool, `1` = int4, `2` = float4, `3` = sampler).
    pub register_set: u16,
    /// First register index.
    pub index: u16,
    /// Register count.
    pub count: u16,
    /// `D3DXPARAMETER_CLASS` (`1` = vector, `2` = matrix rows, `3` = matrix columns, `4` = object).
    pub class: u16,
    /// `D3DXPARAMETER_TYPE` (`3` = float, `10` = sampler, `12` = sampler2D, etc.).
    pub kind: u16,
    /// Row count in `D3DXSHADER_TYPEINFO`.
    pub rows: u16,
    /// Column count in `D3DXSHADER_TYPEINFO`.
    pub columns: u16,
    /// Element count in `D3DXSHADER_TYPEINFO`.
    pub elements: u16,
    /// Optional 4-float default value payload.
    pub default: Option<[f32; 4]>,
}

impl<'a> CtabEntry<'a> {
    /// A single `float4` constant at `c[index]`.
    pub const fn float4(name: &'a str, index: u16) -> Self {
        Self::vector(name, 2, index, 1)
    }

    /// A register-set constant with default `float4` type metadata.
    pub const fn vector(name: &'a str, register_set: u16, index: u16, count: u16) -> Self {
        Self {
            name,
            register_set,
            index,
            count,
            class: 1,
            kind: 3,
            rows: 1,
            columns: 4,
            elements: 1,
            default: None,
        }
    }

    /// A constant with explicit `D3DXSHADER_TYPEINFO` dimensions.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors D3DXSHADER_CONSTANTINFO and D3DXSHADER_TYPEINFO fields directly"
    )]
    pub const fn typed(
        name: &'a str,
        register_set: u16,
        index: u16,
        count: u16,
        class: u16,
        kind: u16,
        rows: u16,
        columns: u16,
        elements: u16,
    ) -> Self {
        Self {
            name,
            register_set,
            index,
            count,
            class,
            kind,
            rows,
            columns,
            elements,
            default: None,
        }
    }

    /// A row-major matrix constant at `c[index]`.
    pub const fn matrix(name: &'a str, index: u16, rows: u16, columns: u16) -> Self {
        Self::typed(name, 2, index, rows, 2, 3, rows, columns, 1)
    }

    /// A sampler entry at `s[index]`.
    pub const fn sampler(name: &'a str, index: u16) -> Self {
        Self {
            name,
            register_set: 3,
            index,
            count: 1,
            class: 4,
            kind: 0,
            rows: 1,
            columns: 1,
            elements: 0,
            default: None,
        }
    }

    /// Attach a 4-float default value to this entry.
    #[must_use]
    pub const fn with_default(mut self, default: [f32; 4]) -> Self {
        self.default = Some(default);
        self
    }
}

/// Infer the default target profile string from an SM3 version token.
pub const fn target_for_version(version: u32) -> &'static str {
    if (version >> 16) == (VS_3_0 >> 16) {
        "vs_3_0"
    } else {
        "ps_3_0"
    }
}

/// Build a `CTAB` comment-block token sequence using the default creator string `"test-fxc"`
/// and zero compiler flags.
pub fn ctab_comment(version: u32, target: &str, entries: &[CtabEntry<'_>]) -> Vec<u32> {
    ctab_comment_with(version, "test-fxc", target, 0, entries)
}

/// Build a `CTAB` comment-block token sequence with explicit creator string and `D3DXSHADER_*` flags.
pub fn ctab_comment_with(
    version: u32,
    creator: &str,
    target: &str,
    flags: u32,
    entries: &[CtabEntry<'_>],
) -> Vec<u32> {
    let header_size = 28usize;
    let info_size = 20usize;
    let type_info_size = 12usize;
    let infos_start = header_size;
    let types_start = infos_start + entries.len() * info_size;
    let mut cursor = types_start + entries.len() * type_info_size;

    let mut name_offsets = Vec::with_capacity(entries.len());
    let mut default_offsets = Vec::with_capacity(entries.len());
    let mut tail = Vec::new();

    for entry in entries {
        name_offsets.push(u32::try_from(cursor).expect("CTAB offset fits u32"));
        tail.extend_from_slice(entry.name.as_bytes());
        tail.push(0);
        cursor += entry.name.len() + 1;
    }
    let creator_offset = u32::try_from(cursor).expect("CTAB offset fits u32");
    tail.extend_from_slice(creator.as_bytes());
    tail.push(0);
    cursor += creator.len() + 1;
    let target_offset = u32::try_from(cursor).expect("CTAB offset fits u32");
    tail.extend_from_slice(target.as_bytes());
    tail.push(0);
    cursor += target.len() + 1;
    while !cursor.is_multiple_of(4) {
        tail.push(0);
        cursor += 1;
    }
    for entry in entries {
        if let Some(val) = entry.default {
            default_offsets.push(u32::try_from(cursor).expect("CTAB offset fits u32"));
            for f in val {
                tail.extend_from_slice(&f.to_le_bytes());
            }
            cursor += 16;
        } else {
            default_offsets.push(0);
        }
    }

    let mut table = Vec::with_capacity(cursor);
    for word in [
        u32::try_from(header_size).expect("fits u32"),
        creator_offset,
        version,
        u32::try_from(entries.len()).expect("entry count fits u32"),
        u32::try_from(infos_start).expect("fits u32"),
        flags,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    for (idx, entry) in entries.iter().enumerate() {
        let type_off = u32::try_from(types_start + idx * type_info_size).expect("fits u32");
        table.extend_from_slice(&name_offsets[idx].to_le_bytes());
        for half in [entry.register_set, entry.index, entry.count, 0u16] {
            table.extend_from_slice(&half.to_le_bytes());
        }
        table.extend_from_slice(&type_off.to_le_bytes());
        table.extend_from_slice(&default_offsets[idx].to_le_bytes());
    }
    for entry in entries {
        for half in [
            entry.class,
            entry.kind,
            entry.rows,
            entry.columns,
            entry.elements,
            0u16,
        ] {
            table.extend_from_slice(&half.to_le_bytes());
        }
    }
    table.extend_from_slice(&tail);
    while !table.len().is_multiple_of(4) {
        table.push(0);
    }

    let length = u32::try_from(table.len() / 4 + 1).expect("CTAB size fits u32");
    let mut out = Vec::with_capacity(2 + table.len() / 4);
    out.push(0xfffe | (length << 16));
    out.push(u32::from_le_bytes(*b"CTAB"));
    for chunk in table.as_chunks::<4>().0 {
        out.push(u32::from_le_bytes(*chunk));
    }
    out
}

/// Build a `CTAB` comment block containing only sampler entries.
pub fn ctab_samplers(version: u32, target: &str, samplers: &[(&str, u16)]) -> Vec<u32> {
    let entries: Vec<CtabEntry<'_>> = samplers
        .iter()
        .map(|&(name, reg)| CtabEntry::sampler(name, reg))
        .collect();
    ctab_comment(version, target, &entries)
}

/// Build a `CTAB` comment block containing sequential `float4` constants starting at `c0`.
pub fn ctab_names(version: u32, target: &str, names: &[&str]) -> Vec<u32> {
    let entries: Vec<CtabEntry<'_>> = names
        .iter()
        .enumerate()
        .map(|(idx, &name)| CtabEntry::float4(name, u16::try_from(idx).expect("reg fits u16")))
        .collect();
    ctab_comment(version, target, &entries)
}

/// Build a complete SM3 byte stream with an embedded `CTAB` comment block and raw body tokens.
///
/// The `CTAB` block is emitted whenever `entries` is non-empty.
pub fn sm3_with_ctab(version: u32, entries: &[CtabEntry<'_>], body: &[u32]) -> Vec<u8> {
    let mut words = Vec::with_capacity(1 + body.len());
    words.push(version);
    if !entries.is_empty() {
        words.extend(ctab_comment(version, target_for_version(version), entries));
    }
    words.extend_from_slice(body);
    encode_words(&words)
}

/// Wrap an existing SM3 token stream (starting with its version token) with a flags-only `CTAB`.
pub fn with_ctab_flags(flags: u32, tokens: &[u32]) -> Vec<u8> {
    let version = tokens[0];
    let target = target_for_version(version);
    let comment = ctab_comment_with(version, "fxc", target, flags, &[]);
    let mut words = Vec::with_capacity(tokens.len() + comment.len());
    words.push(version);
    words.extend(comment);
    words.extend_from_slice(&tokens[1..]);
    encode_words(&words)
}
