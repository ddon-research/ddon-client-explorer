# Check which classes can be edited

Every file the explorer reads, it writes back unchanged. Whether you can *change* a file value by value depends on its [class](../../reference/glossary.md#class): some parts of some files are kept as raw bytes, with no named values to edit. This guide finds out, for the file you have in mind, whether every part of it can be edited.

## 1. Find the file's class

The class is named at the top of the file's [document](../../reference/glossary.md#document) (`export`). `ddon-client-explorer fields` with no argument lists every class the explorer reads, with each class's file extension; the [client data site's list of classes](https://ddon-research.github.io/ddon-data-s2/reference/resource-classes/) says what each one holds.

## 2. Ask the edit ledger

```powershell
ddon-client-explorer fields --edits <class>
```

`fields --edits` prints the [edit ledger](../../reference/glossary.md#edit-ledger). For the class, it lists each [byte field](../../reference/glossary.md#byte-field) of its document (a part of the file kept as raw bytes rather than named values) and what that field is to you:

- **payload**: you edit it through another file, and the line names the command that reads it, such as `sound import` for a sound's samples or `model import` for a model's vertices;
- **derived**: the explorer computes it when it writes the file, so you never edit it;
- **by-files**: kept only for a value that some files hold and the readable form cannot express; the class is editable for the files that do not hold one;
- **opaque**: kept as the file holds it, with no named values.

Without a class, `fields --edits` lists every class and ends with `classes editable N of M` (with `; by files K` beside it when any class is editable by files). [The commands](../reference/commands.md#inspection-and-server) list the other options of `fields`.

## 3. Read the answer

Each class gets one of three verdicts in the `Editable` column:

- **[Editable](../../reference/glossary.md#editable-class)** (`yes`): every byte field is a payload or derived, so every value of its files can be changed by name or through its import.
- **Editable by files** (`by-files`): it has no opaque field, only `by-files` ones; a file of that class is editable when its exported document holds no kept `by-files` bytes, and if it holds any, those bytes round-trip unchanged while the named values can still be edited.
- **Not editable** (`no`): it has an opaque field; its files can still be exported, imported and written back unchanged, and their named values can still be edited, while the opaque bytes cannot be changed in a document.

The [edit ledger's reference](../../developers/reference/edit-ledger.md) in the developer guide says how each kind is declared.
