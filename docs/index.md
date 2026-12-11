# ddon-client-explorer

ddon-client-explorer opens the files of the Dragon's Dogma Online client, shows them, exports them to formats other programs edit, and writes the edited files back into the client's [archives](reference/glossary.md#archive). Every file it reads, it writes back to the same bytes: that [round trip](reference/glossary.md#round-trip) is checked byte for byte, so an edit changes only what you changed.

It comes as a command line (`ddon-client-explorer`), a window (`ddon-client-explorer-gui`), and Rust library crates that other programs build on.

## Where to start

These pages have two parts, one for each reason to be here.

<div class="grid cards" markdown>

- **[The user manual](manual/index.md)**: you play or mod the game and want to explore its [features](manual/features/index.md), export a model, texture, sound or stage, edit data, visualise cutscenes, or build a checked mod. No programming is assumed.
- **[The developer guide](developers/index.md)**: you want to know how the explorer works, use its crates from your own program (a game server links `ddon-client`), or change the explorer itself.

</div>

## What these pages do not explain

What the client's files *mean* (the archive format, each resource class and its fields, how the game uses them) is the subject of the [client data site](https://ddon-research.github.io/ddon-data-s2/). These pages link its pages wherever a class or a format matters, and never repeat them.

The [glossary](reference/glossary.md) holds every term both parts use; a term shows its meaning when you point at it. [Writing these pages](about/writing.md) is the style both parts follow.
