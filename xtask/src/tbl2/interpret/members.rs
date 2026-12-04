//! The interpreter's members and blocks: a path resolved against the class's declared members, a value read
//! by its declared type (`nDDOIO::readData`'s overloads), nested classes, lists and loops.

use super::{Block, DEPTH, Frame, Interpreter, Kind, Place, Read, Refusal, State, Stmt, reads};
use crate::tbl2::source::bare;

/// A record class read by its own method: where its members land in the outer record.
struct Nested<'a> {
    class: &'a str,
    method: &'a str,
    prefix: String,
    offset: Option<usize>,
}

impl Interpreter<'_> {
    /// A block statement: a loop to unroll, a counted list, a guard, an inlined read's fast
    /// path, an embedded table, branches that read alike, or a refusal.
    pub(super) fn control(
        &self,
        frame: &Frame,
        block: Block<'_>,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let Block {
            head, body, tail, ..
        } = block;
        if state.skip.as_deref() == Some(head) {
            state.skip = None;
            return Ok(());
        }
        if head == "{" || (head == "do {" && tail == "} while (false);") {
            return self.block(frame, body, state, depth);
        }
        if let Some(found) = self.shapes.for_loop.captures(head) {
            let var = &found[1];
            let start: usize = found[2]
                .parse()
                .map_err(|_| format!("`{head}`: its start"))?;
            let bound = &found[4];
            if let Some(index) = state.temps.get(bound).copied()
                && start == 0
            {
                return self.counted(frame, index, body, state, depth);
            }
            let count = self.bound(frame, bound)?;
            return self.unrolled(frame, var, start..count, body, state, depth);
        }
        if head == "do {"
            && let Some(found) = self.shapes.do_while.captures(tail)
            && state.counter.as_deref() == Some(&found[1])
        {
            let count = self.bound(frame, &found[2])?;
            let var = found[1].to_owned();
            return self.unrolled(frame, &var, 0..count, body, state, depth);
        }
        if head == "do {"
            && let Some(found) = self.shapes.inlined.counted_do.captures(tail)
            && state.counter.as_deref() == Some(&found[1])
        {
            return self.member_counted(frame, &found[2], body, state, depth);
        }
        let stmt = Stmt::Block {
            head: head.to_owned(),
            body: body.to_vec(),
            tail: tail.to_owned(),
        };
        if !reads(&stmt) {
            return Ok(());
        }
        if self.fast_path(frame, &block, state, depth)? {
            return Ok(());
        }
        let guard = head
            .strip_prefix("if (")
            .and_then(|rest| rest.strip_suffix(" != nullptr) {"));
        if guard.is_some_and(|name| frame.receivers.iter().any(|r| r == name) || name == "p") {
            return self.block(frame, body, state, depth);
        }
        if self.embedded_guard(frame, head, body, state, depth)? {
            return Ok(());
        }
        if self.alike(frame, &block, state, depth)? {
            return Ok(());
        }
        Err(format!(
            "`{head}`: a block that reads, which the generator does not recognize"
        ))
    }

    /// A loop's bound: a number, or a `static const` of the record's or the resource's class.
    fn bound(&self, frame: &Frame, bound: &str) -> Result<usize, Refusal> {
        bound
            .trim_end_matches('u')
            .parse()
            .ok()
            .or_else(|| self.source.constant(&frame.class, bound))
            .or_else(|| self.source.constant(&frame.resource, bound))
            .or_else(|| {
                let (class, name) = bound.rsplit_once("::")?;
                self.source.constant(class, name)
            })
            .ok_or_else(|| format!("a loop bound `{bound}` the sources do not give"))
    }

    fn unrolled(
        &self,
        frame: &Frame,
        var: &str,
        indices: std::ops::Range<usize>,
        body: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        for index in indices {
            let body = substituted(body, var, index);
            self.block(frame, &body, state, depth)?;
        }
        Ok(())
    }

    /// `for (i = 0; i < n; ++i) { T* p = new T; p->load(r); add(p); }` after `n = r.readU32()`.
    fn counted(
        &self,
        frame: &Frame,
        index: usize,
        body: &[Stmt],
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        if index + 1 != state.out.len() {
            return Err("a counted loop whose count is not the read before it".to_owned());
        }
        let mut lines = Vec::new();
        collect_lines(body, &mut lines);
        let element = lines
            .iter()
            .find_map(|line| self.shapes.new_element.captures(line))
            .ok_or("a counted loop that creates no record")?;
        let (class, receiver) = (element[3].to_owned(), element[2].to_owned());
        let added = lines
            .iter()
            .find_map(|line| self.shapes.add_element.captures(line))
            .map(|found| format!("m{}", &found[1]));
        let member = added
            .as_deref()
            .and_then(|name| self.source.member_of(&frame.class, name));
        let inner = Frame {
            class: class.clone(),
            receivers: vec![receiver],
            bare_members: false,
            prefix: String::new(),
            offset: Some(0),
            resource: frame.resource.clone(),
        };
        let mut sub = State::default();
        self.block(&inner, body, &mut sub, depth + 1)?;
        let name = member.as_ref().map_or_else(
            || state.out[index].name.clone(),
            |member| format!("{}{}", frame.prefix, member.name),
        );
        state.out[index] = Read {
            name,
            kind: Kind::List {
                element: class,
                fields: sub.out,
            },
            offset: member.and_then(|member| frame.offset.map(|base| base + member.offset)),
        };
        Ok(())
    }

    /// `nDDOIO::readMtArray(r, member)`: a count and each element's `load`.
    pub(super) fn list(
        &self,
        frame: &Frame,
        place: &Place,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let element = &self.array_element(frame, place, "readMtArray")?;
        let mut sub = State::default();
        let nested = Nested {
            class: element,
            method: "load",
            prefix: String::new(),
            offset: Some(0),
        };
        self.nested(frame, &nested, &mut sub, depth)?;
        state.out.push(Read {
            name: place.name.clone(),
            kind: Kind::List {
                element: element.to_owned(),
                fields: sub.out,
            },
            offset: place.offset,
        });
        Ok(())
    }

    /// The element class of the `MtTypedArray<T>` member `place` names.
    fn array_element(&self, frame: &Frame, place: &Place, read: &str) -> Result<String, Refusal> {
        let ty = place.ty.as_deref().unwrap_or_default();
        // The array type itself, or the one an alias stands for (`using AdjoinInfoArray =
        // MtTypedArray<rStageAdjoinList::cAdjoinInfo>;`).
        // The class's own alias first: two classes may declare one of the same name.
        let ty = self.source.scoped_alias(&frame.class, ty).unwrap_or(ty);
        let array = self
            .source
            .spellings(ty)
            .into_iter()
            .find(|spelling| bare(spelling) == "MtTypedArray");
        let element = array
            .and_then(template_arg)
            .ok_or_else(|| format!("{read} of `{ty}`"))?;
        // A class nested in the reading class before one of the same name outside it.
        Ok(self.qualified(&frame.class, element))
    }

    /// `nDDOIO::readMtArrayEx(r, member)`: a count, then per element the DTI id of its class
    /// and that class's `load`. The element may be the array's class or any class derived
    /// from it that has a DTI (a `getDTI` body); each one's `load` must read, or the read is
    /// refused.
    pub(super) fn classes(
        &self,
        frame: &Frame,
        place: &Place,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let base = self.array_element(frame, place, "readMtArrayEx")?;
        let variants = self.variants(frame, &base, "readMtArrayEx", depth)?;
        state.out.push(Read {
            name: place.name.clone(),
            kind: Kind::Classes { base, variants },
            offset: place.offset,
        });
        Ok(())
    }

    /// `nDDOIO::readData(r, cScopedPtr<T>&)`: the DTI id of the object's class, then that
    /// class's `load`; `MtObject`'s id is no object, and reads nothing more
    /// (`nDDOIO::readMtArray<cPawnAIActInter>`, inlined in the ELF).
    pub(super) fn object(
        &self,
        frame: &Frame,
        place: &Place,
        base: &str,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let base = self.qualified(&frame.class, base);
        let variants = self.variants(frame, &base, "readData of a cScopedPtr", depth)?;
        state.out.push(Read {
            name: place.name.clone(),
            kind: Kind::Object { base, variants },
            offset: place.offset,
        });
        Ok(())
    }

    /// The classes an object of `base` read behind its DTI id may be: `base` and each class
    /// derived from it that has a DTI (a `getDTI` body), by name, each with its `load`'s reads.
    /// A class whose `load` does not read refuses them all.
    fn variants(
        &self,
        frame: &Frame,
        base: &str,
        read: &str,
        depth: usize,
    ) -> Result<Vec<super::Variant>, Refusal> {
        let mut candidates: Vec<&str> = std::iter::once(base)
            .chain(self.source.subclasses(base))
            .filter(|class| !self.source.bodies(class, "getDTI").is_empty())
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.is_empty() {
            return Err(format!("{read} of `{base}`: no class with a DTI"));
        }
        let mut variants = Vec::new();
        for class in candidates {
            // The DTI's name is the class's own; a nested class's would need its scope.
            if class.contains("::") {
                return Err(format!("{read} of `{base}`: the nested class `{class}`"));
            }
            let mut sub = State::default();
            let nested = Nested {
                class,
                method: "load",
                prefix: String::new(),
                offset: Some(0),
            };
            self.nested(frame, &nested, &mut sub, depth)?;
            let declared = self
                .source
                .class(class)
                .map(|(_, decl)| decl.header.clone());
            let load = self
                .source
                .reader_method(class, "load")
                .map(|(_, body)| body.file.clone());
            let mut sources: Vec<String> = declared.into_iter().chain(load).collect();
            sources.dedup();
            variants.push(super::Variant {
                class: class.to_owned(),
                id: ddon_client::dti::class_id(class),
                fields: sub.out,
                sources,
            });
        }
        Ok(variants)
    }

    /// `this->Base::load(r)`: the base class's own `load`, into the frame's record.
    pub(super) fn base_load(
        &self,
        frame: &Frame,
        base: &str,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        // Only inside a record class's own method is `this` the record.
        if !frame.receivers.iter().any(|receiver| receiver == "this") {
            return Err(format!("`this->{base}::load`: not the record's"));
        }
        if !self.source.derives(&frame.class, bare(base)) {
            return Err(format!("`{base}::load` from `{}`, not a base", frame.class));
        }
        let nested = Nested {
            class: base,
            method: "load",
            prefix: frame.prefix.clone(),
            offset: frame.offset,
        };
        self.nested(frame, &nested, state, depth)
    }

    /// `member.load(r)`, `readClass(r, member)`: the member's class's own method.
    pub(super) fn member_load(
        &self,
        frame: &Frame,
        place: &Place,
        method: &str,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let ty = place.ty.as_deref().unwrap_or_default();
        // A pointer member the constructor allocates (`cEditParam* mpEditParam`): the pointee's
        // load, whose members lie in another object, so they have no offset in this one.
        let (class, offset) = match ty.strip_suffix('*') {
            Some(pointee) => (pointee.trim(), None),
            None => (ty, place.offset),
        };
        let nested = Nested {
            class,
            method,
            prefix: format!("{}.", place.name),
            offset,
        };
        self.nested(frame, &nested, state, depth)
    }

    /// `pData->load(r)`: the record's own class's method.
    pub(super) fn record_load(
        &self,
        frame: &Frame,
        method: &str,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let nested = Nested {
            class: &frame.class,
            method,
            prefix: frame.prefix.clone(),
            offset: frame.offset,
        };
        self.nested(frame, &nested, state, depth)
    }

    fn nested(
        &self,
        frame: &Frame,
        nested: &Nested<'_>,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        if depth >= DEPTH {
            return Err(format!("`{}` nests too deep", nested.class));
        }
        let (_, body) = self
            .source
            .reader_method(nested.class, nested.method)
            .ok_or_else(|| format!("no `{}::{}` body", nested.class, nested.method))?;
        let inner = Frame {
            class: nested.class.to_owned(),
            receivers: vec!["this".to_owned()],
            bare_members: true,
            prefix: nested.prefix.clone(),
            offset: nested.offset,
            resource: frame.resource.clone(),
        };
        let mut sub = State::default();
        self.block(&inner, &super::tree(&body.lines), &mut sub, depth + 1)?;
        state.out.append(&mut sub.out);
        Ok(())
    }

    /// `nDDOIO::readData(r, member)`: the overload its declared type selects.
    pub(super) fn typed(
        &self,
        frame: &Frame,
        place: &Place,
        state: &mut State,
        depth: usize,
    ) -> Result<(), Refusal> {
        let ty = place.ty.as_deref().unwrap_or_default();
        if bare(ty) == "cScopedPtr"
            && let Some(base) = template_arg(ty)
        {
            return self.object(frame, place, base, state, depth);
        }
        if let Some(kind) = self.kind_of(ty) {
            state.out.push(Read {
                name: place.name.clone(),
                kind,
                offset: place.offset,
            });
            return Ok(());
        }
        // `MtFloat2` and `MtRect` read their members in order (`nDDOIO.h`).
        let parts: &[&str] = match bare(ty) {
            "MtFloat2" => &["x", "y"],
            // `readData(MtMatrix&)` reads its rows with `readV4`: x, y, z and w.
            "MtMatrix" => &["m[0]", "m[1]", "m[2]", "m[3]"],
            "MtVector4" | "MtFloat4" => &["x", "y", "z", "w"],
            "MtRect" => &["l", "t", "r", "b"],
            _ => &[],
        };
        if parts.is_empty() {
            return Err(format!("readData of `{ty}` (`{}`)", place.name));
        }
        for part in parts {
            // The part as a path from the frame: the member without the frame prefix, behind
            // the record receiver where members are not bare.
            let member = place
                .name
                .strip_prefix(&frame.prefix)
                .unwrap_or(&place.name);
            let path = match frame.receivers.first() {
                Some(receiver) if !frame.bare_members => format!("{receiver}->{member}.{part}"),
                _ => format!("{member}.{part}"),
            };
            let place = self.place(frame, &path)?;
            self.typed(frame, &place, state, depth)?;
        }
        Ok(())
    }

    /// The kind `readData` reads for a declared type with one value.
    pub(super) fn kind_of(&self, ty: &str) -> Option<Kind> {
        let scalar = |name: &str| match name {
            "unsigned char" => Some(Kind::U8),
            "bool" => Some(Kind::Bool),
            "unsigned short" => Some(Kind::U16),
            "short" => Some(Kind::S16),
            "unsigned int" => Some(Kind::U32),
            "int" => Some(Kind::S32),
            "float" => Some(Kind::F32),
            "unsigned long" | "long unsigned int" => Some(Kind::U64),
            _ => None,
        };
        let spellings = self.source.spellings(ty);
        if let Some(kind) = spellings.iter().find_map(|name| scalar(name)) {
            return Some(kind);
        }
        let ty = spellings.last().copied().unwrap_or(ty);
        match bare(ty) {
            "MtVector3" => Some(Kind::Vector3),
            "MtString" => Some(Kind::String),
            "res_ptr" => Some(Kind::Resource),
            "cResPath" | "cResPathBase" => Some(Kind::U64),
            _ if self.source.derives(ty, "cBitSet") => Some(Kind::Words),
            _ if self.source.derives(ty, "cResPathBase") => Some(Kind::U64),
            _ => None,
        }
    }

    /// `char t[64]; r.readString(t, 64u); if (t[0] != '\0') { …; r.readString(t, 64u);
    /// member.mpPtr = create(…); }`: `nDDOIO::readData(r, res_ptr&)` inlined.
    pub(super) fn resource(
        &self,
        frame: &Frame,
        buffer: &str,
        next: &[Stmt],
        state: &mut State,
    ) -> Result<(), Refusal> {
        let head = format!("if ({buffer}[0] != '\\0') {{");
        let Some(Stmt::Block {
            head: found, body, ..
        }) = next.first()
        else {
            return Err(format!("readString({buffer}) without its resource's path"));
        };
        let mut lines = Vec::new();
        collect_lines(body, &mut lines);
        let path_read = format!(".readString({buffer}, 64u);");
        let target = lines
            .iter()
            .find_map(|line| line.split_once(".mpPtr = ").map(|(lhs, _)| lhs.to_owned()));
        let (true, true, Some(target)) = (
            *found == head,
            lines.iter().any(|line| line.ends_with(&path_read)),
            target,
        ) else {
            return Err(format!("readString({buffer}) that is not a res_ptr"));
        };
        let place = self.place(frame, &target)?;
        state.out.push(Read {
            name: place.name,
            kind: Kind::Resource,
            offset: place.offset,
        });
        state.skip = Some(head);
        Ok(())
    }

    /// A member path (`pData->mA.mB[2]`, `this->mX`, `mX`) against the frame's class.
    pub(super) fn place(&self, frame: &Frame, path: &str) -> Result<Place, Refusal> {
        let found = self
            .shapes
            .path
            .captures(path)
            .ok_or_else(|| format!("`{path}`: not a member path"))?;
        let receiver = found.get(1).map(|receiver| receiver.as_str());
        let own = match receiver {
            Some("this") => frame.bare_members || frame.receivers.iter().any(|r| r == "this"),
            Some(receiver) => frame.receivers.iter().any(|r| r == receiver),
            None => frame.bare_members,
        };
        if !own {
            return Err(format!("`{path}`: not the record's member"));
        }
        let name = &found[2];
        let member = self
            .source
            .member_of(&frame.class, name)
            .ok_or_else(|| format!("`{path}`: `{}` has no member `{name}`", frame.class))?;
        let mut ty = self.qualified(&frame.class, &member.ty);
        let mut dims = member.dims.clone();
        let mut offset = frame.offset.map(|base| base + member.offset);
        let mut shown = format!("{}{name}", frame.prefix);
        for part in segments(&found[3]) {
            shown.push_str(part);
            if let Some(index) = part
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                if dims.is_empty()
                    && let Some(pointee) = ty.strip_suffix('*')
                {
                    // An element of the block a pointer member holds: no offset in the record.
                    let element = pointee.trim().to_owned();
                    ty = element;
                    offset = None;
                    continue;
                }
                let index: usize = index.parse().map_err(|_| format!("`{path}`: an index"))?;
                if dims.is_empty() {
                    return Err(format!("`{path}`: an index into a scalar"));
                }
                dims.remove(0);
                let width = size_of(&ty).map(|size| size * dims.iter().product::<usize>());
                offset = offset.zip(width).map(|(base, width)| base + index * width);
            } else if let Some(array) = self.array_type(&ty).filter(|_| part == ".elems") {
                let (element, count) = array_args(array)
                    .ok_or_else(|| format!("`{path}`: a cArray without its arguments"))?;
                let elems = self.source.member_of("cArray", "elems");
                offset = offset.zip(elems).map(|(base, elems)| base + elems.offset);
                ty = element;
                dims = vec![count];
            } else {
                let field = part.trim_start_matches('.');
                let member = self
                    .source
                    .member_of(&ty, field)
                    .ok_or_else(|| format!("`{path}`: `{ty}` has no member `{field}`"))?;
                offset = offset.map(|base| base + member.offset);
                ty = self.qualified(&ty, &member.ty);
                dims = member.dims;
            }
        }
        let array = (!dims.is_empty()).then(|| ty.clone());
        Ok(Place {
            name: shown,
            ty: dims.is_empty().then_some(ty),
            array,
            offset,
        })
    }

    /// `nDDOIO::readDataArray(r, member, N)` of an array of scalars: a `u32` count and that
    /// many values, whatever `N` says (`nDDOIO.h`).
    pub(super) fn values(&self, place: Place, state: &mut State) -> Result<(), Refusal> {
        let element = place
            .array
            .as_deref()
            .and_then(|ty| self.kind_of(ty))
            .filter(|kind| !matches!(kind, Kind::Words | Kind::String | Kind::Resource))
            .ok_or_else(|| format!("readDataArray of `{}`, not an array of values", place.name))?;
        state.out.push(Read {
            name: place.name,
            kind: Kind::Values {
                element: Box::new(element),
            },
            offset: place.offset,
        });
        Ok(())
    }
}

