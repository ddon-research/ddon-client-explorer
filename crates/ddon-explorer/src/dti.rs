//! The resource classes an archive entry's type id names: `MtDTI::from(type)` in the client,
//! here the table ddon-data-s2's class pages give (`dti_table.rs`).

use crate::dti_table::TABLE;

/// A resource class, as a DTI id names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DtiClass {
    /// The class's name.
    pub name: &'static str,
    /// Its file extension (`getExt`), without the dot.
    pub extension: &'static str,
}

/// The class `type_id` names, when the table knows it.
pub fn class_of(type_id: u32) -> Option<DtiClass> {
    TABLE
        .binary_search_by_key(&type_id, |&(id, _, _)| id)
        .ok()
        .and_then(|index| TABLE.get(index))
        .map(|&(_, extension, name)| DtiClass { name, extension })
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
    TABLE
        .iter()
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
    #[case::unknown(0, None)]
    fn a_type_id_names_its_class(#[case] type_id: u32, #[case] expected: Option<DtiClass>) {
        assert_eq!(class_of(type_id), expected);
    }

    #[rstest]
    #[case::known(0x241f_5deb, "tex")]
    #[case::unknown(0x0000_abcd, "0000abcd")]
    fn an_entry_s_extension_is_its_class_s_or_its_id(
        #[case] type_id: u32,
        #[case] extension: &str,
    ) {
        assert_eq!(extension_of(type_id), extension);
    }

    #[test]
    fn the_table_is_sorted_by_id_with_no_repeat() {
        assert!(TABLE.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
