//! The resource classes an archive entry's type id names: `MtDTI::from(type)` in the client,
//! here the table ddon-data-s2's class pages give (`dti_table.rs`) and the classes this crate
//! reads that it leaves out; and the two ways a file names another resource, a class and a path
//! ([`ResourcePath`]) or the `u64` id a `cResPath` holds ([`ResPathId`]).

use crate::Text;
use crate::catalog;
use crate::core::{FieldType, JAMCRC, ReadContext, model};
use crate::dti_names::NAMES;
use crate::dti_table::TABLE;
use binrw::binrw;
use std::sync::LazyLock;

/// A resource a file names by its class's DTI id and its path, without the extension.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourcePath {
    /// The class's DTI id.
    pub type_id: u32,
    /// The path, its folders separated by backslashes.
    pub path: Text,
}

/// `cResPathBase::mId` (`cResPath.h`): a resource named by one `u64`, its class's DTI id in
/// the high word and jamcrc of its path (without the extension) in the low word; 0 names none.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(transparent)]
pub struct ResPathId(pub u64);

impl ResPathId {
    /// The id of the resource of class `type_id` at `path`.
    pub fn of(type_id: u32, path: &[u8]) -> Self {
        Self(u64::from(type_id) << 32 | u64::from(JAMCRC.checksum(path)))
    }

    /// The class's DTI id, the high word.
    pub fn type_id(self) -> u32 {
        let [_, _, _, _, a, b, c, d] = self.0.to_le_bytes();
        u32::from_le_bytes([a, b, c, d])
    }

    /// jamcrc of the path, the low word.
    pub fn path_crc(self) -> u32 {
        let [a, b, c, d, ..] = self.0.to_le_bytes();
        u32::from_le_bytes([a, b, c, d])
    }

    /// Whether the id names no resource.
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl FieldType for ResPathId {
    fn kind(_: ReadContext) -> &'static str {
        "cResPath"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(8)
    }
}

/// The DTI id of the class named `class`: jamcrc of the name, its top bit clear, as every id
/// of the class table is of its name (`MtDTI::from(id)` finds the class by it).
pub fn class_id(class: &str) -> u32 {
    JAMCRC.checksum(class.as_bytes()) & 0x7fff_ffff
}

/// The resource classes this crate reads that the table leaves out, as `TABLE`'s rows sorted
/// by id: each class the table names under no id, under its own [`class_id`] (the id the
/// client registers a class under is that of its name), with the extension its
/// [`Resource`](crate::core::Resource) gives. An id the table holds, or the name list gives to
/// another class, stays theirs.
static READ_CLASSES: LazyLock<Vec<(u32, &'static str, &'static str)>> = LazyLock::new(|| {
    let mut rows: Vec<_> = catalog::all()
        .iter()
        .filter(|info| TABLE.iter().all(|&(_, _, name)| name != info.class))
        .map(|info| (class_id(info.class), info.extension, info.class))
        .filter(|&(id, _, class)| {
            TABLE
                .binary_search_by_key(&id, |&(known, _, _)| known)
                .is_err()
                && NAMES
                    .binary_search_by_key(&id, |&(known, _)| known)
                    .ok()
                    .and_then(|index| NAMES.get(index))
                    .is_none_or(|&(_, name)| name == class)
        })
        .collect();
    rows.sort_unstable();
    rows
});

/// Every resource class an id names: the table's rows, then the classes this crate reads that
/// it leaves out.
fn rows() -> impl Iterator<Item = &'static (u32, &'static str, &'static str)> {
    TABLE.iter().chain(READ_CLASSES.iter())
}

/// The DTI id of the resource class named `class`, when the table knows it or this crate
/// reads it.
pub fn type_id_of_class(class: &str) -> Option<u32> {
    rows()
        .find(|&&(_, _, name)| name == class)
        .map(|&(id, _, _)| id)
}

/// A resource class, as a DTI id names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DtiClass {
    /// The class's name.
    pub name: &'static str,
    /// Its file extension (`getExt`), without the dot.
    pub extension: &'static str,
}

/// The class `type_id` names, when the table knows it or this crate reads it.
pub fn class_of(type_id: u32) -> Option<DtiClass> {
    let found = |rows: &'static [(u32, &'static str, &'static str)]| {
        rows.binary_search_by_key(&type_id, |&(id, _, _)| id)
            .ok()
            .and_then(|index| rows.get(index))
    };
    found(&TABLE)
        .or_else(|| found(&READ_CLASSES))
        .map(|&(_, extension, name)| DtiClass { name, extension })
}

/// The name of the class `type_id` names: a resource class's, or any other class's the client
/// registers, when its name hashes to that id and no other name of the list does.
pub fn name_of(type_id: u32) -> Option<&'static str> {
    class_of(type_id).map(|class| class.name).or_else(|| {
        NAMES
            .binary_search_by_key(&type_id, |&(id, _)| id)
            .ok()
            .and_then(|index| NAMES.get(index))
            .map(|&(_, name)| name)
    })
}

/// The extension an entry of `type_id` is written with: the class's, or the id in eight hex
/// digits when the table does not know it.
pub fn extension_of(type_id: u32) -> String {
    class_of(type_id).map_or_else(
        || format!("{type_id:08x}"),
        |class| class.extension.to_owned(),
    )
}

/// The type id an entry file's extension names, [`extension_of`]'s inverse: the id of the
/// class whose extension it is, or the id an extension of eight hex digits spells. `None` for
/// any other extension.
pub fn type_id_of(extension: &str) -> Option<u32> {
    let spelled = || {
        (extension.len() == 8 && extension.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(extension, 16).ok())
            .flatten()
    };
    rows()
        .find(|&&(_, known, _)| known == extension)
        .map(|&(id, _, _)| id)
        .or_else(spelled)
}

#[cfg(test)]
mod tests {
    use super::{DtiClass, TABLE, class_of, extension_of};
    use rstest::rstest;

    #[rstest]
    #[case::texture(0x241f_5deb, Some(DtiClass { name: "rTexture", extension: "tex" }))]
    #[case::pc_sound(0x724d_f879, Some(DtiClass { name: "rSoundSourceMSADPCM", extension: "xsew" }))]
    #[case::read_here_not_in_the_table(
        0x0235_8e1a,
        Some(DtiClass { name: "rShaderPackage", extension: "spkg" })
    )]
    #[case::unknown(0, None)]
    fn a_type_id_names_its_class(#[case] type_id: u32, #[case] expected: Option<DtiClass>) {
        assert_eq!(class_of(type_id), expected);
    }

    #[rstest]
    #[case::known(0x241f_5deb, "tex")]
    #[case::read_here_not_in_the_table(0x0235_8e1a, "spkg")]
    #[case::unknown(0x0000_abcd, "0000abcd")]
    fn an_entry_s_extension_is_its_class_s_or_its_id(
        #[case] type_id: u32,
        #[case] extension: &str,
    ) {
        assert_eq!(extension_of(type_id), extension);
    }

    #[rstest]
    #[case::read_here_not_in_the_table("spkg", Some(0x0235_8e1a))]
    #[case::in_the_table("tex", Some(0x241f_5deb))]
    #[case::spelled("0000abcd", Some(0x0000_abcd))]
    #[case::neither("nothing", None)]
    fn an_extension_names_its_type_id(#[case] extension: &str, #[case] expected: Option<u32>) {
        assert_eq!(super::type_id_of(extension), expected);
    }

    #[test]
    fn the_table_is_sorted_by_id_with_no_repeat() {
        assert!(TABLE.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
