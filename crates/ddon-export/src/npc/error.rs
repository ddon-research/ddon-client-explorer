use super::client::FetchError;

/// Why an NPC look could not be read or exported.
#[derive(Debug, thiserror::Error)]
pub enum NpcError {
    /// Fetching or exporting a client resource failed.
    #[error("{0}")]
    Fetch(#[source] Box<FetchError>),
    /// Inspecting or exporting an enemy-backed NPC failed.
    #[error("{0}")]
    Enemy(#[from] crate::enemy::EnemyError),
    /// Assembling the glTF scene failed.
    #[error("{0}")]
    Scene(#[from] crate::scene::SceneError),
    /// A resource class had no registered DTI type id.
    #[error("{class} has no DTI id")]
    MissingDtiId {
        /// Name of the DTI class.
        class: String,
    },
    /// Parsing a client resource failed.
    #[error("{shown}: {source}")]
    Schema {
        /// Resource path or archive location as displayed.
        shown: String,
        /// Underlying schema parse error.
        #[source]
        source: ddon_client::Error,
    },
    /// A client resource uses a version without a layout here.
    #[error("{shown}: a version with no layout here")]
    UnsupportedVersion {
        /// Resource path or archive location as displayed.
        shown: String,
    },
    /// A montage file uses an unsupported version.
    #[error("{shown}: montage version {version} has no layout here")]
    UnsupportedMontageVersion {
        /// Resource path or archive location as displayed.
        shown: String,
        /// Montage version found.
        version: u32,
    },
    /// A face preset file uses an unsupported version.
    #[error("{shown}: face preset version {version} has no layout here")]
    UnsupportedFacePresetVersion {
        /// Resource path or archive location as displayed.
        shown: String,
        /// Face preset version found.
        version: u32,
    },
    /// The requested look does not exist in the client's archives.
    #[error("NPC {id}: no look {look:02} ({name}.ned) in the client's archives")]
    MissingLook {
        /// NPC identifier.
        id: u32,
        /// Requested look number.
        look: u32,
        /// Expected look stem (`n<id>_<look>`).
        name: String,
    },
    /// The requested look exceeds the enemy archive's spawn looks.
    #[error("NPC {id}: look {look:02} is past enemy {enemy_name}'s {spawn_count} spawn look(s)")]
    EnemyLookOutOfRange {
        /// NPC identifier.
        id: u32,
        /// Requested look number.
        look: u32,
        /// Enemy archive name (`EM%06X`).
        enemy_name: String,
        /// Total available spawn looks.
        spawn_count: u32,
    },
    /// The NPC ledger lacks the requested NPC id.
    #[error("NPC {id}: the NPC ledger {shown} has no NPC {id}")]
    MissingLedgerNpc {
        /// NPC identifier.
        id: u32,
        /// Ledger archive/file location as displayed.
        shown: String,
    },
    /// An equipment item's model tag has no matching weapon resource row.
    #[error("{slot}: item {item}'s model tag {tag} has no weapon resource row of sex {sex} or 0")]
    MissingWeaponRow {
        /// Equipment slot name.
        slot: &'static str,
        /// Equipment item identifier.
        item: u32,
        /// Equipment model tag.
        tag: u32,
        /// Character sex value.
        sex: u8,
    },
    /// Reading or applying the body edit failed.
    #[error("the body edit: {0}")]
    BodyEdit(#[source] ddon_client::Error),
    /// Reading or applying the face edit failed.
    #[error("the face edit: {0}")]
    FaceEdit(#[source] ddon_client::Error),
    /// The face preset list did not contain the four expected presets.
    #[error("the face presets are not four")]
    FacePresetCount,
    /// Computing parts display failed.
    #[error("{name}: {source}")]
    PartsDisplay {
        /// Look name.
        name: String,
        /// Underlying parts display error.
        #[source]
        source: ddon_client::Error,
    },
    /// Fetching an enemy archive list failed.
    #[error("{name}: no enemy of this id: {source}")]
    EnemyArchiveLookup {
        /// Enemy archive name.
        name: String,
        /// Underlying fetch error.
        #[source]
        source: Box<FetchError>,
    },
    /// Parsing an enemy archive list failed.
    #[error("{name}: {shown}: {source}")]
    EnemyArchiveSchema {
        /// Enemy archive name.
        name: String,
        /// Archive list file location as displayed.
        shown: String,
        /// Underlying schema parse error.
        #[source]
        source: ddon_client::Error,
    },
    /// An enemy archive list uses an unsupported version.
    #[error("{name}: {shown}: a version with no layout")]
    EnemyArchiveVersion {
        /// Enemy archive name.
        name: String,
        /// Archive list file location as displayed.
        shown: String,
    },
    /// An enemy archive list lacked the enemy's tag.
    #[error("{name}: no enemy of this id: {shown} holds no tag 0x{tag_id:08x}")]
    MissingEnemyTag {
        /// Enemy archive name.
        name: String,
        /// Archive list file location as displayed.
        shown: String,
        /// Expected tag identifier.
        tag_id: u32,
    },
    /// An enemy archive list tag named no archive path.
    #[error("{name}: tag 0x{tag_id:08x} names no archive")]
    MissingEnemyArchive {
        /// Enemy archive name.
        name: String,
        /// Tag identifier.
        tag_id: u32,
    },
}

impl From<FetchError> for NpcError {
    fn from(error: FetchError) -> Self {
        Self::Fetch(Box::new(error))
    }
}