impl Interpreter<'_> {
    /// A member type as its class names it: a class nested in the owner (`cAction` in
    /// `cReaction` is `cReaction::cAction`) before one of the same name outside it.
    fn qualified(&self, owner: &str, ty: &str) -> String {
        self.source
            .class(owner)
            .and_then(|(key, _)| self.source.class(&format!("{key}::{ty}")))
            .map_or_else(|| ty.to_owned(), |(nested, _)| nested.to_owned())
    }

    /// The `nDDOUtility::cArray<T, N>` a type is or stands for.
    fn array_type<'a>(&'a self, ty: &'a str) -> Option<&'a str> {
        self.source
            .spellings(ty)
            .into_iter()
            .find(|spelling| bare(spelling) == "cArray")
    }
}

/// A path's segments after its first member: `.name` and `[index]`.
fn segments(rest: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, char) in rest.char_indices().skip(1) {
        if char == '.' || char == '[' {
            parts.push(&rest[start..index]);
            start = index;
        }
    }
    if start < rest.len() {
        parts.push(&rest[start..]);
    }
    parts
}

/// A scalar's width in bytes, for an element's offset in an array.
fn size_of(ty: &str) -> Option<usize> {
    match ty {
        "u8" | "s8" | "bool" | "char" | "unsigned char" | "MT_U8" => Some(1),
        "u16" | "s16" | "short" | "unsigned short" => Some(2),
        "u32" | "s32" | "f32" | "int" | "unsigned int" | "float" => Some(4),
        "u64" | "s64" | "unsigned long" => Some(8),
        _ => None,
    }
}

