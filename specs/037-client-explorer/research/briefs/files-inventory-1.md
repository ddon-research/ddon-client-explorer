Slots: none.

# Brief: plan-FILES-INVENTORY-1: every client file outside the class census, and whether each is an MT resource (037 B2096's D4)

Role: researcher, plan-FILES-INVENTORY-1. Backlog B2096 (037). Read-only. Time box: 45 minutes.

IDA: none.

## Why

The lead number of spec 037: classes read and written back byte for byte, of 291; 285 on explorer main 80b83c7. The census M (291) counts the classes with loose files under `rom`. The user's decision D4 asks whether two other sets of files belong to M, and wants an inventory first: "Create an inventory of the files and check if they are MT-type resources or something else."
- **The folders beside `rom`:** `D:/DDON_02030004/nativePC/` holds `movie`, `sa`, `sound`, `system` and `usershader` beside `rom`.
- **The 74 files under `rom` with no class:** `verify`'s lines list four extensions: `dds` (12 files, 9,307,776 bytes), `lae` (3, 386 bytes), `tags` (2, 4 bytes) and `txt` (57, 80,146 bytes). The file is `C:/ddon-dwarf-reconstructor-rust/target/explorer/last-readers-1-verify.txt`, lines 297 to 306.

## Do

1. **List every file** in the five folders beside `rom`, and the 74 under `rom` (by extension through the explorer's catalog). For each: its path, size, extension and first 16 bytes in hex.
2. **Classify each file:**
   - **An MT resource:** a loose resource whose extension the DTI table names (`D:/ddon-client-explorer/crates/ddon-client/src/dti_table.rs`), whose header is one an MT class reads (a four-byte magic and a version, as the explorer's readers check), or an `.arc` archive whose entries are resources (list the entry classes).
   - **Another known format,** named by its magic or structure: DDS, Bink or another movie container, Wwise or another sound bank, a shader cache, plain text or XML, and so on.
   - **Unknown,** with its first bytes.
3. **Per folder and per extension:** the count, the bytes, the class or format, and whether the explorer already reads it (an archive the explorer opens, a class it reads).
4. **For the `rom` extensions with no class,** say why each has none:
   - no DTI entry;
   - a loose file the game opens by path, not as a resource;
   - a leftover.

   Cite the evidence: the DTI table, and a grep of the extension in `D:/ddon-data-s2/recompilation/src/` or `D:/ddon-data-s2/docs/reference/`.

## Rules

- Read-only: change no repository file outside your output folder, and no git state.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- Run no build.
- The explorer's release CLI may be used read-only if it is already built (`D:/ddon-client-explorer/target/release/`, or `C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/`).
- Say "N of M" with M stated.
- Never delete files by hand.

## Done

Your scripts and the inventory TSV (path, size, extension, first bytes, class or format, MT resource yes or no, read by the explorer yes or no) go under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/files-inventory-1/`. Your final message is the report, which the hook saves as `files-inventory-1/report.md`, at most 600 words:
- the table per folder and extension;
- the MT resources found outside M;
- for each set, what including it in M would add to the lead number's denominator.
