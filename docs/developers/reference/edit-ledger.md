# The edit ledger

The [edit ledger](../../reference/glossary.md#edit-ledger) is the list `fields --edits` prints: for each class, each field of its [document](../../reference/glossary.md#document) that holds bytes rather than named values, with what it is to someone editing, and at the end how many classes are [editable](../../reference/glossary.md#editable-class). It is built by `ddon_export::edit_ledger` from each class's document schema.

## What a byte field is

A byte field is a base64 string (a schema with `contentEncoding`) or an array of `uint8`. Two kinds of bytes are not fields of a class's layouts and are left out: text that keeps the bytes of a string that is not UTF-8, and the `Unknown` variant of a versioned class, a version with no layout, kept whole.

A field's place is written from `data`: `.name` for a property, `[]` for an array's items.

## The four kinds

Each field's kind is the `x-edit` keyword its own schema, or a schema on its path, carries:

| Kind | `x-edit` | Meaning |
| --- | --- | --- |
| <a id="payload"></a>**payload** | `{"kind": "payload", "route": "<command>"}` | Bytes an interchange import writes: the route names the command (`sound import`, `model import`, `texture`…). With `"only"`, the payload is one case of a shared field (one chunk id of a list of chunks), and the field's other cases stay opaque. |
| <a id="derived"></a>**derived** | `{"kind": "derived"}` | Bytes the writer computes, or writes from nothing, whatever the document holds. |
| <a id="by-files"></a>**by-files** | `{"kind": "by-files"}` | Bytes the document keeps only for a value its readable form has no reading for: the class is editable where no file of it needs them, which only its files tell. |
| <a id="opaque"></a>**opaque** | none, or another shape | Bytes kept as the file holds them, with no field or import for them. |

## The verdict

- A class is **editable** when each of its byte fields is a payload or derived.
- It is **editable by files** when it has no opaque field but some by-files ones.
- Otherwise it is not editable: its files still round-trip, and its named values can still be edited, but the opaque bytes cannot.

The last line, `classes editable N of M`, counts the editable classes of all the classes the schema reads, with those editable by files beside it. Across the 297 classes in the schema, 276 are directly editable and 21 are editable by files (`classes editable 276 of 297; by files 21`), leaving zero opaque classes. When a new class or field starts as raw bytes, [Add a typed field](../how-to/add-a-typed-field.md) is how it moves from opaque to editable.
