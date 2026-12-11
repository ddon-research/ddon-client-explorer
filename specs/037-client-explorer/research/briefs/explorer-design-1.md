Slots: none.

# Brief: plan-EXPLORER-DESIGN-1: the explorer's target design: one domain library, the schema described with binrw, shared abstractions, ddon-extractor's architecture as inspiration (037 B24)

Role: researcher, plan-EXPLORER-DESIGN-1. Time box: 60 minutes. Read only: write only your report (and a sketch, as text in it) under `C:/ddon-dwarf-reconstructor-rust/specs/037-client-explorer/research/explorer-design-1/`.

IDA: none.

## Why

The user, 2026-11-30, on the explorer (`D:/ddon-client-explorer`, main 621bce9):

- "You are also not applying any kind of polymorphisms, templating, abstractions or whatever other language features exist to reduce code duplication." Example: `crates/ddon-schema/src/motion_list.rs` defines its own `MAGIC` and `VERSION` constants (24 files do); "Where is the object hierarchy or inheritance features or any other kind of pattern to abstract this stuff?"
- "I do want you to go for Rust idioms, but right now everything is just a flat implementation which will be horrendous to ever refactor. Where are code sharing aspects? Where are the APIs?"
- "What happened to using a library to describe the schema as initially researched?" The scope research (`specs/031-hybrid-reconstruction/research/scripts/explorer-scope-0/scope.md`, finding 1 and the comparison table) chose binrw 0.15 (seeks, magic, asserts, import arguments for PC versus PS4 widths, computed counts; its gap: no `BinWrite` for `FilePtr`). Today binrw is used only in `ddon-container`; `ddon-schema` hand-writes a `Reader`/`Writer` stream per class.
- "You should have a look at ddon-extractor for some clean architecture inspirations": `D:/ddon-extractor` (the user's Java resource decoders): its module and package structure, its resource base types and how a class's header, magic and version are shared, its reader abstractions, its separation of model, parsing and output.
- Also binding: domain-driven design and hexagonal architecture as this repository applies them (one domain library with the formats as modules, pure model and parsing, adapters at the edge, dev tooling outside product crates); tests separated from source (behaviour through the public API from the crate's `tests/` directory); comments documenting the as-is state. EXPLORER-AUDIT-1 is auditing the current code against those rules beside you; you design the target.

## Questions

1. **ddon-extractor:** its architecture in a page: packages, base classes and interfaces (the resource hierarchy, the reader, the header with magic and version), what they share, and what translates to Rust idioms (traits with associated constants and types, generics over the layout, derive macros, enums for closed sets) versus what does not (inheritance chains).
2. **The schema with binrw:** how the explorer's classes map onto `#[binrw]` types: magic as `#[brw(magic = …)]`, version checks as asserts, the PC/PS4 layout as an import argument or a type parameter, offsets and pointers (binrw's `FilePtr` gap for writing: how others close it: a layout pass, `#[bw(calc)]`, a two-pass writer), counts by `calc`. Measure the fit on three real classes of different shapes (an rTbl2 class, an XFS class, rMotionList or rZone): sketch each as binrw types in the report, and name what binrw cannot express and the smallest shared helper that covers it.
3. **Shared abstractions:** the traits and types every resource shares (a `Resource` trait with its DTI, extension, magic, version, layout-generic read and write; the round-trip and field-table capabilities as traits implemented once or derived), and where a derive macro of our own would remove repetition (field tables, document export) instead of per-class code.
4. **The target crate layout** with its APIs: the domain library's modules (containers, resources by category, the shared resource core), the adapters (file system, client folder, CLI), the dev tooling (xtask or `tools/`), each boundary with one line of reason; the public API of the domain library as a short list of entry points.
5. **The migration:** how to move from today's code without losing a byte-for-byte round trip: the order (shared core first, then one category at a time with conformance after each), and the cut into packages with disjoint files. Whether rewriting class by class is cheaper than adapting.

## Report

`research/explorer-design-1/report.md`: the answers with the sketches, a decision list (each with its reason and the alternative rejected), the package cut, and a summary of at most 300 words.
