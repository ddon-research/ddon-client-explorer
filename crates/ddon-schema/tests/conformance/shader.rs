//! What the shader family adds to the whole folder's checks; its rows read the
//! client's files through the command line.

use crate::support::FamilyInfo;

/// The shader classes' files lie beside `rom`, and this module reads them.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    beside_rom: &["rShader2", "rShaderPackage"],
    ..FamilyInfo::NONE
};
