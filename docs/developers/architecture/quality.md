# Quality requirements

The [quality goals](index.md#quality-goals) say what matters most; this page makes each one concrete as [quality scenarios](../../reference/glossary.md#quality-scenario): what happens, how the explorer must respond, how that is measured, and which check holds it. A scenario no check holds is marked *not yet measured*.

The figure shows the quality tree: the goals in the middle, each refined into its scenarios on the right, and each scenario with the command that checks it. An arrow means "is refined into"; a red scenario is one no check holds yet.

![The quality tree](../../diagrams/architecture-quality.svg)

## Overview

| Goal | In short |
| --- | --- |
| **Byte-identical round trips** | What the explorer reads it writes back to the same bytes; an edit changes only what was edited. |
| **Coverage** | Every file of the client is read, and every value of it can be edited. |
| **Evidence** | Every layout comes from a source that says so. |
| **A usable library** | The domain crates take bytes and touch nothing else, and their public API changes only on purpose. |
| **Changeability** | A change is tested, and a contributor learns at once what it broke. |

## Scenarios

Each scenario names its source and stimulus, the response the explorer must give, the measure that decides it, and the check that holds it.

| | Source and stimulus | Response | Measure | Held by |
| --- | --- | --- | --- | --- |
| <a id="q1"></a>Q1 | A developer changes a class's reader or writer. | The class's unit tests write synthetic files with the schema, read them and write them back. | Every file comes back byte for byte. | `cargo xtask check`, in its `coverage` step, and CI. |
| <a id="q2"></a>Q2 | A developer changes a family of classes. | The family's [conformance](../../reference/glossary.md#conformance) rows read named files of a real client and check the explorer against them. | Every row passes; without a client folder each reports *unavailable*, never passed. | `cargo xtask conformance <family>` |
| <a id="q3"></a>Q3 | The [milestone run](../../reference/glossary.md#milestone-run) on the main line. | `verify` reads every known file and archive of the client, writes each back and compares, and with `--entries` every archive entry by its class. | Exit 0: every file and archive came back the same; exit 1 names the one that did not. | `ddon-client-explorer verify <rom> --entries` |
| <a id="q4"></a>Q4 | A modder imports an edited glTF model, motion or PNG texture. | The import writes the client's form; where the interchange file still holds the original's values, it writes the original's bytes. | Each edited entry is within its stated tolerance (a model's vertices within 0.01 cm, a motion's rotations within 0.5 degrees, a texture's texels within 32 of 255), and every other entry is byte for byte the client's. | `mod check` |
| <a id="q5"></a>Q5 | A developer types a field that held bytes. | The field leaves the [edit ledger's](../../reference/glossary.md#edit-ledger) opaque list, and the class becomes [editable](../../reference/glossary.md#editable-class) when it was the last. | The count `classes editable N of M` never falls from one change to the next. | *Not yet measured:* the ledger's verdicts are unit-tested (`crates/ddon-export/tests/it/edit_ledger.rs`), but no check compares the count with the one before. |
| <a id="q6"></a>Q6 | A developer adds or changes a layout. | The layout cites its source, by the header or function that defines it, beside the type. | Each class's field table matches its page on the [client data site](https://ddon-research.github.io/ddon-data-s2/). | `cargo xtask docs-check` |
| <a id="q7"></a>Q7 | A change makes a pure crate name `std::fs`, or depend on a crate its layer may not use. | The architecture tests fail. | The failure names the rule and the edge or path. | `cargo xtask check`, in its `xtask-tests` step (`xtask/tests/it/architecture.rs`), and CI; clippy's disallowed lists in each pure crate back it in `cargo xtask lint`. |
| <a id="q8"></a>Q8 | A change removes or alters an item of a library crate's public API. | The API is listed and compared with its [snapshot](../../reference/glossary.md#public-api-snapshot). | An item gone or changed fails; an item added is listed and passes. | `cargo xtask doc`, in `cargo xtask release-check` and the milestone run. |
| <a id="q9"></a>Q9 | Any change. | Every test and doc test runs instrumented. | At least 80% of lines covered, for the workspace and for each crate. | `cargo xtask coverage`, in `check` and CI (there `--no-gpu`). |
| <a id="q10"></a>Q10 | A reader opens a client folder in the window. | The window lists the archives from their tables, from the [index cache](deployment.md#what-they-write) where it is current. | How long the reader waits. | *Not yet measured.* |

The checks themselves, and how to run them, are in [Build and test](../how-to/build-and-test.md); the gaps between them and `check` are [risk R5](risks.md#r5).
