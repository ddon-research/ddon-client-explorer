Slots: none.

# Brief: plan-VERSIONS-1: every version word the season 2 client files hold, and a cited layout for each one the season 2 build does not read (037 B27)

Role: researcher (IDA variant), read-only. Time box: 1.5 hours. At 1.25 hours, write the report with what you have (`cut short: …`) and end.

## Why

The user, 2026-11-30: the explorer reads every season 2 client file and never refuses one because the game's load would. rStageAdjoinList's 8 version-3 files were refused on the E3G-CLASSES branch. In the redesign (CORE-1 running), a version is data: a binrw enum with one variant per version and a raw `Unknown { version, bytes }` fallback. A typed variant for a non-season-2 version needs a layout cited to a source, never guessed. This census tells the category packages (TABLE-1, the classes after it) which variants to write and from what.

## Inputs

- The client folder: `D:/DDON_02030004/nativePC/rom` (read only; archives are rArchive `.arc`).
- The explorer at its `main` (`D:/ddon-client-explorer`, read only): its CLI lists and extracts archive entries; build it into a target dir of your own under `C:/ddon-dwarf-reconstructor-rust/target/scratch/versions-1/`, never in the explorer's tree. Its DTI table (`dti_table.rs`) maps class hashes to classes and extensions.
- The season 2 ELF's load bodies, for each class's `getDataVersion()` / the version its load accepts: IDA 9.5's database of this ELF, on a private copy under `target/ida/` (the role variant's block says how), read-only.
- Layout sources for other versions, in this order: the PC season 3 database (`D:/research/DDON-binaries/IDA9.5/PC_DDON_03040008…`, a private copy, read-only), the older PS4 builds and launchers under `D:/research/DDON-binaries/IDA9.3/` (leads, not 02020005 facts), and ddon-extractor's season registries (`D:/ddon-extractor`, a lead to check, never a fact).

## The work

1. **Census.** For every class with files in the client folder, read each file's version word (at the offset its header shape puts it: magic+u16, magic+u32, u32, u16) and count files per (class, version). Put the census script in `specs/037-client-explorer/research/versions-1/` and its output table in the report.
2. **The season 2 version** of each class, cited to its load in the ELF (address and the comparison).
3. **For each (class, version) not the season 2 one:** the layout's source: which build's load reads it (address), and the field-level difference from season 2's layout. Where no source exists, say so: that version stays `Unknown` until one does.
4. rStageAdjoinList first, in full.

## Output

`specs/037-client-explorer/research/versions-1/report.md`: the census table, the citations, the per-version layout differences, what stays `Unknown`, and a summary of at most 300 words. Write nothing else, change no git state, and keep raw extracts in `target/scratch/versions-1/`, never under `specs/`.
