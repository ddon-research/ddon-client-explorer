//! The contents of a save file's known entries, field by field.
//!
//! - `DATA_BODY` of the main save is what `cStorageData::save` writes: its own members, then
//!   `sPadExt`'s pad list and `sInputManager::writeData`'s key settings, each from the version
//!   that added it;
//! - `DATA_BODY` of an edit preset is what `cStorageDataEdit::save` writes;
//! - an edit preset's user header is what `cStorageDataEdit::saveUserHeader` writes: a version
//!   and `cStorageDataBase::UserHeader`;
//! - `SubTitle` and `Detail` are zero-padded text.
//!
//! The writers' save version is the file's `DATA_VERSION`. A body's bytes after the last field
//! are the rest of its buffer, which the client fills with zeros before it writes.

use super::cursor::{Cursor, size, text_of};
use super::{SaveError, SaveFile};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

/// `SAVEDATA_TYPE`: which save a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SaveDataType {
    /// `SAVEDATA_TYPE_MAIN`, `savedata.dat`: it holds the launcher's keys.
    #[serde(rename = "SAVEDATA_TYPE_MAIN")]
    Main,
    /// `SAVEDATA_TYPE_EDIT`, an `editdata<n>.dat` preset.
    #[serde(rename = "SAVEDATA_TYPE_EDIT")]
    Edit,
}

/// A field's value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum FieldValue {
    /// An unsigned number.
    Unsigned(u64),
    /// A signed number.
    Signed(i64),
    /// A float.
    Float(f32),
    /// Text.
    Text(String),
    /// A list of numbers.
    List(Vec<u64>),
}

/// Named fields in their write order, a document's object.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fields(pub Vec<(&'static str, FieldValue)>);

impl Fields {
    fn push(&mut self, name: &'static str, value: FieldValue) {
        self.0.push((name, value));
    }

    /// The value of the field `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&FieldValue> {
        self.0
            .iter()
            .find(|(field, _)| *field == name)
            .map(|(_, value)| value)
    }
}

impl Serialize for Fields {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// An entry's key and type by name, in the file's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryName {
    /// The key's name, when it is one of [`KEYS`](super::KEYS).
    pub key: Option<&'static str>,
    /// The type's name, when `sSavedata::TYPE` names it.
    pub type_name: Option<&'static str>,
}

/// A save file's known entries, decoded.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Decoded {
    /// Each entry's key and type by name, in the file's order.
    pub entries: Vec<EntryName>,
    /// Which save the file is, by its keys.
    pub save_type: Option<SaveDataType>,
    /// `DATA_VERSION`, the save version the body was written with.
    pub data_version: Option<u32>,
    /// `DATA_LAUNCHER_VERSION`.
    pub launcher_version: Option<u32>,
    /// `DATA_BODY` of the main save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_data: Option<StorageData>,
    /// `DATA_BODY` of an edit preset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<EditBody>,
    /// An edit preset's user header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_header: Option<EditUserHeader>,
    /// `SubTitle`'s text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_title: Option<String>,
    /// `Detail`'s text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Whether `DATA_LAUNCHER_BODY` is all zeros.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launcher_body_zero: Option<bool>,
    /// Each entry whose content did not decode, with the reason.
    pub problems: Vec<String>,
}

/// `cStorageData`'s members and what its `save` writes after them.
#[derive(Debug, Clone, Serialize)]
pub struct StorageData {
    /// `mDataU8`, `mDataU16`, `mDataU32` (written as a `u8`, a `u16` and a `u32`).
    pub data: Fields,
    /// `mOptionSys`, `cStorageData::stOptionDataSystem`.
    pub option_sys: Fields,
    /// `mOptionSys.mKeyJobLinks`, written after its count.
    pub key_job_links: Vec<u8>,
    /// `mTitle`, `cStorageData::stTitle`.
    pub title: Fields,
    /// `mTutorialGuide.mFinishTutorial`, one bit per guide.
    pub finish_tutorial: Vec<u32>,
    /// `mTutorialGuide.mLatestTutorial`.
    pub latest_tutorial: Vec<u32>,
    /// `mAreaMasterTalk.mIsFirstTalkEnd`, one bit per area.
    pub is_first_talk_end: Vec<u32>,
    /// `sPadExt`'s list, from save version `0x1000008`.
    pub pad_info: Option<PadInfoList>,
    /// `sInputManager`'s key settings, from save version `0x1000005`.
    pub input_key_config: Option<InputKeyConfig>,
    /// The body's bytes after the last field.
    pub unread: usize,
    /// How many of them are not zero.
    pub unread_nonzero: usize,
}

