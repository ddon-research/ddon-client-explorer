# Your first edit

In this tutorial you point the explorer at your client, take one file out of its archive, export it as a [document](../../reference/glossary.md#document), change a value in it, and build a new archive that holds the change. At the end, `mod check` confirms that your archive differs from the client's in that value alone.

You need an installed PC client of season 2 and a terminal (Windows Terminal or PowerShell). The commands below write `ddon-client-explorer`; run it from the folder that holds `ddon-client-explorer.exe`, or put that folder on your `PATH`. Where a command shows `<archive>` or `<entry>`, put in the names you chose in step 2.

## 1. Tell the explorer where the client is

The explorer reads the [client folder](../../reference/glossary.md#client-folder): the game's `nativePC` folder, or the `rom` folder inside it. Name it once in the `DDON_CLIENT_DIR` environment variable, so you need not type it again:

```powershell
$env:DDON_CLIENT_DIR = "C:\Games\DDON\nativePC"
ddon-client-explorer client
```

`client` prints the folder it will read, or why it found none. The window (`ddon-client-explorer-gui`) reads the same variable.

## 2. Take the files out of an archive

The game's files sit inside [archives](../../reference/glossary.md#archive) under `rom`. You can search the archive index with `find` (`ddon-client-explorer find "**/*.mod"` or `--class rItemList`) or browse visually in [the window](../reference/window.md). Pick an archive, and `extract` writes its files into a folder of their own, with the archive's [manifest](../../reference/glossary.md#manifest) beside it:

```powershell
ddon-client-explorer extract "$env:DDON_CLIENT_DIR\rom\<archive>.arc" work\files
```

Look into `work\files`: each file keeps its path inside the archive, and that path is its `<entry>`. Pick a file whose extension names a kind of file the explorer reads: `ddon-client-explorer fields` lists them all, and the [client data site's list of classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) says what each holds. The window shows the same files, and is the easier way to browse: see [the window](../reference/window.md).

## 3. Export the file as a document

```powershell
ddon-client-explorer export work\files\<archive>\<entry> --to yaml -o work\mod
```

The document starts with the file's [class](../../reference/glossary.md#class) and [layout](../../reference/glossary.md#layout), then every value under its name. Add `--enrich "$env:DDON_CLIENT_DIR\rom"` and the explorer also writes, beside each item, stage, quest or NPC number, enum value and `cResPath` resource, the name or path the game uses for it.

## 4. Change a value

Open the document in your text editor, change one number, and save it. Before going on, let the explorer check it:

```powershell
ddon-client-explorer check work\mod\<the document>
```

`check` writes the file in memory and reports each problem with the place in the document where it is, such as a value too large for its field. It writes nothing.

## 5. Write the mod's manifest and build the archive

A [mod](../../reference/glossary.md#mod) is a folder with your edited files and a manifest, `mod.json`. The manifest names the [client build](../../reference/glossary.md#client-build) the mod is for and, for each edited file, the archive and the entry it replaces and the entry's SHA-256 hash (a fingerprint of its bytes) as `extract` wrote it. The hash lets the explorer tell when the client has changed since. Create `work\mod\mod.json` and add your edited document with `mod init` and `mod add`:

```powershell
ddon-client-explorer mod init -o work\mod
ddon-client-explorer mod add work\mod --archive <archive>.arc --entry <entry> --file <the document>
```

`mod init` reads the client build from `$env:DDON_CLIENT_DIR`, and `mod add` computes `base_sha256` from the client's archive automatically (or accepts `--base-sha256` when no client folder is present). The generated `work\mod\mod.json` looks like:

```json
{
  "client": "02030004",
  "files": [
    {
      "document": "<the document>",
      "archive": "<archive>.arc",
      "entry": "<entry>",
      "base_sha256": "<the client entry's SHA-256>"
    }
  ]
}
```

`archive` is the archive's path under `rom` and `entry` the file's path inside the archive's folder, both written with `/`. Then build:

```powershell
ddon-client-explorer mod build work\mod --client "$env:DDON_CLIENT_DIR\rom" -o work\built
```

`mod build` reads each file the manifest names, checks that the client's entry is still the one the mod was made from, and writes each changed archive into `work\built`. It prints a `note` line for each thing an import changed beyond your values, and writes nothing if anything is wrong.

## 6. Check the result

```powershell
ddon-client-explorer mod check work\mod work\built --client "$env:DDON_CLIENT_DIR\rom"
```

`mod check` exports each entry you edited again and compares it with your document, then reads every entry of the archive back and compares every entry you did not edit with the client's, byte for byte. Its `unchanged` line counts them:

```text
read-back   <archive>.arc   9 of 9 entries
unchanged   <archive>.arc   8 of 8 entries byte for byte
checked     1 archives      1 files
```

When it passes, the archive in `work\built` is the client's archive with your one change.

## What you have learned

You have taken a file out of an archive, edited it as a document, and put it back with a check that nothing else changed. The same round works for models, textures and sounds, each through its own export: [export a model to glTF](../how-to/export-a-model.md) and [replace a sound](../how-to/replace-a-sound.md) show the commands, and [the commands](../reference/commands.md) lists them all.
