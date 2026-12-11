
Summary (five lines):
1. Most families already rebuild their structural fields (offsets, counts, sizes, padding, alignment) from the model. After an edit, import gives a valid file for tbl2, rMsgSet, rQuestTextData, rEffectAnim and messages in rGUIMessage, and for the PS4 layout too.
2. The main finding: some fields that should be derived are copied from the document as they are, and the import accepts them without checking. rGUIMessage's key hashes, hash table and links; the cross-record indices and ranges in sound (rSoundBank's program ranges, the speaker links); rEffectList's and rMotionList's offsets into data stored as raw bytes; rCollision's bounding boxes; and rModel's header totals. A mod-style edit to any of these imports without an error and gives a file that is silently wrong.
3. Measured (probe.py, 45 cases over 10 classes): 24 valid, 11 refused with a clear message, 7 silently wrong, 1 value silently dropped. The rGUIMessage hash is pinned on 21,067 of 21,067 keys in 193 files: hashA = jamcrc(name×2), hashB = jamcrc(name×3), bucket = jamcrc(name) & 0xff. So the writer can compute all of them.
4. The library can already add an entry to an archive, recompress it bit for bit (49 of 49 on the one archive tested) and lay it out again, but the command line has no `pack`. None of the 442 Deserialize derives in the schema crate refuses unknown fields, so a misspelled extra key is dropped without a message. No JSON Schema exists.
5. Proposed cut, after the category packages: MOD-GMD-1, MOD-REFS-1, MOD-VALIDATE-1, MOD-PACK-1 and MOD-FORMAT-1. Opaque data and derived geometry come later. Four questions for the user are at the end.

---

# MOD-WRITE-RESEARCH-1: edited JSON/YAML to valid custom binaries (037 B30)

**Inputs.** The explorer is `D:/ddon-client-explorer` main 20e7ab2 (the checkout is on main and clean; I read the files there and did not change them). I built it with `CARGO_TARGET_DIR=C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-write/target cargo build --release --locked -p ddon-cli`. The sample files are copies of five PC archives from `D:/DDON_02030004/nativePC/rom` (`character_edit_select`, `game_common`, `ui/gui_cmn`, `quest/q00000001`, `clankyoten`), placed in `target/scratch/mod-write/rom*`. I extracted them with `extract … --filter`, exported them with `export --to json`, and wrote nothing to the client folders.

**Scripts and outputs.** They are in `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/mod-write-research-1/`:
- `gmd_hash.py` and `gmd_hash.out.txt`
- `probe.py` and `probe.out.txt`

To rerun the probe: `python -X utf8 -I probe.py <exe> target/scratch/mod-write/docs target/scratch/mod-write/probe`.

**Migrated families.** The families already in binrw on main are tbl2, text, sound, effect and rMotionList (the git log of main). The others are read from source only.

## 1. Per-class table: field kinds and how the writer handles each

Terms:
- **computed**: the writer derives the field from the model, so the document does not hold it.
- **copied**: the writer writes the document's value as it is.
- **copied+checked**: copied, but the writer refuses a value that does not fit the model.

