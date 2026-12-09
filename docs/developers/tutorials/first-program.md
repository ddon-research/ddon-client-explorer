# A first program with ddon-client

In this tutorial you write a small Rust program on `ddon-client`, the explorer's library of the client's storage. It reads an [archive](../../reference/glossary.md#archive), names the [class](../../reference/glossary.md#class) of each [entry](../../reference/glossary.md#archive-entry), reads each file of a class the library knows and writes it back, checks the [round trip](../../reference/glossary.md#round-trip), and writes the archive again. These are the calls the command line's `verify` and `replace` are made of.

You need Rust (the explorer's crates build with Rust 1.89 or newer) and a client folder.

## 1. Make the project

```powershell
cargo new first-program
cd first-program
cargo add ddon-client
```

`ddon-client` re-exports the resource schema (`ddon-schema`), so this one dependency reaches every class's reader and writer. To build against a checkout of the explorer instead, write `ddon-client = { path = "<checkout>/crates/ddon-client" }` in `Cargo.toml`.

## 2. Write the program

Put this in `src/main.rs`:

```rust
use ddon_client::container::{Archive, Cipher};
use ddon_client::{Layout, catalog, dti};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("usage: first-program <archive.arc>")?;
    let bytes = std::fs::read(&path)?;
    let cipher = Cipher::pc()?;

    let Archive::Resources(mut archive) = Archive::read(&bytes, &cipher)? else {
        return Err("an ARCS file lists ids and holds no entries".into());
    };

    let mut checked = 0;
    for entry in &mut archive.entries {
        let info = entry.info();
        let class = dti::class_of(info.type_id);
        let name = class.map_or("unknown class", |class| class.name);
        println!("{}  {name}", info.path_text());

        // A class the schema reads: read the file, write it back, compare.
        let Some(format) = class.and_then(|class| catalog::by_class(class.name)) else {
            continue;
        };
        let content = entry.inflate()?.data;
        let written = format.round_trip(&content, Layout::Pc)?;
        assert_eq!(written, content, "{} did not round-trip", info.path_text());
        entry.set_content(&written)?;
        checked += 1;
    }

    let rewritten = Archive::Resources(archive).write(&cipher)?;
    std::fs::write("rewritten.arc", &rewritten)?;
    println!("{checked} files read and written back the same; rewritten.arc written");
    Ok(())
}
```

What each step does:

- `Cipher::pc()` is the PC client's archive key. `Archive::read` takes the archive's bytes apart, deciphering an ARCC archive with it; an ARCS file is a list of ids (`Archive::Ids`) and holds no files. The data site's [archive page](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/) describes the three forms.
- Each entry carries its path and its [type id](../../reference/glossary.md#type-id). `dti::class_of` names the class the id stands for, and `catalog::by_class` finds the class's reader and writer, where the library has one.
- `inflate` gives the entry's file. `round_trip` reads it in the PC [layout](../../reference/glossary.md#layout) and writes the model back; the library's promise is that the bytes come back the same.
- `set_content` puts a file back into its entry, compressed the way the client compresses, and `write` lays the archive out again under its cipher.

The program does no file system work of its own beyond reading and writing two files: the library takes bytes and gives bytes, and reads no file itself.

## 3. Run it

```powershell
cargo run --release -- "C:\Games\DDON\nativePC\rom\ui\GUIField.arc"
```

It prints each entry's path and class, then the count:

```text
ui\00_font\ddo_font_img_fly  rGUIFont
ui\01_hud\damage  rGUI
ui\01_hud\gauge_shake  rGUI
46 files read and written back the same; rewritten.arc written
```

## Where to go next

From here you can edit documents through `ddon-export`, read a whole client folder through `ddon-client-fs`, or look up the client's file formats:

- To edit a value rather than write the file back unchanged, read the file into its model, change the field, and write the model: [the library's entry points](../reference/library.md) name the calls, and `ddon-export`'s `document` feature turns a model into a JSON or YAML [document](../../reference/glossary.md#document) and back.
- To read a whole client folder rather than one archive, `ddon-client-fs` finds the folder and indexes every archive's table: [Export the catalogue and names for a server](../how-to/server-catalogue.md) uses it.
- What the files hold is explained on the [client data site](https://ddon-research.github.io/ddon-data-s2/), the archive's layout on its [archive page](https://ddon-research.github.io/ddon-data-s2/reference/formats/archive/).
