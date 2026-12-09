# The developer guide

This part is for programmers: those who want to understand how the explorer works, those who build on its library crates (a game server links `ddon-client` to read the client's tables), and those who change the explorer itself. It assumes Rust.

## What is here

- **Tutorial:** [a first program with ddon-client](tutorials/first-program.md) reads an archive, round-trips one of its files, and writes the archive back.
- **How-to guides:** [export the catalogue and names for a server](how-to/server-catalogue.md), [add a typed field and prove its round trip](how-to/add-a-typed-field.md), and [build and test](how-to/build-and-test.md).
- **Architecture**, after arc42's sections: [introduction and goals](architecture/index.md), [context and scope](architecture/context.md), [building blocks](architecture/building-blocks.md), three runtime views ([an edit and its write-back](architecture/runtime-edit.md), [an export and its resolution](architecture/runtime-export.md), [the catalogue for a server](architecture/runtime-catalogue.md)), the [deployment](architecture/deployment.md) (what runs where), the [cross-cutting concepts](architecture/concepts.md) (the document contract, the round-trip proof, the edit ledger, conformance), the [decisions](architecture/decisions.md), the [quality requirements](architecture/quality.md) and the [risks and technical debt](architecture/risks.md).
- **Reference:** [the library's entry points](reference/library.md) and [the edit ledger](reference/edit-ledger.md).

The API documentation of each crate (`cargo xtask doc`, or docs.rs for the published crates) lists every item; these pages say how the items fit together.

## What is not here

The client's file formats and the meaning of each class and field are the subject of the [client data site](https://ddon-research.github.io/ddon-data-s2/): the [archive format](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/), [XFS](https://ddon-research.github.io/ddon-data-s2/reference/formats/xfs/), [rTbl2](https://ddon-research.github.io/ddon-data-s2/reference/formats/rtbl2/) and every [resource class](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/). These pages link them and never restate them: here a format is something the explorer's code reads and writes, and each type in the code cites the header or function that defines its layout.

The repository's own rules for contributors (the gates, the architecture tests, the writing rules for code) are in its `AGENTS.md`.