| Family (class) | Free to edit | Derived, computed | Derived, copied (risk) |
|---|---|---|---|
| tbl2 (161 classes) | every record field; records added or removed; strings (a NUL refused) | record count, list counts, `cBitSet` word counts (`Tbl2Body`, `types.rs`) | none in the format. Indices into other files (`mMsgGmdIdx`, `mGmdIndex`, …) are not checked against those files |
| text: rGUIMessage `.gmd` | messages (length, add), package name, language, update time | `mIndexNum`, `mMessageNum`, both buffer sizes, the package name's length, each name's offset | **hashA, hashB, `hash_table[256]`, `link`, `isSameHashDiffName`, and a key's message `index`** (`gui_message.rs` `entries()`: copied, never checked) |
| text: rMsgSet `.mss`, rQuestTextData `.qtd` | everything | group and message counts (`msg_set.rs`), text count | none |
| sound: rSoundRequest `.srqr`, rSoundStreamRequest `.stqr` | element fields, bank and stream paths | header offsets (`Placed`/`Computed`), counts, path table and path offsets, alignment to 16 | `mBankFileNameTableIndex`, `mSpeakerSetIndex`, a speaker set's first speaker plus `mSpeakerNum`, curve links: copied. The path table is partly checked: removing a path that an element names is refused. `mpBank`, `mpPackage`, `mpSpeakerSet` are run-time slots, copied unchecked |
| sound: rSoundBank `.sbkr` | element fields, paths (63 bytes at most, checked), buses | program, element and bus counts; bit fields packed and checked against their widths | **a program's `first_element` and `element_num`**, a range into the flat element list: copied, not checked |
| sound: rSoundSourceMSADPCM `.xsew` | chunk data | every RIFF size and pad (`wave.rs`) | the `fmt ` and `smpl` fields that describe `data` stay inside the opaque chunk bytes |
| effect: rEffectAnim `.ean` | sequences, patterns | `SeqNum`, `SeqPatTopOffset`, `SeqPatNum`, `ParamBuffSize` | none |
| effect: rEffectList `.efl` | header fields; the parameter buffer only as raw bytes (base64) | `ParamBuffSize` | **`offsets[4]` into the buffer**, and every offset inside the buffer: copied, not range-checked |
| effect: rEffectProvider `.epv` | everything (tbl2 kinds) | list counts | none found |
| motion: rMotionList `.lmt` | the motion table; the motions only as raw bytes | `motion_num`, the table's width | **each table offset into the raw bytes**: only checked to be in range. On the PC layout, no motion structure is checked. The PS4 crossing walks the motions and refuses a broken one, but some PC files have no PS4 write at all (`PS4_AMBIGUOUS`; my sample is one) |
| motion: rDDOModelMontage, rScheduler | header and track fields | table offsets and counts | offsets into raw bytes, copied. rScheduler's **`crc` is copied** (what it is a checksum of is not established) |
| model: rModel `.mod` | joints, parts, materials, boundaries; vertex and index buffers as raw bytes | section offsets, `index_num`, `vertexbuf_size`, `parts_num`, boundary count (checked against the sum of the primitives' counts) | **`vertex_num`, `polygon_num`, `texture_num`** in the header: copied (`model.rs:397-401`). Bounding sphere and box: copied. A primitive's vertex and index ranges into the raw buffers: copied |
| model: rMaterial `.mrl` | textures, materials (added or removed); state and animation data only as raw bytes | table offsets, material and texture counts | `states` and `animation_list` offsets into the raw data, `state_bufsize`, `animation_bufsize`, `state_num`: copied. `name` is a hash of a name the file does not hold |
| model: rCollision `.sbc` | triangles, vertices, leaves, materials | parts, triangle, vertex, leaf and material counts; `BroadPhaseInsideBufferSize` | `NodeNum`: copied+checked (a mismatch is refused). Not checked: `LeafNum`; each part's ranges into the flat arrays; `bv`, `TotalAABB` and the BVH trees (derived geometry) |
| model: rObjCollision `.col` | the tables | counts (tbl2) | none found |
| xfs (21 classes) | objects, values, properties | the object table's offsets, the string pool, `database_size`, each object's size | a property's `offset`, `count`, `setter` and `setcount` words in the type database, copied. They describe the type, not the data |
| stage: rZone `.zon` | layouts, groups, contents (XFS) | the whole memory header (refused if the parts do not give it back) | `mContentsListNum`, copied. Writing PS4 is refused |
| stage: rLayout `.lot` | every set-info record | record count | `mSetInfoNeedNums[22]`: whether these are derived is not established |
| texture: rTexture `.tex`, rRenderTargetTexture | header; pixels in a sidecar file | subresource offsets; pixel lengths checked against the sidecar | `level_count × array_count` is checked against the number of subresources. Width, height and format against the pixel byte counts: not read (see "Not verified") |
| any class: `Unknown { version, bytes }` | opaque: base64 of everything after the version | n/a | written back byte for byte: valid but not editable |

## 2. Probe outcomes (`probe.out.txt`, 45 cases)

Each case:
1. edits a copy of the exported JSON;
2. imports it with `import <doc> --out <dir> [--layout ps4]`;
3. reads the result back with `export`;
4. checks the invariants the reader does not: GMD hashes, buckets and reachability, message index ranges, sound-bank ranges, bank path indices, EFL offsets, collision bounding boxes, LMT offsets.

Totals: 24 valid, 11 refused, 7 silently wrong, 1 value lost. The five baseline cases with no edit all pass.

- **Valid**:
  - tbl2 `.acv`: a number changed, a record added, a record removed.
  - `.gmd`: a message lengthened (7,692 to 7,809 bytes); a message added; the PC document written as PS4 (9,388 bytes, read back).
  - `.mss`: a group added, a message removed.
  - `.qtd`: a text added.
  - `.srqr`: a path lengthened, an element added, the document written as PS4.
  - `.ean`: a pattern added, a sequence removed.
  - `.efl`: 16 bytes appended to the buffer.
  - `.lmt`: a motion entry removed.
- **Refused with a clear message** (each names the field and the line where there is one):
  - u8 set to 300: "invalid value: integer `300`, expected u8 at line 14 column 22".
  - A number written as a string.
  - A key renamed: "missing field `target_num`".
  - A NUL inside a message.
  - Removing a bank path that an element names: "the bank paths: there is not one per index up to the largest an element names".
  - `mElementNum` past its 10 bits.
  - A 70-byte wave path: "past readString's buffer".
  - A collision node added without changing `NodeNum`.
  - Three `.lmt` PS4 cases: the sample has no PS4 write, so they do not test the edits.
- **Silently wrong** (the import succeeds and the explorer's own reader accepts the file):
  1. gmd, remove message 0: key 55 still points to message 55, past the 55 messages that remain, and every key after it is off by one.
  2. gmd, rename a key: hashA and hashB are no longer the name's, and the key sits in the wrong bucket.
  3. gmd, add a key: wrong hashes, and the key is unreachable from the table.
  4. gmd, remove the last key: bucket 47 points to entry 55, past the 55 keys that remain.
  5. sbkr, remove element 0: the programs' ranges end at 122, but only 121 elements remain.
  6. efl, set an offset past the buffer: written as it is (1,000,000 into a 15,488-byte buffer).
  7. sbc, move a vertex: the vertex is now outside its part's `bv`.

  Also silently wrong, but outside the probe's checks: `.lmt` with a motion offset moved by 4 bytes, and `.lmt` with 64 bytes cut from the data, are both "valid" on the PC layout. Nothing walks the motions there. The srqr run-time slot set to 1234 is also written without a check.
- **Value lost**: an unknown key added to a tbl2 record is dropped without a message.

**GMD hash** (`gmd_hash.out.txt`, 193 `.gmd` files from the sample archives, 21,067 keys): hashA = jamcrc(name×2) for 21,067 of 21,067 keys; hashB = jamcrc(name×3) for 21,067 of 21,067; every key is reachable from the table in 193 of 193 files; bucket = jamcrc(name) & 0xff for 21,067 of 21,067. So all of these can be computed from the names.

## 3. Beyond one file

- **Archives:**
  - `ddon-container` already has `Entry::new` (path, `type_id`, quality), `Entry::set_content` (level 6 through zlib-bitexact-rs, padding, `datasize` and `orgsize`), and `ResourceArchive::relayout` (the first entry at 0x8000, the rest packed).
  - `verify <rom2> --recompress` on `clankyoten.arc` (ARCC): 49 entries, 49 inflated, 49 reproduced.
  - The command line has no `pack` or `replace` command, and nothing fills in an entry's `type_id` from the catalog when a file is added.
- **Layout on import:**
  - `import --layout pc|ps4` overrides the layout the document names; it worked for `.gmd` and `.srqr`.
  - Writing PS4 is refused for rZone, and for `.lmt` files that are `PS4_AMBIGUOUS`.
  - The classes that store raw bytes cross to PS4 through the pc32 rules, so on PS4 an edit to those bytes is checked structurally, and on PC it is not.
- **Unknown versions:** `Unknown { version, bytes: Rest }` is base64 of the whole body. It writes back exactly, but it is opaque to editing.
- **Document validation:**
  - serde checks types, integer widths and missing fields, and the messages are clear.
  - `deny_unknown_fields` is set only on the CLI's `Document`, `TextureData` and `PixelsFile`. None of the schema crate's 442 Deserialize derives has it.
  - There is no JSON Schema (no schemars) and no range or enum check beyond the Rust types: the meaning of enum-like `u32` fields is not checked.

## 4. The gap, and a package cut (after the category packages: MOTION, MODEL, XFS, STAGE, TEXTURE, CRATES)

1. **MOD-GMD-1** (text): the rGUIMessage writer computes hashA, hashB, the buckets, the links and `isSameHashDiffName` from the names. These leave the document, or become optional and checked; that is a declared change to the document's shape. A key's `index` must be below the message count.
   - Proof: a table of edit cases (rename, add or remove a key, remove a message), checked by an independent invariant check. Conformance must stay byte-identical on all 6,840 `.gmd` files: the order of keys within a chain is not yet measured.
2. **MOD-REFS-1** (sound and model): compute the ranges from the structure.
   - rSoundBank: the model nests each program's elements, or the writer computes `first_element` and checks that the ranges are contiguous.
   - rSoundRequest and rSoundStreamRequest: range-check every index (bank path, speaker set, speaker, curve).
   - rCollision: `NodeNum` and `LeafNum` computed, not merely checked. Each part's ranges are checked.
   - rModel: the header totals computed, if they turn out to be derived (unverified).
   - Proof: a case table per class.
3. **MOD-VALIDATE-1:**
   - `deny_unknown_fields` on every model type.
   - A JSON Schema exported per class (schemars) for editors.
   - A `check <doc>` command: import in memory, then the invariant checks, writing nothing.
   - Proof: a table of malformed documents per class family, each case with its expected message.
4. **MOD-PACK-1:**
   - `pack <folder> --manifest <arc.json> --out <arc>`, plus `replace <arc> <entry> <file>`: `type_id` from the catalog by extension, the cipher chosen from the manifest, the archive laid out again, bit-exact zlib.
   - Proof: repacking an extracted archive gives the same bytes (layout-normalised); a replaced entry inflates to the new file.
5. **MOD-FORMAT-1:** a mod is a folder of edited documents plus a manifest (client build 02030004, layout, the SHA-256 of each base file, the target archive). `mod build` resolves each document to its archive and writes new archives; `mod diff` exports only the files that changed.
   - Proof: an end-to-end edit table over a small fixture archive.
6. **Later:**
   - the classes that keep data as raw bytes need a decode, or at least checks on their offsets (range and alignment) before their data can be edited as fields: rEffectList, rMotionList, rDDOModelMontage, rScheduler, rMaterial, rModel's buffers;
   - derived geometry needs recomputation: collision bounding boxes and BVH trees, model bounding volumes;
   - cross-file references need a check: `.qtd`, `.mss` and `.gmd` indices, sound paths.

The test pattern is the same throughout: an edit-conformance table (class × edit kind → expected outcome), next to the identity conformance that exists today.

## Questions for the user

1. Should derived fields such as the GMD hashes leave the document (cleaner, but the document's shape changes), or stay as optional overrides that the writer checks?
2. Do mods target the PC client only, or the PS4 as well (rZone and some `.lmt` files have no PS4 write)?
3. Should a mod ship repacked `.arc` files, or loose override files? Whether the PC client loads loose files is not established.
4. Is checking references across files (`.qtd`/`.mss` → `.gmd` indices, sound paths) in scope for modding validation?

## Not verified

- Whether rModel's `vertex_num`, `polygon_num` and `texture_num`, rLayout's `mSetInfoNeedNums` and rZone's `mContentsListNum` are derivable from other fields.
- What rScheduler's `crc` is a checksum of.
- The rule for the order of keys within a GMD bucket chain.
- rTexture: whether the header's size and format are checked against the pixel byte lengths. Texture, rModel, rMaterial and xfs were read from source, not probed.
- Whether the game rejects or repairs a non-zero run-time slot (`mpBank`).
- The archive `pack` path end to end: the library API was read, not exercised beyond `verify --recompress` on one archive.
- All counts come from the sample archives, not the whole client.

## Files

- Scripts and outputs: `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/scripts/mod-write-research-1/` (`probe.py`, `probe.out.txt`, `gmd_hash.py`, `gmd_hash.out.txt`).
- Scratch: `C:/ddon-dwarf-reconstructor-rust/target/scratch/mod-write/` holds the build, the archive copies, the docs and the probe's case folders. It can be deleted.
