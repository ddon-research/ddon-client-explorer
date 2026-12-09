# Introduction and goals

These pages describe the explorer's architecture after arc42's sections: this page holds its goals, its constraints and its solution strategy; the next pages its [context](context.md), its [building blocks](building-blocks.md), three runtime views ([an edit](runtime-edit.md), [an export and its resolution](runtime-export.md), [the catalogue](runtime-catalogue.md)), its [deployment](deployment.md), its [cross-cutting concepts](concepts.md), its [decisions](decisions.md), its [quality requirements](quality.md) and its [risks and technical debt](risks.md).

## Requirements

The explorer reads and writes every file of the season 2 client of Dragon's Dogma Online, in both of its [layouts](../../reference/glossary.md#layout): the PC client's 32-bit files and the PS4 client's 64-bit ones. For people it shows those files and converts them to formats other programs edit (glTF, PNG, WAV, FLAC, BMFont, JSON, YAML) and back; for programs it is a set of library crates, of which a game server links `ddon-client` to read the client's tables.

## Quality goals

| Goal | What it means here |
| --- | --- |
| **Byte-identical round trips** | Every file and archive it reads, it writes back to the same bytes, checked byte for byte; an edit changes only what was edited. A check that did not run is *unavailable*, never passed. |
| **Coverage** | It reads every file of the client. A file no reader handles yet is a gap to close, never refused because the game's own load would refuse it. |
| **Evidence** | A file's layout comes from a source that says so (the client's code, its headers, a documented format), cited where the type is defined; never guessed from a sample. |
| **A usable library** | The domain crates read no file, start no process and read no environment: bytes in, bytes out, so another program can embed them. |

[Quality requirements](quality.md) makes each goal concrete as scenarios, each with the check that holds it; [risks and technical debt](risks.md) lists where the explorer still falls short of them.

## Constraints

These workspace rules bind every crate and tool in the repository:

- Rust, Windows first: every check runs in Git Bash or PowerShell, with no WSL.
- No game file is part of the repository: the tests write synthetic files with the schema, and the [conformance](../../reference/glossary.md#conformance) tests read a client folder named at run time.
- Formats, compression, hashes and ciphers come from maintained crates; third-party code is a dependency, never a copy.
- MIT licence for every crate.

## Solution strategy

The explorer is built as a domain with ports and adapters. The domain is the client's formats: containers and resources, their models, readers, writers and conversions. Around it, adapters reach the outside (the client folder on disk, the GPU), and the two applications compose them.

The figure shows the four layers from the applications at the top to the schema at the bottom. An arrow means "depends on": each layer uses only the layers below it, which the architecture tests check for every crate.

![The layers](../../diagrams/architecture-overview.svg)

- The **resource schema** declares each class once, as Rust structs read and written by binrw; the schema's derives give each record its field table and each class its document's JSON Schema.
- The **domain** builds the client's storage on the schema: archives, the index of every archive's table, the resources a file names, and the exports for readers.
- **Adapters** implement the domain's [ports](../../reference/glossary.md#port) for the real world.
- The **applications** parse arguments, read the environment and print.
