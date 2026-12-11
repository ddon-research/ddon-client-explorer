Slots: none.

# Brief: plan-ENRICH-RESEARCH-1: what metadata can optionally enrich the explorer's full export, as ddon-extractor's does (037 B2124)

Role: researcher, plan-ENRICH-RESEARCH-1. Backlog B2124 (037). Read-only. Time box: 60 minutes.

IDA: none.

## Why

The user, 2026-12-04: "After adding read/write support for all client resources in season 2, I want you to run a researcher and check on the kind of metadata we can use to optionally enrich the full export dump like I did in ddon-extractor. Usually I added links to GMD files or name lookups for items and NPCs etc. or added a translation of raw numbers to their named enums. This must be a togglable behavior."

Spec 037's lead number is classes read and written back, of 291; 285 on explorer main, and the last six are running. This research moves none of it. It plans the next feature on top: the export enriched on request, for modders and the server work.

## The sources to read

- **ddon-extractor** (`D:/ddon-extractor`, the user's Java tool, read only):
  - `README.adoc`: the `-m, --meta-information` option and the translation CSV argument;
  - `lib-api/.../api/serialization/MetaInformation.java` and `MetaInformationIntrospector.java`;
  - `lib-season2/.../season2/logic/resource/ResourceMetadataLookupUtilSeason2.java`;
  - `lib-common/.../logic/resource/ClientResourceFileManager.java`;
  - the deserializers that attach meta information (`rg -l MetaInformation` under `lib-common` and `lib-season2`).
- **Its output for this client,** to see the enrichment as it looks: `D:/ddon-data-s2/client/02030004` (JSON).
- **The explorer** (`D:/ddon-client-explorer`, main):
  - the `export` command and the document model (`crates/ddon-cli/src/document/`, the `#[model]` and field-table attributes in `crates/ddon-client/src/core/`);
  - what it already names (enums, flags, `Text`), and how `import` reads a document back byte for byte.
- **Enum sources:**
  - the DWARF enum types in the reconstructor's bundle `C:/ddon-dwarf-reconstructor-rust/output_2026-12-02_024_merge974/` (the headers' `enum` definitions, and a field's DWARF type);
  - the class pages under `D:/ddon-data-s2/docs/reference/resource-classes/`;
  - the recompilation sources `D:/ddon-data-s2/recompilation/src/`.
- **The GMD and message data:** the rGUIMessage / GMD class in the explorer. Find the user's translation CSV, if it is on the machine.

## Questions

1. **ddon-extractor's enrichment, catalogued.** Every kind it adds, with the classes and fields it applies to and its counts. The kinds to expect:
   - links to GMD messages, by key or index;
   - name lookups for items, NPCs, quests, stages, enemies, skills, jobs;
   - raw numbers translated to named enums or flags;
   - anything else.

   For each kind: the source it reads (a client resource class, a GMD file, the translation CSV, a table hard-coded in the Java), and how it joins (the key, the table).
2. **The same in the explorer.**
   - **The source:** for each kind, does the explorer read its source today (class read or not; GMD read or not)?
   - **The key:** what joins a field to it (an id, an index, a hash)?
   - **The enums:** for each, would the name come from DWARF (the field's declared enum type; give how many of the explorer's fields have an enum type in DWARF), from the docs, or from ddon-extractor's tables? Where DWARF declares only an integer, say so.
3. **The design constraints.**
   - Enrichment is optional and off by default: a flag on `export`.
   - `import` must still write the file byte for byte from an enriched document: enrichment never replaces a value.
   - Compare where it can go:
     - beside each value (a sibling key);
     - in a separate sidecar;
     - in a document header.

     Say which keeps `import` and `check` simplest.
   - Give the cost per export: the lookups need the whole client's tables loaded once.
4. **A ranked list of enrichment kinds,** by fields covered times use (modders, server work). Each with its source and size in agent-hours, and the count it would move: fields enriched, of the fields the explorer exports.

## Rules

- Read-only: change no repository file outside your output folder, and no git state, in any of the three repositories.
- Never write into `D:/DDON_02030004` or `D:/ddon-data-s2`.
- No build; the explorer's built release CLI may be run read-only (`C:/ddon-dwarf-reconstructor-rust/target/explorer/main-release/release/ddon-client-explorer.exe`), with scratch under your output folder.
- Say "N of M" with M stated.
- Never delete files by hand.

## Done

Your scripts and tables go under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/enrich-research-1/`. Your final message is the report, which the hook saves as `report.md` there, at most 900 words:
- the catalogue;
- the explorer's sources and keys;
- the enum sources with their counts;
- the design compared and one recommended;
- the ranked list, with its sizes and counts.
