//! An `rTbl2` table embedded in a record: a member pointer the record's constructor allocates
//! (`mpBreakInfo = new (16u) rRegionBreakInfo();`), whose `loadRoot` reads a whole table from
//! the stream (`rTbl2<T>::loadRoot`: the version, which must be the class's, then `loadCore`).

use super::{Frame, Interpreter, Kind, Read, Refusal, State, Stmt};
use crate::tbl2::source::bare;

impl Interpreter<'_> {
    /// `pData->mpX->loadRoot(in)`: the table `mpX` points to.
    pub(super) fn embedded(
        &self,
        frame: &Frame,
        target: &str,
        state: &mut State,
    ) -> Result<(), Refusal> {
        let place = self.place(frame, target)?;
        let ty = place.ty.as_deref().unwrap_or_default();
        let class = ty
            .strip_suffix('*')
            .map(str::trim)
            .filter(|class| self.source.tables.contains_key(*class))
            .ok_or_else(|| format!("`{target}`: loadRoot of `{ty}`, not a table class"))?;
        let member = target.rsplit(['>', '.']).next().unwrap_or(target);
        if !self.constructs(&frame.class, member, class) {
            return Err(format!(
                "`{target}`: `{}`'s constructor does not allocate it",
                frame.class
            ));
        }
        state.out.push(Read {
            name: place.name,
            kind: Kind::Table {
                class: class.to_owned(),
            },
            offset: place.offset,
        });
        Ok(())
    }

    /// `if (pData->mpX != nullptr) { … }` and `if (pData->mpX != nullptr &&
    /// pData->mpX->loadRoot(in)) { … }` over a member the constructor allocates: the block is
    /// the path every record takes.
    pub(super) fn embedded_guard(
        &self,
        frame: &Frame,
        head: &str,
        body: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<bool, Refusal> {
        let Some(condition) = head
            .strip_prefix("if (")
            .and_then(|rest| rest.strip_suffix(") {"))
        else {
            return Ok(false);
        };
        let (pointer, loaded) = match condition.split_once(" != nullptr && ") {
            Some((pointer, rest)) if rest.starts_with(&format!("{pointer}->loadRoot(")) => {
                (pointer, true)
            }
            Some(_) => return Ok(false),
            None => match condition.strip_suffix(" != nullptr") {
                Some(pointer) => (pointer, false),
                None => return Ok(false),
            },
        };
        let Ok(place) = self.place(frame, pointer) else {
            return Ok(false);
        };
        let ty = place.ty.as_deref().unwrap_or_default();
        let member = pointer.rsplit(['>', '.']).next().unwrap_or(pointer);
        let allocated = ty
            .strip_suffix('*')
            .is_some_and(|class| self.constructs(&frame.class, member, class.trim()));
        if !allocated {
            return Ok(false);
        }
        if loaded {
            self.embedded(frame, pointer, state)?;
        }
        self.block(frame, body, state, depth)?;
        Ok(true)
    }

    /// Whether `class`'s constructor sets `member` to a new `ty`.
    fn constructs(&self, class: &str, member: &str, ty: &str) -> bool {
        let Some((key, _)) = self.source.class(class) else {
            return false;
        };
        let allocation = format!("{member} = new (16u) {ty}");
        self.source.bodies(key, bare(key)).iter().any(|body| {
            body.lines.iter().any(|line| {
                let line = line.trim().trim_start_matches("this->");
                line.starts_with(&allocation) && matches!(&line[allocation.len()..], ";" | "();")
            })
        })
    }
}