/// `sPadExt`'s pad list as its save writes it.
#[derive(Debug, Clone, Serialize)]
pub struct PadInfoList {
    /// The number the client compares on load before it reads the list.
    pub magic: u32,
    /// The pads, one per `sPadExt::cPadInfo`.
    pub pads: Vec<PadInfo>,
}

/// One `sPadExt::cPadInfo`: three texts, each written after its size.
#[derive(Debug, Clone, Serialize)]
pub struct PadInfo {
    /// The texts, without their padding.
    pub texts: Vec<String>,
}

/// `sInputManager::writeData`: `sInputManager::header`, then each `cKeyCustomManager`.
#[derive(Debug, Clone, Serialize)]
pub struct InputKeyConfig {
    /// `header.magic`: `KCM`.
    pub magic: String,
    /// `header.version`.
    pub version: u32,
    /// `header.settingNum`: how many settings follow.
    pub setting_num: u16,
    /// The header's two padding bytes.
    pub padding: u16,
    /// The settings.
    pub settings: Vec<KeyCustomManager>,
}

/// One `cKeyCustomManager` as its writer writes it.
#[derive(Debug, Clone, Serialize)]
pub struct KeyCustomManager {
    /// The byte the writer starts with, which `sInputManager::writeData` passes as 255.
    pub lead: u8,
    /// `mUserName`.
    pub user_name: String,
    /// The `cKeyCustom` records, each its `mSt`.
    pub keys: Vec<KeyCustom>,
}

/// `cKeyCustom::stKeyCustom`, 20 bytes.
#[derive(Debug, Clone, Serialize)]
pub struct KeyCustom {
    /// `mJobId`.
    pub job_id: u8,
    /// `mKbcIndex`.
    pub kbc_index: u8,
    /// `mKbmFlag`: `mValidKey`, `mValidBtn`, `mCtrl`, `mShift`, `mAlt`, `mTab`, `mToggle` from bit 0.
    pub kbm_flag: u16,
    /// `mKey`.
    pub key: u16,
    /// `mBtn`.
    pub btn: u16,
    /// `mPadFlag`: `mValidPad`, `mLB`, `mRB`, `mLT`, `mRT`, `mLS`, `mRS` and the second set from bit 8.
    pub pad_flag: u16,
    /// The two padding bytes before `mPad`.
    pub padding: u16,
    /// `mPad`.
    pub pad: u32,
    /// `mPad2`.
    pub pad2: u32,
}

/// What `cStorageDataEdit::save` writes.
#[derive(Debug, Clone, Serialize)]
pub struct EditBody {
    /// The members in their write order.
    pub fields: Fields,
    /// The body's bytes after the last field.
    pub unread: usize,
    /// How many of them are not zero.
    pub unread_nonzero: usize,
}

/// What `cStorageDataEdit::saveUserHeader` writes.
#[derive(Debug, Clone, Serialize)]
pub struct EditUserHeader {
    /// The user header's version (`USER_HEADER_SAVEDATA_VERSION`, 1).
    pub version: u32,
    /// `playerName`.
    pub player_name: String,
    /// `comment`.
    pub comment: String,
    /// `createTime`, seconds since 1970.
    pub create_time: i64,
    /// `bodyType`.
    pub body_type: u8,
}

const OPTION_SYS: [&str; 50] = [
    "mGamma",
    "mVolChatRcv",
    "mVolSysSE",
    "mVolVoiceNpc",
    "mVolVoicePawn",
    "mVolVoicePl",
    "mVolVoicePt",
    "mVolVoiceEm",
    "mVolVoiceSCC",
    "mVolBGMBattle",
    "mVolBGMOther",
    "mVolSEEnv",
    "mVolSEEm",
    "mVolSEPl",
    "mVolSEPt",
    "mVolSEOther",
    "mPadVibration",
    "mActPltType",
    "mIsDirectChat",
    "mIsCamVRevPad",
    "mIsCamHRevPad",
    "mIsCamVRevKeyboard",
    "mIsCamHRevKeyboard",
    "mCamSpdPad",
    "mCamSpdMouse",
    "mMouseCursorSpd",
    "mOthersEffTrans",
    "mFrameRate",
    "mTexResolution",
    "mAntiAliasing",
    "mLightHardwareMode",
    "mShadowQuality",
    "mShadowResolution",
    "mShadowDistance",
    "mShadow00",
    "mShadow01",
    "mShadow02",
    "mShadowVtxSmoother",
    "mShadowLantern",
    "mGrassVolume",
    "mGrassQuality",
    "mGrassDistance",
    "mOmDistance",
    "mOmLOD",
    "mChrDispNum",
    "mChrDispDistance",
    "mEftBGQuality",
    "mEftBattleTarget",
    "mEftResponse",
    "mUILarge",
];