/// `MtTypedArray<T>`'s `T`.
fn template_arg(ty: &str) -> Option<&str> {
    let start = ty.find('<')?;
    ty.get(start + 1..ty.len().checked_sub(1)?)
}

/// `cArray<T, N>`'s `T` and `N`.
fn array_args(ty: &str) -> Option<(String, usize)> {
    let (element, count) = template_arg(ty)?.rsplit_once(", ")?;
    Some((
        element.to_owned(),
        count.trim_end_matches('u').parse().ok()?,
    ))
}

/// The statements with `[var]` written `[index]`.
fn substituted(stmts: &[Stmt], var: &str, index: usize) -> Vec<Stmt> {
    let from = format!("[{var}]");
    let to = format!("[{index}]");
    stmts
        .iter()
        .map(|stmt| match stmt {
            Stmt::Line(line) => Stmt::Line(line.replace(&from, &to)),
            Stmt::Block { head, body, tail } => Stmt::Block {
                head: head.replace(&from, &to),
                body: substituted(body, var, index),
                tail: tail.replace(&from, &to),
            },
        })
        .collect()
}

/// Every line of the statements, blocks included, in order.
pub(super) fn collect_lines(stmts: &[Stmt], out: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Line(line) => out.push(line.clone()),
            Stmt::Block { head, body, .. } => {
                out.push(head.clone());
                collect_lines(body, out);
            }
        }
    }
}
