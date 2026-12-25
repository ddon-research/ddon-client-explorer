//! The client's event register (`rEventParam`, `base/event/event_list.evp`) as a list of
//! events: each record's id, name, type and flags, and the archive that holds the event.
//!
//! - An event's id is its record's index: `sEventManager::getEventID` returns the index of the
//!   first record whose (`mStage`, `mEvNo`) match, so a later record with the same pair is never
//!   found by it ([`EventList::shadowed`]).
//! - Its name is `st%04dev%03d` of `mStage` and `mEvNo` (`sEventManager::getEventStage`), and
//!   its archive is `event/stNNNN/stNNNNevMMM.arc` under `rom`.
//! - `mType` is `cEventParam::EVENT_TYPE` and `mFlag` holds `cEventParam::EVENT_FLAG`'s bits
//!   (`rEventParam.h`); a type or a bit the enums do not name is kept as its number.

use crate::Error;
use crate::Text;
use crate::tbl2::season1::CEventParamS1;
use crate::tbl2::{CEventParam, EventParam};
use std::collections::BTreeMap;
use std::fmt;

/// The event register's path under `rom`.
pub const EVENT_LIST: &str = "base/event/event_list.evp";

/// The folder under `rom` that holds the events' archives.
pub const EVENT_FOLDER: &str = "event";

/// The refusal of an event register of a version with no layout here.
pub const EVENT_LIST_VERSION: Error = Error::Invalid {
    what: "an event register",
    why: "its version has no layout here",
};

/// An event's stage and number, `mStage` and `mEvNo`: its name is `st%04dev%03d` of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventName {
    /// `mStage`, the stage the event plays in.
    pub stage: u16,
    /// `mEvNo`, the event's number in its stage.
    pub number: u16,
}

impl EventName {
    /// The name `stNNNNevMMM` written as `fmt::Display` writes it, or `None` for any other
    /// spelling.
    pub fn parse(name: &str) -> Option<Self> {
        let (stage, number) = name.strip_prefix("st")?.split_once("ev")?;
        let parsed = Self {
            stage: digits(stage)?,
            number: digits(number)?,
        };
        (parsed.to_string() == name).then_some(parsed)
    }

    /// The event's archive under `rom`: `event/stNNNN/stNNNNevMMM.arc`.
    pub fn archive(self) -> String {
        format!("{EVENT_FOLDER}/st{:04}/{self}.arc", self.stage)
    }

    /// The event whose archive `path` (under `rom`, its folders separated by `/`) is, or
    /// `None` for any other file.
    pub fn of_archive(path: &str) -> Option<Self> {
        let stem = path
            .strip_prefix(EVENT_FOLDER)?
            .strip_prefix('/')?
            .split_once('/')?
            .1
            .strip_suffix(".arc")?;
        let name = Self::parse(stem)?;
        (name.archive() == path).then_some(name)
    }
}

/// A run of ASCII digits as a number.
fn digits(text: &str) -> Option<u16> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl fmt::Display for EventName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "st{:04}ev{:03}", self.stage, self.number)
    }
}

/// `cEventParam::EVENT_TYPE`, how the event plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventType {
    /// `TYPE_CUTIN`.
    Cutin,
    /// `TYPE_MOVIE`.
    Movie,
    /// `TYPE_FSM`.
    Fsm,
    /// A value the enum does not name.
    Other(u16),
}

impl EventType {
    /// The type `mType` holds.
    pub const fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Cutin,
            1 => Self::Movie,
            2 => Self::Fsm,
            other => Self::Other(other),
        }
    }

    /// The value `mType` holds.
    pub const fn raw(self) -> u16 {
        match self {
            Self::Cutin => 0,
            Self::Movie => 1,
            Self::Fsm => 2,
            Self::Other(raw) => raw,
        }
    }
}

/// The enumerator's name, or the number of a value the enum does not name.
impl fmt::Display for EventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cutin => f.write_str("TYPE_CUTIN"),
            Self::Movie => f.write_str("TYPE_MOVIE"),
            Self::Fsm => f.write_str("TYPE_FSM"),
            Self::Other(raw) => write!(f, "{raw}"),
        }
    }
}

/// One of `cEventParam::EVENT_FLAG`'s bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventFlag {
    Light1,
    Dummy,
    NoFsmSdl,
    NoParty,
    ChgSubMixer,
    OnStgBgm,
    OnBtlBgm,
}

impl EventFlag {
    /// Every flag, in bit order.
    pub const ALL: [Self; 7] = [
        Self::Light1,
        Self::Dummy,
        Self::NoFsmSdl,
        Self::NoParty,
        Self::ChgSubMixer,
        Self::OnStgBgm,
        Self::OnBtlBgm,
    ];