/// How `cStorageDataEdit::save` writes a member.
#[derive(Clone, Copy)]
enum Width {
    /// A signed word (`s32`).
    Signed,
    /// A float (`f32`).
    Float,
}

/// `cStorageDataEdit`'s members `save` writes after the body type, in write order;
/// `mElfmimi` only from save version `0x1000016`.
const EDIT_FIELDS: [(&str, Width); 61] = [
    ("mHair", Width::Signed),
    ("mBeard", Width::Signed),
    ("mMakeup", Width::Signed),
    ("mScar", Width::Signed),
    ("mWrinkleValue", Width::Float),
    ("mEyePresetNo", Width::Signed),
    ("mEyebrowTexNo", Width::Signed),
    ("mNosePresetNo", Width::Signed),
    ("mMouthPresetNo", Width::Signed),
    ("mSokutoubuValue", Width::Float),
    ("mHitaiValue", Width::Float),
    ("mMimijyougeValue", Width::Float),
    ("mMabisasijyougeValue", Width::Float),
    ("mHitomiookisaValue", Width::Float),
    ("mMeookisaValue", Width::Float),
    ("mMekaitenValue", Width::Float),
    ("mKannkakuValue", Width::Float),
    ("mEyebrowUVOffsetYValue", Width::Float),
    ("mEyebrowUVOffsetXValue", Width::Float),
    ("mMayukaitenValue", Width::Float),
    ("mMikentakasaValue", Width::Float),
    ("mMikenhabaValue", Width::Float),
    ("mHanajyougeValue", Width::Float),
    ("mHanahabaValue", Width::Float),
    ("mHanatakasaValue", Width::Float),
    ("mHanakakudoValue", Width::Float),
    ("mHohobonejyougeValue", Width::Float),
    ("mHohoboneryouValue", Width::Float),
    ("mMimiookisaValue", Width::Float),
    ("mMimimukiValue", Width::Float),
    ("mElfmimi", Width::Float),
    ("mHanakuchijyougeValue", Width::Float),
    ("mAgozengoValue", Width::Float),
    ("mKuchihabaValue", Width::Float),
    ("mKuchiatsusaValue", Width::Float),
    ("mHohonikuValue", Width::Float),
    ("mAgosakijyougeValue", Width::Float),
    ("mAgosakihabaValue", Width::Float),
    ("mErahonejyougeValue", Width::Float),
    ("mErahonehabaValue", Width::Float),
    ("mHeightValue", Width::Float),
    ("mHeadSizeValue", Width::Float),
    ("mNeckOffsetValue", Width::Float),
    ("mNeckScaleValue", Width::Float),
    ("mUpperBodyScaleXValue", Width::Float),
    ("mBellySizeValue", Width::Float),
    ("mTeatScaleValue", Width::Float),
    ("mTekubiSizeValue", Width::Float),
    ("mKoshiOffsetValue", Width::Float),
    ("mKoshiSizeValue", Width::Float),
    ("mAnkleOffsetValue", Width::Float),
    ("mFatValue", Width::Float),
    ("mMuscleValue", Width::Float),
    ("mMotionFilterValue", Width::Float),
    ("mColorSkin", Width::Signed),
    ("mColorHair", Width::Signed),
    ("mColorBeard", Width::Signed),
    ("mColorEyebrow", Width::Signed),
    ("mColorREye", Width::Signed),
    ("mColorLEye", Width::Signed),
    ("mColorMakeup", Width::Signed),
];

/// `sSavedataExt::DATA_VERSION`, the save version the writers this module reads write: a
/// later build's main body adds options this decoder does not know, and its edit body adds
/// fields after the last one decoded here.
const DATA_VERSION: u32 = 0x100_001A;
/// The save version from which `sPadExt`'s list is written.
const PAD_INFO_VERSION: u32 = 0x100_0008;
/// The save version from which `sInputManager`'s key settings are written.
const KEY_CONFIG_VERSION: u32 = 0x100_0005;
/// The save version from which `mElfmimi` is written.
const ELFMIMI_VERSION: u32 = 0x100_0016;

/// Decodes `file`'s known entries; an entry that does not decode is listed in
/// [`Decoded::problems`].
#[must_use]
pub fn decode(file: &SaveFile) -> Decoded {
    let mut decoded = Decoded {
        data_version: file.entry("DATA_VERSION").map(super::Entry::low_word),
        launcher_version: file
            .entry("DATA_LAUNCHER_VERSION")
            .map(super::Entry::low_word),
        entries: file
            .entries
            .iter()
            .map(|entry| EntryName {
                key: super::key_name(entry.hash),
                type_name: super::ValueType::of(entry.value_type).map(super::ValueType::name),
            })
            .collect(),
        ..Decoded::default()
    };
    decoded.save_type = match (decoded.launcher_version, file.entry("DATA_BODY")) {
        (Some(_), _) => Some(SaveDataType::Main),
        (None, Some(_)) => Some(SaveDataType::Edit),
        (None, None) => None,
    };
    let version = decoded.data_version.unwrap_or(0);
    if version > DATA_VERSION {
        decoded.problems.push(format!(
            "DATA_BODY: save version {version:#x} is newer than the writers' {DATA_VERSION:#x}: \
             a later build's fields are not decoded"
        ));
    }
    if let Some(body) = file.entry("DATA_BODY") {
        match decoded.save_type {
            Some(SaveDataType::Main) if version > DATA_VERSION => {}
            Some(SaveDataType::Main) => match storage_data(&body.data.0, version) {
                Ok(data) => decoded.storage_data = Some(data),
                Err(error) => decoded.problems.push(format!("DATA_BODY: {error}")),
            },
            _ => match edit_body(&body.data.0, version) {
                Ok(data) => decoded.edit = Some(data),
                Err(error) => decoded.problems.push(format!("DATA_BODY: {error}")),
            },
        }
    }
    if decoded.save_type == Some(SaveDataType::Edit)
        && let Some(user_header) = &file.user_header
    {
        match edit_user_header(&user_header.0) {
            Ok(header) => decoded.user_header = Some(header),
            Err(error) => decoded.problems.push(format!("the user header: {error}")),
        }
    }
    decoded.sub_title = file.entry("SubTitle").map(|entry| text_of(&entry.data.0));
    decoded.detail = file.entry("Detail").map(|entry| text_of(&entry.data.0));
    decoded.launcher_body_zero = file
        .entry("DATA_LAUNCHER_BODY")
        .map(|entry| entry.data.0.iter().all(|&byte| byte == 0));
    decoded
}

fn unread(at: &Cursor<'_>) -> (usize, usize) {
    let rest = at.rest();
    (rest.len(), rest.iter().filter(|&&byte| byte != 0).count())
}

fn storage_data(bytes: &[u8], version: u32) -> Result<StorageData, SaveError> {
    let mut at = Cursor::new(bytes);
    let mut data = Fields::default();
    data.push("mDataU8", FieldValue::Unsigned(at.u8("mDataU8")?.into()));
    data.push("mDataU16", FieldValue::Unsigned(at.u16("mDataU16")?.into()));
    data.push("mDataU32", FieldValue::Unsigned(at.u32("mDataU32")?.into()));
    let mut option_sys = Fields::default();
    for name in OPTION_SYS {
        option_sys.push(name, FieldValue::Unsigned(at.u8(name)?.into()));
    }
    let links = at.u8("mKeyJobLinks' count")?;
    let key_job_links = at.bytes(usize::from(links), "mKeyJobLinks")?.to_vec();
    let mut title = Fields::default();
    title.push(
        "mLookOpMovie",
        FieldValue::Unsigned(at.u8("mLookOpMovie")?.into()),
    );
    title.push(
        "mIsFirstOption",
        FieldValue::Unsigned(at.u8("mIsFirstOption")?.into()),
    );
    let mut finish_tutorial = Vec::new();
    for _ in 0..16 {
        finish_tutorial.push(at.u32("mFinishTutorial")?);
    }
    let mut latest_tutorial = Vec::new();
    for _ in 0..5 {
        latest_tutorial.push(at.u32("mLatestTutorial")?);
    }
    let is_first_talk_end = vec![at.u32("mIsFirstTalkEnd")?];
    let pad_info = if version >= PAD_INFO_VERSION {
        Some(pad_info(&mut at)?)
    } else {
        None
    };
    let input_key_config = if version >= KEY_CONFIG_VERSION {
        Some(input_key_config(&mut at)?)
    } else {
        None
    };
    let (unread, unread_nonzero) = unread(&at);
    Ok(StorageData {
        data,
        option_sys,
        key_job_links,
        title,
        finish_tutorial,
        latest_tutorial,
        is_first_talk_end,
        pad_info,
        input_key_config,
        unread,
        unread_nonzero,
    })
}