    /// The flag's bit in `mFlag`.
    pub const fn bit(self) -> u16 {
        match self {
            Self::Light1 => 1,
            Self::Dummy => 2,
            Self::NoFsmSdl => 4,
            Self::NoParty => 8,
            Self::ChgSubMixer => 16,
            Self::OnStgBgm => 32,
            Self::OnBtlBgm => 64,
        }
    }

    /// The enumerator's name, `FLAG_LIGHT1`, …
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light1 => "FLAG_LIGHT1",
            Self::Dummy => "FLAG_DUMMY",
            Self::NoFsmSdl => "FLAG_NO_FSM_SDL",
            Self::NoParty => "FLAG_NO_PARTY",
            Self::ChgSubMixer => "FLAG_CHG_SUB_MIXER",
            Self::OnStgBgm => "FLAG_ON_STG_BGM",
            Self::OnBtlBgm => "FLAG_ON_BTL_BGM",
        }
    }
}

/// `mFlag`: the event's `EVENT_FLAG` bits, with any bit the enum does not name kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct EventFlags(pub u16);

impl EventFlags {
    /// The named flags set, in bit order.
    pub fn flags(self) -> Vec<EventFlag> {
        EventFlag::ALL
            .into_iter()
            .filter(|flag| self.0 & flag.bit() != 0)
            .collect()
    }

    /// The bits set that no flag names.
    pub fn unknown(self) -> u16 {
        let named = EventFlag::ALL
            .into_iter()
            .fold(0, |bits, flag| bits | flag.bit());
        self.0 & !named
    }
}

/// The flags' names joined by `|`, then the unnamed bits in hex; `-` when none is set.
impl fmt::Display for EventFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = self
            .flags()
            .into_iter()
            .map(|flag| flag.name().to_owned())
            .collect();
        match self.unknown() {
            0 => {}
            bits => parts.push(format!("{bits:#x}")),
        }
        if parts.is_empty() {
            return f.write_str("-");
        }
        f.write_str(&parts.join("|"))
    }
}

/// One record of the event register.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The record's index in the file.
    pub id: usize,
    /// `mStage` and `mEvNo`.
    pub name: EventName,
    /// `mType`.
    pub kind: EventType,
    /// `mFlag`.
    pub flags: EventFlags,
    /// `mFname`, the event's file path without its extension.
    pub fname: Text,
}

/// A record the game's lookup never finds: an earlier record has the same stage and number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shadowed {
    /// The record's own id.
    pub id: usize,
    /// The id of the first record with the same pair, which `getEventID` returns.
    pub first: usize,
}

/// The event register's records, in file order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventList {
    pub events: Vec<Event>,
}

impl EventList {
    /// The events of a register; refused for a version with no layout here.
    pub fn new(param: &EventParam) -> Result<Self, Error> {
        let events = match param {
            EventParam::V18(body) => body.records.iter().enumerate().map(event).collect(),
            EventParam::V9(body) => body.records.iter().enumerate().map(event_s1).collect(),
            EventParam::Unknown { .. } => return Err(EVENT_LIST_VERSION),
        };
        Ok(Self { events })
    }

    /// The id `getEventID` returns for a stage and number: the first record's with that pair.
    pub fn id(&self, name: EventName) -> Option<usize> {
        self.events
            .iter()
            .find(|event| event.name == name)
            .map(|event| event.id)
    }

    /// Each record an earlier one with the same pair hides from the lookup, in file order.
    pub fn shadowed(&self) -> Vec<Shadowed> {
        let mut first = BTreeMap::new();
        self.events
            .iter()
            .filter_map(|event| {
                let found = *first.entry(event.name).or_insert(event.id);
                (found != event.id).then_some(Shadowed {
                    id: event.id,
                    first: found,
                })
            })
            .collect()
    }
}

/// The event of record `id`.
fn event((id, record): (usize, &CEventParam)) -> Event {
    Event {
        id,
        name: EventName {
            stage: record.stage,
            number: record.ev_no,
        },
        kind: EventType::from_raw(record.type_),
        flags: EventFlags(record.flag),
        fname: record.fname.clone(),
    }
}

/// The season 1 event of record `id`.
fn event_s1((id, record): (usize, &CEventParamS1)) -> Event {
    Event {
        id,
        name: EventName {
            stage: record.stage,
            number: record.ev_no,
        },
        kind: EventType::from_raw(record.type_),
        flags: EventFlags(record.flag),
        fname: record.fname.clone(),
    }
}