fn pad_info(at: &mut Cursor<'_>) -> Result<PadInfoList, SaveError> {
    let magic = at.u32("sPadExt's list")?;
    let count = at.u32("sPadExt's list")?;
    let mut pads = Vec::new();
    for _ in 0..count {
        let mut texts = Vec::new();
        for _ in 0..3 {
            let len = size(at.u32("a pad's text size")?, "a pad's text")?;
            texts.push(text_of(at.bytes(len, "a pad's text")?));
        }
        pads.push(PadInfo { texts });
    }
    Ok(PadInfoList { magic, pads })
}

fn input_key_config(at: &mut Cursor<'_>) -> Result<InputKeyConfig, SaveError> {
    let header_size = at.u8("sInputManager::header's size")?;
    let header = at.bytes(usize::from(header_size), "sInputManager::header")?;
    let mut fields = Cursor::new(header);
    let magic = text_of(fields.bytes(4, "header.magic")?);
    let version = fields.u32("header.version")?;
    let setting_num = fields.u16("header.settingNum")?;
    let padding = fields.u16("the header's padding")?;
    let mut settings = Vec::new();
    for _ in 0..setting_num {
        let lead = at.u8("a key setting")?;
        let user_name = at.c_string("mUserName")?;
        let count = at.u8("the key count")?;
        let mut keys = Vec::new();
        for _ in 0..count {
            let record_size = at.u8("a key's size")?;
            let record = at.bytes(usize::from(record_size), "a key")?;
            let mut key = Cursor::new(record);
            keys.push(KeyCustom {
                job_id: key.u8("mJobId")?,
                kbc_index: key.u8("mKbcIndex")?,
                kbm_flag: key.u16("mKbmFlag")?,
                key: key.u16("mKey")?,
                btn: key.u16("mBtn")?,
                pad_flag: key.u16("mPadFlag")?,
                padding: key.u16("mPadFlag's padding")?,
                pad: key.u32("mPad")?,
                pad2: key.u32("mPad2")?,
            });
        }
        settings.push(KeyCustomManager {
            lead,
            user_name,
            keys,
        });
    }
    Ok(InputKeyConfig {
        magic,
        version,
        setting_num,
        padding,
        settings,
    })
}

fn edit_body(bytes: &[u8], version: u32) -> Result<EditBody, SaveError> {
    let mut at = Cursor::new(bytes);
    let mut fields = Fields::default();
    fields.push("mPlayerName", FieldValue::Text(at.c_string("mPlayerName")?));
    fields.push("mComment", FieldValue::Text(at.c_string("mComment")?));
    fields.push(
        "mBodyType",
        FieldValue::Unsigned(at.u8("mBodyType")?.into()),
    );
    for (name, kind) in EDIT_FIELDS {
        if name == "mElfmimi" && version < ELFMIMI_VERSION {
            continue;
        }
        match kind {
            Width::Signed => fields.push(name, FieldValue::Signed(at.i32(name)?.into())),
            Width::Float => fields.push(name, FieldValue::Float(at.f32(name)?)),
        }
    }
    let (unread, unread_nonzero) = unread(&at);
    Ok(EditBody {
        fields,
        unread,
        unread_nonzero,
    })
}

fn edit_user_header(bytes: &[u8]) -> Result<EditUserHeader, SaveError> {
    let mut at = Cursor::new(bytes);
    let version = at.u32("the user header's version")?;
    let player_name = text_of(at.bytes(64, "playerName")?);
    let comment = text_of(at.bytes(128, "comment")?);
    let create_time = at.i64("createTime")?;
    let body_type = at.u8("bodyType")?;
    Ok(EditUserHeader {
        version,
        player_name,
        comment,
        create_time,
        body_type,
    })
}
